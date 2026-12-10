//! Translates LSP line numbers between the author's buffer and the synthesized
//! text `rheo lsp` hands to tinymist.

use crate::lsp::synth::SynthesizedPage;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Keys whose object value is a range with `start` and `end` positions.
const RANGE_KEYS: [&str; 7] = [
    "range",
    "targetRange",
    "targetSelectionRange",
    "selectionRange",
    "originSelectionRange",
    "insert",
    "replace",
];

/// An author line, and the file it is in when that is not the document the
/// position was asked about.
#[derive(Debug, PartialEq, Eq)]
pub struct Mapped {
    pub line: usize,
    pub file: Option<PathBuf>,
}

/// A line mapping between a document's author text and the text a server sees.
pub trait LineMap {
    /// Where a synthesized line came from, or `None` when it is not authored text.
    fn to_author(&self, synth_line: usize) -> Option<Mapped>;
    /// Synthesized line for an author line; always succeeds.
    fn to_synth(&self, author_line: usize) -> usize;
}

impl LineMap for SynthesizedPage {
    fn to_author(&self, synth_line: usize) -> Option<Mapped> {
        if let Some(line) = self.synth_line_to_author(synth_line) {
            return Some(Mapped { line, file: None });
        }
        let prelude = self.prelude()?;
        Some(Mapped {
            line: prelude.line_of(synth_line)?,
            file: Some(prelude.path.clone()),
        })
    }

    fn to_synth(&self, author_line: usize) -> usize {
        self.author_line_to_synth(author_line)
    }
}

/// Outcome of translating a value towards the author's buffer.
#[derive(Debug, PartialEq, Eq)]
pub enum Translated {
    /// The value was translated; unmappable array elements were dropped.
    Kept,
    /// A position outside the author's text had no enclosing array to drop
    /// from, so the whole value is unmappable; the caller replaces it with `null`.
    Unmappable,
}

/// Rewrites line numbers inside LSP JSON using a per-document [`LineMap`].
///
/// Only `line` is rewritten (the injection is a whole-line prefix, so
/// `character` is unchanged). A position's document is the nearest enclosing
/// `uri`/`targetUri`, else the URI the caller supplies; positions of documents
/// absent from the map are left alone. A position that lands in another
/// authored file moves that enclosing `uri`/`targetUri` to the file's URI.
pub struct PositionTranslator<'a, M> {
    maps: &'a HashMap<String, M>,
    uri_of: &'a dyn Fn(&Path) -> String,
}

/// A mapped position's file when it is not the document asked about.
type Retarget = Option<PathBuf>;

impl<'a, M: LineMap> PositionTranslator<'a, M> {
    /// `uri_of` names the URI of a file a position may move to.
    pub fn new(maps: &'a HashMap<String, M>, uri_of: &'a dyn Fn(&Path) -> String) -> Self {
        Self { maps, uri_of }
    }

    /// Maps synthesized lines to author lines (tinymist to editor).
    ///
    /// An unmappable position is never relocated: the nearest enclosing array
    /// element holding it is removed (an emptied array stays, as an empty
    /// `diagnostics` array clears stale diagnostics). With no enclosing array
    /// this returns [`Translated::Unmappable`].
    pub fn to_author(&self, value: &mut Value, uri: Option<&str>) -> Translated {
        if self.walk(value, uri, true) {
            Translated::Kept
        } else {
            Translated::Unmappable
        }
    }

    /// Maps author lines to synthesized lines (editor to tinymist); cannot fail.
    pub fn to_synth(&self, value: &mut Value, uri: Option<&str>) {
        self.walk(value, uri, false);
    }

    /// Returns `false` when the value holds an unmappable position.
    fn walk(&self, value: &mut Value, uri: Option<&str>, to_author: bool) -> bool {
        if Self::is_range(value) {
            let mut file: Retarget = None;
            return self.range(value, uri, to_author, &mut file) && file.is_none();
        }
        match value {
            Value::Array(items) => {
                items.retain_mut(|item| self.walk(item, uri, to_author));
                true
            }
            Value::Object(map) => {
                let own_key = ["uri", "targetUri"]
                    .into_iter()
                    .find(|k| map.get(*k).is_some_and(Value::is_string));
                let own = own_key.and_then(|k| map[k].as_str()).map(str::to_owned);
                if !self.fold(map, own.as_deref().or(uri), to_author) {
                    return false;
                }
                // `documentChanges` entries name their file on `textDocument`.
                let edits_uri = map
                    .get("textDocument")
                    .and_then(|t| t.get("uri"))
                    .and_then(Value::as_str)
                    .filter(|_| map.contains_key("edits"))
                    .map(str::to_owned);
                let mut moved: Retarget = None;
                for (key, child) in map.iter_mut() {
                    // A link's origin is in the document asked about.
                    let uri = match key.as_str() {
                        "originSelectionRange" => uri,
                        "edits" if edits_uri.is_some() => edits_uri.as_deref(),
                        _ => own.as_deref().or(uri),
                    };
                    let mut file: Retarget = None;
                    let ok = if key == "changes"
                        && let Some(by_uri) = child.as_object_mut()
                    {
                        // `WorkspaceEdit.changes` keys each edit list by its file.
                        by_uri
                            .iter_mut()
                            .all(|(u, edits)| self.walk(edits, Some(u), to_author))
                    } else if RANGE_KEYS.contains(&key.as_str()) && child.is_object() {
                        self.range(child, uri, to_author, &mut file)
                    } else if key == "position" && child.is_object() {
                        self.position(child, uri, to_author, &mut file)
                    } else {
                        self.walk(child, uri, to_author)
                    };
                    if !ok {
                        return false;
                    }
                    if let Some(file) = file {
                        // Only an object's own `uri` can follow its position.
                        if own_key.is_none() || moved.as_ref().is_some_and(|m| *m != file) {
                            return false;
                        }
                        moved = Some(file);
                    }
                }
                if let (Some(file), Some(key)) = (moved, own_key) {
                    map.insert(key.to_string(), Value::from((self.uri_of)(&file)));
                }
                true
            }
            _ => true,
        }
    }

    /// A bare `{start: {line}, end: {line}}` range, as in `prepareRename`.
    fn is_range(value: &Value) -> bool {
        value.as_object().is_some_and(|m| {
            m.len() == 2
                && ["start", "end"].iter().all(|k| {
                    m.get(*k)
                        .is_some_and(|p| p.get("line").is_some_and(Value::is_number))
                })
        })
    }

    /// A folding range carries bare `startLine`/`endLine` numbers, not a
    /// `range`. Both lines map through the same line map; `false` when either
    /// is unmappable or lands in another file.
    fn fold(
        &self,
        map: &mut serde_json::Map<String, Value>,
        uri: Option<&str>,
        to_author: bool,
    ) -> bool {
        let (Some(start), Some(end)) = (
            map.get("startLine").and_then(Value::as_u64),
            map.get("endLine").and_then(Value::as_u64),
        ) else {
            return true;
        };
        let mut lines = Vec::with_capacity(2);
        for line in [start, end] {
            let mut pos = serde_json::json!({ "line": line });
            let mut file: Retarget = None;
            if !self.position(&mut pos, uri, to_author, &mut file) || file.is_some() {
                return false;
            }
            lines.push(pos["line"].clone());
        }
        map.insert("startLine".to_owned(), lines[0].clone());
        map.insert("endLine".to_owned(), lines[1].clone());
        true
    }

    fn range(
        &self,
        range: &mut Value,
        uri: Option<&str>,
        to_author: bool,
        file: &mut Retarget,
    ) -> bool {
        let mut ends = Vec::new();
        for k in ["start", "end"] {
            let mut end: Retarget = None;
            if let Some(p) = range.get_mut(k)
                && !self.position(p, uri, to_author, &mut end)
            {
                return false;
            }
            ends.push(end);
        }
        // A range straddling two files has no one place to go.
        if ends[0] != ends[1] {
            return false;
        }
        *file = ends.swap_remove(0);
        true
    }

    fn position(
        &self,
        pos: &mut Value,
        uri: Option<&str>,
        to_author: bool,
        file: &mut Retarget,
    ) -> bool {
        let Some(map) = uri.and_then(|u| self.maps.get(u)) else {
            return true;
        };
        let Some(line) = pos.get("line").and_then(Value::as_u64) else {
            return true;
        };
        let line = line as usize;
        let mapped = if to_author {
            map.to_author(line)
        } else {
            Some(Mapped {
                line: map.to_synth(line),
                file: None,
            })
        };
        match mapped {
            Some(mapped) => {
                pos["line"] = Value::from(mapped.line);
                *file = mapped.file;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lsp::synth::Span;
    use serde_json::json;

    struct Fake {
        delta: usize,
        body: usize,
        prelude: Option<Span>,
    }

    fn translator(maps: &HashMap<String, Fake>) -> PositionTranslator<'_, Fake> {
        PositionTranslator::new(maps, &|path| format!("file://{}", path.display()))
    }

    impl LineMap for Fake {
        fn to_author(&self, l: usize) -> Option<Mapped> {
            if let Some(file) = self.prelude.as_ref().filter(|p| p.line_of(l).is_some()) {
                return Some(Mapped {
                    line: file.line_of(l)?,
                    file: Some(file.path.clone()),
                });
            }
            let line = l.checked_sub(self.delta).filter(|a| *a < self.body)?;
            Some(Mapped { line, file: None })
        }
        fn to_synth(&self, l: usize) -> usize {
            l + self.delta
        }
    }

    fn maps() -> HashMap<String, Fake> {
        HashMap::from([(
            "file:///a.typ".to_owned(),
            Fake {
                delta: 10,
                body: 20,
                prelude: None,
            },
        )])
    }

    fn diag(line: u64) -> Value {
        json!({"message": "m", "range": {
            "start": {"line": line, "character": 3},
            "end": {"line": line, "character": 7}}})
    }

    #[test]
    fn diagnostic_in_body_is_translated() {
        let m = maps();
        let mut v = json!({"uri": "file:///a.typ", "diagnostics": [diag(15)]});
        assert_eq!(translator(&m).to_author(&mut v, None), Translated::Kept);
        let r = &v["diagnostics"][0]["range"];
        assert_eq!(r["start"], json!({"line": 5, "character": 3}));
        assert_eq!(r["end"], json!({"line": 5, "character": 7}));
    }

    #[test]
    fn diagnostic_in_injected_prefix_is_dropped_not_moved() {
        let m = maps();
        let mut v = json!({"uri": "file:///a.typ", "diagnostics": [diag(2), diag(12)]});
        translator(&m).to_author(&mut v, None);
        let d = v["diagnostics"].as_array().unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0]["range"]["start"]["line"], 2);
    }

    #[test]
    fn unmappable_without_array_reports_unmappable() {
        let m = maps();
        let mut v = diag(2);
        assert_eq!(
            translator(&m).to_author(&mut v, Some("file:///a.typ")),
            Translated::Unmappable
        );
    }

    #[test]
    fn unmappable_related_information_keeps_diagnostic() {
        let m = maps();
        let mut d = diag(12);
        d["relatedInformation"] = json!([
            {"location": {"uri": "file:///a.typ", "range": diag(1)["range"]}, "message": "x"}
        ]);
        let mut v = json!({"uri": "file:///a.typ", "diagnostics": [d]});
        translator(&m).to_author(&mut v, None);
        assert_eq!(v["diagnostics"][0]["relatedInformation"], json!([]));
        assert_eq!(v["diagnostics"][0]["range"]["start"]["line"], 2);
    }

    #[test]
    fn unknown_uri_is_unchanged() {
        let m = maps();
        let mut v = json!({"uri": "file:///other.typ", "diagnostics": [diag(2)]});
        let before = v.clone();
        translator(&m).to_author(&mut v, None);
        assert_eq!(v, before);
    }

    #[test]
    fn location_array_translated_per_element() {
        let m = maps();
        let mut v = json!([
            {"uri": "file:///a.typ", "range": diag(11)["range"]},
            {"uri": "file:///other.typ", "range": diag(11)["range"]}
        ]);
        translator(&m).to_author(&mut v, None);
        assert_eq!(v[0]["range"]["start"]["line"], 1);
        assert_eq!(v[1]["range"]["start"]["line"], 11);
    }

    #[test]
    fn inherited_uri_and_position_key() {
        let m = maps();
        let mut v = json!({"position": {"line": 4, "character": 2}});
        translator(&m).to_synth(&mut v, Some("file:///a.typ"));
        assert_eq!(v["position"], json!({"line": 14, "character": 2}));
    }

    #[test]
    fn author_to_synth_adds_delta() {
        let m = maps();
        let mut v = json!({"textDocument": {"uri": "file:///a.typ"}, "range": diag(3)["range"]});
        translator(&m).to_synth(&mut v, Some("file:///a.typ"));
        assert_eq!(v["range"]["start"]["line"], 13);
        assert_eq!(v["range"]["end"]["character"], 7);
    }

    /// Lines 4..9 of the page are the prelude's own lines 0..5; 10..30 the body.
    fn with_prelude() -> HashMap<String, Fake> {
        HashMap::from([(
            "file:///a.typ".to_owned(),
            Fake {
                delta: 10,
                body: 20,
                prelude: Some(Span {
                    path: "/p.typ".into(),
                    start: 4,
                    lines: 5,
                }),
            },
        )])
    }

    #[test]
    fn location_in_the_prelude_moves_to_its_file() {
        let m = with_prelude();
        let mut v = json!([
            {"uri": "file:///a.typ", "range": diag(6)["range"]},
            {"uri": "file:///a.typ", "range": diag(12)["range"]},
            {"uri": "file:///a.typ", "range": diag(1)["range"]}
        ]);
        translator(&m).to_author(&mut v, None);
        let v = v.as_array().unwrap();
        assert_eq!(v.len(), 2, "injected text is dropped: {v:?}");
        assert_eq!(v[0]["uri"], "file:///p.typ");
        assert_eq!(v[0]["range"]["start"]["line"], 2);
        assert_eq!(v[1]["uri"], "file:///a.typ");
        assert_eq!(v[1]["range"]["start"]["line"], 2);
    }

    #[test]
    fn location_link_target_in_the_prelude_keeps_its_origin() {
        let m = with_prelude();
        let mut v = json!([{
            "originSelectionRange": diag(15)["range"],
            "targetUri": "file:///a.typ",
            "targetRange": diag(5)["range"],
            "targetSelectionRange": diag(5)["range"]}]);
        translator(&m).to_author(&mut v, Some("file:///a.typ"));
        assert_eq!(v[0]["targetUri"], "file:///p.typ");
        assert_eq!(v[0]["targetRange"]["start"]["line"], 1);
        assert_eq!(v[0]["originSelectionRange"]["start"]["line"], 5);
    }

    #[test]
    fn range_straddling_the_prelude_and_body_is_dropped() {
        let m = with_prelude();
        let mut range = diag(8)["range"].clone();
        range["end"]["line"] = json!(11);
        let mut v = json!([{"uri": "file:///a.typ", "range": range}]);
        translator(&m).to_author(&mut v, None);
        assert_eq!(v, json!([]));
    }

    fn fold(start: u64, end: u64) -> Value {
        json!({"startLine": start, "endLine": end,
            "startCharacter": 4, "endCharacter": 9, "kind": "region"})
    }

    #[test]
    fn fold_in_body_is_translated_and_characters_kept() {
        let m = maps();
        let mut v = json!({"uri": "file:///a.typ", "folds": [fold(15, 18)]});
        assert_eq!(translator(&m).to_author(&mut v, None), Translated::Kept);
        assert_eq!(
            v["folds"][0],
            json!({"startLine": 5, "endLine": 8,
            "startCharacter": 4, "endCharacter": 9, "kind": "region"})
        );
    }

    #[test]
    fn fold_wholly_in_prelude_is_dropped() {
        let m = with_prelude();
        let mut v = json!({"uri": "file:///a.typ", "folds": [fold(5, 7), fold(12, 14)]});
        translator(&m).to_author(&mut v, None);
        let f = v["folds"].as_array().unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0]["startLine"], 2);
        assert_eq!(f[0]["endLine"], 4);
    }

    #[test]
    fn fold_starting_in_prelude_and_ending_in_body_is_dropped() {
        let m = with_prelude();
        let mut v = json!({"uri": "file:///a.typ", "folds": [fold(8, 12)]});
        translator(&m).to_author(&mut v, None);
        assert_eq!(v["folds"], json!([]));
    }

    #[test]
    fn a_position_in_the_prelude_with_no_uri_to_move_is_unmappable() {
        let m = with_prelude();
        let mut v = json!({"range": diag(6)["range"]});
        assert_eq!(
            translator(&m).to_author(&mut v, Some("file:///a.typ")),
            Translated::Unmappable
        );
    }

    fn two_files() -> HashMap<String, Fake> {
        let mut m = maps();
        m.insert(
            "file:///b.typ".to_owned(),
            Fake {
                delta: 3,
                body: 20,
                prelude: None,
            },
        );
        m
    }

    #[test]
    fn workspace_edit_changes_use_their_key_uri() {
        let m = two_files();
        let mut v =
            json!({"changes": {"file:///b.typ": [{"range": diag(8)["range"], "newText": "x"}]}});
        translator(&m).to_author(&mut v, Some("file:///a.typ"));
        assert_eq!(
            v["changes"]["file:///b.typ"][0]["range"]["start"]["line"],
            5
        );
    }

    #[test]
    fn document_changes_use_text_document_uri() {
        let m = two_files();
        let mut v = json!({"documentChanges": [{
            "textDocument": {"uri": "file:///b.typ", "version": 1},
            "edits": [{"range": diag(8)["range"], "newText": "x"}]}]});
        translator(&m).to_author(&mut v, Some("file:///a.typ"));
        assert_eq!(
            v["documentChanges"][0]["edits"][0]["range"]["start"]["line"],
            5
        );
    }

    #[test]
    fn insert_replace_edit_is_translated() {
        let m = maps();
        let mut v = json!({"textEdit": {"newText": "x",
            "insert": diag(15)["range"], "replace": diag(16)["range"]}});
        translator(&m).to_author(&mut v, Some("file:///a.typ"));
        assert_eq!(v["textEdit"]["insert"]["start"]["line"], 5);
        assert_eq!(v["textEdit"]["replace"]["end"]["line"], 6);
    }

    #[test]
    fn bare_range_result_is_translated() {
        let m = maps();
        let mut v = diag(15)["range"].clone();
        assert_eq!(
            translator(&m).to_author(&mut v, Some("file:///a.typ")),
            Translated::Kept
        );
        assert_eq!(v["start"]["line"], 5);
    }

    #[test]
    fn ranges_array_is_translated() {
        let m = maps();
        let mut v = json!({"ranges": [diag(15)["range"], diag(2)["range"]]});
        translator(&m).to_author(&mut v, Some("file:///a.typ"));
        assert_eq!(v["ranges"].as_array().unwrap().len(), 1);
        assert_eq!(v["ranges"][0]["start"]["line"], 5);
    }
}
