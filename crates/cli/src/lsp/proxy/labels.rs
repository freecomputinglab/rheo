//! Filters and fuzzy-ranks label completion items.

use rheo_core::{RESERVED_LIGAMENT_LABEL_PREFIX, RESERVED_META_LABEL_PREFIX};
use std::cmp::Reverse;

/// How well a label matches typed text. Orders worse to better: a contiguous
/// match outranks a scattered one, then a word-start match outranks a
/// mid-word one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LabelScore {
    contiguous: bool,
    word_start: bool,
}

/// Filters and ranks label strings against what the author has typed.
pub struct LabelMatcher;

impl LabelMatcher {
    /// Whether rheo reserves `label` as internal plumbing an author never types.
    pub fn is_reserved(label: &str) -> bool {
        label.starts_with(RESERVED_META_LABEL_PREFIX)
            || label.starts_with(RESERVED_LIGAMENT_LABEL_PREFIX)
    }

    /// Score `typed` against the whole of `label` as a case-insensitive
    /// subsequence; `None` when it does not match.
    pub fn score(label: &str, typed: &str) -> Option<LabelScore> {
        let label: Vec<char> = label.chars().flat_map(char::to_lowercase).collect();
        let typed: Vec<char> = typed.chars().flat_map(char::to_lowercase).collect();
        if typed.is_empty() {
            return Some(LabelScore {
                contiguous: true,
                word_start: true,
            });
        }
        let is_word_start = |i: usize| i == 0 || matches!(label[i - 1], ':' | '-' | '_' | '.');

        let contiguous_starts: Vec<usize> = (0..label.len())
            .filter(|&i| label[i..].starts_with(&typed))
            .collect();
        if !contiguous_starts.is_empty() {
            return Some(LabelScore {
                contiguous: true,
                word_start: contiguous_starts.iter().any(|&i| is_word_start(i)),
            });
        }

        let scattered_from = |start: usize| {
            let mut rest = typed.iter().peekable();
            for &c in &label[start..] {
                if rest.peek() == Some(&&c) {
                    rest.next();
                }
            }
            rest.peek().is_none()
        };
        let starts: Vec<usize> = (0..label.len())
            .filter(|&i| label[i] == typed[0] && scattered_from(i))
            .collect();
        (!starts.is_empty()).then(|| LabelScore {
            contiguous: false,
            word_start: starts.iter().any(|&i| is_word_start(i)),
        })
    }

    /// The non-reserved labels matching `typed`, best match first; ties break
    /// on the shorter label, then alphabetically.
    pub fn rank<'a>(labels: &[&'a str], typed: &str) -> Vec<&'a str> {
        let mut scored: Vec<(LabelScore, &str)> = labels
            .iter()
            .filter(|l| !Self::is_reserved(l))
            .filter_map(|&l| Self::score(l, typed).map(|s| (s, l)))
            .collect();
        scored.sort_by_key(|&(s, l)| (Reverse(s), l.chars().count(), l));
        scored.into_iter().map(|(_, l)| l).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(labels: &[&str], typed: &str) -> Vec<String> {
        LabelMatcher::rank(labels, typed)
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn scattered_letters_match() {
        assert!(LabelMatcher::score("chapters:intro", "chint").is_some());
        assert!(LabelMatcher::score("idea:beads", "idea:bds").is_some());
        assert!(LabelMatcher::score("intro", "xyz").is_none());
        assert!(LabelMatcher::score("intro", "ortni").is_none());
    }

    #[test]
    fn contiguous_outranks_scattered() {
        assert_eq!(
            rank(&["a-b-c-d", "abcd-long-x"], "abcd"),
            ["abcd-long-x", "a-b-c-d"]
        );
    }

    #[test]
    fn word_start_outranks_mid_word() {
        assert_eq!(
            rank(&["xintro", "chapters:intro"], "intro"),
            ["chapters:intro", "xintro"]
        );
    }

    #[test]
    fn case_insensitive() {
        assert!(LabelMatcher::score("Chapters:Intro", "cHINT").is_some());
    }

    #[test]
    fn multiple_colons() {
        assert!(LabelMatcher::score("a:b:c", "abc").is_some());
        assert_eq!(
            LabelMatcher::score("a:b:c", "b:c"),
            Some(LabelScore {
                contiguous: true,
                word_start: true
            })
        );
    }

    #[test]
    fn reserved_prefixes_filtered() {
        let meta = format!("{RESERVED_META_LABEL_PREFIX}x");
        let lig = format!("{RESERVED_LIGAMENT_LABEL_PREFIX}x");
        assert!(LabelMatcher::is_reserved(&meta));
        assert!(LabelMatcher::is_reserved(&lig));
        assert_eq!(rank(&[&meta, &lig, "x"], "x"), ["x"]);
    }

    #[test]
    fn empty_typed_text_orders_by_length_then_alpha() {
        assert_eq!(
            rank(&["bb", "a", "ccc", "ab"], ""),
            ["a", "ab", "bb", "ccc"]
        );
    }
}
