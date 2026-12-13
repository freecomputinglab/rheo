//! Decides whether a watched-file change requires the rheo project to be reloaded.

use crate::lsp::uri::FileUri;
use serde_json::Value;
use std::path::Path;

/// LSP `FileChangeType::Created`.
const CREATED: u64 = 1;
/// LSP `FileChangeType::Deleted`.
const DELETED: u64 = 3;

/// The params of a `workspace/didChangeWatchedFiles` notification, judged
/// against a project root. Adding or removing a page changes the spine and so
/// every page's injection; editing one does not.
pub struct WatchedChanges<'a> {
    params: &'a Value,
}

impl<'a> WatchedChanges<'a> {
    pub fn new(params: &'a Value) -> Self {
        Self { params }
    }

    /// Whether any change forces a reload: a page created or deleted under
    /// `content`, or the manifest at `root` touched. Malformed params never do.
    pub fn requires_reload(&self, root: &Path, content: &Path) -> bool {
        self.touches_manifest(root)
            || self.any(|path, kind| {
                (kind == CREATED || kind == DELETED)
                    && path.starts_with(content)
                    && path.extension().is_some_and(|e| e == "typ")
            })
    }

    /// Whether any change touches the manifest at `root`, which a reload must
    /// honour even when the spine it yields is unchanged.
    pub fn touches_manifest(&self, root: &Path) -> bool {
        let manifest = root.join("rheo.toml");
        self.any(|path, _| path == manifest)
    }

    fn any(&self, mut pred: impl FnMut(&Path, u64) -> bool) -> bool {
        let Some(changes) = self.params.get("changes").and_then(Value::as_array) else {
            return false;
        };
        changes.iter().any(|change| {
            let (Some(uri), Some(kind)) = (
                change.get("uri").and_then(Value::as_str),
                change.get("type").and_then(Value::as_u64),
            ) else {
                return false;
            };
            FileUri::to_path(uri).is_some_and(|path| pred(&path, kind))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reloads(uri: &str, kind: u64) -> bool {
        let params = json!({ "changes": [ { "uri": uri, "type": kind } ] });
        WatchedChanges::new(&params).requires_reload(Path::new("/proj"), Path::new("/proj/content"))
    }

    #[test]
    fn created_page_reloads() {
        assert!(reloads("file:///proj/content/a.typ", 1));
    }

    #[test]
    fn deleted_page_reloads() {
        assert!(reloads("file:///proj/content/a.typ", 3));
    }

    #[test]
    fn content_change_does_not_reload() {
        assert!(!reloads("file:///proj/content/a.typ", 2));
    }

    #[test]
    fn nested_created_page_reloads() {
        assert!(reloads("file:///proj/content/a/b.typ", 1));
    }

    #[test]
    fn manifest_change_reloads() {
        assert!(reloads("file:///proj/rheo.toml", 2));
    }

    #[test]
    fn content_dir_is_the_effective_one() {
        let params = json!({ "changes": [ { "uri": "file:///proj/a.typ", "type": 1 } ] });
        let changes = WatchedChanges::new(&params);
        assert!(changes.requires_reload(Path::new("/proj"), Path::new("/proj")));
        assert!(!changes.requires_reload(Path::new("/proj"), Path::new("/proj/content")));
    }

    #[test]
    fn content2_does_not_reload() {
        assert!(!reloads("file:///proj/content2/a.typ", 1));
    }

    #[test]
    fn non_typ_under_content_does_not_reload() {
        assert!(!reloads("file:///proj/content/a.png", 1));
    }

    #[test]
    fn percent_encoded_path_is_decoded() {
        assert!(reloads("file:///proj/content/my%20page.typ", 1));
        assert!(reloads("file:///pr%6Fj/content/a.typ", 1));
    }

    #[test]
    fn malformed_params_do_not_reload() {
        let root = Path::new("/proj");
        let content = Path::new("/proj/content");
        for params in [
            json!({}),
            json!({ "changes": 3 }),
            json!({ "changes": [ { "uri": 5, "type": 1 } ] }),
            json!({ "changes": [ { "uri": "file:///proj/content/a.typ" } ] }),
            json!({ "changes": [ { "uri": "file:///proj/content/%zz.typ", "type": 1 } ] }),
        ] {
            assert!(!WatchedChanges::new(&params).requires_reload(root, content));
        }
    }
}
