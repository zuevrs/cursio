//! `Show what is left` (the row of the Subscriptions page, `limits_left`, b2780): one switch that every bar of a plan follows. The row stands after the cards of the plans and before the Used
//! block, a press on it picks the key (the other way when the file says on), and with it on the plans' cards say what is left: the line of `describe` carries the figures as the bars say them.
//! The windows are GPUI's test platform: what an agent tells is the stand-in of `limits::told_in_test`, the answer of the switch is the thread's own, and nothing is written.

use super::agent_list::scrolled_to;
use super::*;
use crate::limits::{self, Pace, Part, Said};

fn part(percent: u32) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
}

/// What an agent told: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    Said { five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
}

/// The line of the page's dump that says what an agent told.
fn plan_line(cx: &mut TestAppContext, view: &Entity<SettingsView>, agent: &str) -> String {
    said(cx, view).lines().find(|line| line.trim_start().starts_with(&format!("subscription: {agent}:"))).unwrap_or("no line").trim().to_string()
}

#[gpui_kit::test]
fn the_row_stands_after_the_cards_and_before_the_used_block_and_a_press_picks_the_key(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = scrolled_to(cx, handle, &view, "settings-limits-left");
    assert!(boxes.has("settings-limits-left"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("settings-") || name.starts_with("card-")).collect::<Vec<_>>());
    let (card, switch, used) = (boxes.at("card-subscriptions-codex"), boxes.at("settings-limits-left"), boxes.at("card-usage-7d"));
    assert!(card.bottom() <= switch.y + 1.0, "after the card of the plan: {card:?} {switch:?}");
    assert!(switch.bottom() <= used.y + 1.0, "and before the Used block, which is about tokens and not about the plan: {switch:?} {used:?}");
    click(cx, handle, "settings-limits-left");
    assert_eq!(*picked.borrow(), [Pick::LimitsLeft(true)], "the file said off, so a press turns it on");
}

#[gpui_kit::test]
fn with_the_key_on_the_press_picks_off_and_the_row_is_found_by_its_words(cx: &mut TestAppContext) {
    let config = Config::parse("limits_left = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &config);
    let (picked, _listening) = listen(cx, &view);
    scrolled_to(cx, handle, &view, "settings-limits-left");
    click(cx, handle, "settings-limits-left");
    assert_eq!(*picked.borrow(), [Pick::LimitsLeft(false)], "on in the file: a press turns it off");
    for words in ["what is left", "remaining"] {
        let hits = super::agent_list::found(cx, handle, &view, words);
        assert!(hits.iter().any(|hit| hit.contains("Show what is left")), "`{words}` finds the row: {hits:?}");
    }
}

#[gpui_kit::test]
fn with_the_switch_on_the_cards_of_the_plans_say_what_is_left_and_off_what_is_used(cx: &mut TestAppContext) {
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    drawn(cx, handle);
    assert_eq!(plan_line(cx, &view, "Codex"), "subscription: Codex: 5h 15%, week 33%, month -", "as it always was");
    // The window takes the key as the shell does when the pick is written: the answer of the bars changes, and the page is drawn again.
    limits::set_showing_left(true);
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).unwrap();
    let boxes = drawn(cx, handle);
    assert_eq!(plan_line(cx, &view, "Codex"), "subscription: Codex: 5h 85%, week 67%, month - shown-as-left", "the figures that the bars say, and that they say what is left");
    assert!(boxes.has("card-subscriptions-codex-0-used") && boxes.has("card-subscriptions-codex-0-bar") && boxes.has("card-subscriptions-codex-0-left"), "the block has its three parts either way");
    limits::set_showing_left(false);
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).unwrap();
    drawn(cx, handle);
    assert_eq!(plan_line(cx, &view, "Codex"), "subscription: Codex: 5h 15%, week 33%, month -");
}

#[gpui_kit::test]
fn the_sentence_of_the_row_says_what_it_does_and_its_title_is_in_no_other_row(cx: &mut TestAppContext) {
    assert_eq!(subscriptions_page::SHOW_LEFT, "Show what is left");
    assert!(subscriptions_page::SHOW_LEFT_ABOUT.contains("left") && subscriptions_page::SHOW_LEFT_ABOUT.contains("used"), "{}", subscriptions_page::SHOW_LEFT_ABOUT);
    let (_guard, _handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let searchable = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert_eq!(searchable.iter().filter(|(title, ..)| *title == subscriptions_page::SHOW_LEFT).count(), 1, "searched as one row");
}

/// A block of the card says both numbers either way: the head is what the bar's fill says.
#[test]
fn a_block_says_what_is_used_over_what_remains_and_where_left_is_asked_for_what_is_left_over_what_is_used() {
    let block = |percent: u32, left: bool| crate::controls::limits_card::block_words(&part(percent), left);
    assert_eq!(block(42, false), ("42% used".to_string(), "58% remaining".to_string()), "as it always was");
    assert_eq!(block(42, true), ("58% left".to_string(), "42% used".to_string()));
    for percent in [0, 1, 99, 100] {
        let (head, foot) = block(percent, true);
        assert_eq!((head, foot), (format!("{}% left", 100 - percent), format!("{percent}% used")), "{percent}");
    }
}
