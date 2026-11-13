//! A press on a group of `Plan limits` in the card of the Usage foot opens the plan of that agent alone, as the card that the Thread's chip opens draws it
//! (`controls::limits_card`), and the sign at its head goes back to the sections (`design39_rich_cards_modes_limits_hover`).

use super::panel_foot_tests::{Layout, Scaled, told};
use super::usage_card_tests::{opened, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, "card-")
}

#[gpui_kit::test]
fn a_press_on_a_group_of_limits_opens_that_agents_plan_alone_and_the_back_sign_brings_the_sections_again(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    let _guard = crate::probe::lock_window();
    let (handle, _host) = opened(cx, &Layout::new((1280.0, 1200.0)), |_| {});
    let at_rest = names(cx, handle);
    assert!(at_rest.contains(&"card-limits-claude".to_string()) && at_rest.contains(&"card-limits-codex".to_string()), "both groups stand in the card: {at_rest:?}");
    assert!(!at_rest.contains(&"card-limits-detail".to_string()), "the sections come first: {at_rest:?}");
    click(cx, handle, "card-", "card-limits-codex");
    settle(cx, handle);
    let alone = names(cx, handle);
    assert!(alone.contains(&"card-limits-detail".to_string()) && alone.contains(&"card-limits-detail-head-title".to_string()), "the plan of the agent is drawn: {alone:?}");
    assert!(alone.contains(&"card-limits-detail-0".to_string()) && alone.contains(&"card-limits-detail-1".to_string()), "a block for each window the agent told: {alone:?}");
    assert!(!alone.contains(&"card-limits-claude".to_string()), "the other agent's group is gone: the plan of one agent stands alone: {alone:?}");
    click(cx, handle, "card-", "card-limits-back");
    settle(cx, handle);
    let back = names(cx, handle);
    assert!(back.contains(&"card-limits-claude".to_string()) && back.contains(&"card-limits-codex".to_string()), "the sections are back: {back:?}");
    assert!(!back.contains(&"card-limits-detail".to_string()), "and the plan alone is gone: {back:?}");
}
