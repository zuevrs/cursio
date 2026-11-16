//! A resume that reads the whole session again (`b1425`; Synara asks before a cold resume): Claude Code holds a session's prompt cache for an hour, so a
//! session that has been quiet for that long is read whole, at the price of a first message, when it is gone back to. The window says so twice and only then, in
//! one dim clause that both places word the same way: the tip of a row of the Sessions panel, and the second line of the Thread while it loads. It asks
//! nothing and holds nothing back.
//!
//! The age is the last write of the session's file, which the Sessions list already knows (`sessions::Past::at`): no file is read for it. An age that cannot
//! be told is not cold, because the window does not say what it does not know: the list has not been read, the session is not in it, the clock says the file was
//! written later than now, or the time is one that no one wrote at (a file with no time has the epoch's, fifty years ago). Only Claude Code's sessions say it:
//! no other agent's resume is priced by an hour of quiet.

use crate::sessions::Product;
use std::time::{Duration, SystemTime};

/// The least age from which a resume of a Claude session is cold: an hour, which is how long its prompt cache is held. A session of exactly that age is cold.
pub(crate) const COLD_AFTER: Duration = Duration::from_secs(60 * 60);

/// The greatest age that is believed: ten years. The epoch of a file that has no time, and a time that is nonsense, are older, and are no age.
pub(crate) const BELIEVED_TO: Duration = Duration::from_secs(10 * 365 * 24 * 60 * 60);

/// How long before `now` it was that `at`: none when `at` is after `now`, as when the clock went back or the file was written by a computer that is a
/// minute ahead of this one.
pub(crate) fn age_of(now: SystemTime, at: SystemTime) -> Option<Duration> {
    now.duration_since(at).ok()
}

/// Whether a resume of a session of `product` that has been quiet for `age` reads the whole session again.
pub(crate) fn cold_resume(age: Option<Duration>, product: Product) -> bool {
    product == Product::Claude && age.is_some_and(|age| age >= COLD_AFTER && age <= BELIEVED_TO)
}

/// The hint of the tip of a Sessions row (what stands under its first line) with the clause of a cold resume last, as a sentence: it is the thing to know
/// before pressing. The hint of a row that is not cold is as it was.
pub(crate) fn with_clause(hint: &str, cold: bool) -> String {
    if !cold {
        return hint.to_string();
    }
    let clause = format!("{}.", super::words::COLD_RESUME);
    if hint.is_empty() { clause } else { format!("{hint} {clause}") }
}

/// What a Thread that has been quiet says of its prompt cache, when the next message would read all of it again (`ChatView::cold_now`, the chip of the row over the field).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stale {
    /// How long the Thread has been quiet.
    pub age: Duration,
    /// How many tokens of context the next message reads again: what the agent last told of the size of its context.
    pub tokens: u64,
}

/// The cold cache of a Thread of `product` whose last word was at `since`, when the window knows enough to say so: the quiet has lasted the hour (`cold_resume`: only an agent
/// that holds a cache for an hour is cold at all) and the agent has told a size that is not nothing. Anything else is none, since the window does not say what it does not know:
/// a last word that cannot be dated (none, or after now), an agent that the cards do not know, a size that was never told, a size of nothing (no cost to name).
pub(crate) fn stale(now: SystemTime, since: Option<SystemTime>, product: Option<Product>, tokens: Option<u64>) -> Option<Stale> {
    let age = age_of(now, since?)?;
    let tokens = tokens.filter(|tokens| *tokens > 0)?;
    cold_resume(Some(age), product?).then_some(Stale { age, tokens })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes(n: u64) -> Option<Duration> {
        Some(Duration::from_secs(n * 60))
    }

    #[test]
    fn an_hour_of_quiet_is_where_a_claude_resume_turns_cold_and_each_edge_of_it_is_pinned() {
        assert!(!cold_resume(minutes(59), Product::Claude), "59 minutes: the cache is held");
        assert!(!cold_resume(Some(COLD_AFTER - Duration::from_secs(1)), Product::Claude), "59 minutes and 59 seconds");
        assert!(cold_resume(minutes(60), Product::Claude), "60 minutes: the hour is over, and the edge is cold");
        assert!(cold_resume(Some(COLD_AFTER + Duration::from_secs(1)), Product::Claude));
        assert!(cold_resume(minutes(61), Product::Claude), "61 minutes");
        assert!(cold_resume(minutes(60 * 24 * 30), Product::Claude), "a month");
        assert!(!cold_resume(Some(Duration::ZERO), Product::Claude), "just now");
    }

    #[test]
    fn an_age_that_cannot_be_told_is_not_cold_because_the_window_does_not_say_what_it_does_not_know() {
        assert!(!cold_resume(None, Product::Claude), "the list has not been read, or has no such session");
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert_eq!(age_of(now, now - Duration::from_secs(61 * 60)), Some(Duration::from_secs(61 * 60)));
        assert_eq!(age_of(now, now), Some(Duration::ZERO));
        assert_eq!(age_of(now, now + Duration::from_secs(1)), None, "a clock that went back: the file was written after now");
        assert!(!cold_resume(age_of(now, now + Duration::from_secs(7 * 3600)), Product::Claude), "and a computer hours ahead is no cold resume");
        // A file with no time has the epoch's: fifty-odd years, which no one wrote at. And the greatest values do not overflow.
        assert!(!cold_resume(age_of(now, SystemTime::UNIX_EPOCH), Product::Claude), "the epoch is no age");
        assert!(cold_resume(Some(BELIEVED_TO), Product::Claude), "ten years is the last that is believed");
        assert!(!cold_resume(Some(BELIEVED_TO + Duration::from_secs(1)), Product::Claude));
        assert!(!cold_resume(Some(Duration::MAX), Product::Claude));
    }

    #[test]
    fn only_claude_says_it_whatever_the_age_of_another_agents_session() {
        for &product in Product::all() {
            assert_eq!(cold_resume(minutes(180), product), product == Product::Claude, "{product:?} after three hours");
            assert!(!cold_resume(minutes(30), product), "{product:?} after half an hour");
            assert!(!cold_resume(None, product));
        }
    }

    #[test]
    fn the_words_are_one_clause_that_the_tip_ends_a_sentence_with_and_the_thread_says_as_it_is() {
        assert_eq!(super::super::words::COLD_RESUME, "Resuming reads the whole session again");
        assert_eq!(with_clause("", true), "Resuming reads the whole session again.");
        assert_eq!(with_clause("Recap.", true), "Recap. Resuming reads the whole session again.");
        assert_eq!(with_clause("In ~/web. Recap.", true), "In ~/web. Recap. Resuming reads the whole session again.");
        assert_eq!(with_clause("Recap.", false), "Recap.", "a row that is not cold says what it said");
        assert_eq!(with_clause("", false), "");
    }

    #[test]
    fn a_cold_cache_needs_the_hour_a_claude_thread_a_last_word_that_is_dated_and_a_size_that_is_not_nothing() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let ago = |secs: u64| Some(now - Duration::from_secs(secs));
        let claude = Some(Product::Claude);
        assert_eq!(stale(now, ago(3600), claude, Some(887_000)), Some(Stale { age: COLD_AFTER, tokens: 887_000 }), "the hour is the edge, and the edge is cold");
        assert_eq!(stale(now, ago(3599), claude, Some(887_000)), None, "59 minutes and 59 seconds: the cache is held");
        assert_eq!(stale(now, ago(6 * 3600), claude, Some(41_200)), Some(Stale { age: Duration::from_secs(6 * 3600), tokens: 41_200 }), "six hours");
        assert_eq!(stale(now, None, claude, Some(887_000)), None, "a last word that cannot be dated");
        assert_eq!(stale(now, Some(now + Duration::from_secs(1)), claude, Some(887_000)), None, "a last word that is after now");
        assert_eq!(stale(now, ago(7200), claude, Some(0)), None, "a size of nothing is no cost to name");
        assert_eq!(stale(now, ago(7200), claude, None), None, "no size told");
        assert_eq!(stale(now, ago(7200), None, Some(887_000)), None, "an agent that the cards do not know");
        for &product in Product::all() {
            assert_eq!(stale(now, ago(7200), Some(product), Some(887_000)).is_some(), product == Product::Claude, "{product:?}");
        }
    }
}
