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
    // MENDED to the new fact: the line that opens the Updates page is on General, which counts a newer Cursio, and the Updates page counts it with the two agents; About counts none.
    assert_eq!(looks(cx, &view), want(&[("general", 1), ("updates", 3), ("agents", 2), ("shortcuts", 3)]), "a newer Cursio, two agents with a newer version and three lines about the keys");
    // The daily look is a switch: with it off the page of the agents and the row of the version say nothing, and the keys are the system's own word and still count.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config.check_updates = Some(false);
            cx.notify();
        })
    });
    assert_eq!(looks(cx, &view), want(&[("shortcuts", 3)]));
}

#[gpui_kit::test]
fn the_wide_list_draws_the_badge_in_the_row_of_each_page_that_has_something_and_a_search_takes_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    assert_eq!(badges(&drawn(cx, handle)), Vec::<String>::new(), "nothing was found: no badge is drawn");
    told(cx, &view, true, 12, 0);
    let boxes = drawn(cx, handle);
    assert_eq!(badges(&boxes), ["page-agents-badge", "page-general-badge"], "the two pages that have something, and no other");
    for page in ["general", "agents"] {
        let (row, badge) = (boxes.at(&format!("page-{page}")), boxes.at(&format!("page-{page}-badge")));
        assert!(badge.x >= row.x && badge.right() <= row.right() + 0.5 && badge.y >= row.y - 0.5 && badge.bottom() <= row.bottom() + 0.5, "{page}: the badge {badge:?} is in its row {row:?}");
    }
    // A search says how many settings it found on each page, in the same place: the badges give way.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("scroll", window, cx))).expect("the window is open");
    assert_eq!(badges(&drawn(cx, handle)), Vec::<String>::new(), "no badge while a search runs");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.search.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    assert_eq!(badges(&drawn(cx, handle)), ["page-agents-badge", "page-general-badge"], "and they are back when it is cleared");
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
