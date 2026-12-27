use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ecow::eco_format;
use flate2::read::GzDecoder;
use typst_kit::downloader::{Downloader, SystemDownloader};
use typst_kit::files::FsRoot;
use typst_kit::packages::{FsPackages, SystemPackages};
use typst_library::diag::{PackageError, PackageResult};
use typst_syntax::package::{PackageSpec, PackageVersion};

use crate::config::{NamespaceEntry, NamespaceSource, ReleasesSource};

mod git;
mod manifest;
mod path;

pub use git::GitPackages;
pub use manifest::{
    PackageIndex, find_package_in_dirs, manifest_package_assets, prewarm_packages,
    scan_project_package_imports, scan_transitive_package_imports, typst_package_search_dirs,
};
pub use path::PathPackages;

/// The download base `@rheo` uses when no `[packages.rheo]` table overrides it.
const REGISTRY_URL: &str = "https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages";

/// The user agent every package download identifies itself with.
const USER_AGENT: &str = concat!("rheo/", env!("CARGO_PKG_VERSION"));

/// Where one configured namespace serves packages from.
pub(crate) trait PackageSource: Send + Sync {
    fn obtain(&self, spec: &PackageSpec) -> PackageResult<FsRoot>;
    fn kind(&self) -> SourceKind;

    /// The directory holding this source's `<name>/<version>/` trees for
    /// `namespace`, fetching it first where it must be (a repository
    /// checkout). `None` when the source has nowhere to keep one.
    fn package_root(&self, namespace: &str) -> PackageResult<Option<PathBuf>>;

    /// Delete any cached checkouts backing this source. Only a repository ref
    /// has one to prune.
    fn prune(&self) -> std::io::Result<usize> {
        Ok(0)
    }
}

/// Which kind of `[packages.<ns>]` table backs a namespace.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceKind {
    Repo,
    Releases,
    Path,
}

/// Runs `f` the first time only, for a one-time log line that would otherwise
/// repeat on every `obtain`.
struct Announce(AtomicBool);

impl Announce {
    fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    fn once(&self, f: impl FnOnce()) {
        if !self.0.swap(true, Ordering::Relaxed) {
            f();
        }
    }
}

/// The base directory every package cache lives under.
fn cache_root() -> Option<PathBuf> {
    dirs::cache_dir()
}

/// Why [`package_dir`] found no directory for a spec.
struct NotFound {
    /// The versioned path (`<name>/<version>/`), which didn't exist.
    dir: PathBuf,
    /// What the flat `<name>/typst.toml` said, when it didn't match.
    flat: Flat,
}

/// What a flat package directory's `typst.toml` yielded.
#[derive(Debug, PartialEq)]
enum Flat {
    /// No `typst.toml` there.
    Missing,
    /// A `typst.toml` exists but can't be read, parsed, or lacks a valid
    /// `[package] version`.
    Unusable,
    /// The manifest declares this version.
    Declares(PackageVersion),
}

impl NotFound {
    /// The clause appended to a backend's not-found message, empty when no
    /// flat manifest disagreed.
    fn mismatch(&self) -> String {
        let manifest = self.dir.parent().unwrap_or(&self.dir).join("typst.toml");
        match &self.flat {
            Flat::Declares(v) => format!(": {} declares {v}", manifest.display()),
            Flat::Unusable => format!(": {} has no readable [package] version", manifest.display()),
            Flat::Missing => String::new(),
        }
    }
}

/// The directory for `@<ns>/<name>:<version>` under `root` (and `subdir`, when
/// set). Typst's `<name>/<version>/` wins when it exists; otherwise a flat
/// `<name>/` serves the package if its `typst.toml` declares exactly that
/// version. `Err` carries the versioned path, so each backend can word its own
/// not-found error around it, plus any version the flat manifest declared.
fn package_dir(root: &Path, subdir: &str, spec: &PackageSpec) -> Result<PathBuf, NotFound> {
    let mut flat = root.to_path_buf();
    if !subdir.is_empty() {
        flat.push(subdir);
    }
    flat.push(spec.name.as_str());
    let versioned = flat.join(spec.version.to_string());
    if versioned.exists() {
        return Ok(versioned);
    }
    match flat_manifest_version(&flat) {
        Flat::Declares(v) if v == spec.version => Ok(flat),
        found => Err(NotFound {
            dir: versioned,
            flat: found,
        }),
    }
}

/// What `<dir>/typst.toml` says about its `[package] version`.
fn flat_manifest_version(dir: &Path) -> Flat {
    let path = dir.join("typst.toml");
    if !path.exists() {
        return Flat::Missing;
    }
    let version = (|| {
        let content = std::fs::read_to_string(&path).ok()?;
        let value: toml::Value = toml::from_str(&content).ok()?;
        value.get("package")?.get("version")?.as_str()?.parse().ok()
    })();
    match version {
        Some(v) => Flat::Declares(v),
        None => Flat::Unusable,
    }
}

/// A filesystem-safe stand-in for a source's URL — a git remote or a releases
/// host. Hashed rather than sanitised: a URL carries `:`, `/` and `@`, and any
/// escaping scheme that stayed readable would also have to stay injective.
///
/// `DefaultHasher` is deterministic across runs but not promised to be stable
/// across Rust versions; the cost of it changing is one re-fetch, not a wrong
/// answer, since what sits under a slug names its own content — a commit sha, or
/// an immutable `<name>-<version>` release.
pub(super) fn slug(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// One configured namespace's backend, plus the `packages` key limiting which
/// package names it applies to (`None` means the whole namespace).
struct ConfiguredSource {
    backend: Box<dyn PackageSource>,
    only: Option<Vec<String>>,
}

impl ConfiguredSource {
    /// Whether `name` resolves through this source rather than falling through
    /// to the namespace's default.
    fn applies_to(&self, name: &str) -> bool {
        match &self.only {
            None => true,
            Some(names) => names.iter().any(|n| n == name),
        }
    }
}

/// Resolves a package spec to a directory on disk, routing by namespace.
///
/// Built once per build and shared, because the repository backends memoise
/// their resolved sha — a resolver per file read would run `ls-remote` per file
/// read.
pub struct PackageResolver {
    /// Namespaces with a `[packages.<ns>]` table. Consulted FIRST, so
    /// `[packages.rheo]` overrides the built-in `@rheo` rather than losing to
    /// it — that override is how a project tests a branch of rheo-packages.
    configured: HashMap<String, ConfiguredSource>,
    rheo: RheoPackages,
    universe: SystemPackages,
}

impl PackageResolver {
    pub fn new(sources: &HashMap<String, NamespaceEntry>) -> Self {
        let configured = sources
            .iter()
            .map(|(namespace, entry)| {
                let backend: Box<dyn PackageSource> = match &entry.source {
                    NamespaceSource::Repo(repo) => {
                        Box::new(GitPackages::new(namespace, repo.clone()))
                    }
                    NamespaceSource::Releases(releases) => {
                        Box::new(RheoPackages::with_source(downloader(), releases.clone()))
                    }
                    NamespaceSource::Path(path) => {
                        Box::new(PathPackages::new(namespace, path.clone()))
                    }
                };
                let only = entry.only().cloned();
                (namespace.clone(), ConfiguredSource { backend, only })
            })
            .collect();

        Self {
            configured,
            rheo: RheoPackages::new(downloader()),
            universe: SystemPackages::new(downloader()),
        }
    }

    pub fn obtain(&self, spec: &PackageSpec) -> PackageResult<FsRoot> {
        match self.configured.get(spec.namespace.as_str()) {
            Some(source) if source.applies_to(spec.name.as_str()) => source.backend.obtain(spec),
            _ if spec.namespace == "rheo" => self.rheo.obtain(spec),
            _ => self.universe.obtain(spec),
        }
    }

    /// Delete every cached repository checkout backing this project's
    /// namespaces, returning `(namespace, checkouts removed)` per namespace.
    ///
    /// Only the namespaces this project declares — another project's cache is
    /// none of its business. Namespace-level regardless of `packages`: the
    /// checkout cache is per repository, not per package.
    pub fn prune_checkouts(&self) -> Vec<(String, std::io::Result<usize>)> {
        let mut pruned: Vec<(String, std::io::Result<usize>)> = self
            .configured
            .iter()
            .filter(|(_, source)| source.backend.kind() == SourceKind::Repo)
            .map(|(namespace, source)| (namespace.clone(), source.backend.prune()))
            .collect();
        pruned.sort_by(|a, b| a.0.cmp(&b.0));
        pruned
    }

    /// Whether this `(namespace, name)` pair resolves through a
    /// `[packages.<ns>]` table.
    pub fn is_configured(&self, namespace: &str, name: &str) -> bool {
        self.configured
            .get(namespace)
            .is_some_and(|source| source.applies_to(name))
    }

    /// Whether `obtain` serves this pair from one of rheo's own backends
    /// (a `[packages.<ns>]` table or the built-in `@rheo` releases) rather
    /// than Typst's system package directories.
    pub fn serves(&self, namespace: &str, name: &str) -> bool {
        self.is_configured(namespace, name) || namespace == "rheo"
    }

    /// Whether this `(namespace, name)` pair is served from a repository ref or
    /// a directory on disk, rather than a releases host. Neither carries a
    /// build output, so their packages use their source-mode asset block.
    pub fn is_source_backed(&self, namespace: &str, name: &str) -> bool {
        self.configured.get(namespace).is_some_and(|source| {
            source.applies_to(name)
                && matches!(source.backend.kind(), SourceKind::Repo | SourceKind::Path)
        })
    }

    /// Whether this `(namespace, name)` pair is served from a directory on
    /// disk.
    ///
    /// Unlike a repository ref (a sha-keyed cache directory) or a release (an
    /// immutable, version-keyed cache directory), a `path` source's tree can
    /// change while a watch is running — editing it is the whole point — so a
    /// watch must cover it regardless of whether the package declares any
    /// `[tool.rheo.*]` assets. See `Build::watch_asset_spec`.
    pub fn is_path_backed(&self, namespace: &str, name: &str) -> bool {
        self.configured.get(namespace).is_some_and(|source| {
            source.applies_to(name) && source.backend.kind() == SourceKind::Path
        })
    }

    /// Lays out `dir` as a Typst package path that resolves the way this
    /// resolver does, for a compiler that knows only Typst's own package
    /// directories — the language server's tinymist child, handed `dir` as
    /// `--package-path`.
    ///
    /// Typst looks a package up in its package path first, then in its
    /// download cache, so `dir` takes the place of `local` (the user's
    /// `XDG_DATA_HOME/typst/packages`) and carries both what `local` held and
    /// every `[packages.<ns>]` table, which wins over it as it does here:
    /// - a configured namespace is a directory of `<name>/<version>` links
    ///   into its source (a repository checkout at the ref's current sha, a
    ///   directory on disk, a releases cache). A flat package, whose
    ///   `typst.toml` declares its version, gets a `<version>` link to the
    ///   `<name>` directory itself, since Typst knows only the versioned
    ///   layout;
    /// - a namespace configured for some `packages` only holds those names
    ///   the same way, and the rest as symlinks to `local`;
    /// - every other namespace in `local` is a symlink to it.
    ///
    /// Anything already in `dir` is replaced. A configured source that cannot
    /// be fetched is skipped with a warning, as a compile would fail on it
    /// anyway and report why.
    pub fn link_package_path(&self, dir: &Path, local: Option<&Path>) -> std::io::Result<()> {
        if dir.symlink_metadata().is_ok() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir_all(dir)?;

        let local_entries = |sub: &Path| -> Vec<(String, PathBuf)> {
            let Some(local) = local else {
                return Vec::new();
            };
            let Ok(entries) = std::fs::read_dir(local.join(sub)) else {
                return Vec::new();
            };
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
                .collect()
        };

        for (namespace, source) in &self.configured {
            let root = match source.backend.package_root(namespace) {
                Ok(Some(root)) => root,
                Ok(None) => continue,
                Err(err) => {
                    tracing::warn!(namespace, %err, "could not link a configured namespace into the package path");
                    continue;
                }
            };
            let link = dir.join(namespace);
            match &source.only {
                None => {
                    std::fs::create_dir_all(&link)?;
                    if let Ok(entries) = std::fs::read_dir(&root) {
                        for entry in entries.filter_map(|entry| entry.ok()) {
                            let Ok(name) = entry.file_name().into_string() else {
                                continue;
                            };
                            if entry.path().is_dir() {
                                link_package_versions(&entry.path(), &link.join(name))?;
                            }
                        }
                    }
                }
                Some(names) => {
                    std::fs::create_dir_all(&link)?;
                    for name in names {
                        let source = root.join(name);
                        if source.is_dir() {
                            link_package_versions(&source, &link.join(name))?;
                        }
                    }
                    for (name, path) in local_entries(Path::new(namespace)) {
                        if !names.contains(&name) {
                            symlink_dir(&path, &link.join(name))?;
                        }
                    }
                }
            }
        }
        for (namespace, path) in local_entries(Path::new("")) {
            if !self.configured.contains_key(&namespace) {
                symlink_dir(&path, &dir.join(namespace))?;
            }
        }
        Ok(())
    }

    /// Whether rheo knows how to fetch this `(namespace, name)` pair ahead of
    /// the asset scan.
    ///
    /// A namespace rheo cannot fetch must stay skipped rather than attempting a
    /// download, but a CONFIGURED pair must not be skipped: pre-warming runs
    /// before asset detection, so a package missing from disk at that moment
    /// contributes no stylesheet and the build still succeeds.
    pub fn is_prewarmable(&self, namespace: &str, name: &str) -> bool {
        self.is_configured(namespace, name) || matches!(namespace, "preview" | "rheo")
    }
}

/// Lays out `link` as a Typst `<name>/` directory for the package at `source`:
/// a link per versioned subdirectory, plus a `<version>` link to `source`
/// itself when its `typst.toml` declares one. A versioned subdirectory wins
/// over a flat manifest naming the same version, as in [`package_dir`].
fn link_package_versions(source: &Path, link: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(link)?;
    if let Ok(entries) = std::fs::read_dir(source) {
        for entry in entries.filter_map(|entry| entry.ok()) {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.parse::<PackageVersion>().is_ok() && entry.path().is_dir() {
                symlink_dir(&entry.path(), &link.join(name))?;
            }
        }
    }
    if let Flat::Declares(version) = flat_manifest_version(source) {
        let flat_link = link.join(version.to_string());
        if flat_link.symlink_metadata().is_err() {
            symlink_dir(source, &flat_link)?;
        }
    }
    Ok(())
}

/// A symlink at `link` to the directory `target`.
#[cfg(unix)]
fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A symlink at `link` to the directory `target`.
#[cfg(windows)]
fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

fn downloader() -> SystemDownloader {
    SystemDownloader::new(USER_AGENT)
}

/// Where the built-in `@rheo` backend caches: the shared Typst package cache,
/// which an unconfigured namespace also resolves from.
fn builtin_cache_root(root: &Path) -> PathBuf {
    root.join("typst/packages")
}

/// Where a namespace configured with `releases = ...` caches. Keyed by the
/// source, so two projects backing one namespace name with different hosts
/// cannot serve each other stale packages, and nothing dropped in the shared
/// Typst cache can shadow what the project declares.
fn releases_cache_root(root: &Path, source: &ReleasesSource) -> PathBuf {
    root.join("rheo/releases").join(slug(source.source_key()))
}

/// Downloads and caches packages served as release tarballs.
///
/// Packages are stored as `{name}-{version}.tar.gz` release assets under the tag
/// `{name}-{version}`. The host comes from the namespace's `releases` key, or
/// from the built-in rheo-packages base when a project configures nothing.
pub struct RheoPackages {
    source: ReleasesSource,
    cache: Option<FsPackages>,
    downloader: SystemDownloader,
}

impl RheoPackages {
    /// The built-in `@rheo` backend, serving from the rheo-packages releases.
    pub fn new(downloader: SystemDownloader) -> Self {
        let source = ReleasesSource::Base(REGISTRY_URL.to_string());
        let cache = cache_root().map(|d| FsPackages::new(builtin_cache_root(&d)));
        Self::with_root(downloader, source, cache)
    }

    /// A backend for a namespace configured with `releases = ...`.
    pub fn with_source(downloader: SystemDownloader, source: ReleasesSource) -> Self {
        let cache = cache_root().map(|d| FsPackages::new(releases_cache_root(&d, &source)));
        Self::with_root(downloader, source, cache)
    }

    fn with_root(
        downloader: SystemDownloader,
        source: ReleasesSource,
        cache: Option<FsPackages>,
    ) -> Self {
        Self {
            source,
            cache,
            downloader,
        }
    }

    pub fn obtain(&self, spec: &PackageSpec) -> PackageResult<FsRoot> {
        // No invalidation, deliberately: a release at `<name>-<version>` is
        // immutable, so a cache hit can never be stale. The repository-ref path
        // is keyed by commit sha for the opposite reason — a branch moves — so
        // do not "fix" one of these to match the other.
        //
        // The cache root for a configured namespace is keyed by its source
        // (`releases_cache_root`), so two hosts serving one namespace name get
        // two directories and cannot collide here.
        if let Some(cache) = &self.cache
            && let Some(root) = cache.obtain(spec)
        {
            return Ok(root);
        }

        let url = self.source.url_for(&spec.name, &spec.version.to_string());

        let data = self
            .downloader
            .download(spec, &url)
            .map_err(|e: std::io::Error| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    // A 404 is nearly always an unreleased package or a typo in
                    // `releases`, and neither is guessable from the spec alone.
                    PackageError::Other(Some(eco_format!(
                        "@{namespace}/{name}:{version} was not found at {url} — the package may \
                         not be released yet, or [packages.{namespace}] `releases` may be wrong",
                        namespace = spec.namespace,
                        name = spec.name,
                        version = spec.version,
                    )))
                } else {
                    PackageError::NetworkFailed(Some(eco_format!(
                        "downloading @{namespace}/{name}:{version} from {url}: {e}",
                        namespace = spec.namespace,
                        name = spec.name,
                        version = spec.version,
                    )))
                }
            })?;

        let Some(cache) = &self.cache else {
            return Err(PackageError::Other(Some(eco_format!(
                "no cache directory available to store @{}/{} {}",
                spec.namespace,
                spec.name,
                spec.version,
            ))));
        };

        cache.store(spec, |tempdir| {
            let decompressed = GzDecoder::new(Cursor::new(data));
            let mut archive = tar::Archive::new(decompressed);
            archive
                .unpack(tempdir)
                .map_err(|e| PackageError::MalformedArchive(Some(eco_format!("{e}"))))
        })?;

        cache
            .obtain(spec)
            .ok_or_else(|| PackageError::NotFound(spec.clone()))
    }
}

impl PackageSource for RheoPackages {
    fn obtain(&self, spec: &PackageSpec) -> PackageResult<FsRoot> {
        self.obtain(spec)
    }

    fn kind(&self) -> SourceKind {
        SourceKind::Releases
    }

    /// The releases cache for `namespace`. It holds only the versions some
    /// build has already downloaded, which pre-warming does for every import.
    fn package_root(&self, namespace: &str) -> PackageResult<Option<PathBuf>> {
        Ok(self
            .cache
            .as_ref()
            .map(|cache| cache.path().join(namespace)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{NamespaceSource, PathSource, RheoConfig, RheoConfigRaw};

    /// `<root>/<rel>/typst.toml`, a package directory as Typst lays one out.
    fn package_at(root: &Path, rel: &str) {
        let dir = root.join(rel);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("typst.toml"), "[package]\n").unwrap();
    }

    /// A `typst.toml` declaring `version`, at `<root>/<rel>`.
    fn flat_package(root: &Path, rel: &str, version: &str) {
        let dir = root.join(rel);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("typst.toml"),
            format!("[package]\nname = \"x\"\nversion = \"{version}\"\n"),
        )
        .unwrap();
    }

    fn spec(version: &str) -> PackageSpec {
        format!("@ns/core:{version}").parse().unwrap()
    }

    #[test]
    fn package_dir_resolves_versioned_dir() {
        let tmp = tempfile::tempdir().unwrap();
        package_at(tmp.path(), "core/0.2.1");
        let dir = package_dir(tmp.path(), "", &spec("0.2.1")).ok().unwrap();
        assert_eq!(dir, tmp.path().join("core/0.2.1"));
    }

    #[test]
    fn package_dir_resolves_flat_dir_with_matching_version() {
        let tmp = tempfile::tempdir().unwrap();
        flat_package(tmp.path(), "core", "0.2.1");
        let dir = package_dir(tmp.path(), "", &spec("0.2.1")).ok().unwrap();
        assert_eq!(dir, tmp.path().join("core"));
    }

    #[test]
    fn package_dir_prefers_versioned_over_flat() {
        let tmp = tempfile::tempdir().unwrap();
        flat_package(tmp.path(), "core", "0.2.1");
        package_at(tmp.path(), "core/0.2.1");
        let dir = package_dir(tmp.path(), "", &spec("0.2.1")).ok().unwrap();
        assert_eq!(dir, tmp.path().join("core/0.2.1"));
    }

    #[test]
    fn package_dir_reports_flat_version_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        flat_package(tmp.path(), "core", "0.2.2");
        let err = package_dir(tmp.path(), "", &spec("0.2.1")).err().unwrap();
        assert_eq!(err.dir, tmp.path().join("core/0.2.1"));
        assert_eq!(err.flat, Flat::Declares("0.2.2".parse().unwrap()));
        assert!(err.mismatch().ends_with("core/typst.toml declares 0.2.2"));
        let missing = package_dir(tmp.path(), "", &spec("0.2.1").clone());
        assert!(missing.is_err());
        let none = package_dir(tmp.path(), "", &"@ns/other:1.0.0".parse().unwrap())
            .err()
            .unwrap();
        assert_eq!(none.flat, Flat::Missing);
        assert_eq!(none.mismatch(), "");
    }

    #[test]
    fn package_dir_reports_unreadable_flat_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("core")).unwrap();
        std::fs::write(tmp.path().join("core/typst.toml"), "not toml [[[").unwrap();
        let err = package_dir(tmp.path(), "", &spec("0.2.1")).err().unwrap();
        assert_eq!(err.flat, Flat::Unusable);
        assert!(
            err.mismatch()
                .ends_with("core/typst.toml has no readable [package] version")
        );
    }

    #[test]
    fn package_dir_respects_subdir_for_flat_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        flat_package(tmp.path(), "packages/core", "0.2.1");
        let dir = package_dir(tmp.path(), "packages", &spec("0.2.1"))
            .ok()
            .unwrap();
        assert_eq!(dir, tmp.path().join("packages/core"));
        assert!(package_dir(tmp.path(), "", &spec("0.2.1")).is_err());
    }

    /// The package path serves a configured namespace from its source over
    /// the user's local packages, keeps the local names a `packages` list
    /// leaves out, and carries every other local namespace through.
    #[test]
    fn package_path_resolves_configured_namespaces_over_local_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let (source, local) = (tmp.path().join("source"), tmp.path().join("local"));
        package_at(&source, "pkg/0.1.1");
        package_at(&source, "only/0.2.0");
        package_at(&local, "whole/pkg/0.1.0");
        package_at(&local, "part/only/0.1.0");
        package_at(&local, "part/other/0.1.0");
        package_at(&local, "plain/thing/1.0.0");
        let path = |root: &Path| {
            NamespaceSource::Path(PathSource {
                root: root.to_path_buf(),
                subdir: String::new(),
            })
        };
        let resolver = PackageResolver::new(&HashMap::from([
            (
                "whole".to_string(),
                NamespaceEntry::new(path(&source), None),
            ),
            (
                "part".to_string(),
                NamespaceEntry::new(path(&source), Some(vec!["only".to_string()])),
            ),
        ]));

        let dir = tmp.path().join("packages");
        // Stale contents from an earlier session are replaced.
        package_at(&dir, "stale/x/0.0.1");
        resolver.link_package_path(&dir, Some(&local)).unwrap();

        assert!(dir.join("whole/pkg/0.1.1/typst.toml").exists());
        assert!(
            !dir.join("whole/pkg/0.1.0").exists(),
            "a configured namespace must not fall through to local"
        );
        assert!(dir.join("part/only/0.2.0/typst.toml").exists());
        assert!(!dir.join("part/only/0.1.0").exists());
        assert!(dir.join("part/other/0.1.0/typst.toml").exists());
        assert!(dir.join("plain/thing/1.0.0/typst.toml").exists());
        assert!(!dir.join("stale").exists());
    }

    /// A flat package gets a `<version>` link, and a versioned one keeps its
    /// own, so tinymist finds both under Typst's layout.
    #[test]
    fn package_path_links_flat_packages_under_their_version() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        flat_package(&source, "core", "0.2.2");
        package_at(&source, "search/0.2.3");
        let resolver = PackageResolver::new(&HashMap::from([(
            "ns".to_string(),
            NamespaceEntry::new(
                NamespaceSource::Path(PathSource {
                    root: source.clone(),
                    subdir: String::new(),
                }),
                None,
            ),
        )]));

        let dir = tmp.path().join("packages");
        resolver.link_package_path(&dir, None).unwrap();

        assert!(dir.join("ns/core/0.2.2/typst.toml").exists());
        assert!(dir.join("ns/search/0.2.3/typst.toml").exists());
    }

    fn parse_source(releases: &str) -> NamespaceSource {
        let toml = format!(
            "version = \"{}\"\n[packages.ns]\nreleases = \"{releases}\"",
            env!("CARGO_PKG_VERSION"),
        );
        let raw: RheoConfigRaw = toml::from_str(&toml).expect("raw parse failed");
        RheoConfig::try_from(raw)
            .expect("parse failed")
            .packages
            .remove("ns")
            .expect("namespace absent")
            .source
    }

    /// Unwraps a `releases = ...` value straight to its `ReleasesSource`.
    fn releases_of(releases: &str) -> ReleasesSource {
        match parse_source(releases) {
            NamespaceSource::Releases(source) => source,
            other => panic!("expected a releases source, got {other:?}"),
        }
    }

    #[test]
    fn two_releases_hosts_do_not_share_a_cache_directory() {
        let root = Path::new("/cache");
        let mine = releases_cache_root(root, &releases_of("freecomputinglab/rookery"));
        let theirs = releases_cache_root(root, &releases_of("someone-else/rookery"));
        assert_ne!(mine, theirs);
        assert!(mine.starts_with("/cache/rheo/releases"));
    }

    #[test]
    fn the_built_in_backend_stays_in_the_typst_cache() {
        assert_eq!(
            builtin_cache_root(Path::new("/cache")),
            Path::new("/cache/typst/packages"),
        );
    }

    /// The built-in base has moved from GitHub to releases.ohrg.org, deliberately;
    /// a project configuring nothing requests this URL.
    #[test]
    fn default_base_builds_the_rheo_packages_url() {
        let source = ReleasesSource::Base(REGISTRY_URL.to_string());
        assert_eq!(
            source.url_for("feeds", "0.1.1"),
            "https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.1/feeds-0.1.1.tar.gz",
        );
    }

    /// `releases = "fcl.ohrg.org/rheo-packages"` must be indistinguishable
    /// from configuring nothing at all.
    #[test]
    fn shorthand_matches_the_built_in_base() {
        let NamespaceSource::Releases(shorthand) = parse_source("fcl.ohrg.org/rheo-packages")
        else {
            panic!("expected a releases source");
        };
        assert_eq!(
            shorthand.url_for("feeds", "0.1.1"),
            ReleasesSource::Base(REGISTRY_URL.to_string()).url_for("feeds", "0.1.1"),
        );
    }

    #[test]
    fn template_substitutes_every_placeholder() {
        let source = ReleasesSource::Template(
            "https://git.example.org/pkgs/{name}/-/releases/{version}/{name}.tar.gz".to_string(),
        );
        assert_eq!(
            source.url_for("core", "0.1.0"),
            "https://git.example.org/pkgs/core/-/releases/0.1.0/core.tar.gz",
        );
    }
}
