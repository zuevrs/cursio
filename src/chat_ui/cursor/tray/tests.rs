//! What the tip and the tray say of what an agent said of its context: logic only, no window. A number that is said is a number that an agent said, a part that it did not say is a dash,
//! and every count of tokens is written by the one writer (`chat::compact`). Nothing here pins a size, a colour or a gap of the look.

use super::*;

fn usage(used: u64, size: u64, cost: Option<f64>) -> chat::Usage {
    chat::Usage { used, size, cost: cost.map(|amount| chat::Cost { amount, currency: "USD".into() }) }
}

#[test]
fn the_tray_warns_at_four_fifths_and_escalates_at_ninety_two_percent() {
    for (used, expected) in [(799, RingTone::Calm), (800, RingTone::Warn), (919, RingTone::Warn), (920, RingTone::Danger)] {
        let tray = tray_of(&usage(used, 1000, None), None);
        assert_eq!(bar_tone(tray.filled.unwrap()), expected);
    }
}

/// The two figures over the bar as the tray says them, each as the test says it: how full the window is (where the agent said enough for a share) and the count against the window.
fn figures(percent: &str, used: &str, size: &str) -> (Option<String>, Option<String>) {
    (Some(tr_f!("{percent} full", percent = percent)), Some(tr_f!("{approx}{used} / {size} tokens", approx = "", used = used, size = size)))
}

/// The readout made of its parts, each as the test says it: the share (where the agent said enough for one), the count and the window.
fn said(percent: Option<&str>, used: &str, size: &str) -> String {
    let said = tr_f!("{used} of {size}", used = used, size = size);
    match percent {
        Some(percent) => format!("{percent} \u{b7} {said}"),
        None => said,
    }
}

#[test]
fn the_readout_is_the_share_the_count_and_the_window_that_the_agent_said() {
    for (used, size, percent) in [(74_000, 200_000, "37%"), (194_000, 200_000, "97%"), (199_500, 200_000, "99%"), (200_000, 200_000, "100%"), (50_000, 1_000_000, "5%")] {
        assert_eq!(readout(&usage(used, size, None)), Some(said(Some(percent), &chat::compact(used), &chat::compact(size))));
    }
    // A count that is something and comes to less than a percent is less than one percent and not none.
    for (used, size) in [(300, 200_000), (1, 1_000_000)] {
        assert_eq!(readout(&usage(used, size, None)), Some(said(Some("<1%"), &chat::compact(used), &chat::compact(size))));
    }
    // The agent's own numbers are said as it said them, past its window too.
    assert_eq!(readout(&usage(310_000, 300_000, None)), Some(said(Some("103%"), &chat::compact(310_000), &chat::compact(300_000))));
}

#[test]
fn a_part_that_the_agent_did_not_say_is_a_dash_in_its_place_and_no_number_made_up() {
    let size = chat::compact(200_000);
    // A window and no count: a dash for the count, and no share of nothing.
    assert_eq!(readout(&usage(0, 200_000, None)), Some(said(None, DASH, &size)));
    // A count and no window: a dash for the window, and no share to say against it.
    assert_eq!(readout(&usage(5_000, 0, Some(0.31))), Some(said(None, &chat::compact(5_000), DASH)));
    // Neither: nothing to read, with a cost said or not.
    assert_eq!(readout(&usage(0, 0, None)), None);
    assert_eq!(readout(&usage(0, 0, Some(0.31))), None);
}

#[test]
fn the_bar_is_how_much_of_the_window_is_used_and_never_more_than_the_window() {
    let filled = |used, size| tray_of(&usage(used, size, None), None).filled;
    assert!((filled(74_000, 200_000).expect("a window said") - 0.37).abs() < 1e-6);
    assert_eq!(filled(310_000, 300_000), Some(1.0), "the bar is the window, however much the agent says is in it");
    assert_eq!(filled(0, 200_000), Some(0.0), "a window that nothing is counted in is an empty bar and not a share");
    assert_eq!(filled(5_000, 0), None, "no window said, no bar");
}

#[test]
fn a_context_over_its_window_has_nothing_left_and_says_what_the_agent_said() {
    let tray = tray_of(&usage(310_000, 300_000, None), None);
    let left = tray.rows.iter().find(|row| row.probe == "chat-usage-left").expect("the row of what is left is there");
    assert_eq!(left.value, chat::compact(0), "nothing is left, and not a number below nothing");
    // Mended to the new fact: the tray says the context in two figures over its bar (`103% full`, `310k / 300k tokens`) and not in the one readout that the tip keeps (`readout`).
    assert_eq!((tray.full.clone(), tray.count.clone()), figures("103%", &chat::compact(310_000), &chat::compact(300_000)));
    assert_eq!(tray, tray_of(&usage(310_000, 300_000, None), None), "the same numbers make the same tray");
}

#[test]
fn an_agent_that_says_no_window_has_no_bar_and_no_left_and_the_count_in_the_readout() {
    let tray = tray_of(&usage(5_000, 0, Some(0.31)), None);
    assert_eq!(tray.filled, None, "nothing to fill");
    assert_eq!(tray.note, None);
    assert_eq!((tray.full.clone(), tray.count.clone()), (None, Some(tr_f!("{approx}{used} tokens", approx = "", used = chat::compact(5_000)))), "a count and no window: no share, and the count by itself");
    assert_eq!(tray.rows.iter().map(|row| row.probe).collect::<Vec<_>>(), ["chat-usage-cost"], "what it cost is a row, since that was said; what is left of a window that is not said is not");
    let nothing = tray_of(&usage(0, 0, Some(0.31)), None);
    assert_eq!((nothing.full, nothing.count), (None, None), "no count and no window: nothing to read");
}

#[test]
fn a_window_with_no_count_is_said_in_words_and_has_no_row_of_numbers() {
    let tray = tray_of(&usage(0, 200_000, None), None);
    assert!(tray.note.is_some(), "the dashes are said in words under the readout");
    assert!(tray.rows.is_empty(), "no number that the agent did not say: {tray:?}");
    assert!(tray_of(&usage(1_000, 200_000, None), None).note.is_none(), "a count that is said needs no words for what is not");
}

#[test]
fn a_cost_is_a_row_only_where_the_agent_said_one() {
    let said = tray_of(&usage(1_000, 2_000, Some(0.31)), None);
    assert_eq!(said.rows.last().map(|row| row.probe), Some("chat-usage-cost"));
    for none in [None, Some(0.0), Some(f64::NAN)] {
        let tray = tray_of(&usage(1_000, 2_000, none), None);
        assert!(tray.rows.iter().all(|row| row.probe != "chat-usage-cost"), "{none:?} is no cost to speak of");
    }
}

#[test]
fn every_count_of_tokens_is_written_by_the_one_writer() {
    let tray = tray_of(&usage(64_500, 300_000, None), Some(&Request { read: Some(40_200), written: Some(1_500), input: Some(12) }));
    let left = tray.rows.iter().find(|row| row.probe == "chat-usage-left").expect("what is left is said");
    assert_eq!(left.value, chat::compact(235_500));
    let count = tray.count.as_deref().expect("a count over the bar");
    assert!(count.contains(&chat::compact(64_500)) && count.contains(&chat::compact(300_000)), "the figure says the same numbers in the same spelling: {count}");
    let cache = tray.cache.as_deref().expect("a line of the cache");
    for tokens in [40_200, 1_500, 12] {
        assert!(cache.contains(&chat::compact(tokens)), "{cache}");
    }
}

#[test]
fn what_claude_said_of_its_last_turn_is_one_line_of_what_it_said_and_no_part_of_the_context() {
    let without = tray_of(&usage(64_500, 300_000, None), None);
    let with = tray_of(&usage(64_500, 300_000, None), Some(&Request { read: Some(40_000), written: None, input: Some(12) }));
    assert_eq!((with.filled, &with.full, &with.count, &with.rows), (without.filled, &without.full, &without.count, &without.rows), "a turn's tally is not a part of the context, so nothing of the window takes it");
    let line = with.cache.as_deref().expect("a line");
    assert!(line.contains(&chat::compact(40_000)) && line.contains(&chat::compact(12)), "{line}");
    assert!(!line.contains(&chat::compact(1_500)), "only what the agent said: {line}");
    assert!(line.find(&chat::compact(40_000)) < line.find(&chat::compact(12)), "in the order of the agent's words: {line}");
    assert_eq!(without.cache, None);
    assert_eq!(cache_line(&Request { read: None, written: None, input: None }), None, "a turn that said none of them has no line");
}

#[test]
fn the_tip_says_the_readout_and_what_it_cost_and_nothing_where_nothing_was_said() {
    let calm = tip_of(&usage(24_000, 200_000, None)).expect("a window said is a tip");
    assert_eq!(Some(calm.head.clone()), readout(&usage(24_000, 200_000, None)), "the tip and the tray say the context in the same words");
    assert!(calm.dim.is_empty(), "nothing else was said: {:?}", calm.dim);
    let priced = tip_of(&usage(24_000, 200_000, Some(0.31))).expect("a tip");
    assert_eq!(priced.head, calm.head, "a cost does not change what the headline says");
    assert_eq!(priced.dim.len(), 1, "the cost, a line");
    assert!(priced.dim[0].contains("0.31"), "{}", priced.dim[0]);
    // Mended to the new fact: a window with no count has no ring and so no tip where it said no cost (`Usage::ring_percent`); it was a tip whose small print said so in words. The tray, which the chip of a cost opens, still says it.
    assert_eq!(tip_of(&usage(0, 200_000, None)), None, "a window that was never counted has no ring and no tip");
    // A cost with no window and no count: the cost is the headline.
    let cost_only = tip_of(&usage(0, 0, Some(0.31))).expect("a cost alone is a tip");
    assert!(cost_only.head.contains("0.31"), "{}", cost_only.head);
    assert!(cost_only.dim.is_empty());
    // Mended to the new fact: a count with no window has no ring and no tip unless a cost was said (`Usage::words`); it was a tip that read the count against a dash. With a cost the cost is the headline and the count stands under it.
    assert_eq!(tip_of(&usage(5_000, 0, None)), None);
    assert_eq!(tip_of(&usage(5_000, 0, Some(0.31))).map(|tip| tip.dim.len()), Some(1));
    assert_eq!(usage(5_000, 0, None).words(), None);
    assert_eq!(tip_of(&usage(0, 0, None)), None, "neither a window nor a cost: nothing is said");
}

#[test]
fn compacting_is_offered_where_the_agent_has_it_and_pressed_only_when_nothing_stands_in_the_way() {
    // Mended to the new fact: the row carries what stands in the way of a press (`Blocker`), and not a flag that says only that something does, so that the tray can say which; it carries the name that
    // the agent compacts by (`chat_offer::Talk::compact_word`), `compact` or `compress`, with the rest. A compaction that is under way is the row `Compacting…`, with the command or without it.
    let waits = [Blocker::Responding, Blocker::NotConnected, Blocker::Ended];
    for (word, wait, wanted) in [
        (Some("compact"), None, Compact::Row { wait: None, word: "compact" }),
        (None, None, Compact::No),
        // An agent that has only `/compress` has the row too, by that name.
        (Some("compress"), None, Compact::Row { wait: None, word: "compress" }),
        // An agent that says it is compacting is compacting, with the command or without it.
        (Some("compact"), Some(Blocker::Compacting), Compact::Busy),
        (None, Some(Blocker::Compacting), Compact::Busy),
        (Some("compress"), Some(Blocker::Compacting), Compact::Busy),
    ] {
        assert_eq!(compact_of(word, wait), wanted, "word {word:?}, in the way {wait:?}");
    }
    for blocker in waits {
        assert_eq!(compact_of(Some("compact"), Some(blocker)), Compact::Row { wait: Some(blocker), word: "compact" }, "{blocker:?}");
        assert_eq!(compact_of(Some("compress"), Some(blocker)), Compact::Row { wait: Some(blocker), word: "compress" }, "{blocker:?}");
        assert_eq!(compact_of(None, Some(blocker)), Compact::No, "{blocker:?}: an agent with no such command has no row, whatever it waits for");
    }
}

#[test]
fn the_breakdown_is_a_row_where_the_agent_says_it_and_waits_for_what_the_compact_row_waits_for() {
    // Mended to the new fact: the row says what stands in the way (`Blocker`), as the row that compacts does, and not only that something does.
    for says in [true, false] {
        for wait in [None, Some(Blocker::Responding), Some(Blocker::NotConnected), Some(Blocker::Ended), Some(Blocker::Compacting)] {
            let wanted = if says { Parts::Row { wait } } else { Parts::No };
            assert_eq!(parts_of(says, wait), wanted, "says {says}, in the way {wait:?}");
        }
    }
}

#[test]
fn an_agent_is_compacting_when_it_says_so_in_what_it_is_busy_with() {
    let mut log = chat::ChatLog::default();
    assert!(!is_compacting(&log), "an agent at rest is not");
    log.apply(chat::Event::Working { doing: Some("Running cargo test".into()), secs: 0 });
    assert!(!is_compacting(&log), "an agent at work on something else is not");
    log.apply(chat::Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 1 });
    assert!(is_compacting(&log));
    log.apply(chat::Event::Working { doing: Some("Compacting context (threshold)\u{2026}".into()), secs: 2 });
    assert!(is_compacting(&log), "with the reason after it, as the engine words it");
}

#[test]
fn the_tip_says_the_numbers_of_the_last_turn_nowhere_but_in_the_tray() {
    let turn = Request { read: Some(40_000), written: Some(1_534), input: Some(12) };
    let counted = cache_hint::request_words(&turn).expect("three numbers make a sentence");
    let cache = CacheTip {
        rows: vec!["Prompt cache: likely expired".to_string(), "Last response 7m ago".to_string()],
        sentences: vec!["The next message may re-read about 84k tokens.".to_string(), counted.clone(), "This is an estimate.".to_string()],
    };
    let print = tip_print(&cache, Some(&turn));
    assert_eq!(print, "The next message may re-read about 84k tokens. This is an estimate.");
    assert!(!print.contains(&chat::compact(40_000)), "the tally is said by the tray's rows and not twice: {print}");
    // Where the Thread has no tally the sentences are as `cache_hint` made them, and a tally that is another one is not taken out.
    assert_eq!(tip_print(&cache, None), cache.paragraph(""));
    let other = Request { read: Some(1), written: None, input: None };
    assert_eq!(tip_print(&cache, Some(&other)), cache.paragraph(""));
}
