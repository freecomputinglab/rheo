//! Unsaved editor texts that stand in for files on disk.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

/// Full texts keyed by canonical absolute path, read in place of those files.
#[derive(Debug, Default, Clone)]
pub struct Buffers(HashMap<PathBuf, String>);

impl Buffers {
    /// `path`'s buffered text, else its text on disk.
    pub fn read_to_string(&self, path: &Path) -> io::Result<String> {
        match self.get(path) {
            Some(text) => Ok(text.clone()),
            None => std::fs::read_to_string(path),
        }
    }

    /// The files whose text differs from `previous`'s: buffered in only one
    /// of them with a text that is not what is on disk, or in both with
    /// different texts.
    pub(crate) fn changed_since(&self, previous: &Self) -> Vec<PathBuf> {
        let on_disk = |path: &PathBuf, text: &String| {
            std::fs::read_to_string(path).is_ok_and(|disk| disk == *text)
        };
        let moved = self
            .0
            .iter()
            .filter(|(path, text)| match previous.0.get(*path) {
                Some(before) => before != *text,
                None => !on_disk(path, text),
            });
        let dropped = previous
            .0
            .iter()
            .filter(|(path, text)| !self.0.contains_key(*path) && !on_disk(path, text));
        moved.chain(dropped).map(|(path, _)| path.clone()).collect()
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    pub(crate) fn get(&self, path: &Path) -> Option<&String> {
        if self.0.is_empty() {
            return None;
        }
        self.0
            .get(path)
            .or_else(|| self.0.get(&path.canonicalize().ok()?))
    }

    /// The same texts keyed by `/`-separated path relative to `root`, the way
    /// a world names its files; buffers outside `root` are dropped.
    pub(crate) fn relative_to(&self, root: &Path) -> HashMap<String, String> {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        self.0
            .iter()
            .filter_map(|(path, text)| {
                let rel = path.strip_prefix(&root).ok()?;
                Some((crate::util::path::to_forward_slash(rel), text.clone()))
            })
            .collect()
    }
}

impl FromIterator<(PathBuf, String)> for Buffers {
    fn from_iter<I: IntoIterator<Item = (PathBuf, String)>>(iter: I) -> Self {
        Self(
            iter.into_iter()
                .map(|(path, text)| (path.canonicalize().unwrap_or(path), text))
                .collect(),
        )
    }
}
