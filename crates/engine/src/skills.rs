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
