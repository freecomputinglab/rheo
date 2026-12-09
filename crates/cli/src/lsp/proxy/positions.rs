//! Translates LSP line numbers between the author's buffer and the synthesized
//! text `rheo lsp` hands to tinymist.

use crate::lsp::synth::SynthesizedPage;
use serde_json::Value;
use std::collections::HashMap;

/// Keys whose object value is a range with `start` and `end` positions.
const RANGE_KEYS: [&str; 5] = [
    "range",
    "targetRange",
    "targetSelectionRange",
    "selectionRange",
    "originSelectionRange",
];

/// A line mapping between a page's author text and the text a server sees.
pub trait LineMap {
    /// Author line for a synthesized line, or `None` when the line is not the author's text.
    fn to_author(&self, synth_line: usize) -> Option<usize>;
    /// Synthesized line for an author line; always succeeds.
    fn to_synth(&self, author_line: usize) -> usize;
}

impl LineMap for SynthesizedPage {
    fn to_author(&self, synth_line: usize) -> Option<usize> {
        self.synth_line_to_author(synth_line)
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
/// absent from the map are left alone.
pub struct PositionTranslator<'a, M> {
    maps: &'a HashMap<String, M>,
}

impl<'a, M: LineMap> PositionTranslator<'a, M> {
    pub fn new(maps: &'a HashMap<String, M>) -> Self {
        Self { maps }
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
        match value {
            Value::Array(items) => {
                items.retain_mut(|item| self.walk(item, uri, to_author));
                true
            }
            Value::Object(map) => {
                let own = ["uri", "targetUri"]
                    .iter()
                    .find_map(|k| map.get(*k).and_then(Value::as_str))
                    .map(str::to_owned);
                let uri = own.as_deref().or(uri);
                for (key, child) in map.iter_mut() {
                    let ok = if RANGE_KEYS.contains(&key.as_str()) && child.is_object() {
                        self.range(child, uri, to_author)
                    } else if key == "position" && child.is_object() {
                        self.position(child, uri, to_author)
                    } else {
                        self.walk(child, uri, to_author)
                    };
                    if !ok {
                        return false;
                    }
                }
                true
            }
            _ => true,
        }
    }

    fn range(&self, range: &mut Value, uri: Option<&str>, to_author: bool) -> bool {
        ["start", "end"].iter().all(|k| match range.get_mut(*k) {
            Some(p) => self.position(p, uri, to_author),
            None => true,
        })
    }

    fn position(&self, pos: &mut Value, uri: Option<&str>, to_author: bool) -> bool {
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
            Some(map.to_synth(line))
        };
        match mapped {
            Some(l) => {
                pos["line"] = Value::from(l);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Fake {
        delta: usize,
        body: usize,
    }

    impl LineMap for Fake {
        fn to_author(&self, l: usize) -> Option<usize> {
            l.checked_sub(self.delta).filter(|a| *a < self.body)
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
        assert_eq!(
            PositionTranslator::new(&m).to_author(&mut v, None),
            Translated::Kept
        );
        let r = &v["diagnostics"][0]["range"];
        assert_eq!(r["start"], json!({"line": 5, "character": 3}));
        assert_eq!(r["end"], json!({"line": 5, "character": 7}));
    }

    #[test]
    fn diagnostic_in_injected_prefix_is_dropped_not_moved() {
        let m = maps();
        let mut v = json!({"uri": "file:///a.typ", "diagnostics": [diag(2), diag(12)]});
        PositionTranslator::new(&m).to_author(&mut v, None);
        let d = v["diagnostics"].as_array().unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0]["range"]["start"]["line"], 2);
    }

    #[test]
    fn unmappable_without_array_reports_unmappable() {
        let m = maps();
        let mut v = diag(2);
        assert_eq!(
            PositionTranslator::new(&m).to_author(&mut v, Some("file:///a.typ")),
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
        PositionTranslator::new(&m).to_author(&mut v, None);
        assert_eq!(v["diagnostics"][0]["relatedInformation"], json!([]));
        assert_eq!(v["diagnostics"][0]["range"]["start"]["line"], 2);
    }

    #[test]
    fn unknown_uri_is_unchanged() {
        let m = maps();
        let mut v = json!({"uri": "file:///other.typ", "diagnostics": [diag(2)]});
        let before = v.clone();
        PositionTranslator::new(&m).to_author(&mut v, None);
        assert_eq!(v, before);
    }

    #[test]
    fn location_array_translated_per_element() {
        let m = maps();
        let mut v = json!([
            {"uri": "file:///a.typ", "range": diag(11)["range"]},
            {"uri": "file:///other.typ", "range": diag(11)["range"]}
        ]);
        PositionTranslator::new(&m).to_author(&mut v, None);
        assert_eq!(v[0]["range"]["start"]["line"], 1);
        assert_eq!(v[1]["range"]["start"]["line"], 11);
    }

    #[test]
    fn inherited_uri_and_position_key() {
        let m = maps();
        let mut v = json!({"position": {"line": 4, "character": 2}});
        PositionTranslator::new(&m).to_synth(&mut v, Some("file:///a.typ"));
        assert_eq!(v["position"], json!({"line": 14, "character": 2}));
    }

    #[test]
    fn author_to_synth_adds_delta() {
        let m = maps();
        let mut v = json!({"textDocument": {"uri": "file:///a.typ"}, "range": diag(3)["range"]});
        PositionTranslator::new(&m).to_synth(&mut v, Some("file:///a.typ"));
        assert_eq!(v["range"]["start"]["line"], 13);
        assert_eq!(v["range"]["end"]["character"], 7);
    }
}
