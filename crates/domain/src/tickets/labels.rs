use super::ticket::words;
use crate::Refusal;
use std::collections::BTreeSet;

pub const MAX_LABELS: usize = 8;
pub const MAX_LABEL: usize = 24;

words!(LabelColour {
    Red = "red",
    Green = "green",
    Yellow = "yellow",
    Blue = "blue",
    Magenta = "magenta",
    Cyan = "cyan",
});

impl LabelColour {
    /// The colour a label gets on first use, from a random byte the caller drew.
    pub fn pick(random: u8) -> Self {
        Self::ALL[usize::from(random) % Self::ALL.len()]
    }
}

/// Reads one label name: letters and digits, words joined by single hyphens, lower-cased.
pub fn label(raw: &str) -> Result<String, Refusal> {
    let name = raw.trim();
    let is_word = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric());
    // Checked before lower-casing, so a letter such as the Kelvin sign cannot turn into an ASCII one.
    if name.len() > MAX_LABEL || !name.split('-').all(is_word) {
        return Err(Refusal::invalid(format!(
            "a label is 1 to {MAX_LABEL} characters: letters and digits, words joined by single hyphens"
        )));
    }
    Ok(name.to_ascii_lowercase())
}

/// Reads a ticket's whole set of labels, sorted and without repeats.
pub fn labels<S: AsRef<str>>(raw: &[S]) -> Result<Vec<String>, Refusal> {
    let names = raw
        .iter()
        .map(|name| label(name.as_ref()))
        .collect::<Result<BTreeSet<_>, _>>()?;
    if names.len() > MAX_LABELS {
        return Err(Refusal::invalid(format!(
            "a ticket has at most {MAX_LABELS} labels"
        )));
    }
    Ok(names.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_lower_cased() {
        assert_eq!(label(" Needs-Design "), Ok("needs-design".into()));
        assert_eq!(label("v2"), Ok("v2".into()));
        assert_eq!(label(&"a".repeat(24)), Ok("a".repeat(24)));
    }

    #[test]
    fn other_names_are_refused() {
        let long = "a".repeat(25);
        for raw in [
            "", " ", "-", "a-", "-a", "a--b", "a b", "a_b", "é", "\u{212a}", "a\nb", &long,
        ] {
            assert!(label(raw).is_err(), "raw={raw:?}");
        }
    }

    #[test]
    fn a_set_has_no_repeats_and_at_most_eight() {
        assert_eq!(
            labels(&["bug", "Idea", "BUG"]),
            Ok(vec!["bug".into(), "idea".into()])
        );
        let eight: Vec<String> = (0..8).map(|n| format!("l{n}")).collect();
        assert_eq!(labels(&eight).map(|l| l.len()), Ok(8));
        let nine: Vec<String> = (0..9).map(|n| format!("l{n}")).collect();
        assert!(labels(&nine).is_err());
    }

    #[test]
    fn every_random_byte_picks_a_colour() {
        let picked: BTreeSet<&str> = (0..=u8::MAX)
            .map(|b| LabelColour::pick(b).as_str())
            .collect();
        assert_eq!(picked.len(), LabelColour::ALL.len());
    }
}
