//! Answers completion on a label reference with every label rheo compiled,
//! merged with the page child's own and ranked against the typed text.

use super::cursor::{LabelCursor, LabelReference};
use super::labels::LabelMatcher;
use serde_json::{Value, json};
use std::collections::HashMap;

/// LSP `CompletionItemKind.Reference`, the kind tinymist gives labels.
const REFERENCE: u64 = 18;

/// The most items a reply carries; the editor re-asks as the user types.
const MAX_ITEMS: usize = 100;

/// A pending completion request whose cursor sits on a label reference.
#[derive(Debug)]
pub struct LabelCompletion {
    line: u64,
    reference: LabelReference,
}

impl LabelCompletion {
    /// The label completion `position` (author lines, UTF-16) asks for in
    /// `text`, when it sits on a label reference.
    pub fn at(text: &str, position: &Value) -> Option<Self> {
        let field = |key| position.get(key).and_then(Value::as_u64);
        let (line, character) = (field("line")?, field("character")?);
        let reference = LabelCursor::new(text).reference_at(line as u32, character as u32)?;
        Some(Self { line, reference })
    }

    /// The completion list replacing the page child's `result`: its label
    /// items and `labels` (name, page handle), deduped by name and ranked
    /// best first. Its non-label items are dropped.
    pub fn reply<'a>(
        &self,
        result: &Value,
        labels: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    ) -> Value {
        let theirs = match result {
            Value::Array(items) => Some(items),
            list => list.get("items").and_then(Value::as_array),
        };
        let mut items: HashMap<String, Value> = theirs
            .into_iter()
            .flatten()
            .filter(|item| item.get("kind").and_then(Value::as_u64) == Some(REFERENCE))
            .filter_map(|item| Some((item.get("label")?.as_str()?.to_string(), item.clone())))
            .collect();
        for (name, page) in labels {
            let item = items
                .entry(name.to_string())
                .or_insert_with(|| json!({"label": name, "kind": REFERENCE}));
            if let Some(page) = page {
                item["detail"] = json!(page);
            }
        }

        let names: Vec<&str> = items.keys().map(String::as_str).collect();
        let ranked: Vec<String> = LabelMatcher::rank(&names, &self.reference.typed)
            .into_iter()
            .take(MAX_ITEMS)
            .map(String::from)
            .collect();
        let reference = &self.reference;
        let start = json!({"line": self.line, "character": reference.start});
        let end = json!({"line": self.line,
            "character": reference.start + reference.typed.encode_utf16().count() as u32});
        let suffix = if reference.angle { ">" } else { "" };
        let items: Vec<Value> = ranked
            .iter()
            .enumerate()
            .filter_map(|(rank, name)| {
                let mut item = items.remove(name)?;
                item["sortText"] = json!(format!("{rank:05}"));
                item["filterText"] = json!(name);
                item["textEdit"] = json!({"range": {"start": start, "end": end},
                    "newText": format!("{name}{suffix}")});
                Some(item)
            })
            .collect();
        json!({"isIncomplete": true, "items": items})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completion(text: &str, character: u64) -> LabelCompletion {
        LabelCompletion::at(text, &json!({"line": 0, "character": character})).unwrap()
    }

    fn labels(items: &Value) -> Vec<&str> {
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["label"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn index_labels_rank_against_the_typed_prefix() {
        let index = [
            ("chapters:intro", Some("chapters:intro")),
            ("intro", Some("intro")),
            ("idea:beads", None),
        ];
        let reply = completion("See @ch", 7).reply(&Value::Null, index);
        assert_eq!(labels(&reply)[0], "chapters:intro");
        let first = &reply["items"][0];
        assert_eq!(first["kind"], REFERENCE);
        assert_eq!(first["detail"], "chapters:intro");
        assert_eq!(
            first["textEdit"],
            json!({"range": {"start": {"line": 0, "character": 5},
                "end": {"line": 0, "character": 7}}, "newText": "chapters:intro"})
        );
        assert_eq!(reply["isIncomplete"], true);
    }

    #[test]
    fn merges_the_page_childs_labels_and_drops_its_other_items() {
        let theirs = json!({"isIncomplete": false, "items": [
            {"label": "local", "kind": 18, "detail": "Local", "textEdit": {}},
            {"label": "intro", "kind": 18, "detail": "Intro"},
            {"label": "()", "kind": 9},
        ]});
        let reply = completion("#link(<", 7).reply(&theirs, [("intro", Some("intro"))]);
        assert_eq!(labels(&reply), ["intro", "local"]);
        assert_eq!(reply["items"][0]["detail"], "intro");
        assert_eq!(reply["items"][1]["detail"], "Local");
        assert_eq!(reply["items"][1]["sortText"], "00001");
        assert_eq!(reply["items"][1]["textEdit"]["newText"], "local>");
    }

    #[test]
    fn reserved_and_unmatched_labels_are_dropped() {
        let reserved = format!("{}x", rheo_core::RESERVED_META_LABEL_PREFIX);
        let index = [(reserved.as_str(), None), ("zzz", None), ("abc", None)];
        let reply = completion("@ab", 3).reply(&json!([]), index);
        assert_eq!(labels(&reply), ["abc"]);
    }

    #[test]
    fn replies_are_capped_best_first() {
        let names: Vec<String> = (0..150).map(|i| format!("a{i:03}")).collect();
        let index: Vec<(&str, Option<&str>)> = names.iter().map(|n| (n.as_str(), None)).collect();
        let reply = completion("@a", 2).reply(&Value::Null, index);
        let got = labels(&reply);
        assert_eq!(got.len(), 100);
        assert_eq!(reply["items"][0]["sortText"], "00000");
    }

    #[test]
    fn only_label_references_complete() {
        assert!(LabelCompletion::at("plain", &json!({"line": 0, "character": 3})).is_none());
    }
}
