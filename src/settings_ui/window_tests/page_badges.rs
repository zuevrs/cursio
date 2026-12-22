//! The number on a page of the list of pages (b3524, `count_badge.rs`, after Rex Beta's count badge on a cell of its settings list): the pages that have something to look at say how many things, the others say nothing,
//! the badge is drawn within the row of its page in the wide list and within the chip of its page in a narrow window, and a search takes it away (the row says how many settings were found then).

use super::agents_update::newer;
use super::welcome_settings::narrow;
use super::*;
use crate::vendors::VendorId;

/// The window is told what the daily look found and what the system said of the keys, as the window does when the page is opened: a newer Cursio or not, this many agents that have a newer version, this many lines of trouble with the keys.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, app: bool, agents: usize, keys: usize) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = app.then(|| ("0.1.0-alpha.99".to_string(), "https://github.com/zuevrs/cursio/releases/latest".to_string()));
            view.about.agents = vec![newer(VendorId::Claude, "2.1.2", "2.1.9"); agents];
            view.trouble = (0..keys).map(|ix| format!("the key {ix} was not taken")).collect();
            cx.notify();
        })
    });
}

/// How many things each page says, the pages that say none left out, by the name that a script knows the page by.
fn looks(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> std::collections::BTreeMap<String, usize> {
    cx.update(|cx| Page::ALL.iter().map(|page| (page.name(), view.read(cx).looks_wanted(*page))).filter(|(_, count)| *count > 0).collect())
}

/// What `looks` is expected to say, written as a list.
fn want(list: &[(&str, usize)]) -> std::collections::BTreeMap<String, usize> {
    list.iter().map(|(name, count)| (name.to_string(), *count)).collect()
}

/// The names of the badges that a frame drew.
fn badges(boxes: &Drawn) -> Vec<String> {
    boxes.0.keys().filter(|name| name.starts_with("page-") && name.ends_with("-badge")).cloned().collect()
}

#[gpui_kit::test]
fn each_page_with_something_to_look_at_counts_it_and_the_others_count_none(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    assert!(looks(cx, &view).is_empty(), "nothing was found: no page counts anything");
    told(cx, &view, true, 2, 3);
    // MENDED to the new fact: one fact is counted in ONE place. A newer Cursio and two agents with a newer version are the three of the Updates page; the line on General and the block of an agent on the Agents page say
    // it in a word and carry no number, and the fold that holds the Updates page says the same three while it is shut.
    assert_eq!(looks(cx, &view), want(&[("updates", 3), ("shortcuts", 3)]), "a newer Cursio and two agents with a newer version are the Updates page's, and three lines about the keys are Shortcuts'");
    assert_eq!(cx.update(|cx| view.read(cx).looks_behind_fold()), 3, "the pages behind the fold count together");
    // The daily look is a switch: with it off the Updates page and the fold say nothing, and the keys are the system's own word and still count.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config.check_updates = Some(false);
            cx.notify();
        })
    });
    assert_eq!(looks(cx, &view), want(&[("shortcuts", 3)]));
    assert_eq!(cx.update(|cx| view.read(cx).looks_behind_fold()), 0);
}

#[gpui_kit::test]
fn the_wide_list_draws_the_badge_in_the_row_of_each_page_that_has_something_and_a_search_takes_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    assert_eq!(badges(&drawn(cx, handle)), Vec::<String>::new(), "nothing was found: no badge is drawn");
    told(cx, &view, true, 12, 0);
    let boxes = drawn(cx, handle);
    // MENDED to the new fact (one fact, one number): the page that counts, Updates, is behind the fold `Advanced`, which is shut, so the line of the fold says the number once and no row of the list says it again.
    assert_eq!(badges(&boxes), ["page-advanced-badge"], "the fold that holds the page with something, and no other");
    let (row, badge) = (boxes.at("page-advanced"), boxes.at("page-advanced-badge"));
    assert!(badge.x >= row.x && badge.right() <= row.right() + 0.5 && badge.y >= row.y - 0.5 && badge.bottom() <= row.bottom() + 0.5, "the badge {badge:?} is in the line of the fold {row:?}");
    // A search says how many settings it found on each page, in the same place: the badge gives way.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("scroll", window, cx))).expect("the window is open");
    assert_eq!(badges(&drawn(cx, handle)), Vec::<String>::new(), "no badge while a search runs");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    // The fold is shut again, as it was at the start, whatever the search did to the page that is open.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.pages_advanced = false;
            cx.notify();
        })
    });
    assert_eq!(badges(&drawn(cx, handle)), ["page-advanced-badge"], "and it is back when it is cleared");
    // With the fold open its pages are drawn, and the number is on the one that counts: once.
    click(cx, handle, "page-advanced");
    assert_eq!(badges(&drawn(cx, handle)), ["page-updates-badge"], "the fold is open: its page says the number and the fold does not");
}

#[gpui_kit::test]
fn a_narrow_window_has_the_badge_in_the_chip_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    told(cx, &view, false, 0, 4);
    let boxes = narrow(cx, handle, 640.0, 800.0);
    assert_eq!(badges(&boxes), ["page-shortcuts-badge"]);
    let (chip, badge) = (boxes.at("page-shortcuts"), boxes.at("page-shortcuts-badge"));
    assert!(badge.x >= chip.x - 0.5 && badge.right() <= chip.right() + 0.5 && badge.y >= chip.y - 0.5 && badge.bottom() <= chip.bottom() + 0.5, "the badge {badge:?} is in its chip {chip:?}");
}

#[gpui_kit::test]
fn a_narrow_window_says_the_count_of_a_shut_fold_on_its_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    told(cx, &view, true, 1, 0);
    let boxes = narrow(cx, handle, 640.0, 800.0);
    assert_eq!(badges(&boxes), ["page-advanced-badge"], "the Updates page is behind the shut fold: its chip is not drawn, so the chip of the fold says the number");
    let (chip, badge) = (boxes.at("page-advanced"), boxes.at("page-advanced-badge"));
    assert!(badge.x >= chip.x - 0.5 && badge.right() <= chip.right() + 0.5 && badge.y >= chip.y - 0.5 && badge.bottom() <= chip.bottom() + 0.5, "the badge {badge:?} is in the chip of the fold {chip:?}");
}

#[gpui_kit::test]
fn the_number_on_updates_does_not_come_back_with_the_look_that_was_turned_off_and_on_again(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    told(cx, &view, false, 2, 0);
    assert_eq!(looks(cx, &view), want(&[("updates", 2)]), "two agents have a newer version out");
    // The window let go of what it found when the look was turned off, and asks nothing when it is turned on again: the page does not keep the two agents for that time.
    let off = Config { check_updates: Some(false), ..Config::default() };
    cx.update(|cx| view.update(cx, |view, cx| view.show(&off, crate::config::ThemeChoice::Auto, cx)));
    assert!(looks(cx, &view).is_empty(), "the look is off: nothing is counted");
    cx.update(|cx| view.update(cx, |view, cx| view.show(&Config::default(), crate::config::ThemeChoice::Auto, cx)));
    assert!(looks(cx, &view).is_empty(), "turned on again, the page counts what the file says now and not what it knew before the look was turned off");
}
