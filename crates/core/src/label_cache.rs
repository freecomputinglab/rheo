//! The last accepted compiled [`LabelIndex`], persisted to
//! `<build dir>/.rheo-check/labels.json` so the next session can seed
//! template-minted labels (`idea:x` from `#person(<x>)`) before its first
//! full check lands, rather than only the literal ones a syntax scan finds.
//!
//! The cache is only trusted when its header matches: format, rheo version,
//! and the hashes of `rheo.toml` and the `[spine] prelude` file. Each cached
//! label is kept only while the text of its file hashes as it did when the
//! check compiled it.
//!
//! Known limitation: package changes are not hashed, so a minted label that a
//! package edit invalidated lingers until the first check lands.

use crate::buffers::Buffers;
use crate::labels::{CompiledLabel, LabelIndex, LabelSite};
use crate::project::ProjectConfig;
use crate::reticulate::handle::Handle;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const FORMAT: u32 = 2;
const FILE_NAME: &str = "labels.json";

/// One label, flat.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CachedLabel {
    pub name: String,
    pub page: Option<String>,
    pub file: String,
    pub start: usize,
    pub end: usize,
}

/// The on-disk form.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LabelCache {
    pub format: u32,
    pub rheo_version: String,
    pub config_hash: u64,
    pub prelude_hash: u64,
    pub libraries_hash: u64,
    /// Project-relative path to the hash of the text the check compiled.
    pub files: BTreeMap<String, u64>,
    pub labels: Vec<CachedLabel>,
}

/// Where the cache lives and what its header must match.
#[derive(Debug, Clone)]
pub struct CacheKey {
    root: PathBuf,
    path: PathBuf,
    config_hash: u64,
    prelude_hash: u64,
    /// Every `.typ` outside the content dir; a library kept inside it and excluded from the spine is not covered.
    libraries_hash: u64,
}

/// 64-bit FNV-1a; stable across builds and Rust versions.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Hash of `path`'s text, buffered first; `None` when unreadable.
fn hash_file(path: &Path, buffers: &Buffers) -> Option<u64> {
    buffers
        .read_to_string(path)
        .ok()
        .map(|text| fnv1a(text.as_bytes()))
}

impl CacheKey {
    /// The key for `project`; `None` when its build directory cannot be resolved.
    pub fn for_project(project: &ProjectConfig, buffers: &Buffers) -> Option<Self> {
        let dir = crate::check_files::check_dir(project)?;
        let config_hash = hash_file(&project.root.join("rheo.toml"), buffers).unwrap_or(0);
        let content_dir = crate::build::resolve_effective_content_dir(project);
        let prelude_hash = crate::config::Spine::merged_over(
            project.config.spine_for_plugin("html"),
            project.config.spine.as_ref(),
        )
        .prelude
        .and_then(|rel| hash_file(&content_dir.join(rel), buffers))
        .unwrap_or(0);
        let mut libraries = Vec::new();
        for path in crate::reticulate::spine::SpineScan::typ_files(&project.root).ok()? {
            if path.starts_with(&content_dir) {
                continue;
            }
            let rel = path.strip_prefix(&project.root).unwrap_or(&path);
            libraries.extend_from_slice(rel.to_string_lossy().as_bytes());
            libraries.extend_from_slice(&hash_file(&path, buffers).unwrap_or(0).to_le_bytes());
        }
        let libraries_hash = fnv1a(&libraries);
        Some(Self {
            root: project.root.clone(),
            path: dir.join(FILE_NAME),
            config_hash,
            prelude_hash,
            libraries_hash,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn cache_of(&self, index: &LabelIndex, buffers: &Buffers) -> LabelCache {
        let mut files = BTreeMap::new();
        let mut labels = Vec::new();
        for label in index.iter() {
            let Some(site) = &label.site else { continue };
            let file = site.file.to_string_lossy().into_owned();
            if !files.contains_key(&file) {
                let Some(hash) = hash_file(&self.root.join(&site.file), buffers) else {
                    continue;
                };
                files.insert(file.clone(), hash);
            }
            labels.push(CachedLabel {
                name: label.name.clone(),
                page: label.page.as_ref().map(|h| h.as_str().to_string()),
                file,
                start: site.range.start,
                end: site.range.end,
            });
        }
        LabelCache {
            format: FORMAT,
            rheo_version: env!("CARGO_PKG_VERSION").to_string(),
            config_hash: self.config_hash,
            prelude_hash: self.prelude_hash,
            libraries_hash: self.libraries_hash,
            files,
            labels,
        }
    }

    /// Persists `index`, hashing each site file as `buffers` or the disk has
    /// it. Written to a temp file in the same directory, then renamed.
    pub fn write(&self, index: &LabelIndex, buffers: &Buffers) -> std::io::Result<()> {
        let cache = self.cache_of(index, buffers);
        crate::check_files::write_json_atomic(&self.path, &cache)
    }

    /// The cache, when present, readable and its header matches.
    pub fn read(&self) -> Option<LabelCache> {
        let bytes = std::fs::read(&self.path).ok()?;
        let cache: LabelCache = serde_json::from_slice(&bytes).ok()?;
        (cache.format == FORMAT
            && cache.rheo_version == env!("CARGO_PKG_VERSION")
            && cache.config_hash == self.config_hash
            && cache.prelude_hash == self.prelude_hash
            && cache.libraries_hash == self.libraries_hash)
            .then_some(cache)
    }

    /// `scanned` plus the cached labels whose files are unchanged: those
    /// replace the scan's labels from the same files. Cached first, first
    /// name wins. `scanned` unchanged when there is no usable cache.
    pub fn merge(&self, scanned: LabelIndex, buffers: &Buffers) -> LabelIndex {
        let Some(cache) = self.read() else {
            return scanned;
        };
        let kept: HashSet<&str> = cache
            .files
            .iter()
            .filter(|(file, hash)| hash_file(&self.root.join(file), buffers) == Some(**hash))
            .map(|(file, _)| file.as_str())
            .collect();
        let cached = cache
            .labels
            .iter()
            .filter(|l| kept.contains(l.file.as_str()))
            .map(|l| CompiledLabel {
                name: l.name.clone(),
                page: l.page.as_deref().map(Handle::new),
                site: Some(LabelSite {
                    file: PathBuf::from(&l.file),
                    range: l.start..l.end,
                }),
            });
        let fresh = scanned.iter().filter(|l| {
            l.site
                .as_ref()
                .is_none_or(|s| !kept.contains(s.file.to_string_lossy().as_ref()))
        });
        LabelIndex::from_labels(cached.chain(fresh.cloned()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(name: &str, file: &str) -> CompiledLabel {
        CompiledLabel {
            name: name.into(),
            page: None,
            site: Some(LabelSite {
                file: file.into(),
                range: 1..4,
            }),
        }
    }

    fn key(root: &Path) -> CacheKey {
        CacheKey {
            root: root.to_path_buf(),
            path: root.join("build/.rheo-check").join(FILE_NAME),
            config_hash: 7,
            prelude_hash: 0,
            libraries_hash: 0,
        }
    }

    fn setup() -> (tempfile::TempDir, CacheKey) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.typ"), "<a>").unwrap();
        std::fs::write(tmp.path().join("b.typ"), "<b>").unwrap();
        let key = key(tmp.path());
        (tmp, key)
    }

    fn compiled() -> LabelIndex {
        LabelIndex::from_labels(vec![label("idea:x", "a.typ"), label("b", "b.typ")])
    }

    #[test]
    fn round_trips_through_write_and_read() {
        let (_tmp, key) = setup();
        key.write(&compiled(), &Buffers::default()).unwrap();
        let cache = key.read().unwrap();
        assert_eq!(cache.labels.len(), 2);
        assert_eq!(cache.files.len(), 2);
        assert_eq!(cache.labels[0].name, "idea:x");
        assert_eq!((cache.labels[0].start, cache.labels[0].end), (1, 4));
    }

    #[test]
    fn write_leaves_no_temp_file() {
        let (_tmp, key) = setup();
        key.write(&compiled(), &Buffers::default()).unwrap();
        let names: Vec<_> = std::fs::read_dir(key.path().parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![FILE_NAME.to_string()]);
    }

    #[test]
    fn a_header_mismatch_returns_the_scanned_index() {
        let (_tmp, key) = setup();
        key.write(&compiled(), &Buffers::default()).unwrap();
        let scanned = LabelIndex::from_labels(vec![label("s", "a.typ")]);
        let mut other = key.clone();
        other.config_hash = 8;
        let merged = other.merge(scanned.clone(), &Buffers::default());
        assert!(merged.get("idea:x").is_none());
        assert!(merged.get("s").is_some());
        let mut other = key.clone();
        other.prelude_hash = 1;
        assert!(other.read().is_none());
        let mut other = key.clone();
        other.libraries_hash = 1;
        assert!(other.read().is_none());
    }

    fn project_in(root: &Path, toml: &str) -> ProjectConfig {
        std::fs::write(
            root.join("rheo.toml"),
            format!("version = \"{}\"\n{toml}", env!("CARGO_PKG_VERSION")),
        )
        .unwrap();
        ProjectConfig::from_path(root, None).unwrap()
    }

    fn key_hashes(project: &ProjectConfig) -> (u64, u64, u64) {
        let key = CacheKey::for_project(project, &Buffers::default()).unwrap();
        (key.config_hash, key.prelude_hash, key.libraries_hash)
    }

    #[test]
    fn a_changed_library_invalidates_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("content")).unwrap();
        std::fs::create_dir_all(tmp.path().join("lib")).unwrap();
        std::fs::write(tmp.path().join("content/a.typ"), "a").unwrap();
        std::fs::write(tmp.path().join("lib/t.typ"), "one").unwrap();
        let project = project_in(tmp.path(), "content_dir = \"content\"\n");
        let before = key_hashes(&project);
        std::fs::write(tmp.path().join("lib/t.typ"), "two").unwrap();
        assert_ne!(before, key_hashes(&project));
    }

    #[test]
    fn an_html_prelude_change_invalidates_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("content")).unwrap();
        std::fs::write(tmp.path().join("content/a.typ"), "a").unwrap();
        std::fs::write(tmp.path().join("content/p.typ"), "one").unwrap();
        let project = project_in(
            tmp.path(),
            "content_dir = \"content\"\n[html.spine]\nprelude = \"p.typ\"\n",
        );
        let before = key_hashes(&project);
        std::fs::write(tmp.path().join("content/p.typ"), "two").unwrap();
        assert_ne!(before, key_hashes(&project));
    }

    #[test]
    fn a_missing_cache_returns_the_scanned_index() {
        let (_tmp, key) = setup();
        let scanned = LabelIndex::from_labels(vec![label("s", "a.typ")]);
        assert!(key.merge(scanned, &Buffers::default()).get("s").is_some());
    }

    #[test]
    fn a_changed_file_drops_its_cached_labels_and_keeps_its_scanned_ones() {
        let (tmp, key) = setup();
        key.write(&compiled(), &Buffers::default()).unwrap();
        std::fs::write(tmp.path().join("a.typ"), "<a> edited").unwrap();
        let scanned = LabelIndex::from_labels(vec![label("lit", "a.typ"), label("lb", "b.typ")]);
        let merged = key.merge(scanned, &Buffers::default());
        assert!(merged.get("idea:x").is_none());
        assert!(merged.get("lit").is_some());
        // b.typ unchanged: cached label kept, its scanned one replaced.
        assert!(merged.get("b").is_some());
        assert!(merged.get("lb").is_none());
    }

    #[test]
    fn an_unchanged_file_keeps_its_minted_label() {
        let (_tmp, key) = setup();
        key.write(&compiled(), &Buffers::default()).unwrap();
        let scanned = LabelIndex::from_labels(vec![label("x", "a.typ")]);
        let merged = key.merge(scanned, &Buffers::default());
        assert!(merged.get("idea:x").is_some());
    }

    #[test]
    fn an_open_buffer_is_hashed_in_place_of_the_disk() {
        let (tmp, key) = setup();
        let path = tmp.path().canonicalize().unwrap().join("a.typ");
        let buffers: Buffers = [(path, "unsaved".to_string())].into_iter().collect();
        key.write(&compiled(), &buffers).unwrap();
        // Disk text differs from what was compiled.
        let merged = key.merge(LabelIndex::default(), &Buffers::default());
        assert!(merged.get("idea:x").is_none());
        assert!(merged.get("b").is_some());
        let merged = key.merge(LabelIndex::default(), &buffers);
        assert!(merged.get("idea:x").is_some());
    }

    #[test]
    fn fnv1a_is_the_reference_function() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }
}
