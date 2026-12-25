//! What an agent is told of where it stands, once its conversation was shortened or goes on in a new session. The
//! server fills it from its own records, and no model has a part in it.

use crate::printable_line;

/// How many characters all of it may have.
pub const LONGEST: usize = 6000;
/// One record gives no more than this of itself. A tool shows the rest.
const LONGEST_LINE: usize = 300;
/// Kept for the line that says what was left out.
const FOR_THE_REST: usize = 40;

/// Records of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub heading: &'static str,
    /// The tool that shows all of them, whole.
    pub tool: &'static str,
    /// The most important one first.
    pub lines: Vec<String>,
    /// How many more there are that were not even loaded.
    pub more: usize,
}

/// The sections as a text, without those that have nothing to say. Each may fill its share of the space, and what it
/// leaves is for those after it. Nothing, when no section has a line.
pub fn recap(before: &str, sections: &[Section], after: &str) -> Option<String> {
    let mut left: Vec<&Section> = sections.iter().filter(|s| !s.lines.is_empty()).collect();
    if left.is_empty() {
        return None;
    }
    left.reverse();
    let mut said = before.to_owned();
    let mut space = LONGEST.saturating_sub(before.chars().count() + after.chars().count() + 2);
    while let Some(section) = left.pop() {
        let part = fill(section, space / (left.len() + 1));
        space -= part.chars().count();
        said.push_str(&part);
    }
    said.push_str("\n\n");
    said.push_str(after);
    Some(said)
}

fn fill(section: &Section, space: usize) -> String {
    let mut said = format!("\n\n{} ({}):", section.heading, section.tool);
    let mut used = said.chars().count() + FOR_THE_REST;
    let mut shown = 0;
    for line in &section.lines {
        let line = format!("\n- {}", short(line));
        used += line.chars().count();
        if used > space {
            break;
        }
        said.push_str(&line);
        shown += 1;
    }
    let more = section.lines.len() - shown + section.more;
    if more > 0 {
        said.push_str(&format!("\n- {more} more, not shown here"));
    }
    said
}

/// A record on one line, and cut when it is long.
fn short(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = printable_line(&words.join(" "));
    match line.char_indices().nth(LONGEST_LINE) {
        None => line,
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(heading: &'static str, lines: usize, long: usize, more: usize) -> Section {
        let lines = (0..lines).map(|n| format!("{n} {}", "é".repeat(long)));
        Section {
            heading,
            tool: "look",
            lines: lines.collect(),
            more,
        }
    }

    #[test]
    fn says_what_there_is_and_leaves_out_what_is_empty() {
        let one = Section {
            heading: "Tickets",
            tool: "list_tickets",
            lines: vec!["#1 Two\nlines\u{1b}".into()],
            more: 2,
        };
        let said = recap("Now.", &[section("Notes", 0, 0, 0), one], "Go on.");
        let expected = "Now.\n\nTickets (list_tickets):\n- #1 Two lines\u{fffd}\n- 2 more, not shown here\n\nGo on.";
        assert_eq!(said.as_deref(), Some(expected));
        assert_eq!(recap("Now.", &[section("Notes", 0, 0, 0)], "Go on."), None);
    }

    #[test]
    fn stays_short_and_no_section_crowds_out_another() {
        let sections = [
            section("Rules", 500, 900, 0),
            section("Boats", 3, 20, 0),
            section("Notes", 500, 900, 7),
        ];
        let said = recap("Now.", &sections, "Go on.").expect("a text");
        assert!(said.chars().count() <= LONGEST);
        for (heading, lines) in [("Rules", 5), ("Boats", 3), ("Notes", 8)] {
            let part = said.split(heading).nth(1).expect(heading);
            let part = part.split("\n\n").next().expect("a part");
            let shown = part.lines().filter(|l| l.contains('é')).count();
            assert!(shown >= lines, "{heading}: {shown}");
            assert_eq!(part.contains("more, not shown"), heading != "Boats");
        }
        // What was left out is counted, with what was never loaded.
        let shown = said.split("Notes").nth(1).expect("notes");
        let shown = shown.lines().filter(|l| l.contains('é')).count();
        assert!(said.contains(&format!("- {} more, not shown here", 507 - shown)));
        assert!(said.contains(&format!("{}…", "é".repeat(LONGEST_LINE - 2))));
    }
}
