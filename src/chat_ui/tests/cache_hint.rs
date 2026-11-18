//! The estimate of a Claude Thread's prompt cache as data, with no window: when the cache is warm and when it has expired by the clock that the rule is TOLD, what the tip of the ring says
//! and what the one line over the field says, and what a Thread remembers of its agent's last turn. The hostile cases are the clock going back, a lifetime of nothing and of ten years, no usage, a context
//! above its window, and an agent that is not Claude. The window tests (`window_tests::cache_hint_window`) press what these rules say.

use crate::chat_ui::cache_hint::{DEFAULT_TTL, LINE_FROM, LONGEST_TTL, Observation, Request, Seen, Tip, Warmth, ago_words, assess, idle, lifetime, strip_words, tip};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A moment, in seconds after a fixed one.
const START: u64 = 1_800_000_000;
/// The farthest moment that every system's clock holds, for the edges of the table below: a Windows clock ends in the year 30828 (9.1e11 s after 1970), where `u64::MAX / 4` s panics in the addition.
const FAR: u64 = 500_000_000_000;

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

/// A Claude Thread that finished its last turn at `START` and holds `tokens` of a window of 200,000.
fn claude(tokens: u64) -> Observation {
    Observation { claude: true, last_response_at: Some(at(START)), context_tokens: Some(tokens), window: Some(200_000), ..Observation::default() }
}

#[test]
fn the_cache_is_warm_for_five_minutes_after_the_last_response_and_expired_from_the_fifth_on() {
    let seen = claude(50_000);
    for (after, warmth) in [(0, Warmth::Warm), (1, Warmth::Warm), (299, Warmth::Warm), (300, Warmth::Expired), (301, Warmth::Expired), (3_600, Warmth::Expired), (86_400, Warmth::Expired)] {
        assert_eq!(assess(&seen, at(START + after)), warmth, "{after} s after the last response");
    }
}

#[test]
fn a_lifetime_that_was_seen_is_the_one_that_counts_up_to_an_hour() {
    let minute = Observation { ttl: Some(Duration::from_secs(60)), ..claude(50_000) };
    assert_eq!((assess(&minute, at(START + 59)), assess(&minute, at(START + 60))), (Warmth::Warm, Warmth::Expired));
    let hour = Observation { ttl: Some(LONGEST_TTL), ..claude(50_000) };
    assert_eq!((assess(&hour, at(START + 301)), assess(&hour, at(START + 3_599)), assess(&hour, at(START + 3_600))), (Warmth::Warm, Warmth::Warm, Warmth::Expired));
}

#[test]
fn a_lifetime_of_nothing_is_five_minutes_and_one_of_ten_years_is_an_hour() {
    let nothing = Observation { ttl: Some(Duration::ZERO), ..claude(50_000) };
    assert_eq!(lifetime(nothing.ttl), DEFAULT_TTL, "a cache that is kept for no time was never told: the usual five minutes");
    assert_eq!((assess(&nothing, at(START + 299)), assess(&nothing, at(START + 300))), (Warmth::Warm, Warmth::Expired));
    let years = Observation { ttl: Some(Duration::from_secs(10 * 365 * 86_400)), ..claude(50_000) };
    assert_eq!(lifetime(years.ttl), LONGEST_TTL, "no write is kept longer than an hour, so a lifetime of years is not believed");
    assert_eq!((assess(&years, at(START + 3_599)), assess(&years, at(START + 3_600))), (Warmth::Warm, Warmth::Expired));
    let most = Observation { ttl: Some(Duration::MAX), ..claude(50_000) };
    assert_eq!(lifetime(most.ttl), LONGEST_TTL);
    assert_eq!(assess(&most, at(START + 4_000)), Warmth::Expired, "and nothing overflows");
}

#[test]
fn a_clock_that_goes_backwards_says_nothing() {
    let seen = claude(80_000);
    assert_eq!(idle(seen.last_response_at, at(START - 1)), None);
    assert_eq!(assess(&seen, at(START - 1)), Warmth::Unknown, "one second before the response");
    assert_eq!(assess(&seen, at(START - 86_400)), Warmth::Unknown, "a day before it");
    assert!(tip(&seen, at(START - 1)).is_none() && strip_words(&seen, at(START - 1)).is_none(), "no words for a time that has not come");
    // The response itself is in the future of the clock that now reads: the same.
    let future = Observation { last_response_at: Some(at(START + 10 * 365 * 86_400)), ..claude(80_000) };
    assert_eq!(assess(&future, at(START)), Warmth::Unknown);
    // The very moment of the response is warm, not unknown.
    assert_eq!(assess(&seen, at(START)), Warmth::Warm);
}

#[test]
fn no_response_yet_no_usage_and_an_empty_context_are_unknown() {
    let now = at(START + 3_600);
    let none = Observation { last_response_at: None, ..claude(80_000) };
    assert_eq!(assess(&none, now), Warmth::Unknown, "the agent has not finished a turn here");
    let no_usage = Observation { context_tokens: None, ..claude(80_000) };
    assert_eq!(assess(&no_usage, now), Warmth::Unknown, "the agent has said nothing of its context");
    assert_eq!(assess(&claude(0), now), Warmth::Unknown, "an empty context has nothing in a cache to lose");
    for seen in [none, no_usage, claude(0)] {
        assert!(tip(&seen, now).is_none() && strip_words(&seen, now).is_none(), "{seen:?}: nothing is said of what is not known");
    }
    assert_eq!(assess(&Observation::default(), now), Warmth::Unknown);
}

#[test]
fn an_agent_that_is_not_claude_is_unknown_whatever_the_rest_says_and_has_no_words_at_all() {
    let other = Observation { claude: false, ..claude(150_000) };
    for after in [0, 299, 300, 3_600, 10 * 86_400] {
        let now = at(START + after);
        assert_eq!(assess(&other, now), Warmth::Unknown, "{after} s");
        assert!(tip(&other, now).is_none(), "{after} s: no tip");
        assert!(strip_words(&other, now).is_none(), "{after} s: no line");
    }
}

#[test]
fn a_context_above_its_window_is_read_as_the_window_and_a_window_of_nothing_is_none() {
    let now = at(START + 600);
    let above = Observation { window: Some(200_000), ..claude(250_000) };
    assert_eq!(strip_words(&above, now).as_deref(), Some("The cache has expired: the next message re-reads about 200k tokens"));
    let none = Observation { window: Some(0), ..claude(250_000) };
    assert_eq!(strip_words(&none, now).as_deref(), Some("The cache has expired: the next message re-reads about 250k tokens"), "a window of nothing is not a limit");
    let unsaid = Observation { window: None, ..claude(250_000) };
    assert_eq!(strip_words(&unsaid, now), strip_words(&none, now));
    let most = Observation { window: None, ..claude(u64::MAX) };
    assert!(strip_words(&most, now).is_some(), "the largest count there is does not overflow");
}

#[test]
fn the_line_is_for_an_expired_cache_over_twenty_thousand_tokens_and_has_the_words_it_was_asked_for() {
    let expired = at(START + 400);
    assert_eq!(strip_words(&claude(84_000), expired).as_deref(), Some("The cache has expired: the next message re-reads about 84k tokens"));
    assert_eq!(LINE_FROM, 20_000);
    assert!(strip_words(&claude(LINE_FROM - 1), expired).is_none(), "under twenty thousand it is cheap to read again");
    assert_eq!(strip_words(&claude(LINE_FROM), expired).as_deref(), Some("The cache has expired: the next message re-reads about 20k tokens"));
    assert!(strip_words(&claude(84_000), at(START + 299)).is_none(), "a cache that is warm has no line");
    assert!(strip_words(&claude(84_000), at(START)).is_none());
}

#[test]
fn about_ten_thousand_tokens_and_over_is_said_in_whole_thousands() {
    let now = at(START + 400);
    let says = |tokens: u64| strip_words(&Observation { window: Some(2_000_000), ..claude(tokens) }, now).unwrap_or_default();
    assert!(says(84_499).ends_with("about 84k tokens"), "{}", says(84_499));
    assert!(says(84_500).ends_with("about 85k tokens"), "{}", says(84_500));
    assert!(says(99_999).ends_with("about 100k tokens"), "{}", says(99_999));
    assert!(says(1_200_000).ends_with("about 1.2M tokens"), "{}", says(1_200_000));
}

#[test]
fn the_tip_says_warm_and_how_long_ago_for_a_warm_cache_with_no_word_of_reading_again() {
    let warm = tip_of(&claude(50_000), at(START + 120));
    assert_eq!(warm.rows, ["Prompt cache: likely warm", "Last response 2m ago"]);
    assert_eq!(warm.sentences, ["This is an estimate."]);
    let just_now = tip_of(&claude(50_000), at(START + 5));
    // The time is said as the window says it everywhere (`crate::elapsed`): `just now` under a minute, `7m ago`, never `less than a minute ago` or `7 min ago`.
    assert_eq!(just_now.rows[1], "Last response just now");
}

#[test]
fn the_tip_of_an_expired_cache_says_what_the_next_message_may_read_again_and_ends_on_the_estimate() {
    let expired = tip_of(&claude(84_000), at(START + 7 * 60 + 20));
    assert_eq!(expired.rows, ["Prompt cache: likely expired", "Last response 7m ago"]);
    assert_eq!(expired.sentences, ["The next message may re-read about 84k tokens.", "This is an estimate."]);
    // The tip speaks at any size, where the line does not.
    let small = tip_of(&claude(3_000), at(START + 3_600));
    assert_eq!(small.rows, ["Prompt cache: likely expired", "Last response 1h ago"]);
    assert_eq!(small.sentences, ["The next message may re-read about 3k tokens.", "This is an estimate."]);
}

#[test]
fn the_numbers_of_the_last_turn_are_said_where_the_agent_said_them_and_never_made_up() {
    // The agent tallies the requests of a turn together, so what is said is of a turn: `Last turn`, as the first words of this table said `Last request` before the engine told them.
    let now = at(START + 400);
    let said = |request: Request| tip_of(&Observation { last_request: request, ..claude(84_000) }, now).sentences;
    assert_eq!(
        said(Request { read: Some(40_000), written: Some(1_500), input: Some(12) }),
        ["The next message may re-read about 84k tokens.", "Last turn: 40k read from the cache, 1.5k written to it, 12 not cached.", "This is an estimate."]
    );
    assert_eq!(
        said(Request { read: Some(40_000), written: None, input: None }),
        ["The next message may re-read about 84k tokens.", "Last turn: 40k read from the cache.", "This is an estimate."]
    );
    assert_eq!(said(Request { read: None, written: Some(0), input: None })[1], "Last turn: 0 written to it.", "a zero that was said is said");
    assert_eq!(said(Request::default()), ["The next message may re-read about 84k tokens.", "This is an estimate."], "none said, none in the tip");
}

fn tip_of(observation: &Observation, now: SystemTime) -> Tip {
    tip(observation, now).expect("a tip")
}

#[test]
fn the_tip_is_rows_under_the_first_and_one_paragraph_after_what_the_tip_said_already() {
    let tip = tip_of(&claude(84_000), at(START + 400));
    let rows = tip.all_rows("Context 42% used (84k of 200k)".to_string());
    assert_eq!(rows.iter().map(|(words, key)| (words.to_string(), key.is_some())).collect::<Vec<_>>(), [
        ("Context 42% used (84k of 200k)".to_string(), false),
        ("Prompt cache: likely expired".to_string(), false),
        ("Last response 6m ago".to_string(), false),
    ]);
    assert_eq!(tip.paragraph("84,000 of 200,000 tokens in the context, $0.31 so far"), "84,000 of 200,000 tokens in the context, $0.31 so far. The next message may re-read about 84k tokens. This is an estimate.");
    assert_eq!(tip.paragraph(""), "The next message may re-read about 84k tokens. This is an estimate.", "nothing said before: no stray full stop");
}

#[test]
fn how_long_ago_is_said_as_the_window_says_a_time_everywhere() {
    // MENDED to the new fact: the window has ONE way to write a time (`crate::elapsed`, which `words_test::spelled_time` keeps), so the old words of this table (`less than a minute`, `7 min`,
    // `1 h 5 min`, `2 days`) are its (`just now`, `7m ago`, `1h ago`, `2d ago`); the rows that hold them lost their `ago`, which the phrase has.
    let says = |secs: u64| ago_words(Duration::from_secs(secs));
    assert_eq!(says(0), "just now");
    assert_eq!(says(59), "just now");
    assert_eq!(says(60), "1m ago");
    assert_eq!(says(7 * 60 + 59), "7m ago");
    assert_eq!(says(59 * 60 + 59), "59m ago");
    assert_eq!(says(3_600), "1h ago");
    assert_eq!(says(3_600 + 5 * 60), "1h ago");
    assert_eq!(says(3 * 3_600), "3h ago");
    assert_eq!(says(23 * 3_600 + 59 * 60), "23h ago");
    assert_eq!(says(24 * 3_600), "yesterday");
    assert_eq!(says(47 * 3_600), "yesterday");
    assert_eq!(says(48 * 3_600), "2d ago");
    assert_eq!(says(400 * 86_400), "1y ago");
    assert!(!ago_words(Duration::MAX).is_empty(), "the longest time there is says something and does not overflow");
}

#[test]
fn nothing_is_asked_that_overflows_at_the_edges_of_every_number() {
    let times = [None, Some(UNIX_EPOCH), Some(at(START)), Some(at(FAR))];
    let counts = [None, Some(0), Some(1), Some(LINE_FROM), Some(u64::MAX)];
    let lifetimes = [None, Some(Duration::ZERO), Some(Duration::from_nanos(1)), Some(Duration::MAX)];
    let nows = [UNIX_EPOCH, at(START), at(START + 301), at(FAR)];
    for claude in [true, false] {
        for last in times {
            for used in counts {
                for window in counts {
                    for ttl in lifetimes {
                        for last_request in [Request::default(), Request { read: Some(u64::MAX), written: Some(u64::MAX), input: Some(0) }] {
                            let seen = Observation { claude, ttl, last_response_at: last, context_tokens: used, window, last_request };
                            for now in nows {
                                let warmth = assess(&seen, now);
                                if !claude {
                                    assert_eq!(warmth, Warmth::Unknown, "{seen:?}");
                                }
                                if warmth == Warmth::Unknown {
                                    assert!(tip(&seen, now).is_none() && strip_words(&seen, now).is_none(), "{seen:?} at {now:?}");
                                }
                                let _ = (tip(&seen, now), strip_words(&seen, now));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_thread_takes_the_time_of_the_end_of_a_turn_it_watched_and_no_other() {
    let mut seen = Seen::default();
    assert_eq!(seen.last_response(), None);
    // A Thread that was at rest when it was first looked at, as one that came back to a session is: it learns nothing from the rest.
    assert!(!seen.see(false, Some("s1"), at(START)));
    assert!(!seen.see(false, Some("s1"), at(START + 10)));
    assert_eq!(seen.last_response(), None, "the replay of a session is the past of another process");
    // The agent works for a while: still nothing, then the turn ends and that moment is taken, and said so.
    assert!(!seen.see(true, Some("s1"), at(START + 20)));
    assert!(!seen.see(true, Some("s1"), at(START + 30)));
    assert_eq!(seen.last_response(), None, "while it works the response has not come");
    assert!(seen.see(false, Some("s1"), at(START + 40)), "the end of a turn is said");
    assert_eq!(seen.last_response(), Some(at(START + 40)));
    // Rest goes on: the time stays where the turn ended, and nothing is said again.
    assert!(!seen.see(false, Some("s1"), at(START + 500)));
    assert_eq!(seen.last_response(), Some(at(START + 40)));
    // The next turn moves it.
    assert!(!seen.see(true, Some("s1"), at(START + 600)));
    assert_eq!(seen.last_response(), Some(at(START + 40)), "it is the last response until a newer one has come");
    assert!(seen.see(false, Some("s1"), at(START + 700)));
    assert_eq!(seen.last_response(), Some(at(START + 700)));
}

#[test]
fn how_long_a_write_is_kept_is_what_a_turn_said_last_and_a_turn_that_says_nothing_leaves_it_and_another_session_forgets_it() {
    let mut seen = Seen::default();
    assert_eq!(seen.kept(), None, "nothing was said");
    seen.keeps(Some(3_600));
    assert_eq!(seen.kept(), Some(LONGEST_TTL));
    seen.keeps(None);
    assert_eq!(seen.kept(), Some(LONGEST_TTL), "a turn that wrote nothing has no write to say it of: the hour stands");
    seen.keeps(Some(0));
    assert_eq!(seen.kept(), Some(LONGEST_TTL), "a lifetime of nothing is not one");
    seen.keeps(Some(300));
    assert_eq!(seen.kept(), Some(DEFAULT_TTL), "the last turn that said it is the one that counts");
    seen.keeps(Some(u64::MAX));
    assert_eq!(seen.kept(), Some(LONGEST_TTL), "no write is kept longer than an hour, and nothing overflows");
    // It is the lifetime that the rules are given: an hour keeps the cache warm for an hour.
    let hour = Observation { ttl: seen.kept(), ..claude(50_000) };
    assert_eq!((assess(&hour, at(START + 301)), assess(&hour, at(START + 3_599)), assess(&hour, at(START + 3_600))), (Warmth::Warm, Warmth::Warm, Warmth::Expired));
    // Another conversation in the same pane has another cache.
    seen.see(false, Some("s1"), at(START));
    seen.see(false, Some("s2"), at(START + 1));
    assert_eq!(seen.kept(), None);
}

#[test]
fn another_session_has_another_cache_and_a_session_that_is_only_now_known_does_not() {
    let mut seen = Seen::default();
    seen.see(true, None, at(START));
    assert!(seen.see(false, None, at(START + 10)));
    // The session is told after the first turn: the same conversation, the time stays.
    seen.see(false, Some("s1"), at(START + 20));
    assert_eq!(seen.last_response(), Some(at(START + 10)));
    // A session that says nothing for a moment is not another.
    seen.see(false, None, at(START + 30));
    assert_eq!(seen.last_response(), Some(at(START + 10)));
    // Another session in the same pane: its cache is not this one's.
    seen.see(false, Some("s2"), at(START + 40));
    assert_eq!(seen.last_response(), None);
    seen.see(true, Some("s2"), at(START + 50));
    assert!(seen.see(false, Some("s2"), at(START + 60)));
    assert_eq!(seen.last_response(), Some(at(START + 60)));
}
