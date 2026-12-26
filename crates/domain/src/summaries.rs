//! The running summary of a channel. Older posts are folded into it, so that a foreman can read the channel in one go.
//! The posts themselves all stay, and nobody else sees a difference.

/// The newest posts are never folded: a foreman reads them as they are.
pub const KEPT: usize = 10;
/// Posts are folded once those before the newest ones are together this long, in characters.
pub const FOLD_AT: usize = 10_000;
/// How long the posts are that one run folds, at most. A channel that is longer takes several.
const MOST_AT_ONCE: usize = 60_000;
/// What stands around a post, such as who wrote it and when.
const AROUND: usize = 200;
/// How long a summary may be. The run is asked for less.
pub const MAX_SUMMARY: usize = 8000;

/// How long posts are together, given how many characters each one has.
fn length(posts: &[usize]) -> usize {
    posts.iter().map(|chars| chars + AROUND).sum()
}

/// How many of the oldest posts to fold now. `posts` has the characters of each one that is not in the summary yet,
/// oldest first.
pub fn to_fold(posts: &[usize]) -> usize {
    let older = &posts[..posts.len().saturating_sub(KEPT)];
    if length(older) < FOLD_AT {
        return 0;
    }
    let fits = (1..=older.len()).take_while(|n| length(&older[..*n]) <= MOST_AT_ONCE);
    fits.last().unwrap_or(1)
}

/// Takes what a run wrote. The error says why it is not a summary.
pub fn summary(raw: &str) -> Result<String, String> {
    let text = raw.trim();
    match text.chars().count() {
        0 => Err("the summary is empty".to_owned()),
        1..=MAX_SUMMARY => Ok(text.to_owned()),
        chars => Err(format!(
            "the summary has {chars} characters, and may have {MAX_SUMMARY}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_what_is_before_the_newest_posts_once_that_is_long() {
        let short = AROUND;
        let many = |n: usize| vec![short; n];
        let enough = FOLD_AT / (short + AROUND);
        assert_eq!(to_fold(&[]), 0);
        assert_eq!(to_fold(&many(KEPT + enough - 1)), 0);
        assert_eq!(to_fold(&many(KEPT + enough)), enough);
        // However long the newest ones are, they stay.
        assert_eq!(to_fold(&[8000; KEPT]), 0);
        assert_eq!(to_fold(&[8000; KEPT + 1]), 0);
        assert_eq!(to_fold(&[8000; KEPT + 2]), 2);
    }

    #[test]
    fn a_long_past_is_folded_in_several_runs() {
        let mut posts = vec![8000; 100];
        let mut runs = 0;
        loop {
            let fold = to_fold(&posts);
            if fold == 0 {
                break;
            }
            assert!(length(&posts[..fold]) <= MOST_AT_ONCE);
            posts.drain(..fold);
            runs += 1;
        }
        assert_eq!((runs, posts.len()), (13, KEPT));
        // One post longer than all that a run takes would otherwise stop them for ever.
        let mut posts = [1; KEPT + 1];
        posts[0] = MOST_AT_ONCE;
        assert_eq!(to_fold(&posts), 1);
    }

    #[test]
    fn a_summary_says_something_and_stays_short() {
        assert_eq!(summary(" So far. \n").as_deref(), Ok("So far."));
        assert!(summary(" \n").is_err());
        assert!(summary(&"é".repeat(MAX_SUMMARY)).is_ok());
        assert!(summary(&"é".repeat(MAX_SUMMARY + 1)).is_err());
    }
}
