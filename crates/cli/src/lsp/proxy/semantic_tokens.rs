//! Moves a semantic-token array from the synthesized page's lines to the
//! author's.
//!
//! The wire form is a flat run of `[deltaLine, deltaStart, length, type,
//! modifiers]` groups: each `deltaLine` is relative to the previous token's
//! line, and `deltaStart` to the previous token's start only on the same line.

/// `data` with every token on a line `map` has no author line for dropped, and
/// the rest re-encoded against their author lines.
pub fn to_author(data: &[u64], map: impl Fn(usize) -> Option<usize>) -> Vec<u64> {
    let mut out = Vec::with_capacity(data.len());
    let (mut line, mut start) = (0u64, 0u64);
    let (mut prev_line, mut prev_start) = (0u64, 0u64);
    for token in data.chunks_exact(5) {
        line += token[0];
        start = if token[0] == 0 {
            start + token[1]
        } else {
            token[1]
        };
        let Some(author) = map(line as usize).map(|l| l as u64) else {
            continue;
        };
        let delta_line = author - prev_line;
        let delta_start = if delta_line == 0 {
            start - prev_start
        } else {
            start
        };
        out.extend([delta_line, delta_start, token[2], token[3], token[4]]);
        prev_line = author;
        prev_start = start;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Body starts at synthesized line 3.
    fn map(line: usize) -> Option<usize> {
        line.checked_sub(3)
    }

    #[test]
    fn tokens_on_injected_lines_are_dropped() {
        assert_eq!(
            to_author(&[0, 0, 4, 1, 0, 1, 2, 3, 1, 0], map),
            Vec::<u64>::new()
        );
    }

    #[test]
    fn a_body_token_is_shifted_and_the_first_kept_becomes_absolute() {
        // injected token on line 1, body token on line 5 (author line 2).
        assert_eq!(
            to_author(&[1, 0, 4, 1, 0, 4, 6, 3, 2, 0], map),
            vec![2, 6, 3, 2, 0]
        );
    }

    #[test]
    fn two_tokens_on_one_line_keep_their_relative_start() {
        let data = [4, 2, 3, 1, 0, 0, 5, 2, 1, 0];
        assert_eq!(to_author(&data, map), vec![1, 2, 3, 1, 0, 0, 5, 2, 1, 0]);
    }

    #[test]
    fn empty_input_gives_empty_output() {
        assert!(to_author(&[], map).is_empty());
    }
}
