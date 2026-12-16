//! What the tip, the tray and the offer to compact say after each report of a run, as a Thread is told the reports one by one: the numbers hold where the agent says nothing of its
//! count, and a window with no count is not a count of nothing. Logic only, no window; nothing here pins a size, a colour or a gap of the look: the trays are compared with one another
//! and with what the one writer says of the same numbers.

use super::*;
use crate::chat_ui::compact_offer;

const MILLION: u64 = 1_000_000;

fn usage_of(used: u64, size: u64) -> chat::Usage {
    chat::Usage { used, size, cost: None }
}

fn said(used: u64, size: u64) -> chat::Event {
    chat::Event::Usage { used, size, cost: None }
}

fn paid(used: u64, size: u64, amount: f64) -> chat::Event {
    chat::Event::Usage { used, size, cost: Some(chat::Cost { amount, currency: "USD".into() }) }
}

/// The two figures over the bar for a count and a window that an agent said, as the one writer spells them (`2% full`, `23.3k / 1M tokens`).
fn figures_of(used: u64, size: u64) -> (Option<String>, Option<String>) {
    let percent = format!("{}%", used * 100 / size);
    (Some(tr_f!("{percent} full", percent = percent)), Some(tr_f!("{approx}{used} / {size} tokens", approx = "", used = chat::compact(used), size = chat::compact(size))))
}

/// What a Thread says of the context after it was told `event`: the tip and the tray, each made from what the log has (none while the agent has said nothing).
fn after(log: &mut chat::ChatLog, event: chat::Event) -> Option<(TipWords, Tray)> {
    log.apply(event);
    let usage = log.usage.as_ref()?;
    Some((tip_of(usage)?, tray_of(usage, None)))
}

#[test]
fn the_tip_and_the_tray_of_a_turn_say_the_same_at_every_request_that_begins() {
    // The order of a real run of Claude Code (`claude-2026-12-11-edit`): a count of nothing when each request begins, the count after it, and the cost with the update that ends the turn.
    let mut log = chat::ChatLog::default();
    let first = after(&mut log, said(23_339, MILLION)).expect("a count is a reading");
    // Mended to the new fact: the tray says the context in two figures over its bar, which are the numbers that the readout of the tip says, spelled by the same writer.
    assert_eq!((first.1.full.clone(), first.1.count.clone()), figures_of(23_339, MILLION));
    assert_eq!(after(&mut log, said(0, MILLION)).as_ref(), Some(&first), "the request that begins takes nothing back");
    let second = after(&mut log, said(24_717, MILLION)).expect("a reading");
    assert_ne!(second, first, "a count that is said is a change");
    assert_eq!(after(&mut log, said(0, MILLION)).as_ref(), Some(&second));
    let ended = after(&mut log, paid(24_828, MILLION, 0.325636)).expect("a reading");
    assert!(ended.1.rows.iter().any(|row| row.probe == "chat-usage-cost"), "the cost is said when it is said");
    // The next turn: a request that begins, and an update with no cost in it.
    assert_eq!(after(&mut log, said(0, MILLION)).as_ref(), Some(&ended));
    let next = after(&mut log, said(25_100, MILLION)).expect("a reading");
    assert!(next.1.rows.iter().any(|row| row.probe == "chat-usage-cost"), "what the session cost does not go while the turn runs: {:?}", next.1.rows);
    assert_eq!((next.1.full.clone(), next.1.count.clone()), figures_of(25_100, MILLION));
}

#[test]
fn a_window_that_the_agent_said_with_no_count_has_no_ring_until_a_count_is_said() {
    let mut log = chat::ChatLog::default();
    assert!(after(&mut log, chat::Event::Settings { items: Vec::new() }).is_none(), "nothing said, nothing shown");
    // Mended to the new fact: a window with no count in it was a ring that waited, with the tip `Not said by the agent yet`; that is an empty readout, and the ring and its tip are not made for it.
    assert!(after(&mut log, said(0, MILLION)).is_none(), "the window is said and no count is: no ring");
    // Agents that say the count of nothing all the while stay as they are; one that says a count is a ring that fills.
    assert!(after(&mut log, said(0, MILLION)).is_none());
    let (tip, tray) = after(&mut log, said(50_000, MILLION)).expect("a count");
    let counted = readout(&usage_of(50_000, MILLION));
    assert_eq!(Some(tip.head.as_str()), counted.as_deref());
    assert_eq!((tray.full.clone(), tray.count.clone()), figures_of(50_000, MILLION));
    assert_eq!(tray.note, None);
    assert!(tray.filled.is_some_and(|filled| filled > 0.0));
}

#[test]
fn what_a_session_cost_is_a_row_of_the_tray_even_where_the_count_is_not_said() {
    let mut log = chat::ChatLog::default();
    let (tip, tray) = after(&mut log, paid(0, MILLION, 0.31)).expect("a cost and a window");
    assert!(tray.rows.iter().any(|row| row.probe == "chat-usage-cost"));
    // Mended to the new fact: a window with no count has no share to say, so the cost is the headline of the tip (it was a line under `Not said by the agent yet`).
    assert!(tip.head.contains("0.31"), "{tip:?}");
}

#[test]
fn the_offer_to_compact_goes_by_the_count_that_was_held_and_not_by_the_request_that_begins() {
    let mut log = chat::ChatLog::default();
    let large = |log: &chat::ChatLog| compact_offer::large(log.usage.as_ref().map(|usage| usage.used), log.usage.as_ref().map(|usage| usage.size));
    log.apply(said(150_000, 200_000));
    assert!(large(&log));
    // A late update after the turn ended, and the first of the next one, say a count of nothing.
    log.apply(said(0, 200_000));
    assert!(large(&log), "the offer does not go because a request began");
    log.apply(chat::Event::User { text: "/compact".into(), queued: false, files: Vec::new() });
    log.apply(said(0, 200_000));
    log.apply(said(12_000, 200_000));
    assert!(!large(&log), "a compaction that was said is the count that comes after it");
}

#[test]
fn a_window_with_no_count_in_it_is_not_counted_and_a_count_makes_a_share_of_it() {
    let mut log = chat::ChatLog::default();
    log.apply(said(0, 200_000));
    let waits = log.usage.clone().expect("the window is said");
    assert!(!waits.counted());
    log.apply(said(50_000, 200_000));
    let counted = log.usage.clone().expect("a count is said");
    assert!(counted.counted());
    assert_eq!(counted.percent(), Some(25));
}
