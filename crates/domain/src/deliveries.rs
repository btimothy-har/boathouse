//! Which agents a post is handed to, and when the end of a turn answers it. A post that is for an agent waits until the
//! agent's own side says it was taken. Nothing else proves that it landed.

use crate::fleet::Trouble;
use crate::plans::Judge;
use crate::tickets::UpdateKind;
use crate::{Actor, AgentId};

/// How many characters of a turn's last words, or of what was typed, join the conversation. The session has them all.
pub const MAX_LAST_WORDS: usize = 32_000;

/// An entry in a conversation, with the facts that decide who hears of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said<'a> {
    pub author: &'a Actor,
    pub origin: Origin,
    /// What it did to its ticket, if anything.
    pub change: Option<UpdateKind>,
    /// The foreman of the worksite, when it is an entry in a ticket or a channel.
    pub over: Option<&'a AgentId>,
    pub in_channel: bool,
    /// Who held the ticket before this entry, when an agent did, or who finished it.
    pub holder: Option<&'a AgentId>,
    /// Whose direct line it is, or whose job the ticket is being assigned to.
    pub addressed: Option<&'a AgentId>,
    pub mentioned: &'a [AgentId],
    /// Those whose asks it answers.
    pub asked_by: &'a [AgentId],
    /// Who has read it already, because the person typed it at that agent's terminal.
    pub typed_to: Option<&'a AgentId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Somebody chose to say it.
    Written,
    /// An agent asks the person something with it.
    Asked,
    /// The last words of a turn, added by Hopper.
    Captured,
    /// Hopper tells an agent something that it waits for.
    Told(News),
}

/// What an update to a foreman is about, from what was recorded and never from what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum News {
    /// The person wrote it. It comes before everything else.
    Person,
    Ticket(UpdateKind),
    /// A plan is held.
    Plan,
    /// An operator does not go on.
    Job(Trouble),
    Question,
    /// A foreman's own checkout stays behind.
    Folder,
    /// Something that a foreman heard of before still waits for it.
    Reminder,
    Message,
}

impl News {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Ticket(change) => change.as_str(),
            Self::Plan => "plan",
            Self::Job(trouble) => trouble.as_str(),
            Self::Question => "question",
            Self::Folder => "folder",
            Self::Reminder => "reminder",
            Self::Message => "message",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "person" => Some(Self::Person),
            "plan" => Some(Self::Plan),
            "question" => Some(Self::Question),
            "folder" => Some(Self::Folder),
            "reminder" => Some(Self::Reminder),
            "message" => Some(Self::Message),
            other => UpdateKind::parse(other)
                .map(Self::Ticket)
                .or_else(|| Trouble::parse(other).map(Self::Job)),
        }
    }
}

/// How a post reaches an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// It is handed to the agent as it is, also in the middle of a turn.
    Whole,
    /// The agent is told how many of these wait, and reads them when that suits it.
    Counted(News),
}

/// The agents an entry is for, each once.
///
/// A foreman hears of everything in the tickets of its worksite, and of what the person writes in its channels. For
/// everybody else last words are for nobody, since two agents would answer each other for ever. What Hopper itself
/// records wakes nobody else either, unless it was written to tell them, and nobody hears of what they wrote themselves
/// or were told at their terminal.
pub fn recipients(said: Said<'_>) -> Vec<AgentId> {
    let records = *said.author == Actor::Program && !matches!(said.origin, Origin::Told(_));
    let mut found: Vec<AgentId> = Vec::new();
    let mut add = |agent: &AgentId| {
        let is_author = matches!(said.author, Actor::Agent(author) if author == agent);
        let knows = is_author || said.typed_to == Some(agent);
        if !knows && !found.contains(agent) {
            found.push(agent.clone());
        }
    };
    if said.origin != Origin::Captured && !records {
        let all = said.addressed.into_iter().chain(said.holder);
        all.chain(said.mentioned)
            .chain(said.asked_by)
            .for_each(&mut add);
    }
    let hears = !said.in_channel || *said.author == Actor::Human;
    said.over.filter(|_| hears).into_iter().for_each(add);
    found
}

/// How an entry reaches one of its recipients. The person is talking to a foreman, and agents that post would each cut
/// in. So it hears only what the person says to it at once, and a channel is for what can wait. An operator has one
/// piece of work, and a post is about that.
pub fn way(said: Said<'_>, to: &AgentId, is_foreman: bool) -> Way {
    let named = said.addressed.into_iter().chain(said.mentioned);
    let to_it = named.chain(said.asked_by).any(|agent| agent == to);
    let by_person = *said.author == Actor::Human;
    if !is_foreman || (by_person && to_it && !said.in_channel) {
        return Way::Whole;
    }
    Way::Counted(match (said.change, said.origin) {
        (Some(change), _) => News::Ticket(change),
        (None, Origin::Told(news)) => news,
        (None, Origin::Asked) => News::Question,
        (None, Origin::Written) if by_person => News::Person,
        (None, Origin::Written | Origin::Captured) => News::Message,
    })
}

/// How long a foreman is left alone after it was told how many updates wait.
pub const COUNT_EVERY_MS: i64 = 10_000;

/// How many updates an agent reads at a time.
pub const READ_AT_ONCE: usize = 5;

/// The last time that a session was told how many updates wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    pub at: i64,
    /// The newest update it counted.
    pub through: i64,
    pub landed: Landed,
}

/// Where that line is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landed {
    /// It entered a turn.
    Taken,
    /// The session has it, and waits for a turn that it can join.
    Held,
    /// Nobody has it: the answer that carried it was lost.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountDue {
    Now,
    /// The last line again, under its own mark.
    Again,
    /// Look again at this time.
    At(i64),
    /// Not before something new comes.
    No,
}

/// Whether to tell a session how many updates wait. `newest` is the newest one that was not read. Each line needs
/// something new: an agent that leaves its updates for later has heard of them.
pub fn count_due(newest: Option<i64>, last: Option<Counted>, now: i64) -> CountDue {
    let (Some(newest), Some(last)) = (newest, last) else {
        return if newest.is_some() {
            CountDue::Now
        } else {
            CountDue::No
        };
    };
    match last.landed {
        Landed::Lost => CountDue::Again,
        Landed::Held => CountDue::At(now + COUNT_EVERY_MS),
        Landed::Taken if newest <= last.through => CountDue::No,
        Landed::Taken if now - last.at >= COUNT_EVERY_MS => CountDue::Now,
        Landed::Taken => CountDue::At(last.at + COUNT_EVERY_MS),
    }
}

/// How many updates wait, by what they are about: "2 from the person, 6 updates: 2 tickets filed, 1 finished, 3 new
/// messages".
pub fn count_line(waiting: &[News]) -> String {
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let mut kinds = waiting.to_vec();
    kinds.sort_unstable();
    let mut ticket_named = false;
    let parts: Vec<String> = kinds
        .chunk_by(|a, b| a == b)
        .map(|same| {
            let n = same.len();
            match same[0] {
                News::Person => format!("{n} from the person"),
                News::Ticket(change) => {
                    let noun = match std::mem::replace(&mut ticket_named, true) {
                        false => format!(" ticket{}", s(n)),
                        true => String::new(),
                    };
                    format!("{n}{noun} {}", done_to_it(change))
                }
                News::Plan => format!("{n} plan{} held", s(n)),
                News::Job(trouble) => match (trouble, n) {
                    // The job itself is still open.
                    (Trouble::Ended, _) => format!("{n} Operator{} stopped", s(n)),
                    (Trouble::Failed, _) => format!("{n} Job{} failed", s(n)),
                    (Trouble::Waits, 1) => "1 Job waits at a dialog".to_owned(),
                    (Trouble::Waits, _) => format!("{n} Jobs wait at a dialog"),
                    (Trouble::Idle, _) => format!("{n} Job{} idle with work", s(n)),
                },
                News::Question => format!("{n} question{}", s(n)),
                News::Folder => "your folder is behind".to_owned(),
                News::Reminder => format!("{n} reminder{} of what waits for you", s(n)),
                News::Message => format!("{n} new message{}", s(n)),
            }
        })
        .collect();
    // The person's posts are no updates, and stand first by their order.
    let theirs = kinds.iter().filter(|kind| **kind == News::Person).count();
    let (first, updates) = parts.split_at(usize::from(theirs > 0));
    let n = kinds.len() - theirs;
    let updates = (n > 0).then(|| format!("{n} update{}: {}", s(n), updates.join(", ")));
    let said = first.iter().cloned().chain(updates);
    said.collect::<Vec<_>>().join(", ")
}

fn done_to_it(change: UpdateKind) -> &'static str {
    match change {
        UpdateKind::Filed => "filed",
        UpdateKind::Promote => "put into the queue",
        UpdateKind::Rerank => "moved in the queue",
        UpdateKind::Claim => "claimed",
        UpdateKind::Takeover => "claimed from the holder",
        UpdateKind::Block => "blocked",
        UpdateKind::Done => "finished",
        UpdateKind::Release => "released",
        UpdateKind::ReleaseSessionEnd => "released by a Job's end",
        UpdateKind::Return => "returned to the queue",
        UpdateKind::Close => "closed",
    }
}

/// Who an agent asks. What only the person can decide, an operator's foreman brings to them.
pub fn judge_of(is_foreman: bool) -> Judge {
    if is_foreman {
        Judge::Person
    } else {
        Judge::Foreman
    }
}

/// Whether an entry `by` one of them answers the questions for `asked` that are open in its conversation. Whatever they
/// say there next does: they have just read them, and an answer has no other mark. The person can answer every
/// question. Asking something is no answer.
pub fn answers(by: Judge, asked: Judge, origin: Origin, text: &str) -> bool {
    let may = by == Judge::Person || by == asked;
    may && origin == Origin::Written && !text.trim().is_empty()
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Finished,
    /// Somebody stopped it.
    Stopped,
    Failed,
}

/// The part of an agent's or a person's words that joins the conversation, and whether that cut them.
pub fn fitting(words: &str) -> (&str, bool) {
    let end = words.char_indices().nth(MAX_LAST_WORDS).map(|(at, _)| at);
    (&words[..end.unwrap_or(words.len())], end.is_some())
}

/// How a turn answers a post that the agent read in it.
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
            let (words, cut) = fitting(words);
            Answer::Say { words, cut }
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
            change: None,
            over: None,
            in_channel: false,
            holder: None,
            addressed: None,
            mentioned,
            asked_by: &[],
            typed_to: None,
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
        assert_eq!(recipients(answer), [holder.clone(), asker.clone()]);
        let typed = Said {
            typed_to: Some(&asker),
            ..answer
        };
        assert_eq!(
            recipients(typed),
            std::slice::from_ref(&holder),
            "it was told"
        );
    }

    #[test]
    fn a_foreman_answers_its_operators_and_the_person_everybody() {
        use Judge::{Foreman, Person};
        assert_eq!((judge_of(true), judge_of(false)), (Person, Foreman));
        for (by, asked, may) in [
            (Person, Person, true),
            (Person, Foreman, true),
            (Foreman, Foreman, true),
            (Foreman, Person, false),
        ] {
            assert_eq!(answers(by, asked, Origin::Written, "yes"), may);
            // Moving a ticket without a word, last words, or passing the question on are no answer.
            assert!(!answers(by, asked, Origin::Written, " "));
            assert!(!answers(by, asked, Origin::Captured, "yes"));
            assert!(!answers(by, asked, Origin::Asked, "yes"));
        }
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
    fn a_foreman_hears_of_every_entry_in_its_tickets_but_its_own() {
        let [boss, operator] = [1, 2].map(AgentId::mint);
        let own = Actor::Agent(boss.clone());
        let theirs = Actor::Agent(operator.clone());
        for (author, origin, hears) in [
            (&Actor::Human, Origin::Written, true),
            (&Actor::Program, Origin::Written, true),
            (&theirs, Origin::Written, true),
            (&theirs, Origin::Captured, true),
            (&own, Origin::Written, false),
            (&own, Origin::Captured, false),
        ] {
            let entry = Said {
                origin,
                over: Some(&boss),
                ..said(author, &[])
            };
            assert_eq!(recipients(entry).contains(&boss), hears, "{entry:?}");
        }
    }

    #[test]
    fn a_foreman_hears_of_what_the_person_writes_in_a_channel() {
        let [boss, other] = [1, 2].map(AgentId::mint);
        let theirs = Actor::Agent(other);
        for (author, hears) in [(&Actor::Human, true), (&theirs, false)] {
            let entry = Said {
                over: Some(&boss),
                in_channel: true,
                ..said(author, &[])
            };
            assert_eq!(recipients(entry).contains(&boss), hears, "{entry:?}");
        }
    }

    #[test]
    fn only_what_the_person_says_to_a_foreman_reaches_it_whole() {
        let [boss, operator] = [1, 2].map(AgentId::mint);
        let theirs = Actor::Agent(operator.clone());
        let names_it = [boss.clone()];
        let to_boss = |said| way(said, &boss, true);
        let message = Way::Counted(News::Message);
        assert_eq!(to_boss(said(&Actor::Human, &names_it)), Way::Whole);
        assert_eq!(to_boss(said(&theirs, &names_it)), message);
        let from_person = Way::Counted(News::Person);
        assert_eq!(to_boss(said(&Actor::Human, &[])), from_person);
        let answer = Said {
            asked_by: &names_it,
            ..said(&Actor::Human, &[])
        };
        assert_eq!(to_boss(answer), Way::Whole);
        // Nothing said in a channel cuts into its turn.
        for entry in [said(&Actor::Human, &names_it), answer] {
            let in_channel = Said {
                in_channel: true,
                ..entry
            };
            assert_eq!(to_boss(in_channel), from_person);
        }
        let filed = Said {
            change: Some(UpdateKind::Filed),
            ..said(&Actor::Human, &[])
        };
        let news = News::Ticket(UpdateKind::Filed);
        assert_eq!(to_boss(filed), Way::Counted(news));
        for (origin, news) in [
            (Origin::Asked, News::Question),
            (Origin::Told(News::Plan), News::Plan),
        ] {
            let entry = Said {
                origin,
                ..said(&theirs, &names_it)
            };
            assert_eq!(to_boss(entry), Way::Counted(news));
            assert_eq!(way(entry, &operator, false), Way::Whole);
        }
    }

    #[test]
    fn a_count_comes_at_most_once_in_its_window_and_only_for_something_new() {
        let last = |landed| {
            Some(Counted {
                at: 100,
                through: 7,
                landed,
            })
        };
        let end = 100 + COUNT_EVERY_MS;
        let taken = last(Landed::Taken);
        assert_eq!(count_due(None, None, 0), CountDue::No);
        assert_eq!(count_due(Some(1), None, 0), CountDue::Now);
        assert_eq!(count_due(Some(8), taken, 101), CountDue::At(end));
        assert_eq!(count_due(Some(8), taken, end), CountDue::Now);
        assert_eq!(count_due(Some(7), taken, end), CountDue::No);
        assert_eq!(count_due(None, taken, end), CountDue::No);
        assert_eq!(count_due(Some(8), last(Landed::Lost), 101), CountDue::Again);
        let held = count_due(Some(8), last(Landed::Held), end);
        assert_eq!(held, CountDue::At(end + COUNT_EVERY_MS));
        assert_eq!(count_due(None, last(Landed::Lost), end), CountDue::No);
    }

    #[test]
    fn a_count_says_what_waits_by_type() {
        use News::{Folder, Job, Message, Person, Plan, Question, Reminder, Ticket};
        let changes = UpdateKind::ALL.iter().map(|change| Ticket(*change));
        for news in changes
            .chain(Trouble::ALL.map(Job))
            .chain([Person, Plan, Question, Folder, Reminder, Message])
        {
            assert_eq!(News::parse(news.as_str()), Some(news));
        }
        let (filed, done) = (Ticket(UpdateKind::Filed), Ticket(UpdateKind::Done));
        assert_eq!(
            count_line(&[Message, filed, Message, done, filed, Message]),
            "6 updates: 2 tickets filed, 1 finished, 3 new messages"
        );
        assert_eq!(count_line(&[done]), "1 update: 1 ticket finished");
        assert_eq!(count_line(&[Person]), "1 from the person");
        assert_eq!(count_line(&[Folder]), "1 update: your folder is behind");
        assert_eq!(
            count_line(&[Reminder]),
            "1 update: 1 reminder of what waits for you"
        );
        assert_eq!(
            count_line(&[done, Person, Message, Person]),
            "2 from the person, 2 updates: 1 ticket finished, 1 new message"
        );
        assert_eq!(
            count_line(&[Question, Plan]),
            "2 updates: 1 plan held, 1 question"
        );
        let [ended, _, waits, idle] = Trouble::ALL.map(Job);
        assert_eq!(
            count_line(&[idle, waits, ended, ended, waits]),
            "5 updates: 2 Operators stopped, 2 Jobs wait at a dialog, 1 Job idle with work"
        );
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
