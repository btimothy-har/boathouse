//! What an engine wrote down of a conversation, a page at a time.

use super::Crew;
use crate::answer::ApiError;
use hopper_domain::AgentId;
use hopper_engine::wire::Reference;
use hopper_engine::{EngineError, EntryKind, Position};
use hopper_protocol::{Said, TranscriptEntry, TranscriptResponse};
use std::hash::{DefaultHasher, Hash, Hasher};

impl Crew {
    pub fn transcript(
        &self,
        agent: &AgentId,
        from: Option<&str>,
    ) -> Result<TranscriptResponse, ApiError> {
        let empty = TranscriptResponse {
            entries: Vec::new(),
            next: String::new(),
            fresh: true,
        };
        self.store.agent(agent)?;
        let Some(last) = self.store.last_talk(agent)? else {
            return Ok(empty);
        };
        let mut hasher = DefaultHasher::new();
        last.reference.hash(&mut hasher);
        let name = format!("{:x}", hasher.finish());
        let known = from
            .and_then(|from| from.split_once('.'))
            .filter(|(which, _)| *which == name)
            .and_then(|(_, at)| at.parse().ok());
        let ready = self.machine.engine(&last.engine);
        let ready = ready.map_err(ApiError::unavailable)?;
        let from = Position(known.unwrap_or(0));
        let page = match ready.engine.transcript(&Reference(last.reference), from) {
            Ok(page) => page,
            // An engine may write nothing down before the first turn.
            Err(EngineError::NoConversation) => return Ok(empty),
            Err(e) => return Err(ApiError::unavailable(e.to_string())),
        };
        Ok(TranscriptResponse {
            entries: page.entries.into_iter().map(entry).collect(),
            next: format!("{name}.{}", page.next.0),
            fresh: known.is_none(),
        })
    }
}

fn entry(entry: hopper_engine::Entry) -> TranscriptEntry {
    TranscriptEntry {
        at: entry.at,
        said: match entry.kind {
            EntryKind::Told { text } => Said::Told { text },
            EntryKind::Said { text } => Said::Said { text },
            EntryKind::Thought { text } => Said::Thought { text },
            EntryKind::Called {
                call,
                tool,
                arguments,
            } => Said::Called {
                call,
                tool,
                arguments,
            },
            EntryKind::Returned { call, text, failed } => Said::Returned { call, text, failed },
            EntryKind::Shortened { summary } => Said::Shortened { summary },
            EntryKind::Failed { text } => Said::Failed { text },
        },
    }
}
