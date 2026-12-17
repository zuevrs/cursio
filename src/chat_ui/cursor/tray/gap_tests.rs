//! What the tray says of the context where the Thread has the parts of it and where it has none, and why: logic only, no window. The figures over the bar are of the parts where there are some from
//! now and of what the agent said where there are not, the legend is drawn only for parts that are from now, and a Thread that has none says in words why, with a link only where something can be
//! asked. Nothing here pins a size, a colour or a gap of the look.

use super::*;
use crate::chat::parts::{Category, Held, Known, Measure, Snapshot, Source};
use std::sync::Arc;

fn usage(used: u64, size: u64) -> chat::Usage {
    chat::Usage { used, size, cost: None }
}

/// The eight parts of the owner's reference, 253,200 tokens in a window of 300 thousand, as Claude Code said them.
fn owner(window: Option<u64>, fresh: Fresh) -> Held {
    let said = [
        (Known::SYSTEM_PROMPT, "System prompt", 2_000),
        (Known::TOOLS, "System tools", 7_200),
        (Known::RULES, "Memory files", 5_700),
        (Known::SKILLS, "Skills", 5_900),
        (Known::MCP, "MCP tools", 6_500),
        (Known::SUBAGENTS, "Custom agents", 2_000),
        (Known::SUMMARIZED, "Summary", 11_600),
        (Known::CONVERSATION, "Messages", 212_300),
    ];
    let categories = said.iter().map(|(id, name, tokens)| Category { id: (*id).into(), name: (*name).into(), tokens: Some(*tokens), measure: Measure::Estimated, items: Vec::new() }).collect();
    Held { snapshot: Arc::new(Snapshot { source: Source::ClaudeContext, window, categories, ..Snapshot::default() }), fresh }
}

fn row_of<'a>(tray: &'a Tray, probe: &str) -> Option<&'a Row> {
    tray.rows.iter().find(|row| row.probe == probe)
}

const ASKS: Parts = Parts::Row { wait: None };

#[test]
fn a_tray_has_no_parts_for_one_of_five_reasons_and_each_is_said() {
    // (parts drawn, parts from before, the door, the look) -> why there are none
    let table = [
        (false, false, Parts::No, Look::Idle, Some(Gap::Totals)),
        (false, true, Parts::No, Look::Idle, Some(Gap::Older)),
        (false, false, ASKS, Look::Idle, Some(Gap::NotAsked)),
        (false, true, ASKS, Look::Idle, Some(Gap::Older)),
        (false, false, ASKS, Look::Asking, Some(Gap::Asking)),
        (false, false, ASKS, Look::Failed, Some(Gap::Failed)),
        (true, false, ASKS, Look::Idle, None),
        (true, true, Parts::No, Look::Failed, None),
    ];
    for (has, older, door, look, gap) in table {
        assert_eq!(gap_of(has, older, door, look), gap, "has {has}, older {older}, {door:?}, {look:?}");
    }
}

#[test]
fn only_a_gap_that_can_be_mended_has_a_link_and_the_link_says_what_it_does() {
    assert_eq!(Gap::Totals.ask(), None, "an agent that says no more has nothing to be asked");
    assert_eq!(Gap::Asking.ask(), None, "a question that is out is not asked twice");
    assert_eq!(Gap::NotAsked.ask(), Some(tr!("Get breakdown")));
    assert_eq!(Gap::Older.ask(), Some(tr!("Update")));
    assert_eq!(Gap::Failed.ask(), Some(tr!("Try again")));
    let words: Vec<String> = [Gap::Totals, Gap::NotAsked, Gap::Older, Gap::Asking, Gap::Failed].into_iter().map(Gap::words).collect();
    for (at, one) in words.iter().enumerate() {
        assert!(!one.is_empty() && words.iter().skip(at + 1).all(|other| other != one), "each reason has words of its own: {words:?}");
    }
}

#[test]
fn parts_from_now_are_the_scale_of_the_figures_the_bar_and_what_is_left() {
    let held = owner(Some(300_000), Fresh::Current);
    // The ring says something else (the agent's last report); what the parts say is what the tray draws, in one scale.
    let tray = tray_with(&usage(250_000, 300_000), None, None, Seeing { held: Some(&held), who: "Claude Code", door: ASKS, look: Look::Idle });
    let parts = tray.parts.as_ref().expect("parts from now are drawn");
    assert_eq!((parts.used, parts.track), (253_200, 300_000));
    assert_eq!(tray.gap, None);
    assert_eq!(tray.full, Some(tr_f!("{percent} full", percent = "84%")));
    assert_eq!(tray.count, Some(tr_f!("{approx}{used} / {size} tokens", approx = "~", used = chat::compact(253_200), size = chat::compact(300_000))), "an estimate says so with a mark before it");
    let left = row_of(&tray, "chat-usage-left").expect("what is left is said");
    assert_eq!((left.tokens, left.value.as_str()), (Some(46_800), chat::compact(46_800).as_str()));
    assert_eq!(parts.legs.iter().map(|leg| leg.tokens).sum::<u64>(), parts.used, "no part is counted twice and none is left out of the sum");
}

#[test]
fn parts_from_before_the_last_message_are_not_drawn_against_figures_that_moved_on() {
    let held = owner(Some(300_000), Fresh::Older);
    let tray = tray_with(&usage(260_000, 300_000), None, None, Seeing { held: Some(&held), who: "Claude Code", door: ASKS, look: Look::Idle });
    assert!(tray.parts.is_none(), "an old breakdown is not a legend");
    assert_eq!(tray.gap, Some(Gap::Older));
    let totals = tray_of(&usage(260_000, 300_000), None);
    assert_eq!((tray.full.clone(), tray.count.clone()), (totals.full, totals.count), "the figures are what the agent said last");
    assert!(!tray.count.as_deref().unwrap_or_default().contains('~'), "what the agent counted is not an estimate of Cursio's");
}

#[test]
fn where_there_are_no_parts_the_totals_are_what_the_agent_said_and_nothing_is_added() {
    let seen = |door, look| tray_with(&usage(80_000, 100_000), None, None, Seeing { held: None, who: "Codex", door, look });
    let totals = seen(Parts::No, Look::Idle);
    assert_eq!((totals.parts.is_some(), totals.gap), (false, Some(Gap::Totals)));
    assert_eq!(totals.full, Some(tr_f!("{percent} full", percent = "80%")));
    assert_eq!(totals.count, Some(tr_f!("{approx}{used} / {size} tokens", approx = "", used = chat::compact(80_000), size = chat::compact(100_000))));
    assert_eq!(totals.filled, Some(0.8));
    assert_eq!(seen(ASKS, Look::Idle).gap, Some(Gap::NotAsked));
    assert_eq!(seen(ASKS, Look::Asking).gap, Some(Gap::Asking));
    assert_eq!(seen(ASKS, Look::Failed).gap, Some(Gap::Failed));
}

#[test]
fn a_window_the_parts_do_not_say_is_the_rings_and_where_neither_says_it_the_count_stands_alone() {
    let held = owner(None, Fresh::Current);
    let seeing = Seeing { held: Some(&held), who: "Claude Code", door: ASKS, look: Look::Idle };
    let with_ring = tray_with(&usage(250_000, 300_000), None, None, seeing);
    assert_eq!(with_ring.parts.as_ref().and_then(|parts| parts.window), Some(300_000), "the ring's window is the agent's own and the bar is put against it");
    let alone = tray_with(&usage(250_000, 0), None, None, seeing);
    assert_eq!(alone.full, None, "no window, no share of it");
    assert_eq!(alone.count, Some(tr_f!("{approx}{used} tokens", approx = "~", used = chat::compact(253_200))));
    assert!(row_of(&alone, "chat-usage-left").is_none(), "no window, nothing is left of it");
}

#[test]
fn a_rest_that_reads_as_the_window_is_not_a_row_of_the_tray_and_any_other_is() {
    let left = |used: u64, size: u64| tray_of(&usage(used, size), None).rows.iter().find(|row| row.probe == "chat-usage-left").map(|row| (row.tokens, row.value.clone()));
    // The owner's omp: 14.5k of 1,048,576 leaves 1,034,076, and `1M left` under `14.5k / 1M tokens` says that nothing is used.
    assert_eq!(left(14_500, 1_048_576), None);
    // Codex's 253.2k of 300k leaves a rest that is its own figure, and the same row is said as before.
    assert_eq!(left(253_200, 300_000), Some((Some(46_800), chat::compact(46_800))));
    assert_eq!(left(14_500, 1_000_000), Some((Some(985_500), chat::compact(985_500))), "the window of a million has a rest of its own");
    // What the tray draws besides the row is as it was: the figures and the bar still put the count against the window.
    let said = tray_of(&usage(14_500, 1_048_576), None);
    assert_eq!((said.full.is_some(), said.count.is_some(), said.filled.is_some()), (true, true, true));
}
