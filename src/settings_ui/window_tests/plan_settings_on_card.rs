//! Where the three settings of the plans stand (`Show what's left`, `Limits under tabs`, `Task budget`): at the end of the plan part of the card of an agent that tells a plan, and in the fold More of
//! the page of the agents only where no agent does; and a door that goes to one of them opens a card that holds it. Nothing here pins a size, a colour or a word: where a row is, what it is called to
//! a script and which card a door opens. The stores are folders of the tests' own and no program is run.

use super::accounts_page::{four_accounts, open_card, the_page};
use super::agent_list::{back_to_the_list, scrolled_to};
use super::agents_calm::open_more;
use super::*;
use crate::limits::{Pace, Part, Said};
use crate::settings_ui::subscriptions_page::{IN_LIST, SHOW_LEFT, TASK_BUDGET};
use crate::testkit::atomic_file::kit;

/// What an agent told of its windows: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    let part = |percent: u32| Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() };
    Said { pools: Vec::new(), five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
}

/// The name that a script knows the row of a setting by where it stands in the plan part of a card.
fn on_the_card(title: &str) -> String {
    format!("agent-page-plan-setting-{}", crate::probe::slug(title, || "row".to_string()))
}

#[gpui_kit::test]
fn the_three_settings_stand_one_under_the_other_after_the_plan_of_a_card_that_tells_one(cx: &mut TestAppContext) {
    let base = kit::folder("plan-settings-on-card");
    four_accounts(&base, crate::limits::now());
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(15, 33));
    let (_guard, handle, view) = the_page(cx, &base);
    assert!(cx.update(|cx| view.read(cx).plan_settings_on_cards()), "an agent told its plan, so the cards hold the settings");
    let boxes = drawn(cx, handle);
    let (frame, plan) = (boxes.at("agent-page-frame-plan"), boxes.at("agent-page-plan"));
    let mut above = plan.bottom();
    for title in [SHOW_LEFT, IN_LIST, TASK_BUDGET] {
        let name = on_the_card(title);
        assert!(boxes.has(&name), "{title} is on the card: {:?}", boxes.0.keys().filter(|key| key.starts_with("agent-page-plan")).collect::<Vec<_>>());
        let spot = boxes.at(&name);
        assert!(spot.y >= above - 1.0 && spot.bottom() <= frame.bottom() + 1.0, "{title} stands in the plan part, under what comes before it: {spot:?} in {frame:?}");
        above = spot.bottom();
    }
    // A card that tells no plan has no part for them.
    open_card(cx, handle, &view, "omp");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-page-frame-plan") && !boxes.has(&on_the_card(SHOW_LEFT)), "omp told nothing: {:?}", boxes.0.keys().filter(|key| key.starts_with("agent-page")).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn where_no_agent_tells_a_plan_the_three_settings_stay_in_more_and_no_card_has_them(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    assert!(!cx.update(|cx| view.read(cx).plan_settings_on_cards()), "no agent told a plan");
    open_more(cx, handle, &view);
    let boxes = scrolled_to(cx, handle, &view, "settings-limits-left");
    for name in ["settings-limits-left", "settings-limits-in-list"] {
        assert!(boxes.has(name), "{name} is in More: {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-")).collect::<Vec<_>>());
    }
    assert!(!boxes.0.keys().any(|key| key.starts_with("agent-page-plan-setting-")), "and none is drawn on a card: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_door_to_one_of_the_three_leaves_a_card_that_has_no_plan_for_one_that_has(cx: &mut TestAppContext) {
    let base = kit::folder("plan-settings-door");
    four_accounts(&base, crate::limits::now());
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(15, 33));
    let (_guard, handle, view) = the_page(cx, &base);
    for title in [SHOW_LEFT, IN_LIST, TASK_BUDGET] {
        open_card(cx, handle, &view, "omp");
        assert!(said(cx, &view).contains("picked: omp"), "the card of omp is open: {}", said(cx, &view));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_for_row(tr!(title), window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("picked: claude"), "{title}: the door goes to the card that has the plan part: {}", said(cx, &view));
        assert!(boxes.has(&on_the_card(title)), "{title} is drawn there");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The title of the part in More, as a script knows it.
const PLAN_PART_TITLE: &str = "settings-part-usage-and-limits";

#[gpui_kit::test]
fn the_title_of_usage_and_limits_stands_in_more_where_a_row_is_under_it_though_the_cards_hold_the_settings(cx: &mut TestAppContext) {
    let base = kit::folder("plan-part-title-here");
    four_accounts(&base, crate::limits::now());
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(15, 33));
    let (_guard, handle, view) = the_page(cx, &base);
    assert!(cx.update(|cx| view.read(cx).plan_settings_on_cards()), "an agent told its plan, so the cards hold the settings");
    back_to_the_list(cx, handle);
    // A Computer that is not this one: the line that says the plans are read here only stands under the title, and it is the one row the part has in More.
    let place = crate::spend_read::Source { place: Some("studio".to_string()), ..Default::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_subscriptions(place, false, cx))).expect("the window is open");
    open_more(cx, handle, &view);
    let boxes = scrolled_to(cx, handle, &view, PLAN_PART_TITLE);
    assert!(boxes.has(PLAN_PART_TITLE), "a row stands under the title: {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-part-")).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_title_of_usage_and_limits_is_not_drawn_where_the_cards_hold_every_row_of_the_part(cx: &mut TestAppContext) {
    let base = kit::folder("plan-part-title");
    four_accounts(&base, crate::limits::now());
    let _told = crate::testkit::limits::told_in_test("Claude Code", told(15, 33));
    let (_guard, handle, view) = the_page(cx, &base);
    assert!(cx.update(|cx| view.read(cx).plan_settings_on_cards()), "an agent told its plan, so the cards hold the settings and More has no row of this part");
    back_to_the_list(cx, handle);
    open_more(cx, handle, &view);
    // The part after it is drawn, so a title that is not in the boxes is not drawn and has not only gone out of the window.
    let boxes = scrolled_to(cx, handle, &view, "settings-part-your-agents");
    assert!(boxes.has("settings-part-your-agents"), "the part after it is in sight: {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-part-")).collect::<Vec<_>>());
    assert!(!boxes.has(PLAN_PART_TITLE), "a title with no row under it is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-part-")).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&base);
}
