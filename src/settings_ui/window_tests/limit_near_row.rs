//! `Warn when a limit is near` (the row of the Notifications page, `limit_near`, b2780): one line in the Thread, once for each window of a plan, when 80 per cent of it is used. The row stands
//! after `Continue when a limit resets`, needs no banner (it stays when the banners are off), a press on it picks the key (the other way when the file says off), its sentence says the number that
//! the line is told at, and the page's search finds it. The windows are GPUI's test platform: nothing is read or written.

use super::agent_list::{found, scrolled_to};
use super::*;
use crate::limits::near::NEAR_PERCENT;
use crate::settings_ui::page_words;

#[gpui_kit::test]
fn the_row_stands_after_go_on_when_a_limit_resets_stays_without_banners_and_a_press_picks_the_key(cx: &mut TestAppContext) {
    for (text, press) in [("", false), ("[notifications]\nenabled = false\n", false), ("limit_near = false\n", true)] {
        let config = Config::parse(text).expect("the file is right");
        let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
        let (picked, _listening) = listen(cx, &view);
        let boxes = scrolled_to(cx, handle, &view, "settings-limit-near");
        assert!(boxes.has("settings-limit-near") && boxes.has("settings-limit-go-on"), "{text:?}: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-limit")).collect::<Vec<_>>());
        assert!(boxes.at("settings-limit-go-on").bottom() <= boxes.at("settings-limit-near").y + 1.0, "{text:?}: after the row of going on, with the rows of limits");
        click(cx, handle, "settings-limit-near");
        assert_eq!(*picked.borrow(), [Pick::LimitNear(press)], "{text:?}: on as it comes, so a press turns it off; off in the file, so a press turns it on");
    }
}

#[gpui_kit::test]
fn the_sentence_says_the_number_the_line_is_told_at_and_the_search_finds_the_row_once(cx: &mut TestAppContext) {
    assert_eq!(page_words::LIMIT_NEAR, "Warn when a limit is near");
    assert!(page_words::LIMIT_NEAR_ABOUT.contains(&format!("{NEAR_PERCENT}%")), "the sentence says the number that the rule has: {}", page_words::LIMIT_NEAR_ABOUT);
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Notifications));
    assert_eq!(rows.iter().filter(|(title, ..)| *title == page_words::LIMIT_NEAR).count(), 1, "one row of the search");
    for words in ["limit is near", "almost"] {
        let hits = found(cx, handle, &view, words);
        assert!(hits.iter().any(|hit| hit.contains(page_words::LIMIT_NEAR)), "`{words}` finds the row: {hits:?}");
    }
}

#[test]
fn the_key_is_on_by_default_and_a_pick_writes_it_both_ways() {
    assert!(Config::default().limit_near);
    assert!(Config::parse("").unwrap().limit_near);
    assert!(!Config::parse("limit_near = false\n").unwrap().limit_near);
    for on in [true, false] {
        let text = crate::config_edit::apply("", &Pick::LimitNear(on).changes()).expect("a flat key can be written");
        assert!(text.contains(&format!("limit_near = {on}")), "{text}");
        assert_eq!(Config::parse(&text).unwrap().limit_near, on);
    }
}
