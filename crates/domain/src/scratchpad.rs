//! The dockmaster's private memory. An entry's words never change and nothing is deleted: a finished entry is struck
//! through with a reason. Entries belong to a place, so the next dock opened there reads what the last one wrote.
//!
//! Search is a reading of stored entries and lives with the store.

use crate::{Caller, DockId, Refusal, text as length};

pub const MAX_ENTRY: usize = 1000;
pub const MAX_EVIDENCE: usize = 3000;
pub const MAX_REASON: usize = 200;
pub const MAX_QUERY: usize = 200;
/// How many entries may stand unstruck in one place.
pub const MAX_STANDING: usize = 50;
/// How many entries one search answers with, unless it asks for fewer or more.
pub const DEFAULT_LIMIT: usize = 10;
pub const MAX_LIMIT: usize = 50;
/// How many entries one call may read by number.
pub const MAX_READ: usize = 10;

/// An entry's own words, checked and ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub text: String,
    /// The person's words that back the entry, quoted.
    pub evidence: Option<String>,
    /// A rule the dockmaster is shown at every turn until it is struck.
    pub standing_rule: bool,
}

impl NewEntry {
    pub fn new(text: &str, evidence: Option<&str>, standing_rule: bool) -> Result<Self, Refusal> {
        let text = length::filled(text, MAX_ENTRY, || {
            format!("an entry needs a text of 1 to {MAX_ENTRY} characters")
        })?;
        // Blank evidence is refused, not dropped: the writer meant to quote something.
        let evidence = evidence
            .map(|raw| {
                length::filled(raw, MAX_EVIDENCE, || {
                    format!("evidence is 1 to {MAX_EVIDENCE} characters")
                })
            })
            .transpose()?;
        Ok(Self {
            text,
            evidence,
            standing_rule,
        })
    }
}

/// Only the dock's own dockmaster writes to the scratchpad and searches it.
pub fn may_use(caller: &Caller, dock: &DockId) -> Result<(), Refusal> {
    match caller {
        Caller::Dockmaster { dock: own, .. } if own == dock => Ok(()),
        _ => Err(Refusal::forbidden(
            "only this dock's dockmaster may use its scratchpad",
        )),
    }
}

/// The person may read all of it, from the dockmaster's page.
pub fn may_read_all(caller: &Caller, dock: &DockId) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        _ => may_use(caller, dock),
    }
}

/// Refuses another entry when `standing` already fill the place.
pub fn check_room(standing: usize) -> Result<(), Refusal> {
    if standing >= MAX_STANDING {
        return Err(Refusal::conflict(format!(
            "{MAX_STANDING} entries stand: strike the ones that are done first"
        )));
    }
    Ok(())
}

/// Why an entry is struck, on one line.
pub fn strike_reason(raw: &str) -> Result<String, Refusal> {
    let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    length::one_line(&line, MAX_REASON, || {
        format!("a strike needs a reason of 1 to {MAX_REASON} characters")
    })
}

pub fn check_not_struck(number: i64, struck: bool) -> Result<(), Refusal> {
    if struck {
        return Err(Refusal::conflict(format!("S{number} is struck already")));
    }
    Ok(())
}

/// Checks a search. Blank text means every entry.
pub fn check_search(text: Option<&str>, limit: Option<usize>) -> Result<usize, Refusal> {
    if text.is_some_and(|t| t.chars().count() > MAX_QUERY) {
        return Err(Refusal::invalid(format!(
            "a search text is at most {MAX_QUERY} characters"
        )));
    }
    match limit.unwrap_or(DEFAULT_LIMIT) {
        limit @ 1..=MAX_LIMIT => Ok(limit),
        _ => Err(Refusal::invalid(format!("a limit is 1 to {MAX_LIMIT}"))),
    }
}

/// The entries to read, in the order asked for and without repeats.
pub fn entries_to_read(numbers: &[i64]) -> Result<Vec<i64>, Refusal> {
    if numbers.is_empty() || numbers.len() > MAX_READ {
        return Err(Refusal::invalid(format!(
            "read 1 to {MAX_READ} entries at a time"
        )));
    }
    let mut wanted = Vec::with_capacity(numbers.len());
    for &number in numbers {
        if number < 1 {
            return Err(Refusal::invalid("an entry number starts at 1"));
        }
        if !wanted.contains(&number) {
            wanted.push(number);
        }
    }
    Ok(wanted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, BoatId, PlaceKey, RefusalKind};

    #[test]
    fn entries_are_trimmed_and_counted_in_code_points() {
        let entry = NewEntry::new("  promised a demo ", Some(" \"Friday\" "), true).expect("valid");
        assert_eq!(entry.text, "promised a demo");
        assert_eq!(entry.evidence.as_deref(), Some("\"Friday\""));

        assert!(NewEntry::new(&"é".repeat(1000), Some(&"é".repeat(3000)), false).is_ok());
        assert!(NewEntry::new(&"a".repeat(1001), None, false).is_err());
        assert!(NewEntry::new(" ", None, false).is_err());
        assert!(NewEntry::new("ok", Some(" "), false).is_err());
        assert!(NewEntry::new("ok", Some(&"a".repeat(3001)), false).is_err());
    }

    #[test]
    fn the_fiftieth_entry_fits_and_the_next_does_not() {
        assert_eq!(check_room(49), Ok(()));
        assert_eq!(
            check_room(50).map_err(|r| r.kind),
            Err(RefusalKind::Conflict)
        );
    }

    #[test]
    fn a_reason_becomes_one_line() {
        assert_eq!(
            strike_reason("  merged\n in  #12 "),
            Ok("merged in #12".into())
        );
        assert!(strike_reason(" \n ").is_err());
        assert!(strike_reason(&"a".repeat(200)).is_ok());
        assert!(strike_reason(&"a".repeat(201)).is_err());
        assert!(strike_reason("a\u{7}b").is_err());
    }

    #[test]
    fn reads_and_searches_are_bounded() {
        assert_eq!(check_search(None, None), Ok(10));
        assert_eq!(check_search(Some(&"é".repeat(200)), Some(50)), Ok(50));
        assert!(check_search(Some(&"a".repeat(201)), None).is_err());
        assert!(check_search(None, Some(0)).is_err());
        assert!(check_search(None, Some(51)).is_err());

        assert_eq!(entries_to_read(&[7, 3, 7]), Ok(vec![7, 3]));
        assert!(entries_to_read(&[]).is_err());
        assert!(entries_to_read(&[0]).is_err());
        assert!(entries_to_read(&(1..=11).collect::<Vec<_>>()).is_err());
    }

    #[test]
    fn only_the_docks_own_dockmaster_writes_and_the_person_may_read() {
        let (own, other) = (DockId::mint(1), DockId::mint(2));
        let dockmaster = |dock: &DockId| Caller::Dockmaster {
            agent: AgentId::mint(1),
            dock: dock.clone(),
        };
        let skipper = Caller::Skipper {
            agent: AgentId::mint(2),
            boat: BoatId::mint(1),
            dock: own.clone(),
            place: PlaceKey::parse("/work/repo").expect("place"),
        };
        assert!(may_use(&dockmaster(&own), &own).is_ok());
        for caller in [&Caller::Human, &dockmaster(&other), &skipper] {
            assert!(may_use(caller, &own).is_err(), "{caller:?}");
        }
        assert!(may_read_all(&Caller::Human, &own).is_ok());
        assert!(may_read_all(&dockmaster(&own), &own).is_ok());
        assert!(may_read_all(&dockmaster(&other), &own).is_err());
        assert!(may_read_all(&skipper, &own).is_err());
    }
}
