//! Rewrites the pages an editor opens in a rheo project to the text rheo
//! synthesizes for them, so the page child compiles what a build would.

use super::positions::{LineMap, PositionTranslator, Translated};
use super::reload::file_uri_path;
use crate::lsp::synth::{RheoProject, SynthesizedPage};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::{debug, warn};

/// The editor's open pages by URI. Every other document passes through as is.
#[derive(Default)]
pub struct OpenDocuments {
    open: HashMap<String, OpenDocument>,
}

impl OpenDocuments {
    /// The message the page child gets in place of `message`, or `None` to
    /// forward it unchanged.
    pub fn rewrite(&mut self, project: &RheoProject, message: &Value) -> Option<Value> {
        let uri = message.pointer("/params/textDocument/uri")?.as_str()?;
        match message.get("method")?.as_str()? {
            "textDocument/didOpen" => self.did_open(project, uri, message),
            "textDocument/didChange" => self.did_change(project, uri, message),
            "textDocument/didClose" => {
                self.open.remove(uri);
                None
            }
            _ => None,
        }
    }

    /// Maps `value`'s synthesized lines to its open pages' author lines;
    /// `uri` is the document of positions that name none of their own.
    pub fn to_author(&self, value: &mut Value, uri: Option<&str>) -> Translated {
        PositionTranslator::new(&self.open).to_author(value, uri)
    }

    /// Maps `value`'s author lines to its open pages' synthesized lines.
    pub fn to_synth(&self, value: &mut Value, uri: Option<&str>) {
        PositionTranslator::new(&self.open).to_synth(value, uri)
    }

    /// The author's text of the open page `uri`.
    pub fn text(&self, uri: &str) -> Option<&str> {
        self.open.get(uri).map(|doc| doc.text.as_str())
    }

    /// Each open page's absolute path, URI and author text.
    pub fn texts<'a>(
        &'a self,
        project: &'a RheoProject,
    ) -> impl Iterator<Item = (PathBuf, &'a str, &'a str)> {
        self.open.iter().map(|(uri, doc)| {
            (
                project.page_path(&doc.rel_path),
                uri.as_str(),
                doc.text.as_str(),
            )
        })
    }

    /// A full-text `didChange` per open page, re-synthesized against
    /// `project`. A page it no longer synthesizes stops being tracked and the
    /// author's own text goes instead, as for any page outside a project.
    pub fn resend(&mut self, project: &RheoProject) -> Vec<Value> {
        let mut messages = Vec::new();
        for (uri, doc) in std::mem::take(&mut self.open) {
            let synthesized = OpenDocument::rel_path(project, &uri).and_then(|rel_path| {
                project.has_page(&rel_path).then_some(())?;
                let page = project.synthesize_buffer(&rel_path, &doc.text).ok()?;
                Some((rel_path, page))
            });
            let text = match synthesized {
                Some((rel_path, page)) => {
                    let text = page.text.clone();
                    self.open.insert(
                        uri.clone(),
                        OpenDocument {
                            rel_path,
                            page,
                            ..doc
                        },
                    );
                    text
                }
                None => doc.text,
            };
            messages.push(
                json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
                "textDocument": {"uri": uri, "version": doc.version},
                "contentChanges": [{"text": text}]}}),
            );
        }
        messages
    }

    fn did_open(&mut self, project: &RheoProject, uri: &str, message: &Value) -> Option<Value> {
        let rel_path = OpenDocument::rel_path(project, uri)?;
        let text = message
            .pointer("/params/textDocument/text")?
            .as_str()?
            .to_string();
        let page = project
            .synthesize_buffer(&rel_path, &text)
            .inspect_err(
                |err| debug!(uri, %err, "not a page rheo synthesizes; forwarding it as is"),
            )
            .ok()?;
        let mut out = message.clone();
        out["params"]["textDocument"]["text"] = json!(page.text);
        let version = message.pointer("/params/textDocument/version");
        self.open.insert(
            uri.to_string(),
            OpenDocument {
                rel_path,
                text,
                version: version.and_then(Value::as_i64).unwrap_or_default(),
                page,
            },
        );
        Some(out)
    }

    /// Applies the editor's changes to the author's text and forwards the
    /// whole re-synthesized page as a single full-text change. If synthesis
    /// fails the author's text goes instead and the page stops being tracked,
    /// so later incremental changes still apply to what the child holds.
    fn did_change(&mut self, project: &RheoProject, uri: &str, message: &Value) -> Option<Value> {
        let changes = message.pointer("/params/contentChanges")?.as_array()?;
        let doc = self.open.get_mut(uri)?;
        changes.iter().for_each(|change| doc.apply(change));
        doc.version = message
            .pointer("/params/textDocument/version")
            .and_then(Value::as_i64)
            .unwrap_or(doc.version);
        let text = match project.synthesize_buffer(&doc.rel_path, &doc.text) {
            Ok(page) => {
                doc.page = page;
                doc.page.text.clone()
            }
            Err(err) => {
                warn!(uri, %err, "could not re-synthesize the page; forwarding the author's text");
                self.open.remove(uri)?.text
            }
        };
        let mut out = message.clone();
        out["params"]["contentChanges"] = json!([{"text": text}]);
        Some(out)
    }
}

/// One open page: the author's own text as the editor holds it, and the
/// synthesized page last sent for it.
struct OpenDocument {
    /// Path relative to the project's content directory.
    rel_path: String,
    text: String,
    /// The editor's last version of the page.
    version: i64,
    page: SynthesizedPage,
}

impl LineMap for OpenDocument {
    fn to_author(&self, synth_line: usize) -> Option<usize> {
        self.page.to_author(synth_line)
    }

    fn to_synth(&self, author_line: usize) -> usize {
        self.page.to_synth(author_line)
    }
}

impl OpenDocument {
    /// `uri`'s path relative to `project`'s content directory, when it names
    /// a `.typ` file there.
    fn rel_path(project: &RheoProject, uri: &str) -> Option<String> {
        let path = file_uri_path(uri)?;
        if path.extension()? != "typ" {
            return None;
        }
        let path = path.canonicalize().unwrap_or(path);
        let rel = path.strip_prefix(project.content_dir()).ok()?;
        Some(rel.to_string_lossy().replace('\\', "/"))
    }

    /// Applies one `contentChanges` entry: a ranged edit, or with no range a
    /// replacement of the whole text.
    fn apply(&mut self, change: &Value) {
        let Some(new_text) = change.get("text").and_then(Value::as_str) else {
            return;
        };
        match change.get("range") {
            Some(range) => {
                let start = self.offset(&range["start"]);
                let end = self.offset(&range["end"]).max(start);
                self.text.replace_range(start..end, new_text);
            }
            None => self.text = new_text.to_string(),
        }
    }

    /// The byte offset of an LSP position (UTF-16 columns), clamped to the
    /// end of its line and of the text.
    fn offset(&self, position: &Value) -> usize {
        let field = |key| position.get(key).and_then(Value::as_u64).unwrap_or(0) as usize;
        let (line, character) = (field("line"), field("character"));
        let start: usize = self
            .text
            .split_inclusive('\n')
            .take(line)
            .map(str::len)
            .sum();
        let row = self.text[start..].split('\n').next().unwrap_or_default();
        let row = row.strip_suffix('\r').unwrap_or(row);
        let mut units = 0;
        for (i, c) in row.char_indices() {
            if units >= character {
                return start + i;
            }
            units += c.len_utf16();
        }
        start + row.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project() -> (TempDir, RheoProject) {
        let tmp = TempDir::new().unwrap();
        let toml = format!(
            "version = \"{}\"\ncontent_dir = \"content\"\n",
            env!("CARGO_PKG_VERSION")
        );
        std::fs::write(tmp.path().join("rheo.toml"), toml).unwrap();
        std::fs::create_dir_all(tmp.path().join("content/ch")).unwrap();
        std::fs::write(tmp.path().join("content/intro.typ"), "= Intro\n").unwrap();
        std::fs::write(tmp.path().join("content/ch/one.typ"), "= One\n").unwrap();
        std::fs::write(tmp.path().join("notes.typ"), "= Notes\n").unwrap();
        let rheo = RheoProject::open(tmp.path()).unwrap();
        (tmp, rheo)
    }

    fn uri(tmp: &TempDir, rel: &str) -> String {
        format!("file://{}", tmp.path().join(rel).display())
    }

    fn did_open(uri: &str, text: &str) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument":
            {"uri": uri, "languageId": "typst", "version": 1, "text": text}}})
    }

    fn did_change(uri: &str, changes: Value) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2}, "contentChanges": changes}})
    }

    fn sent_text(message: &Value) -> &str {
        message["params"]["textDocument"]["text"].as_str().unwrap()
    }

    #[test]
    fn did_open_forwards_synthesized_text() {
        let (tmp, rheo) = project();
        let mut docs = OpenDocuments::default();
        let uri = uri(&tmp, "content/ch/one.typ");
        let out = docs.rewrite(&rheo, &did_open(&uri, "= Buffer\n")).unwrap();
        let text = sent_text(&out);
        assert!(text.contains("rheo-context"), "{text}");
        assert!(text.contains("= Buffer"), "{text}");
        assert!(!text.contains("sys.inputs"), "{text}");
        assert_eq!(out["params"]["textDocument"]["version"], 1);
        assert!(docs.open.contains_key(&uri));
    }

    #[test]
    fn documents_outside_the_content_dir_pass_through() {
        let (tmp, rheo) = project();
        let mut docs = OpenDocuments::default();
        for rel in ["notes.typ", "content/intro.md"] {
            let message = did_open(&uri(&tmp, rel), "= X\n");
            assert_eq!(docs.rewrite(&rheo, &message), None, "{rel}");
        }
        assert!(docs.open.is_empty());
    }

    #[test]
    fn did_change_forwards_one_full_resynthesized_change() {
        let (tmp, rheo) = project();
        let mut docs = OpenDocuments::default();
        let uri = uri(&tmp, "content/intro.typ");
        docs.rewrite(&rheo, &did_open(&uri, "= Intro\nab\n"));
        let range =
            json!({"start": {"line": 1, "character": 1}, "end": {"line": 1, "character": 2}});
        let out = docs
            .rewrite(
                &rheo,
                &did_change(&uri, json!([{"range": range, "text": "XY"}])),
            )
            .unwrap();
        assert_eq!(docs.open[&uri].text, "= Intro\naXY\n");
        let changes = out["params"]["contentChanges"].as_array().unwrap();
        assert_eq!(changes.len(), 1);
        assert!(changes[0].get("range").is_none());
        let text = changes[0]["text"].as_str().unwrap();
        assert!(text.contains("rheo-context") && text.contains("= Intro\naXY\n"));
        assert_eq!(out["params"]["textDocument"]["version"], 2);

        let out = docs
            .rewrite(&rheo, &did_change(&uri, json!([{"text": "= Whole\n"}])))
            .unwrap();
        assert!(
            out["params"]["contentChanges"][0]["text"]
                .as_str()
                .unwrap()
                .contains("= Whole")
        );
    }

    #[test]
    fn did_close_forgets_the_page() {
        let (tmp, rheo) = project();
        let mut docs = OpenDocuments::default();
        let uri = uri(&tmp, "content/intro.typ");
        docs.rewrite(&rheo, &did_open(&uri, "= Intro\n"));
        let close =
            json!({"method": "textDocument/didClose", "params": {"textDocument": {"uri": uri}}});
        assert_eq!(docs.rewrite(&rheo, &close), None);
        assert!(docs.open.is_empty());
        let change = did_change(&uri, json!([{"text": "x"}]));
        assert_eq!(docs.rewrite(&rheo, &change), None);
    }

    #[test]
    fn offsets_count_utf16_and_clamp() {
        let (_tmp, rheo) = project();
        let mut doc = OpenDocument {
            rel_path: "intro.typ".into(),
            text: "aé😀b\r\nz".into(),
            version: 0,
            page: rheo.synthesize("intro.typ").unwrap(),
        };
        let at = |line, character| json!({"line": line, "character": character});
        assert_eq!(doc.offset(&at(0, 4)), "aé😀".len());
        assert_eq!(doc.offset(&at(0, 99)), "aé😀b".len());
        assert_eq!(doc.offset(&at(1, 0)), "aé😀b\r\n".len());
        assert_eq!(doc.offset(&at(9, 0)), doc.text.len());
        doc.apply(&json!({"range": {"start": at(0, 2), "end": at(1, 0)}, "text": ""}));
        assert_eq!(doc.text, "aéz");
    }
}
