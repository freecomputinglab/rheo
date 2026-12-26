//! Which tinymist executable `rheo lsp` spawns: the one `RHEO_TINYMIST` names,
//! else the copy embedded in this binary (feature `bundled-tinymist`), else
//! `tinymist` on PATH. The bundled copy beats PATH because an editor's own
//! tinymist on PATH may not match the version this rheo was tested with.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// Names a tinymist executable to run instead of any other, for debugging.
const OVERRIDE_ENV: &str = "RHEO_TINYMIST";

/// The tinymist executable `rheo lsp` spawns, by where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TinymistBinary {
    /// The path in `RHEO_TINYMIST`.
    Override(PathBuf),
    /// The embedded copy, extracted to this path.
    Bundled(PathBuf),
    /// `tinymist`, looked up on PATH.
    OnPath,
}

impl TinymistBinary {
    pub(crate) fn resolve() -> Self {
        Self::resolve_from(std::env::var_os(OVERRIDE_ENV), bundled::extracted)
    }

    fn resolve_from(env: Option<OsString>, bundled: impl FnOnce() -> Option<PathBuf>) -> Self {
        match env.filter(|path| !path.is_empty()) {
            Some(path) => Self::Override(path.into()),
            None => bundled().map_or(Self::OnPath, Self::Bundled),
        }
    }

    pub(crate) fn program(&self) -> &OsStr {
        match self {
            Self::Override(path) | Self::Bundled(path) => path.as_os_str(),
            Self::OnPath => OsStr::new("tinymist"),
        }
    }

    /// Says what was tried, for a spawn that found no executable.
    pub(crate) fn not_found(&self) -> String {
        match self {
            Self::Override(path) => {
                format!(
                    "`{OVERRIDE_ENV}` names {}, which does not exist",
                    path.display()
                )
            }
            Self::Bundled(path) => format!(
                "the bundled tinymist extracted to {} has disappeared",
                path.display()
            ),
            Self::OnPath => format!(
                "`tinymist` was not found: `{OVERRIDE_ENV}` is unset, {}, and there is no \
                 `tinymist` on PATH; `rheo lsp` proxies it",
                bundled::ABSENT
            ),
        }
    }
}

#[cfg(feature = "bundled-tinymist")]
mod bundled {
    use super::Extraction;
    use flate2::read::GzDecoder;
    use std::path::PathBuf;
    use tracing::warn;

    pub(super) const ABSENT: &str = "the bundled tinymist could not be extracted";

    static GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tinymist.gz"));

    /// Extracts the embedded tinymist once per version and build, under the
    /// user cache directory, and returns its path.
    pub(super) fn extracted() -> Option<PathBuf> {
        let dir = dirs::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("rheo/tinymist")
            .join(concat!(
                env!("RHEO_BUNDLED_TINYMIST_VERSION"),
                "-",
                env!("RHEO_BUNDLED_TINYMIST_HASH")
            ));
        let extraction = Extraction { dir };
        let path = extraction
            .run(GzDecoder::new(GZ))
            .inspect_err(|err| warn!(%err, "could not extract the bundled tinymist"))
            .ok()?;
        extraction.prune_stale_siblings();
        Some(path)
    }
}

#[cfg(not(feature = "bundled-tinymist"))]
mod bundled {
    use std::path::PathBuf;

    pub(super) const ABSENT: &str = "this rheo was built without a bundled tinymist";

    pub(super) fn extracted() -> Option<PathBuf> {
        None
    }
}

/// An executable written once into its own directory.
#[cfg(any(test, feature = "bundled-tinymist"))]
struct Extraction {
    dir: PathBuf,
}

#[cfg(any(test, feature = "bundled-tinymist"))]
impl Extraction {
    /// Writes `contents` to `<dir>/tinymist[.exe]` unless it is already there.
    /// The bytes go to a temp file renamed into place, so a concurrent
    /// `rheo lsp` never sees a half-written executable.
    fn run(&self, mut contents: impl std::io::Read) -> std::io::Result<PathBuf> {
        let target = self
            .dir
            .join(format!("tinymist{}", std::env::consts::EXE_SUFFIX));
        if target.is_file() {
            return Ok(target);
        }
        std::fs::create_dir_all(&self.dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.dir)?;
        std::io::copy(&mut contents, temp.as_file_mut())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temp.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        match temp.persist_noclobber(&target) {
            Ok(_) => Ok(target),
            // Another `rheo lsp` renamed its copy into place first.
            Err(_) if target.is_file() => Ok(target),
            Err(err) => Err(err.error),
        }
    }

    /// Removes every sibling of `dir` left behind by other tinymist versions.
    /// Failures are only logged: another `rheo lsp` may still be running an
    /// old copy, and on Windows its executable is locked.
    fn prune_stale_siblings(&self) {
        let Some(parent) = self.dir.parent() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(parent) else {
            return;
        };
        for path in entries.filter_map(|entry| entry.ok()).map(|e| e.path()) {
            if path == self.dir || !path.is_dir() {
                continue;
            }
            if let Err(err) = std::fs::remove_dir_all(&path) {
                tracing::debug!(%err, path = %path.display(), "could not prune a stale tinymist extraction");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_override_wins_over_the_bundled_copy() {
        let resolved = TinymistBinary::resolve_from(Some("/opt/tinymist".into()), || {
            Some("/cache/tinymist".into())
        });
        assert_eq!(resolved, TinymistBinary::Override("/opt/tinymist".into()));
    }

    #[test]
    fn an_empty_override_is_ignored() {
        let resolved =
            TinymistBinary::resolve_from(Some(OsString::new()), || Some("/cache/tinymist".into()));
        assert_eq!(resolved, TinymistBinary::Bundled("/cache/tinymist".into()));
    }

    #[test]
    fn without_override_or_bundled_copy_path_is_searched() {
        let resolved = TinymistBinary::resolve_from(None, || None);
        assert_eq!(resolved, TinymistBinary::OnPath);
        assert_eq!(resolved.program(), "tinymist");
    }

    #[cfg(not(feature = "bundled-tinymist"))]
    #[test]
    fn a_build_without_the_feature_uses_path() {
        assert_eq!(
            TinymistBinary::resolve_from(None, bundled::extracted),
            TinymistBinary::OnPath
        );
    }

    #[test]
    fn extraction_is_reused_and_leaves_no_temp_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let extraction = Extraction {
            dir: tmp.path().join("0.15.14-abc"),
        };
        let first = extraction.run(&b"first"[..]).expect("first extraction");
        let second = extraction.run(&b"second"[..]).expect("second extraction");
        assert_eq!(first, second);
        assert_eq!(std::fs::read(&first).expect("read"), b"first");
        let entries: Vec<_> = std::fs::read_dir(&extraction.dir)
            .expect("read_dir")
            .map(|entry| entry.expect("entry").path())
            .collect();
        assert_eq!(entries, std::slice::from_ref(&first));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&first)
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111, "extracted tinymist is not executable");
        }
    }

    #[test]
    fn pruning_keeps_only_the_current_extraction() {
        let tmp = tempfile::tempdir().expect("tempdir");
        for stale in ["0.15.0-old", "0.14.9-older"] {
            let dir = tmp.path().join(stale);
            std::fs::create_dir_all(&dir).expect("stale dir");
            std::fs::write(dir.join("tinymist"), b"stale").expect("stale file");
        }
        let extraction = Extraction {
            dir: tmp.path().join("0.15.14-abc"),
        };
        let path = extraction.run(&b"current"[..]).expect("extraction");
        extraction.prune_stale_siblings();
        let names: Vec<_> = std::fs::read_dir(tmp.path())
            .expect("read_dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names, ["0.15.14-abc"]);
        assert!(path.is_file());
    }
}
