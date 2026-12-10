//! Answers go-to-definition and hover on a label from rheo's label index,
//! which places every label where an author wrote it.

use super::cursor::LabelCursor;
use crate::lsp::diagnostics::Utf16Text;
use crate::lsp::uri::FileUri;
use rheo_core::labels::LabelSite;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// A definition or hover request whose cursor sits on a label.
#[derive(Debug, PartialEq, Eq)]
pub struct LabelQuery {
    name: String,
    hover: bool,
}

/// A file a site may point into: its absolute path, URI and text.
pub type OpenFile<'a> = (PathBuf, &'a str, &'a str);

/// The URI and text of the file at `path`: the open buffer when it is open,
/// else the file read from disk.
pub fn file_text(path: &Path, open: &[OpenFile]) -> Option<(String, String)> {
    Some(match open.iter().find(|(p, ..)| p == path) {
        Some((_, uri, text)) => (uri.to_string(), text.to_string()),
        None => (
            FileUri::from_path(path),
            std::fs::read_to_string(path).ok()?,
        ),
    })
}

/// The UTF-16 `(line, character)` start and end of `site` in `text`.
pub fn site_range(text: &Utf16Text, site: &LabelSite) -> ((u32, u32), (u32, u32)) {
    (
        text.position(site.range.start),
        text.position(site.range.end),
    )
}

impl LabelQuery {
    /// The query `message` makes on `text`, its document's author text, when
    /// it asks for a definition or hover on a label.
    pub fn at(message: &Value, text: &str) -> Option<Self> {
        let hover = match message.get("method")?.as_str()? {
            "textDocument/definition" => false,
            "textDocument/hover" => true,
            _ => return None,
        };
        let field = |key| {
            message
                .pointer(&format!("/params/position/{key}"))?
                .as_u64()
        };
        let name =
            LabelCursor::new(text).label_at(field("line")? as u32, field("character")? as u32)?;
        Some(Self { name, hover })
    }

    /// The result answering this query when `site_of` places its label:
    /// a `Location`, or a markdown hover showing the site's line. The site's
    /// file is read from `open` when it is open there, else from disk under
    /// `root`.
    pub fn reply(
        &self,
        site_of: impl Fn(&str) -> Option<LabelSite>,
        root: &Path,
        open: &[OpenFile],
    ) -> Option<Value> {
        // The cursor scan is lexical, so a sentence's closing `.` or `:` may
        // ride along on the name.
        let trimmed = self.name.trim_end_matches(['.', ':']);
        let site = site_of(&self.name).or_else(|| site_of(trimmed))?;
        let (uri, text) = file_text(&root.join(&site.file), open)?;
        let text = Utf16Text(&text);
        let (start, end) = site_range(&text, &site);
        if self.hover {
            let line = text.0.lines().nth(start.0 as usize).unwrap_or_default();
            let value = format!(
                "`{}`, line {}\n\n```typst\n{line}\n```",
                site.file.display(),
                start.0 + 1
            );
            return Some(json!({"contents": {"kind": "markdown", "value": value}}));
        }
        Some(json!({"uri": uri, "range": {
            "start": {"line": start.0, "character": start.1},
            "end": {"line": end.0, "character": end.1}}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(method: &str, text: &str, line: u64, character: u64) -> Option<LabelQuery> {
        let message = json!({"method": method, "params": {
            "position": {"line": line, "character": character}}});
        LabelQuery::at(&message, text)
    }

    fn name(text: &str, line: u64, character: u64) -> Option<String> {
        query("textDocument/definition", text, line, character).map(|q| q.name)
    }

    #[test]
    fn finds_the_whole_name_under_the_cursor() {
        assert_eq!(name("See @ns:x here", 0, 6).as_deref(), Some("ns:x"));
        assert_eq!(name("See @ns:x[supp]", 0, 5).as_deref(), Some("ns:x"));
        assert_eq!(
            name("#link(<chapters:intro>)[x]", 0, 9).as_deref(),
            Some("chapters:intro")
        );
        assert_eq!(name("a\né😀 @intro", 1, 6).as_deref(), Some("intro"));
        assert_eq!(name("plain words", 0, 3), None);
    }

    #[test]
    fn only_definition_and_hover_are_queries() {
        assert!(query("textDocument/hover", "@x", 0, 1).unwrap().hover);
        assert!(query("textDocument/completion", "@x", 0, 1).is_none());
    }

    fn site(file: &str, range: std::ops::Range<usize>) -> Option<LabelSite> {
        Some(LabelSite {
            file: file.into(),
            range,
        })
    }

    #[test]
    fn a_placed_label_answers_from_the_open_buffer_in_utf16() {
        let q = query("textDocument/definition", "See @intro.", 0, 6).unwrap();
        let open = [(
            PathBuf::from("/p/content/i.typ"),
            "editor:i",
            "é\n= Intro <intro>",
        )];
        let at = |name: &str| {
            (name == "intro")
                .then(|| site("content/i.typ", 3..18))
                .flatten()
        };
        let reply = q.reply(at, Path::new("/p"), &open).unwrap();
        assert_eq!(
            reply,
            json!({"uri": "editor:i", "range": {"start": {"line": 1, "character": 0},
                "end": {"line": 1, "character": 15}}})
        );
        assert!(q.reply(|_| None, Path::new("/p"), &open).is_none());
    }

    #[test]
    fn hover_shows_the_path_and_line_read_from_disk() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("content")).unwrap();
        std::fs::write(tmp.path().join("content/i.typ"), "x\n= Intro <intro>\n").unwrap();
        let q = query("textDocument/hover", "@intro", 0, 2).unwrap();
        let reply = q
            .reply(|_| site("content/i.typ", 2..17), tmp.path(), &[])
            .unwrap();
        assert_eq!(
            reply["contents"]["value"],
            "`content/i.typ`, line 2\n\n```typst\n= Intro <intro>\n```"
        );
    }
}
