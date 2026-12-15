//! How a Thread that stopped at a limit says so in the marks of the window (`fix186` t1, b767; the grill's F6 and his answer A544a to its Q2): a failure
//! that the agent worded as a limit of its plan (`accounts::is_rate_limit_error`) is told from a broken thing. It ends by itself, or another agent
//! goes on with it (`Continue with Codex`), so its dot and its ring are the amber of waiting and not the red of a failure (`mark::Status::Limit`), and
//! the words are `Limit · back in 2h` where the agent said when it resets (`limit_resume::reset_of`: only what is certain), else `Limit`.
//!
//! It stays a failure to everything that counts, orders and notifies: its look is still `Error`, and the limit line of the Thread, with its buttons,
//! is what it was. Only how it is DRAWN differs. Time is never read here: the window hands in `now`, as `limit_resume` is handed it.

use super::limit_resume;
use crate::accounts;

/// The head's one chip, the second line of a tab, a line of the list of what goes on, the foot of a card of the Board and the state in the bar of the Quick Entry, for a failure that is a
/// limit: `Limit · back in 2h`, or `Limit` where nothing certain is said of when it resets. A limit that is one model's names it (`Opus limit · back in 2h`, `Opus limit`): the account's
/// other models work. None for what the agent did not word as a limit.
pub(crate) fn words(said: &str, now: i64) -> Option<String> {
    if !accounts::is_rate_limit_error(said) {
        return None;
    }
    Some(match (limit_resume::reset_of(said, None, now), accounts::model_limit_of(said)) {
        (Some(at), None) => tr_f!("Limit \u{b7} back in {}", crate::elapsed::span_fine(at - now)),
        (Some(at), Some(model)) => tr_f!("{model} limit \u{b7} back in {wait}", model = model, wait = crate::elapsed::span_fine(at - now)),
        (None, None) => tr!("Limit").to_string(),
        (None, Some(model)) => tr_f!("{model} limit", model = model),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn a_limit_that_says_when_it_resets_says_how_long_it_is_away() {
        assert_eq!(words("Rate limit reached. Try again in 2h", NOW).as_deref(), Some("Limit \u{b7} back in 2h"));
        assert_eq!(words("rate_limit_error: 5-hour limit reached \u{b7} resets in 2h", NOW).as_deref(), Some("Limit \u{b7} back in 2h"));
        assert_eq!(words("Rate limit reached. Try again in 1 hour and 5 minutes", NOW).as_deref(), Some("Limit \u{b7} back in 1h 5m"));
        assert_eq!(words("You hit your limit. Try again in 3 days 4 hours", NOW).as_deref(), Some("Limit \u{b7} back in 3d 4h"));
    }

    #[test]
    fn a_stamp_that_the_agent_gave_is_told_from_the_time_that_the_window_handed_in() {
        let at = NOW + 90 * 60;
        let said = format!("Claude AI usage limit reached|{at}");
        assert_eq!(words(&said, NOW).as_deref(), Some("Limit \u{b7} back in 1h 30m"));
        // The same words a day later are over, and nothing is promised: `Limit` says only that a limit was met.
        assert_eq!(words(&said, NOW + 86_400).as_deref(), Some("Limit"));
    }

    #[test]
    fn a_limit_that_says_nothing_certain_of_its_reset_is_the_bare_word() {
        assert_eq!(words("Rate limit reached", NOW).as_deref(), Some("Limit"));
        // A clock time with no zone, an `about`: no reset is guessed (`limit_resume`).
        assert_eq!(words("Rate limit reached. Try again at 3pm", NOW).as_deref(), Some("Limit"));
        assert_eq!(words("Rate limit reached. Try again in about 2 hours", NOW).as_deref(), Some("Limit"));
    }

    #[test]
    fn the_refusals_that_claude_words_this_way_are_a_limit_with_no_clock_of_their_own() {
        // Said with no reset: `Limit` and never a `back in` that nothing told. (The refusals that name a model, `You've hit your Opus limit`, were in this list and are no more: the word
        // `Limit` that they pinned is the model's name now, and what they say is held by `a_limit_of_one_model_names_the_model_and_no_other_limit_does`.)
        for said in [
            "You've hit your spend limit",
            "You're out of extra usage",
            "Your org is out of usage",
            "Your seat type does not include this model",
            "Your usage allocation for this month is used up",
        ] {
            assert_eq!(words(said, NOW).as_deref(), Some("Limit"), "{said:?}");
        }
        // What only looks like them is no limit.
        assert_eq!(words("You've hit your stride", NOW), None);
        assert_eq!(words("approaching your usage limit", NOW), None);
    }

    #[test]
    fn a_limit_of_one_model_names_the_model_and_no_other_limit_does() {
        // The account's other models work: the chip says which one is out, and says no time that nothing told.
        for (said, model) in [("You've hit your Opus limit", "Opus"), ("You\u{2019}ve hit your Fable limit", "Fable"), ("You've reached your Opus 4.1 limit", "Opus 4.1")] {
            let line = words(said, NOW).unwrap();
            assert!(line.contains(model), "{said:?}: {line}");
            assert!(!line.contains("back in"), "{said:?}: {line}");
        }
        // The time that its words give is told as it is for any limit.
        let line = words("You've hit your Opus limit \u{b7} resets Jan 17, 8am (UTC)", NOW).unwrap();
        assert!(line.contains("Opus") && line.contains("2d"), "{line}");
        // A limit that is the account's names no model: it is the line of every limit that says nothing of one.
        for said in ["You've hit your limit", "You've hit your spend limit", "You've hit your usage limit", "Your org is out of usage"] {
            assert_eq!(words(said, NOW), words("Rate limit reached", NOW), "{said:?}");
        }
    }

    #[test]
    fn a_clock_that_names_its_zone_says_how_long_it_is_away_and_one_that_does_not_stays_the_bare_word() {
        // NOW is 2027-01-15 08:00 UTC. `UTC` and `UTC+3` are zones that need no file on the disk.
        assert_eq!(words("5-hour limit reached \u{b7} resets 10am (UTC)", NOW).as_deref(), Some("Limit \u{b7} back in 2h"));
        assert_eq!(words("5-hour limit reached \u{b7} resets 6:20pm (UTC)", NOW).as_deref(), Some("Limit \u{b7} back in 10h 20m"));
        assert_eq!(words("You've hit your limit \u{b7} resets tomorrow 9am (UTC+3)", NOW).as_deref(), Some("Limit \u{b7} back in 22h"));
        // A clock that is a date is read as one (this was said of an Opus limit, which names its model now and says the same time).
        assert_eq!(words("You've hit your limit \u{b7} resets Jan 17, 8am (UTC)", NOW).as_deref(), Some("Limit \u{b7} back in 2d"));
        // The same words with no zone, with a zone that is not one, or with no am or pm say that a limit was met and no more.
        for said in [
            "5-hour limit reached \u{b7} resets 10am",
            "5-hour limit reached \u{b7} resets 10am (Nowhere/Land)",
            "5-hour limit reached \u{b7} resets 10:00 (UTC)",
        ] {
            assert_eq!(words(said, NOW).as_deref(), Some("Limit"), "{said:?}");
        }
    }

    #[test]
    fn what_is_not_worded_as_a_limit_has_no_words_of_one() {
        for said in ["Connection refused", "The service is busy", "Failed: cargo test: 2 failed", "", "It refused"] {
            assert_eq!(words(said, NOW), None, "{said:?}");
        }
    }
}
