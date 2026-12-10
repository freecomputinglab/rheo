//! Answers `textDocument/references` on a label from a scan of every label
//! site in the project, which tinymist cannot list across a rheo spine.

use super::cursor::LabelCursor;
use super::definition::{OpenFile, file_text};
use crate::lsp::diagnostics::Utf16Text;
use rheo_core::buffers::Buffers;
use rheo_core::labels::is_segment_suffix;
use rheo_core::parser::{LabelRole, LabelSites};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use typst::syntax::Source;

/// A label site: its page (relative to the project root), byte range and role.
pub type Site = (PathBuf, Range<usize>, LabelRole);

/// A references request whose cursor sits on a label.
#[derive(Debug, PartialEq, Eq)]
pub struct ReferencesQuery {
    name: String,
    include_declaration: bool,
}

impl ReferencesQuery {
    /// The query `message` makes on `text`, its document's author text, when
    /// it asks for references on a label.
    pub fn at(message: &Value, text: &str) -> Option<Self> {
        if message.get("method")?.as_str()? != "textDocument/references" {
            return None;
        }
        let field = |key| {
            message
                .pointer(&format!("/params/position/{key}"))?
                .as_u64()
        };
        let name =
            LabelCursor::new(text).label_at(field("line")? as u32, field("character")? as u32)?;
        let include_declaration = message
            .pointer("/params/context/includeDeclaration")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        Some(Self {
            name,
            include_declaration,
        })
    }

    /// The label name as written, less a sentence's closing `.` or `:` that
    /// the lexical cursor scan may have taken along.
    pub fn names(&self) -> [&str; 2] {
        [&self.name, self.name.trim_end_matches(['.', ':'])]
    }

    /// The `Location` array for the label `canonical` stands for: every site
    /// in the index, with the open buffers' own sites in place of their
    /// files' entries.
    pub fn reply(
        &self,
        canonical: &str,
        index: &ReferenceIndex,
        root: &Path,
        open: &[OpenFile],
    ) -> Value {
        let mut sites: Vec<Site> = Vec::new();
        let mut buffered: Vec<PathBuf> = Vec::new();
        for (path, _, text) in open {
            if let Ok(rel) = path.strip_prefix(root) {
                buffered.push(rel.to_path_buf());
                sites.extend(
                    text_sites(text)
                        .into_iter()
                        .filter(|(_, name, _)| matches(name, canonical))
                        .map(|(range, _, role)| (rel.to_path_buf(), range, role)),
                );
            }
        }
        sites.extend(
            index
                .sites_matching(canonical)
                .into_iter()
                .filter(|(file, ..)| !buffered.contains(file)),
        );
        sites.sort_by(|a, b| (&a.0, a.1.start).cmp(&(&b.0, b.1.start)));
        let mut texts: HashMap<PathBuf, Option<(String, String)>> = HashMap::new();
        let mut locations = Vec::new();
        for (file, range, role) in sites {
            if !self.include_declaration && role == LabelRole::Definition {
                continue;
            }
            let Some((uri, text)) = texts
                .entry(file.clone())
                .or_insert_with(|| file_text(&root.join(&file), open))
                .as_ref()
            else {
                continue;
            };
            let text = Utf16Text(text);
            let (start, end) = (text.position(range.start), text.position(range.end));
            locations.push(json!({"uri": uri, "range": {
                "start": {"line": start.0, "character": start.1},
                "end": {"line": end.0, "character": end.1}}}));
        }
        Value::Array(locations)
    }
}

/// Whether a site called `site` names the label `canonical`: the same name, or
/// a bare literal a template mints into it.
fn matches(site: &str, canonical: &str) -> bool {
    site == canonical || is_segment_suffix(canonical, site)
}

/// Every label site in `text`, as `(range, name, role)`.
fn text_sites(text: &str) -> Vec<(Range<usize>, String, LabelRole)> {
    let sites = LabelSites::from_source(&Source::detached(text));
    sites
        .definitions
        .into_iter()
        .chain(sites.references)
        .map(|s| (s.range, s.name, s.role))
        .collect()
}

/// Every label site of every page, by site name, as of the last scan.
#[derive(Debug, Default)]
pub struct ReferenceIndex {
    by_name: HashMap<String, Vec<Site>>,
}

impl ReferenceIndex {
    /// Scans `pages` (relative to `root`), reading an open buffer in place of
    /// its file.
    pub fn scan<'a>(
        root: &Path,
        pages: impl IntoIterator<Item = &'a str>,
        buffers: &Buffers,
    ) -> Self {
        let mut index = Self::default();
        for page in pages {
            let Ok(text) = buffers.read_to_string(&root.join(page)) else {
                continue;
            };
            for (range, name, role) in text_sites(&text) {
                index
                    .by_name
                    .entry(name)
                    .or_default()
                    .push((PathBuf::from(page), range, role));
            }
        }
        index
    }

    /// The sites that name `canonical`.
    pub fn sites_matching(&self, canonical: &str) -> Vec<Site> {
        self.by_name
            .iter()
            .filter(|(name, _)| matches(name, canonical))
            .flat_map(|(_, sites)| sites.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(pages: &[(&str, &str)]) -> (tempfile::TempDir, ReferenceIndex) {
        let tmp = tempfile::tempdir().unwrap();
        for (page, text) in pages {
            std::fs::write(tmp.path().join(page), text).unwrap();
        }
        let index = ReferenceIndex::scan(
            tmp.path(),
            pages.iter().map(|(page, _)| *page),
            &Buffers::default(),
        );
        (tmp, index)
    }

    #[test]
    fn a_bare_literal_and_a_marker_both_match_the_canonical_name() {
        let (_tmp, index) = index(&[
            ("a.typ", "#f(<x>) @ns:x @ns:xx @y-x"),
            ("b.typ", "= B <ns:x>"),
        ]);
        let found = index.sites_matching("ns:x");
        let mut files: Vec<_> = found.iter().map(|(f, ..)| f.to_str().unwrap()).collect();
        files.sort();
        assert_eq!(files, ["a.typ", "a.typ", "b.typ"]);
    }

    #[test]
    fn a_name_needs_a_segment_boundary() {
        let (_tmp, index) = index(&[("a.typ", "@x-y")]);
        assert!(index.sites_matching("ns:xx-y").is_empty());
        assert_eq!(index.sites_matching("ns:x-y").len(), 1);
    }

    #[test]
    fn include_declaration_filters_definitions() {
        let (tmp, index) = index(&[("a.typ", "= A <a>\n@a")]);
        let query = |include_declaration| ReferencesQuery {
            name: "a".into(),
            include_declaration,
        };
        let all = query(true).reply("a", &index, tmp.path(), &[]);
        assert_eq!(all.as_array().unwrap().len(), 2);
        let refs = query(false).reply("a", &index, tmp.path(), &[]);
        assert_eq!(refs.as_array().unwrap().len(), 1);
        assert_eq!(
            refs[0]["range"]["start"],
            json!({"line": 1, "character": 0})
        );
    }

    #[test]
    fn an_open_buffer_replaces_its_file_in_the_index() {
        let (tmp, index) = index(&[("a.typ", "@a")]);
        let open = [(tmp.path().join("a.typ"), "editor:a", "\n\n@a")];
        let query = ReferencesQuery {
            name: "a".into(),
            include_declaration: true,
        };
        let reply = query.reply("a", &index, tmp.path(), &open);
        assert_eq!(reply.as_array().unwrap().len(), 1);
        assert_eq!(reply[0]["uri"], "editor:a");
        assert_eq!(reply[0]["range"]["start"]["line"], 2);
    }
}
