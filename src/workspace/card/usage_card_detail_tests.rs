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

#[gpui_kit::test]
fn the_plan_of_codex_alone_has_the_sign_that_asks_again_and_what_codex_says_is_there_at_once_and_the_plan_of_claude_code_has_none(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    let now = crate::limits::now();
    let window = |used: f32, after: i64| crate::limits::Window { used, resets_at: now + after };
    let said = crate::limits::Limits { five_hour: Some(window(20.0, 3600)), week: Some(window(40.0, 4 * 86_400)), month: Some(window(8.0, 20 * 86_400)), seen_at: now, plan: None };
    let _answer = crate::limits::answer_in_test(Ok(said));
    let _guard = crate::probe::lock_window();
    let (handle, _host) = opened(cx, &Layout::new((1280.0, 1200.0)), |_| {});
    click(cx, handle, "card-", "card-limits-claude");
    settle(cx, handle);
    let claude = names(cx, handle);
    assert!(claude.contains(&"card-limits-detail-head-title".to_string()), "the plan of Claude Code alone: {claude:?}");
    assert!(!claude.contains(&"card-limits-detail-refresh".to_string()), "Claude Code tells its limits in its status line and has nothing to ask: {claude:?}");
    click(cx, handle, "card-", "card-limits-back");
    settle(cx, handle);
    click(cx, handle, "card-", "card-limits-codex");
    settle(cx, handle);
    let before = names(cx, handle);
    assert!(before.contains(&"card-limits-detail-refresh".to_string()), "the plan of Codex has the sign, next to the way back: {before:?}");
    assert!(before.contains(&"card-limits-detail-1".to_string()) && !before.contains(&"card-limits-detail-2".to_string()), "two windows were told: {before:?}");
    click(cx, handle, "card-", "card-limits-detail-refresh");
    settle(cx, handle);
    let after = names(cx, handle);
    assert!(after.contains(&"card-limits-detail-2".to_string()), "what Codex said when it was asked has a month, and the card has a block for it: {after:?}");
    assert!(after.contains(&"card-limits-detail-refresh".to_string()) && after.contains(&"card-limits-back".to_string()), "the sign and the way back are still there: {after:?}");
}
