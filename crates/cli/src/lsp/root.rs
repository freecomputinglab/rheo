//! Locating a rheo project root from an arbitrary path.

use std::path::{Path, PathBuf};

/// A rheo project root: a directory containing a `rheo.toml`.
pub struct ProjectRoot;

impl ProjectRoot {
    const MANIFEST: &'static str = "rheo.toml";

    /// The nearest ancestor of `path` (itself, if a directory) holding a
    /// `rheo.toml`. The manifest's contents are not read.
    pub fn find(path: &Path) -> Option<PathBuf> {
        let start = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        start
            .ancestors()
            .find(|dir| dir.join(Self::MANIFEST).is_file())
            .map(Path::to_path_buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_root_from_nested_file() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::write(root.join("rheo.toml"), "").unwrap();
        let nested = root.join("content/ch");
        std::fs::create_dir_all(&nested).unwrap();
        let file = nested.join("a.typ");
        std::fs::write(&file, "").unwrap();
        assert_eq!(ProjectRoot::find(&file), Some(root.clone()));
        assert_eq!(ProjectRoot::find(&root), Some(root));
    }

    #[test]
    fn none_without_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let nested = tmp.path().join("a/b");
        std::fs::create_dir_all(&nested).unwrap();
        // Assumes no rheo.toml above the system temp dir.
        assert_eq!(ProjectRoot::find(&nested), None);
    }
}
