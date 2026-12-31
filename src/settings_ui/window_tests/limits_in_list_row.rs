//! `Limits under tabs` (the second row of the plans' rows on the page of the agents, `limits_in_list`, b2837): one switch for the line of limits at the foot of the tab list. The row stands under
//! `Show what's left`, in the same card, before the Used block; a press on it picks the key the other way from what the file says; the page's search finds it by what it is about; and the key is
//! on until the file says off. The windows are GPUI's test platform: what an agent tells is the stand-in of `limits::told_in_test`, the answer of the switch is the thread's own, nothing is written.

use super::agent_list::{found, scrolled_to};
use super::agents_calm::open_more;
use super::*;
use crate::limits::{Pace, Part, Said};

fn part(percent: u32) -> Part {
    Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
}

/// What an agent told: the 5 hours and the week.
fn told(five: u32, week: u32) -> Said {
    Said { pools: Vec::new(), five: Some(part(five)), week: Some(part(week)), month: None, resets: None, old: None }
}

#[gpui_kit::test]
fn the_row_stands_under_the_row_of_the_bars_before_the_used_block_and_a_press_picks_the_key(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let _told = crate::testkit::limits::told_in_test("Codex", told(15, 33));
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Mended to the new fact (one card for each agent): the plans' rows and the Used block stand in the fold More of the page of the agents, which is opened first.
    open_more(cx, handle, &view);
    let boxes = scrolled_to(cx, handle, &view, "settings-limits-in-list");
    assert!(boxes.has("settings-limits-in-list") && boxes.has("settings-limits-left"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("settings-")).collect::<Vec<_>>());
    let (bars, row, used) = (boxes.at("settings-limits-left"), boxes.at("settings-limits-in-list"), boxes.at("card-usage-7d"));
    assert!(bars.bottom() <= row.y + 1.0, "under the switch of the bars, which it goes with: {bars:?} {row:?}");
    assert!(row.bottom() <= used.y + 1.0, "and before the Used block, which is about tokens and not about the plan: {row:?} {used:?}");
    click(cx, handle, "settings-limits-in-list");
    assert_eq!(*picked.borrow(), [Pick::LimitsInList(false)], "it is on as it comes, so a press turns it off");
}

#[gpui_kit::test]
fn with_the_key_off_the_press_picks_on_and_the_row_is_found_by_what_it_is_about(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let config = Config::parse("limits_in_list = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "settings-limits-in-list");
    click(cx, handle, "settings-limits-in-list");
    assert_eq!(*picked.borrow(), [Pick::LimitsInList(true)], "off in the file: a press turns it on");
    for words in ["tab list", "foot", "meter"] {
        let hits = found(cx, handle, &view, words);
        assert!(hits.iter().any(|hit| hit.ends_with(subscriptions_page::IN_LIST)), "`{words}` finds the row: {hits:?}");
    }
}

#[gpui_kit::test]
fn the_row_is_searched_as_one_row_of_the_page(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let searchable = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    assert_eq!(searchable.iter().filter(|(title, ..)| *title == subscriptions_page::IN_LIST).count(), 1, "one row, listed once");
}

#[test]
fn the_key_is_on_by_default_and_a_pick_writes_it_both_ways() {
    assert!(Config::default().limits_in_list);
    assert!(Config::parse("").unwrap().limits_in_list);
    assert!(!Config::parse("limits_in_list = false\n").unwrap().limits_in_list);
    for on in [true, false] {
        let text = crate::config_edit::apply("", &Pick::LimitsInList(on).changes()).expect("a flat key can be written");
        assert!(text.contains(&format!("limits_in_list = {on}")), "{text}");
        assert_eq!(Config::parse(&text).unwrap().limits_in_list, on);
    }
}
