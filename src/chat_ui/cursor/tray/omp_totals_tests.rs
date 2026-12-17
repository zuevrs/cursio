//! What the tray says for an agent whose context is only totals until it is asked, omp's: the totals as it said them, ONE action that asks for more and no sentence about what is missing, the parts it named once it
//! has been asked, drawn in the hues that belong to them, and the totals again, with the way to update, where the breakdown is from before the last message. Logic only, no window; nothing here pins a size, a
//! colour or a gap of the look.

use super::*;
use crate::chat::parts::{Category, Held, Known, Measure, Scope, Snapshot, Source};
use std::sync::Arc;

const ASKS: Parts = Parts::Row { wait: None };

/// The owner's omp: 14.5k tokens in a window of 1,048,576, which is 1 per cent of it.
fn totals() -> chat::Usage {
    chat::Usage { used: 14_500, size: 1_048_576, cost: None }
}

fn part(id: &str, name: &str, tokens: u64) -> Category {
    Category { id: id.into(), name: name.into(), tokens: Some(tokens), measure: Measure::Estimated, items: Vec::new() }
}

/// What omp said when it was asked what its context is made of: the parts that every agent has and its own slice, `System context`.
fn from_omp(fresh: Fresh) -> Held {
    let categories = vec![
        part(Known::SYSTEM_PROMPT, "System prompt", 4_500),
        part(Known::TOOLS, "System tools", 9_800),
        part("x-system-context", "System context", 1_200),
        part(Known::CONVERSATION, "Messages", 27_300),
    ];
    Held { snapshot: Arc::new(Snapshot { source: Source::OmpContext, scope: Scope::Window, window: Some(1_048_576), free: Some(1_000_000), categories, ..Snapshot::default() }), fresh }
}

fn tray_of_omp(held: Option<&Held>, door: Parts, look: Look) -> Tray {
    tray_with(&totals(), None, None, Seeing { held, who: "omp", door, look })
}

#[test]
fn omp_that_has_said_its_totals_has_them_as_it_said_them_and_one_action_that_asks_for_more() {
    let tray = tray_of_omp(None, ASKS, Look::Idle);
    assert_eq!(tray.full, Some(tr_f!("{percent} full", percent = "1%")));
    assert_eq!(tray.count, Some(tr_f!("{approx}{used} / {size} tokens", approx = "", used = "14.5k", size = "1M")));
    assert!(tray.parts.is_none(), "nothing is drawn that omp did not say");
    assert_eq!(tray.gap, Some(Gap::NotAsked));
    assert!(Gap::NotAsked.is_only_a_link(), "the action is the whole of the line: no sentence about what is missing stands beside it");
    assert_eq!(Gap::NotAsked.ask(), Some(tr!("Get breakdown")));
}

#[test]
fn every_other_reason_for_having_no_parts_says_something_that_a_link_cannot() {
    for gap in [Gap::Totals, Gap::Older, Gap::Asking, Gap::Failed] {
        assert!(!gap.is_only_a_link(), "{gap:?} has its sentence");
    }
}

#[test]
fn the_parts_omp_named_are_drawn_each_in_the_hue_that_belongs_to_it() {
    let held = from_omp(Fresh::Current);
    let tray = tray_of_omp(Some(&held), ASKS, Look::Idle);
    assert_eq!(tray.gap, None, "there is no gap where there are parts");
    let parts = tray.parts.expect("parts from now are drawn");
    let ids: Vec<&str> = parts.legs.iter().map(|leg| leg.id.as_str()).collect();
    for id in [Known::SYSTEM_PROMPT, Known::TOOLS, "x-system-context", Known::CONVERSATION] {
        assert!(ids.contains(&id), "{id} has a row: {ids:?}");
    }
    // A hue belongs to the part and not to the place it stands in: the same part has the same hue beside any others, and omp's own slice is none of the eight.
    let beside_the_others = hues(&ids);
    for (at, id) in ids.iter().enumerate() {
        assert_eq!(hues(&[*id])[0], beside_the_others[at], "{id}");
    }
    assert!(!beside_the_others.iter().skip(1).any(|hue| *hue == beside_the_others[0]), "no two rows are alike: {ids:?}");
    assert_eq!(parts.legs.iter().map(|leg| leg.tokens).sum::<u64>(), parts.used, "no part is counted twice and none is left out of the sum");
    assert!(parts.caption.contains("/context"), "the line under the legend says where the figures are from: {}", parts.caption);
}

#[test]
fn a_report_from_before_the_last_message_is_not_drawn_and_the_totals_stay_what_omp_said() {
    let held = from_omp(Fresh::Older);
    let older = tray_of_omp(Some(&held), ASKS, Look::Idle);
    assert!(older.parts.is_none(), "an old report is not a legend");
    assert_eq!(older.gap, Some(Gap::Older));
    assert_eq!(Gap::Older.ask(), Some(tr!("Update")));
    let bare = tray_of_omp(None, ASKS, Look::Idle);
    assert_eq!((older.full, older.count, older.filled), (bare.full, bare.count, bare.filled), "the figures are what omp said last, with or without a report from before");
}

#[test]
fn a_question_that_is_out_is_said_and_one_that_came_to_nothing_can_be_asked_again() {
    let asking = tray_of_omp(None, ASKS, Look::Asking);
    assert_eq!((asking.gap, Gap::Asking.ask()), (Some(Gap::Asking), None), "it is not asked twice");
    let failed = tray_of_omp(None, ASKS, Look::Failed);
    assert_eq!((failed.gap, Gap::Failed.ask()), (Some(Gap::Failed), Some(tr!("Try again"))));
    for tray in [&asking, &failed] {
        assert_eq!((tray.full.clone(), tray.count.clone()), (tray_of_omp(None, ASKS, Look::Idle).full, tray_of_omp(None, ASKS, Look::Idle).count), "the totals do not move with the question");
    }
}

#[test]
fn an_agent_that_gives_totals_only_has_the_same_figures_and_no_action() {
    let omp = tray_of_omp(None, ASKS, Look::Idle);
    for who in ["Codex", "Gemini CLI"] {
        let tray = tray_with(&totals(), None, None, Seeing { held: None, who, door: Parts::No, look: Look::Idle });
        assert_eq!(tray.gap, Some(Gap::Totals), "{who}");
        assert_eq!((tray.full.clone(), tray.count.clone()), (omp.full.clone(), omp.count.clone()), "{who}: a number is spelled one way whoever said it");
    }
    assert_eq!(Gap::Totals.ask(), None, "there is nothing to ask of an agent that has no command for it");
}
