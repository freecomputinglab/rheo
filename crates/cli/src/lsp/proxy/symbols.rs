//! Answers `workspace/symbol` from rheo's label index: tinymist has no
//! project-wide symbol list for a rheo spine.

use super::definition::{OpenFile, file_text, site_range};
use super::labels::LabelMatcher;
use crate::lsp::diagnostics::Utf16Text;
use rheo_core::labels::{CompiledLabel, LabelIndex};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The most symbols one request returns.
const LIMIT: usize = 100;
/// LSP `SymbolKind::File`, for page handles.
const FILE: u8 = 1;
/// LSP `SymbolKind::Key`, for every other label.
const KEY: u8 = 20;

/// The `SymbolInformation` array for `query`: labels ranked by fuzzy match, or
/// the first labels in index order when `query` is empty. Labels without a
/// site are skipped.
pub fn workspace_symbols(
    labels: &LabelIndex,
    query: &str,
    root: &Path,
    open: &[OpenFile],
) -> Value {
    let sited: Vec<&CompiledLabel> = labels.iter().filter(|l| l.site.is_some()).collect();
    let by_name: HashMap<&str, &CompiledLabel> =
        sited.iter().map(|l| (l.name.as_str(), *l)).collect();
    let chosen: Vec<&CompiledLabel> = if query.is_empty() {
        sited.into_iter().take(LIMIT).collect()
    } else {
        let names: Vec<&str> = sited.iter().map(|l| l.name.as_str()).collect();
        LabelMatcher::rank(&names, query)
            .into_iter()
            .take(LIMIT)
            .map(|name| by_name[name])
            .collect()
    };
    let mut texts: HashMap<PathBuf, Option<(String, String)>> = HashMap::new();
    let mut symbols = Vec::new();
    for label in chosen {
        let Some(site) = &label.site else { continue };
        let path = root.join(&site.file);
        let Some((uri, text)) = texts
            .entry(path.clone())
            .or_insert_with(|| file_text(&path, open))
            .as_ref()
        else {
            continue;
        };
        let (start, end) = site_range(&Utf16Text(text), site);
        let kind = if label.page.is_some() && site.range == (0..0) {
            FILE
        } else {
            KEY
        };
        symbols.push(json!({
            "name": label.name,
            "kind": kind,
            "location": {"uri": uri, "range": {
                "start": {"line": start.0, "character": start.1},
                "end": {"line": end.0, "character": end.1}}},
            "containerName": site.file.display().to_string(),
        }));
    }
    Value::Array(symbols)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_core::buffers::Buffers;
    use rheo_core::reticulate::handle::Handle;

    fn index(root: &Path, body: &str) -> LabelIndex {
        std::fs::create_dir_all(root.join("content")).unwrap();
        std::fs::write(root.join("content/a.typ"), body).unwrap();
        let handle = Handle::new("a");
        LabelIndex::scanned(
            root,
            [("content/a.typ", Some(&handle))],
            &Buffers::default(),
        )
    }

    fn names(symbols: &Value) -> Vec<&str> {
        symbols
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn a_contiguous_match_ranks_first() {
        let tmp = tempfile::tempdir().unwrap();
        let labels = index(tmp.path(), "= A <xaxbxc>\n= B <abc>\n");
        let result = workspace_symbols(&labels, "abc", tmp.path(), &[]);
        assert_eq!(names(&result), ["abc", "xaxbxc"]);
    }

    #[test]
    fn a_handle_is_a_file_and_a_label_a_key() {
        let tmp = tempfile::tempdir().unwrap();
        let labels = index(tmp.path(), "x\n= B <bee>\n");
        let result = workspace_symbols(&labels, "", tmp.path(), &[]);
        assert_eq!(result[0]["name"], "a");
        assert_eq!(result[0]["kind"], 1);
        assert_eq!(result[0]["containerName"], "content/a.typ");
        assert_eq!(result[1]["name"], "bee");
        assert_eq!(result[1]["kind"], 20);
        assert_eq!(result[1]["location"]["range"]["start"]["line"], 1);
    }

    #[test]
    fn results_are_capped() {
        let tmp = tempfile::tempdir().unwrap();
        let body: String = (0..150).map(|i| format!("= H <l{i}>\n")).collect();
        let labels = index(tmp.path(), &body);
        assert_eq!(
            workspace_symbols(&labels, "", tmp.path(), &[])
                .as_array()
                .unwrap()
                .len(),
            LIMIT
        );
        assert_eq!(
            workspace_symbols(&labels, "l", tmp.path(), &[])
                .as_array()
                .unwrap()
                .len(),
            LIMIT
        );
    }
}
