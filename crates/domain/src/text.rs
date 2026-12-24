//! Lengths are counted in code points after trimming, as the web app and the agents' tools count them.

use crate::Refusal;

/// One line of text from outside as a terminal or a message may show it. A tab becomes a space. Every other control
/// character, and each mark that reorders text, becomes U+FFFD, so the line can neither break nor lie about itself.
pub fn printable_line(line: &str) -> String {
    line.chars()
        .map(|c| match c {
            '\t' => ' ',
            '\u{61c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => '\u{fffd}',
            c if breaks_a_line(c) => '\u{fffd}',
            c => c,
        })
        .collect()
}

/// Whether a character would break one line of text into two, or steer the terminal that prints it.
pub(crate) fn breaks_a_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Trims `raw` and requires 1 to `most` characters.
pub(crate) fn filled(
    raw: &str,
    most: usize,
    refusal: impl Fn() -> String,
) -> Result<String, Refusal> {
    let text = at_most(raw, most, &refusal)?;
    if text.is_empty() {
        return Err(Refusal::invalid(refusal()));
    }
    Ok(text)
}

/// Trims `raw` and allows 0 to `most` characters.
pub(crate) fn at_most(
    raw: &str,
    most: usize,
    refusal: impl Fn() -> String,
) -> Result<String, Refusal> {
    let text = raw.trim();
    if text.chars().count() > most {
        return Err(Refusal::invalid(refusal()));
    }
    Ok(text.to_owned())
}

/// Trims `raw` and requires one line of 1 to `most` characters.
pub(crate) fn one_line(
    raw: &str,
    most: usize,
    refusal: impl Fn() -> String,
) -> Result<String, Refusal> {
    let text = filled(raw, most, &refusal)?;
    if text.chars().any(breaks_a_line) {
        return Err(Refusal::invalid(refusal()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printable_lines_hold_no_control_or_reordering_characters() {
        for (label, line, expected) in [
            (
                "escape sequences",
                "a\u{1b}]0;title\u{7}b\u{1b}[31mc",
                "a\u{fffd}]0;title\u{fffd}b\u{fffd}[31mc",
            ),
            ("a tab", "a\tb", "a b"),
            ("line breaks", "a\nb\u{2028}c", "a\u{fffd}b\u{fffd}c"),
            ("DEL and C1", "\u{7f}\u{9b}", "\u{fffd}\u{fffd}"),
            (
                "bidirectional marks",
                "\u{202e}\u{2066}\u{200f}",
                "\u{fffd}\u{fffd}\u{fffd}",
            ),
            ("other spaces stay", "\u{a0}\u{202f}", "\u{a0}\u{202f}"),
            ("other scripts stay", "é 漢字 😀", "é 漢字 😀"),
        ] {
            assert_eq!(printable_line(line), expected, "{label}");
        }
    }
}
