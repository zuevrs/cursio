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
/// other models work. None for what the agent did not word as a limit. For a failure that was told just now; a row that is drawn for a Thread that has stood at its stop for a while asks `words_since`.
#[cfg(test)]
pub(crate) fn words(said: &str, now: i64) -> Option<String> {
    words_since(said, now, 0)
}

/// `words` for a Thread that has stood at its stop for `age` seconds (`rail::Agent::for_secs`, how long it has been as it said it is). What the agent said is read at the moment it said it: `try again in 2h` is
/// two hours from the stop and `resets 3pm` is the first 3pm after it, so an idle Thread's row counts down to its reset, and once the reset is by it says `Limit` and promises nothing, instead of reading the same
/// words from each frame's own clock (a span that never got shorter, and a clock that was tomorrow's the second after it struck). The age is taken in whole minutes, as the words say a time, so that a row does not
/// change under a minute and a failure that was told a moment ago reads as `words` does.
pub(crate) fn words_since(said: &str, now: i64, age: u64) -> Option<String> {
    if !accounts::is_rate_limit_error(said) {
        return None;
    }
    let stopped = now.saturating_sub(i64::try_from(age / 60 * 60).unwrap_or(i64::MAX));
    words_until(said, now, limit_resume::reset_of(said, None, stopped))
}

/// The words of a limit whose reset is at `resets` (Unix seconds) when that is known: `Limit · back in 2h` while it is ahead of `now`, and `Limit` where it is not known or is by (nothing is promised then). The one
/// place the words are made, for a reset that was read from the words (`words_since`) and for one that the window kept (`words_of`).
pub(crate) fn words_until(said: &str, now: i64, resets: Option<i64>) -> Option<String> {
    if !accounts::is_rate_limit_error(said) {
        return None;
    }
    Some(match (resets.filter(|at| *at > now), accounts::model_limit_of(said)) {
        (Some(at), None) => tr_f!("Limit \u{b7} back in {}", crate::elapsed::span_fine(at - now)),
        (Some(at), Some(model)) => tr_f!("{model} limit \u{b7} back in {wait}", model = model, wait = crate::elapsed::span_fine(at - now)),
        (None, None) => tr!("Limit").to_string(),
        (None, Some(model)) => tr_f!("{model} limit", model = model),
    })
}

/// `words_since` for a pane that the window may have found at its stop (`rail::limit_found`): one that was found there when the window took it up (Cursio was started again) has been at its stop for a time that
/// nothing here knows, and `age` is only how long the window has known it, so nothing is counted from it. Where the window kept when that Thread's limit resets (`LimitWait::resets_at`, of the Thread of the
/// pane and of no other) the words say how long that is away; where it kept nothing they say `Limit` and promise no time. A pane that was not found at its stop is counted from it as `words_since` does.
pub(crate) fn words_of(said: &str, now: i64, age: u64, found: Option<crate::rail::LimitFound>) -> Option<String> {
    match found {
        Some(found) => words_until(said, now, found.resets_at),
        None => words_since(said, now, age),
    }
}

/// `words_of` for the agent of a row or a card: what it said, how long it has been so and what the window knows of the limit it was found at (`rail::limit_found`, set when the window looked at its panes).
pub(crate) fn words_for(agent: &crate::rail::Agent, now: i64) -> Option<String> {
    agent.message.as_deref().and_then(|said| words_of(said, now, agent.for_secs, crate::rail::limit_found(&agent.key)))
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

    #[test]
    fn a_stop_that_said_a_span_counts_it_down_from_the_stop_and_is_over_when_the_span_is() {
        let said = "Rate limit reached. Try again in 2h";
        assert_eq!(words_since(said, NOW, 0).as_deref(), Some("Limit \u{b7} back in 2h"), "told just now it reads as `words` does");
        // Under a minute changes nothing, so that a row does not count seconds.
        assert_eq!(words_since(said, NOW + 59, 59), words(said, NOW + 59));
        // With the Thread at its stop all that time, the same words say what is left of the two hours: twenty minutes on, and an hour and a half after that.
        assert_eq!(words_since(said, NOW + 1_200, 1_200).as_deref(), Some("Limit \u{b7} back in 1h 40m"));
        assert_eq!(words_since(said, NOW + 6_600, 6_600).as_deref(), Some("Limit \u{b7} back in 10m"));
        // At the second the span is over, and after it, nothing is promised: the row says that a limit was met and no more.
        assert_eq!(words_since(said, NOW + 7_200, 7_200).as_deref(), Some("Limit"));
        assert_eq!(words_since(said, NOW + 5 * 3_600, 5 * 3_600).as_deref(), Some("Limit"));
    }

    #[test]
    fn a_stop_worded_as_a_clock_counts_down_to_that_clock_and_after_it_does_not_read_the_next_days() {
        // NOW is 08:00 UTC, so the clock is two hours away when the Thread stops.
        let said = "5-hour limit reached \u{b7} resets 10am (UTC)";
        assert_eq!(words_since(said, NOW + 5_400, 5_400).as_deref(), Some("Limit \u{b7} back in 30m"));
        // A minute after it struck, and a day after, the 10am that the words meant is by: the row does not say tomorrow's 10am, which the same words read from the clock of the frame would be.
        assert_eq!(words_since(said, NOW + 7_260, 7_260).as_deref(), Some("Limit"));
        assert_eq!(words_since(said, NOW + 86_400, 86_400).as_deref(), Some("Limit"));
    }

    #[test]
    fn a_reset_that_the_window_kept_is_counted_to_and_the_words_of_the_stop_are_not_read_again() {
        let said = "Rate limit reached. Try again in 2h";
        // The kept time is the reset: ninety minutes on, whatever the words say. The same words with no time kept say no time.
        assert_eq!(words_until(said, NOW, Some(NOW + 5_400)).as_deref(), Some("Limit \u{b7} back in 1h 30m"));
        assert_eq!(words_until(said, NOW, None).as_deref(), Some("Limit"));
        // At the second it resets, and after it, nothing is promised.
        assert_eq!(words_until(said, NOW, Some(NOW)).as_deref(), Some("Limit"));
        assert_eq!(words_until(said, NOW, Some(NOW - 60)).as_deref(), Some("Limit"));
        // A limit of one model names it, with the time or without.
        let opus = "You've hit your Opus limit";
        assert_eq!(words_until(opus, NOW, Some(NOW + 600)).as_deref(), Some("Opus limit \u{b7} back in 10m"));
        assert_eq!(words_until(opus, NOW, None).as_deref(), Some("Opus limit"));
        // What is no limit has no words of one, whatever time is kept.
        assert_eq!(words_until("Connection refused", NOW, Some(NOW + 600)), None);
    }

    #[test]
    fn a_pane_found_at_its_stop_says_what_was_kept_and_one_that_was_not_is_counted_from_its_stop() {
        use crate::rail::LimitFound;
        let said = "Rate limit reached. Try again in 2h";
        let found = |resets_at| Some(LimitFound { resets_at });
        // Found at its stop: its age is the window's own (it begins when the pane is taken up), so it is not read, however long it is. The kept time is what is said, and with none kept no time is.
        assert_eq!(words_of(said, NOW, 3_600, found(Some(NOW + 600))).as_deref(), Some("Limit \u{b7} back in 10m"));
        assert_eq!(words_of(said, NOW, 3_600, found(None)).as_deref(), Some("Limit"));
        assert_eq!(words_of(said, NOW, 0, found(None)).as_deref(), Some("Limit"), "not the two hours of the words, counted from the moment it was found");
        // Not found: the age is the stop's own and the words are read from it, as `words_since` does.
        assert_eq!(words_of(said, NOW, 3_600, None), words_since(said, NOW, 3_600));
        assert_eq!(words_of(said, NOW, 3_600, None).as_deref(), Some("Limit \u{b7} back in 1h"));
        assert_eq!(words_of("Connection refused", NOW, 0, found(Some(NOW + 600))), None);
    }

    #[test]
    fn an_age_that_is_longer_than_the_clock_reaches_back_says_the_bare_word_and_never_panics() {
        // A Thread cannot have stood at its stop for longer than the clock has run; whatever the numbers are, the words are those of a stop that is over.
        for age in [u64::MAX, u64::MAX / 2, NOW as u64 + 1] {
            assert_eq!(words_since("Rate limit reached. Try again in 2h", NOW, age).as_deref(), Some("Limit"), "age {age}");
        }
        assert_eq!(words_since("Connection refused", NOW, u64::MAX), None, "and what is no limit is none whatever the age");
    }
}
