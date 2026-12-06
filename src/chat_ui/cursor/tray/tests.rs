//! What the tip and the tray say of what an agent said of its context: logic only, no window. A number that is said is a number that an agent said, and every count of tokens is
//! written by the one writer (`chat::compact`). Nothing here pins a size, a colour or a word of the look.

use super::*;

fn usage(used: u64, size: u64, cost: Option<f64>) -> chat::Usage {
    chat::Usage { used, size, cost: cost.map(|amount| chat::Cost { amount, currency: "USD".into() }) }
}

fn tokens_of(tray: &Tray) -> Vec<(Shade, u64)> {
    tray.pieces.iter().map(|piece| (piece.shade, piece.tokens)).collect()
}

#[test]
fn the_bar_is_what_the_agent_said_and_what_is_left_of_its_window_and_nothing_counted() {
    let tray = tray_of(&usage(64_500, 300_000, None), None);
    assert_eq!(tokens_of(&tray), [(Shade::Used, 64_500), (Shade::Free, 235_500)]);
    assert_eq!(tray.pieces.iter().map(|piece| piece.tokens).sum::<u64>(), 300_000, "the pieces are the window and no number that the agent did not say");
    // No text on screen is in it: the tray is made of the agent's numbers alone, so the same numbers make the same tray.
    assert_eq!(tray, tray_of(&usage(64_500, 300_000, None), None));
}

#[test]
fn a_context_over_its_window_has_nothing_left_and_no_piece_beyond_the_window() {
    let tray = tray_of(&usage(310_000, 300_000, None), None);
    assert_eq!(tokens_of(&tray), [(Shade::Used, 300_000), (Shade::Free, 0)], "the bar is the window, however much the agent says is in it");
    let left = tray.rows.iter().find(|row| row.probe == "chat-usage-left").expect("the row of what is left is there");
    assert_eq!(left.value, chat::compact(0), "nothing is left, and not a number below nothing");
    let used = tray.rows.iter().find(|row| row.probe == "chat-usage-used").expect("the row of what is used is there");
    assert_eq!(used.value, chat::compact(310_000), "what the agent said is said as it said it");
}

#[test]
fn an_agent_that_says_no_window_has_no_bar_no_percent_and_the_tokens_alone() {
    let tray = tray_of(&usage(5_000, 0, Some(0.31)), None);
    assert!(tray.pieces.is_empty(), "nothing to divide");
    assert_eq!(tray.full, None, "no share of a window that is not said");
    assert_eq!(tray.of, tr_f!("{} tokens", chat::compact(5_000)));
    assert_eq!(tray.rows.iter().map(|row| row.probe).collect::<Vec<_>>(), ["chat-usage-cost"], "the tokens are the line under the title, so no row says them again; what it cost is a row, since that was said");
    assert!(tray.rows.iter().all(|row| row.piece.is_none()), "no row is a piece of a bar that is not there");
    assert_eq!(tray_of(&usage(0, 0, Some(0.31)), None).of, "", "no tokens and no window: nothing to say under the title");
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
    let said: Vec<(&str, String)> = tray.rows.iter().chain(&tray.last_turn).map(|row| (row.probe, row.value.clone())).collect();
    assert_eq!(
        said,
        [
            ("chat-usage-used", chat::compact(64_500)),
            ("chat-usage-left", chat::compact(235_500)),
            ("chat-usage-turn-read", chat::compact(40_200)),
            ("chat-usage-turn-written", chat::compact(1_500)),
            ("chat-usage-turn-fresh", chat::compact(12)),
        ]
    );
    assert!(tray.of.contains(&chat::compact(64_500)) && tray.of.contains(&chat::compact(300_000)), "the line under the title says the same numbers in the same spelling: {}", tray.of);
}

#[test]
fn a_row_that_is_a_piece_is_that_piece_and_says_its_tokens() {
    for (used, size) in [(0, 200_000), (1, 200_000), (64_500, 300_000), (299_999, 300_000), (300_000, 300_000)] {
        let tray = tray_of(&usage(used, size, Some(0.5)), None);
        for row in &tray.rows {
            let Some(at) = row.piece else { continue };
            let piece = tray.pieces.get(at).unwrap_or_else(|| panic!("{} names piece {at}, which is not there", row.probe));
            assert_eq!(row.name, piece.name, "the row and its piece have one name");
            assert_eq!(row.value, chat::compact(piece.tokens), "the row and its piece say one number ({used} of {size})");
        }
        assert_eq!(tray.rows.iter().filter(|row| row.piece.is_some()).count(), tray.pieces.len(), "each piece has its row and the other way");
    }
}

#[test]
fn what_claude_said_of_its_last_turn_is_rows_of_its_own_and_no_piece_of_the_bar() {
    let without = tray_of(&usage(64_500, 300_000, None), None);
    let with = tray_of(&usage(64_500, 300_000, None), Some(&Request { read: Some(40_000), written: None, input: Some(12) }));
    assert_eq!(tokens_of(&with), tokens_of(&without), "a turn's tally is not a part of the context, so the bar does not take it");
    assert_eq!(with.rows, without.rows);
    assert_eq!(with.last_turn.iter().map(|row| row.probe).collect::<Vec<_>>(), ["chat-usage-turn-read", "chat-usage-turn-fresh"], "only what the agent said, in its order");
    assert!(without.last_turn.is_empty());
}

#[test]
fn the_tip_says_how_full_and_how_much_and_what_it_cost_and_nothing_where_nothing_was_said() {
    let calm = tip_of(&usage(24_000, 200_000, None)).expect("a window said is a tip");
    assert_eq!(calm.dim.len(), 1, "the tokens, one line");
    assert!(calm.head.contains("12"), "the percent of 24k in 200k: {}", calm.head);
    assert!(calm.dim[0].contains(&chat::compact(24_000)) && calm.dim[0].contains(&chat::compact(200_000)), "{}", calm.dim[0]);
    let priced = tip_of(&usage(24_000, 200_000, Some(0.31))).expect("a tip");
    assert_eq!(priced.dim.len(), 2, "the tokens and then the cost, a line each");
    assert_eq!(priced.head, calm.head, "a cost does not change what the headline says");
    // A cost with no window: the cost is the headline and the tokens are under it.
    let cost_only = tip_of(&usage(5_000, 0, Some(0.31))).expect("a cost alone is a tip");
    assert!(cost_only.head.contains("0.31"), "{}", cost_only.head);
    assert_eq!(cost_only.dim.len(), 1);
    assert_eq!(tip_of(&usage(0, 0, Some(0.31))).expect("a cost alone is a tip").dim, Vec::<String>::new(), "no tokens, no line of them");
    // Neither a window nor a cost: nothing is said, and no ring is drawn either (`Usage::words`).
    assert_eq!(tip_of(&usage(5_000, 0, None)), None);
    assert_eq!(usage(5_000, 0, None).words(), None);
}

#[test]
fn compacting_is_offered_where_the_agent_has_it_and_pressed_only_when_the_thread_is_at_rest() {
    // Mended to the new fact: the row carries the name that the agent compacts by (`chat_offer::Talk::compact_word`), `compact` or `compress`, so the table says it with the rest; it was a flag that the agent
    // compacts, and its row was always `/compact`.
    for (word, ready, compacting, wanted) in [
        (Some("compact"), true, false, Compact::Row { ready: true, word: "compact" }),
        (Some("compact"), false, false, Compact::Row { ready: false, word: "compact" }),
        (None, true, false, Compact::No),
        (None, false, false, Compact::No),
        // An agent that has only `/compress` has the row too, by that name.
        (Some("compress"), true, false, Compact::Row { ready: true, word: "compress" }),
        (Some("compress"), false, false, Compact::Row { ready: false, word: "compress" }),
        // An agent that says it is compacting is compacting, with the command or without it.
        (Some("compact"), false, true, Compact::Busy),
        (None, false, true, Compact::Busy),
        (Some("compact"), true, true, Compact::Busy),
        (Some("compress"), true, true, Compact::Busy),
    ] {
        assert_eq!(compact_of(word, ready, compacting), wanted, "word {word:?}, ready {ready}, compacting {compacting}");
    }
}

#[test]
fn the_breakdown_is_a_row_where_the_agent_says_it_and_is_pressed_only_when_the_thread_is_at_rest() {
    for (says, ready, wanted) in [(true, true, Parts::Row { ready: true }), (true, false, Parts::Row { ready: false }), (false, true, Parts::No), (false, false, Parts::No)] {
        assert_eq!(parts_of(says, ready), wanted, "says {says}, ready {ready}");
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
