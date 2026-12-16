//! `Show what's left` (the first of the plans' rows on the page of the agents, `limits_left`, b2780): one switch that every bar of a plan follows. The row stands before the Used block, and a press on it picks the key
//! (the other way when the file says on). With it on every place that says a plan says what is left (the block of the card: the last test here; the tests of the foot and of the line under the field).
//! The windows are GPUI's test platform: the answer of the switch is the thread's own, and nothing is written.

use super::agent_list::scrolled_to;
use super::agents_calm::open_more;
use super::*;
use crate::limits::{Pace, Part};

fn part(percent: u32) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
}

#[gpui_kit::test]
fn the_row_stands_before_the_used_block_and_a_press_picks_the_key(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Mended to the new fact (one card for each agent): the plans' rows and the Used block stand in the fold More of the page of the agents, which is opened first.
    open_more(cx, handle, &view);
    let boxes = scrolled_to(cx, handle, &view, "settings-limits-left");
    assert!(boxes.has("settings-limits-left"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("settings-") || name.starts_with("card-")).collect::<Vec<_>>());
    // Mended to the new fact (the plans left Settings): the card of a plan that the row stood after is not there.
    let (switch, used) = (boxes.at("settings-limits-left"), boxes.at("card-usage-7d"));
    assert!(switch.bottom() <= used.y + 1.0, "the row stands before the Used block, which is about tokens and not about the plan: {switch:?} {used:?}");
    click(cx, handle, "settings-limits-left");
    assert_eq!(*picked.borrow(), [Pick::LimitsLeft(true)], "the file said off, so a press turns it on");
}

#[gpui_kit::test]
fn with_the_key_on_the_press_picks_off_and_the_row_is_found_by_its_words(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let config = Config::parse("limits_left = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "settings-limits-left");
    click(cx, handle, "settings-limits-left");
    assert_eq!(*picked.borrow(), [Pick::LimitsLeft(false)], "on in the file: a press turns it off");
    for words in ["what is left", "remaining"] {
        let hits = super::agent_list::found(cx, handle, &view, words);
        assert!(hits.iter().any(|hit| hit.contains("Show what's left")), "`{words}` finds the row: {hits:?}");
    }
}

#[gpui_kit::test]
fn the_sentence_of_the_row_says_what_it_does_and_its_title_is_in_no_other_row(cx: &mut TestAppContext) {
    assert_eq!(subscriptions_page::SHOW_LEFT, "Show what's left");
    assert!(subscriptions_page::SHOW_LEFT_ABOUT.contains("left") && subscriptions_page::SHOW_LEFT_ABOUT.contains("used"), "{}", subscriptions_page::SHOW_LEFT_ABOUT);
    let (_guard, _handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let searchable = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    assert_eq!(searchable.iter().filter(|(title, ..)| *title == subscriptions_page::SHOW_LEFT).count(), 1, "searched as one row");
}

/// MENDED to the new fact: a block of the card said both numbers (`42% used` over `58% remaining`); it says ONE, the one that its bar's fill says, so that a window is never two figures that can be read
/// as two things.
#[test]
fn a_block_says_one_figure_what_is_used_and_where_left_is_asked_for_what_is_left() {
    let block = |percent: u32, left: bool| crate::controls::limits_card::block_words(&part(percent), left);
    assert_eq!(block(42, false), "42% used");
    assert_eq!(block(42, true), "58% left");
    for percent in [0, 1, 99, 100] {
        assert_eq!(block(percent, true), format!("{}% left", 100 - percent), "{percent}");
        assert_eq!(block(percent, false), format!("{percent}% used"), "{percent}");
    }
}
