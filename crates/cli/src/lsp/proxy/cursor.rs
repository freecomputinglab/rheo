//! Decides, from document text and an LSP position, whether the cursor sits on
//! a label reference.

/// A label reference under the cursor.
#[derive(Debug, PartialEq, Eq)]
pub struct LabelReference {
    /// The whole name.
    pub name: String,
    /// The part of the name before the cursor.
    pub typed: String,
    /// The UTF-16 column the name starts at.
    pub start: u32,
    /// Whether `<` opens it rather than `@`.
    pub angle: bool,
}

/// A document's text, queried by LSP position.
pub struct LabelCursor<'a> {
    text: &'a str,
}

impl<'a> LabelCursor<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// The label name at `line`/`character` (UTF-16 units) when the cursor is
    /// on a `<name>` or `@name` reference, from the opening marker through the
    /// position just after the last name character. A bare marker yields `""`.
    /// Lexical on purpose: it never parses Typst, so it may over-match.
    #[allow(dead_code)] // Read by hover and definition.
    pub fn label_at(&self, line: u32, character: u32) -> Option<String> {
        self.reference_at(line, character).map(|r| r.name)
    }

    /// The label reference at `line`/`character`, as [`Self::label_at`] finds it.
    pub fn reference_at(&self, line: u32, character: u32) -> Option<LabelReference> {
        let row = self.text.split('\n').nth(line as usize)?;
        let row = row.strip_suffix('\r').unwrap_or(row);
        let chars: Vec<char> = row.chars().collect();
        let cursor = Self::column(&chars, character);

        let mut start = cursor;
        while start > 0 && Self::is_name(chars[start - 1]) {
            start -= 1;
        }
        let marker = if start > 0 && Self::opens(&chars, start - 1) {
            start - 1
        } else if chars
            .get(cursor)
            .is_some_and(|_| Self::opens(&chars, cursor))
        {
            start = cursor + 1;
            cursor
        } else {
            return None;
        };
        debug_assert_eq!(marker + 1, start);

        let end = chars[start..]
            .iter()
            .position(|c| !Self::is_name(*c))
            .map_or(chars.len(), |n| start + n);
        Some(LabelReference {
            name: chars[start..end].iter().collect(),
            typed: chars[start..cursor.max(start)].iter().collect(),
            start: chars[..start].iter().map(|c| c.len_utf16() as u32).sum(),
            angle: chars[marker] == '<',
        })
    }

    /// Char index for a UTF-16 column, clamped to the line's end.
    fn column(chars: &[char], utf16: u32) -> usize {
        let mut units = 0u32;
        for (i, c) in chars.iter().enumerate() {
            if units >= utf16 {
                return i;
            }
            units += c.len_utf16() as u32;
        }
        chars.len()
    }

    fn is_name(c: char) -> bool {
        c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')
    }

    /// Whether `chars[i]` opens a reference: `<`, or `@` not glued to a
    /// preceding letter or digit (so `a@b.com` is not one).
    fn opens(chars: &[char], i: usize) -> bool {
        match chars[i] {
            '<' => true,
            '@' => i == 0 || !chars[i - 1].is_alphanumeric(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, line: u32, col: u32) -> Option<String> {
        LabelCursor::new(text).label_at(line, col)
    }

    #[test]
    fn inside_canonical_label() {
        assert_eq!(
            at("#link(<chapters:intro>)[x]", 0, 12).as_deref(),
            Some("chapters:intro")
        );
    }

    #[test]
    fn plain_identifier_is_none() {
        assert_eq!(at("#link(<a>) foo bar", 0, 13), None);
    }

    #[test]
    fn escape_form() {
        assert_eq!(
            at("#link(<intro.typ>)", 0, 10).as_deref(),
            Some("intro.typ")
        );
    }

    #[test]
    fn after_at_name() {
        assert_eq!(at("see @chap", 0, 9).as_deref(), Some("chap"));
    }

    #[test]
    fn bare_markers() {
        assert_eq!(at("see @", 0, 5).as_deref(), Some(""));
        assert_eq!(at("#link(<", 0, 7).as_deref(), Some(""));
    }

    #[test]
    fn unterminated_label() {
        assert_eq!(at("#link(<ch", 0, 9).as_deref(), Some("ch"));
    }

    #[test]
    fn email_is_none() {
        assert_eq!(at("a@b.com", 0, 3), None);
        assert_eq!(at("a@b.com", 0, 7), None);
    }

    #[test]
    fn utf16_columns() {
        // "é" is 1 unit, the emoji 2: `<` is at UTF-16 column 5.
        let text = "é😀 <x:y>";
        assert_eq!(at(text, 0, 7).as_deref(), Some("x:y"));
        assert_eq!(at(text, 0, 2), None);
    }

    #[test]
    fn typed_prefix_and_its_start() {
        let at = |text, col| LabelCursor::new(text).reference_at(0, col).unwrap();
        let r = at("é😀 <chapters:intro>", 7);
        assert_eq!((r.typed.as_str(), r.start, r.angle), ("ch", 5, true));
        assert_eq!(r.name, "chapters:intro");
        let r = at("see @", 5);
        assert_eq!((r.typed.as_str(), r.start, r.angle), ("", 5, false));
        let r = at("#link(<", 6);
        assert_eq!((r.typed.as_str(), r.start), ("", 7));
    }

    #[test]
    fn later_lines_and_crlf() {
        assert_eq!(at("one\r\n@ab\r\n", 1, 3).as_deref(), Some("ab"));
        assert_eq!(at("one", 5, 0), None);
    }
}
