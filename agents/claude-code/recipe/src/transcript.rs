//! Reads a conversation from the file that Claude Code keeps it in: one JSON object a line, only ever added to.

use boathouse_engine::{EngineError, Entry, EntryKind, Page, Position};
use serde_json::Value;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// As much as one page reads, so that a long conversation does not have to fit into memory twice.
const PAGE_BYTES: u64 = 4 * 1024 * 1024;

pub fn read(path: &Path, from: Position) -> Result<Page, EngineError> {
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound => EngineError::NoConversation,
        _ => EngineError::Failed(format!("the conversation could not be read: {error}")),
    };
    let mut file = File::open(path).map_err(failed)?;
    file.seek(SeekFrom::Start(from.0)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(PAGE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 == PAGE_BYTES && !bytes.contains(&b'\n') {
        // One line that is longer than a page.
        let mut byte = [0];
        while byte != *b"\n" && file.read(&mut byte).map_err(failed)? == 1 {
            bytes.push(byte[0]);
        }
    }
    // A line without an end is still being written.
    let whole = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |end| end + 1);
    let mut entries = Vec::new();
    for line in bytes[..whole].split(|byte| *byte == b'\n') {
        // A line that cannot be read is one that Claude Code could not either. The rest still counts.
        if let Ok(line) = serde_json::from_slice::<Value>(line) {
            add(&line, &mut entries);
        }
    }
    Ok(Page {
        entries,
        next: Position(from.0 + whole as u64),
    })
}

/// A field that is text, or nothing.
fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or_default()
}

/// The words of a message, whose content is a text or a list of blocks.
fn words(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => {
            let texts = blocks.iter().filter_map(|block| match block {
                Value::String(text) => Some(text.as_str()),
                _ => (block["type"] == "text").then(|| text(block, "text")),
            });
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

/// Claude Code says before and after a post how it came. Only the post is worth reading.
fn unframed(words: &str) -> &str {
    let Some(rest) = words.strip_prefix("The boathouse plugin sent a message") else {
        return words;
    };
    let post = rest.split_once('\n').map_or(rest, |(_, post)| post);
    post.rsplit_once("\n\nThis is how Claude Code surfaces")
        .map_or(post, |(post, _)| post)
}

/// Leaves out what Claude Code answered to a command of the person's, which the agent did not do.
fn tell(words: &str, push: &mut impl FnMut(EntryKind)) {
    if !words.trim().is_empty() && !words.starts_with("<local-command-") {
        push(EntryKind::Told {
            text: unframed(words).to_owned(),
        });
    }
}

fn add(line: &Value, entries: &mut Vec<Entry>) {
    // What a subagent said is no part of the agent's own conversation.
    if line["isSidechain"] == true {
        return;
    }
    let at = milliseconds(text(line, "timestamp"));
    let mut push = |kind| entries.push(Entry { at, kind });
    let content = &line["message"]["content"];
    match text(line, "type") {
        "user" if line["isCompactSummary"] == true => push(EntryKind::Shortened {
            summary: words(content),
        }),
        // Claude Code's own remarks, which nobody told the agent.
        "user" if line["isMeta"] == true => {}
        "user" => {
            for block in content.as_array().into_iter().flatten() {
                if block["type"] == "tool_result" {
                    push(EntryKind::Returned {
                        call: text(block, "tool_use_id").to_owned(),
                        text: words(&block["content"]),
                        failed: block["is_error"] == true,
                    });
                }
            }
            tell(&words(content), &mut push);
        }
        // A post that joined a turn, what the server says of where the agent stands, and a post that waited for
        // somebody to type.
        "attachment" => {
            let attachment = &line["attachment"];
            match text(attachment, "type") {
                "queued_command" => tell(&words(&attachment["prompt"]), &mut push),
                "plugin_note" | "hook_additional_context" => {
                    tell(&words(&attachment["content"]), &mut push);
                }
                _ => {}
            }
        }
        "assistant" if line["isApiErrorMessage"] == true => push(EntryKind::Failed {
            text: words(content),
        }),
        "assistant" => {
            for block in content.as_array().into_iter().flatten() {
                match text(block, "type") {
                    "text" if !text(block, "text").trim().is_empty() => push(EntryKind::Said {
                        text: text(block, "text").to_owned(),
                    }),
                    "thinking" if !text(block, "thinking").trim().is_empty() => {
                        push(EntryKind::Thought {
                            text: text(block, "thinking").to_owned(),
                        });
                    }
                    "tool_use" => push(EntryKind::Called {
                        call: text(block, "id").to_owned(),
                        tool: text(block, "name").to_owned(),
                        arguments: block["input"].clone(),
                    }),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

/// Reads a time in the one form that JavaScript writes: `2026-12-25T01:02:03.456Z`.
fn milliseconds(time: &str) -> Option<i64> {
    let shape = "0000-00-00T00:00:00.000Z";
    let fits = time.len() == shape.len()
        && time.bytes().zip(shape.bytes()).all(|(byte, like)| {
            if like == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == like
            }
        });
    if !fits {
        return None;
    }
    let number = |from: usize, to: usize| time[from..to].parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    // Days since 1970, counting years from March so that a leap day comes last.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days =
        year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day - 719_469;
    let seconds = ((days * 24 + number(11, 13)?) * 60 + number(14, 16)?) * 60 + number(17, 19)?;
    Some(seconds * 1000 + number(20, 23)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn times_are_read() {
        assert_eq!(milliseconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(
            milliseconds("2000-02-29T12:00:00.001Z"),
            Some(951_825_600_001)
        );
        assert_eq!(
            milliseconds("2026-12-25T01:02:03.456Z"),
            Some(1_798_160_523_456)
        );
        for bad in [
            "",
            "2026-12-25",
            "2026-12-25T01:02:03.456+",
            "é026-12-25T01:02:03.456Z",
        ] {
            assert_eq!(milliseconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_failed_turn_keeps_its_reason() {
        let mut entries = Vec::new();
        let content = json!([{"type": "text", "text": "No credit"}]);
        add(
            &json!({"type": "assistant", "isApiErrorMessage": true, "message": {"content": content}}),
            &mut entries,
        );
        assert_eq!(
            entries[0].kind,
            EntryKind::Failed {
                text: "No credit".into()
            }
        );
    }

    #[test]
    fn a_line_that_is_still_being_written_waits_for_the_next_page() {
        let path =
            std::env::temp_dir().join(format!("boathouse-half-{}.jsonl", std::process::id()));
        let line = |text: &str| {
            json!({"type": "user", "message": {"role": "user", "content": text}}).to_string()
        };
        std::fs::write(&path, format!("{}\nnot json\n{}", line("one"), line("two"))).unwrap();
        let first = read(&path, Position::default()).unwrap();
        std::fs::write(
            &path,
            format!("{}\nnot json\n{}\n", line("one"), line("two")),
        )
        .unwrap();
        let second = read(&path, first.next).unwrap();
        std::fs::remove_file(&path).unwrap();
        let told = |page: &Page| {
            page.entries
                .iter()
                .map(|e| e.kind.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(told(&first), [EntryKind::Told { text: "one".into() }]);
        assert_eq!(told(&second), [EntryKind::Told { text: "two".into() }]);
    }
}
