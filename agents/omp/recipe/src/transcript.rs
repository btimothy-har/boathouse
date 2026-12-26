//! Reads a conversation from the file that omp keeps it in: one JSON object a line, only ever added to.

use hopper_engine::lines::{self, milliseconds, text};
use hopper_engine::{EngineError, Entry, EntryKind, Page, Position};
use serde_json::Value;
use std::path::Path;

pub fn read(path: &Path, from: Position) -> Result<Page, EngineError> {
    lines::read(path, from, add)
}

/// The words of a message, whose content is a text or a list of parts.
fn words(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => {
            let texts: Vec<&str> = parts
                .iter()
                .filter(|part| part["type"] == "text")
                .map(|part| text(part, "text"))
                .collect();
            texts.join("\n")
        }
        _ => String::new(),
    }
}

fn add(line: &Value, entries: &mut Vec<Entry>) {
    let at = milliseconds(text(line, "timestamp"));
    let mut push = |kind| entries.push(Entry { at, kind });
    match text(line, "type") {
        "message" => {}
        "custom_message" if line["display"] == true => {
            return push(EntryKind::Told {
                text: words(&line["content"]),
            });
        }
        "compaction" => {
            return push(EntryKind::Shortened {
                summary: text(line, "summary").to_owned(),
            });
        }
        _ => return,
    }
    let message = &line["message"];
    match text(message, "role") {
        "user" => push(EntryKind::Told {
            text: words(&message["content"]),
        }),
        "toolResult" => push(EntryKind::Returned {
            call: text(message, "toolCallId").to_owned(),
            text: words(&message["content"]),
            failed: message["isError"] == true,
        }),
        "assistant" => {
            for part in message["content"].as_array().into_iter().flatten() {
                match text(part, "type") {
                    "text" if !text(part, "text").trim().is_empty() => push(EntryKind::Said {
                        text: text(part, "text").to_owned(),
                    }),
                    "thinking" if !text(part, "thinking").trim().is_empty() => {
                        push(EntryKind::Thought {
                            text: text(part, "thinking").to_owned(),
                        });
                    }
                    "toolCall" => push(EntryKind::Called {
                        call: text(part, "id").to_owned(),
                        tool: text(part, "name").to_owned(),
                        arguments: part["arguments"].clone(),
                    }),
                    _ => {}
                }
            }
            if message["stopReason"] == "error" {
                push(EntryKind::Failed {
                    text: text(message, "errorMessage").to_owned(),
                });
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_failed_turn_keeps_its_reason() {
        let mut entries = Vec::new();
        let message = json!({
            "role": "assistant", "content": [], "stopReason": "error", "errorMessage": "No credit",
        });
        add(
            &json!({"type": "message", "message": message}),
            &mut entries,
        );
        assert_eq!(
            entries[0].kind,
            EntryKind::Failed {
                text: "No credit".into()
            }
        );
    }
}
