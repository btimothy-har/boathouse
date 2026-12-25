//! Which agents a post is handed to, and when the end of a turn answers it. A post that is for an agent waits until the
//! agent's own side says it was taken. Nothing else proves that it landed.

use crate::tickets::UpdateKind;
use crate::{Actor, AgentId};

/// How many characters of a turn's last words join the conversation. The session has them all.
pub const MAX_LAST_WORDS: usize = 32_000;

/// An entry in a conversation, with the facts that decide who hears of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said<'a> {
    pub author: &'a Actor,
    pub origin: Origin,
    /// Who held the ticket before this entry, when an agent did.
    pub holder: Option<&'a AgentId>,
    /// Whose direct line it is, or whose boat the ticket is being assigned to.
    pub addressed: Option<&'a AgentId>,
    pub mentioned: &'a [AgentId],
    /// Those whose asks it answers.
    pub asked_by: &'a [AgentId],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Somebody chose to say it.
    Written,
    /// An agent asks the person something with it.
    Asked,
    /// The last words of a turn, added by Boathouse.
    Captured,
    /// Boathouse tells an agent something that it waits for.
    Told,
}

/// The agents an entry is for, each once.
///
/// Last words are for nobody: two agents would answer each other for ever. [`dockmaster_hears_answer`] is the
/// exception. What Boathouse itself records wakes nobody either, unless it was written to tell them, and nobody hears of
/// what they wrote themselves.
pub fn recipients(said: Said<'_>) -> Vec<AgentId> {
    let records = *said.author == Actor::Program && said.origin != Origin::Told;
    if said.origin == Origin::Captured || records {
        return Vec::new();
    }
    let mut found: Vec<AgentId> = Vec::new();
    let all = said.addressed.into_iter().chain(said.holder);
    for agent in all.chain(said.mentioned).chain(said.asked_by) {
        let is_author = matches!(said.author, Actor::Agent(author) if author == agent);
        if !is_author && !found.contains(agent) {
            found.push(agent.clone());
        }
    }
    found
}

/// Whether a dockmaster has to hear that one of its skippers did this. Each of these leaves something to decide, and a
/// dockmaster at rest would otherwise never know.
pub fn dockmaster_hears(change: UpdateKind) -> bool {
    match change {
        UpdateKind::Filed | UpdateKind::Block | UpdateKind::Done | UpdateKind::Release => true,
        UpdateKind::Promote
        | UpdateKind::Rerank
        | UpdateKind::Claim
        | UpdateKind::Takeover
        | UpdateKind::ReleaseSessionEnd
        | UpdateKind::Return
        | UpdateKind::Close => false,
    }
}

/// What a skipper did since it took a post of its dockmaster, when its turn answers that post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SinceAsked {
    /// It moved a ticket. The dockmaster hears of that already, or of how the work ends.
    pub moved: bool,
    /// It wrote something that is for the dockmaster.
    pub told: bool,
}

/// Whether a dockmaster has to hear the answer of its skipper, which is otherwise for nobody. Nothing goes the other way
/// by itself, so the two never go on for ever.
pub fn dockmaster_hears_answer(since: SinceAsked) -> bool {
    !since.moved && !since.told
}

/// Whether an entry answers the asks that are open in its conversation: whatever the person says there next does. They
/// have just read them, and an answer has no other mark.
pub fn answers_asks(author: &Actor, text: &str) -> bool {
    *author == Actor::Human && !text.trim().is_empty()
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Finished,
    /// Somebody stopped it.
    Stopped,
    Failed,
}

/// How a turn answers the post that started it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<'a> {
    /// The agent posted there itself, and this is its newest post.
    Posted(i64),
    /// Its last words go there. `cut` when they were too long to go there whole.
    Say { words: &'a str, cut: bool },
    /// It said nothing, or was cut off. What it had said by then is no answer.
    None,
}

/// `own` is the newest post the agent wrote in that conversation since it took the post.
pub fn answer(ending: Ending, last_words: Option<&str>, own: Option<i64>) -> Answer<'_> {
    if let Some(own) = own {
        return Answer::Posted(own);
    }
    match last_words.map(str::trim) {
        Some(words) if ending == Ending::Finished && !words.is_empty() => {
            let end = words.char_indices().nth(MAX_LAST_WORDS).map(|(at, _)| at);
            Answer::Say {
                words: &words[..end.unwrap_or(words.len())],
                cut: end.is_some(),
            }
        }
        _ => Answer::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said<'a>(author: &'a Actor, mentioned: &'a [AgentId]) -> Said<'a> {
        Said {
            author,
            origin: Origin::Written,
            holder: None,
            addressed: None,
            mentioned,
            asked_by: &[],
        }
    }

    #[test]
    fn a_post_is_for_the_holder_and_whoever_is_named() {
        let [one, two, three] = [1, 2, 3].map(AgentId::mint);
        let mentioned = [two.clone(), one.clone(), two.clone()];
        let post = Said {
            holder: Some(&one),
            addressed: Some(&three),
            ..said(&Actor::Human, &mentioned)
        };
        assert_eq!(recipients(post), [three, one, two]);
        assert!(recipients(said(&Actor::Human, &[])).is_empty());
    }

    #[test]
    fn an_answer_is_for_whoever_asked() {
        let [holder, asker] = [1, 2].map(AgentId::mint);
        let answer = Said {
            holder: Some(&holder),
            asked_by: &[asker.clone(), holder.clone(), asker.clone()],
            ..said(&Actor::Human, &[])
        };
        assert_eq!(recipients(answer), [holder.clone(), asker]);
        assert!(answers_asks(&Actor::Human, "yes"));
        // Moving a ticket without a word, or another agent's opinion, is no answer.
        assert!(!answers_asks(&Actor::Human, " "));
        assert!(!answers_asks(&Actor::Agent(holder), "yes"));
        assert!(!answers_asks(&Actor::Program, "yes"));
    }

    #[test]
    fn nobody_hears_their_own_words() {
        let [one, two] = [1, 2].map(AgentId::mint);
        let author = Actor::Agent(one.clone());
        let mentioned = [one.clone(), two.clone()];
        let post = Said {
            holder: Some(&one),
            addressed: Some(&one),
            ..said(&author, &mentioned)
        };
        assert_eq!(recipients(post), [two]);
    }

    #[test]
    fn last_words_and_records_wake_nobody() {
        let [one, two] = [1, 2].map(AgentId::mint);
        let (author, mentioned) = (Actor::Agent(one), [two.clone()]);
        let captured = Said {
            origin: Origin::Captured,
            holder: Some(&two),
            ..said(&author, &mentioned)
        };
        assert!(recipients(captured).is_empty());
        let recorded = Said {
            holder: Some(&two),
            ..said(&Actor::Program, &[])
        };
        assert!(recipients(recorded).is_empty());
    }

    #[test]
    fn an_answer_reaches_a_dockmaster_once() {
        for (moved, told) in [(false, false), (true, false), (false, true), (true, true)] {
            let hears = dockmaster_hears_answer(SinceAsked { moved, told });
            assert_eq!(hears, !moved && !told);
        }
    }

    #[test]
    fn only_a_finished_turn_answers_with_its_last_words() {
        let say = |words, cut| Answer::Say { words, cut };
        assert_eq!(
            answer(Ending::Finished, Some(" yes\n"), None),
            say("yes", false)
        );
        let long = "é".repeat(MAX_LAST_WORDS + 1);
        let kept = "é".repeat(MAX_LAST_WORDS);
        assert_eq!(
            answer(Ending::Finished, Some(&long), None),
            say(&kept, true)
        );
        assert_eq!(
            answer(Ending::Finished, Some(&kept), None),
            say(&kept, false)
        );
        for ending in [Ending::Stopped, Ending::Failed] {
            assert_eq!(answer(ending, Some("I was abou"), None), Answer::None);
            assert_eq!(answer(ending, Some("x"), Some(7)), Answer::Posted(7));
        }
        assert_eq!(answer(Ending::Finished, Some(" "), None), Answer::None);
        assert_eq!(answer(Ending::Finished, None, None), Answer::None);
        assert_eq!(
            answer(Ending::Finished, Some("Posted it."), Some(7)),
            Answer::Posted(7)
        );
    }
}
