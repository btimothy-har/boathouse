//! What every agent can look up when it needs it, and the brief of a subagent that argues against a plan. They name no
//! engine. What an engine needs said in its own words is in that engine's folder: how to work a browser, and the head
//! of the subagent. docs/engines.md has more.

pub const WRITING_TESTS: &[u8] = include_bytes!("../skills/writing-tests/SKILL.md");
pub const PULL_REQUEST: &[u8] = include_bytes!("../skills/pull-request/SKILL.md");
pub const PUBLISHING: &[u8] = include_bytes!("../skills/publishing/SKILL.md");
pub const MERGING: &[u8] = include_bytes!("../skills/merging/SKILL.md");
pub const BROWSER_CHECKS: &[u8] = include_bytes!("../skills/browser-checks/SKILL.md");
/// What the subagent is told. The recipe puts its engine's head before it.
pub const DEVILS_ADVOCATE: &str = include_str!("../subagents/devils-advocate.md");

/// The skills as files in the folder `$parent`, with the engine's own `$driving` beside the one that sends to it.
#[macro_export]
macro_rules! skill_files {
    ($parent:literal, $driving:expr) => {
        [
            $crate::File {
                path: concat!($parent, "/skills/writing-tests/SKILL.md"),
                contents: $crate::skills::WRITING_TESTS,
            },
            $crate::File {
                path: concat!($parent, "/skills/pull-request/SKILL.md"),
                contents: $crate::skills::PULL_REQUEST,
            },
            $crate::File {
                path: concat!($parent, "/skills/publishing/SKILL.md"),
                contents: $crate::skills::PUBLISHING,
            },
            $crate::File {
                path: concat!($parent, "/skills/merging/SKILL.md"),
                contents: $crate::skills::MERGING,
            },
            $crate::File {
                path: concat!($parent, "/skills/browser-checks/SKILL.md"),
                contents: $crate::skills::BROWSER_CHECKS,
            },
            $crate::File {
                path: concat!($parent, "/skills/browser-checks/driving.md"),
                contents: $driving,
            },
        ]
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An engine passes over a head that it cannot read, and the agent then has no word of what the skill is for.
    #[test]
    fn every_skill_says_its_name_and_when_to_use_it() {
        for (name, contents) in [
            ("writing-tests", WRITING_TESTS),
            ("pull-request", PULL_REQUEST),
            ("publishing", PUBLISHING),
            ("merging", MERGING),
            ("browser-checks", BROWSER_CHECKS),
        ] {
            let text = std::str::from_utf8(contents).expect("words");
            let head = text.strip_prefix("---\n").expect("a head");
            let (head, _) = head.split_once("\n---\n").expect("the end of the head");
            let about = head.strip_prefix(&format!("name: {name}\ndescription: "));
            let about: String =
                serde_json::from_str(about.expect("its name first")).expect("one text in quotes");
            assert!(about.contains("Use "), "{name}: {about}");
        }
    }
}
