//! The card `Ask first` of the General page (`ask_before_close_running`, `ask_before_unpin`, `ask_before_archive`): three switches under a word of their own, after the rows that General had. Each is off
//! as the window comes, a press on it picks its key the other way from what the file says, and the page's search finds it. What a switch does to a press is the workspace's
//! (`workspace/ask_first_tests.rs`, `workspace/card/ask_archive_tests.rs`).

use super::cursor_rows::into_view;
use super::*;

/// The rows of the card, in the order the page draws them, with the name of each one's switch and the pick that it makes.
const THE_THREE: [(&str, &str); 3] = [
    ("Ask before closing a running terminal", "ask-close-running"),
    ("Ask before unpinning a tab", "ask-unpin"),
    ("Ask before archiving a session", "ask-archive"),
];

/// The words that stand over the rows of General, and the titles of its rows, as `items` draws them.
fn general_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (Vec<&'static str>, Vec<&'static str>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::General, window, cx);
            let heads = items.iter().filter_map(|item| if let Item::Heading(word) = item { Some(*word) } else { None }).collect();
            let titles = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            (heads, titles)
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_card_stands_after_the_rows_of_general_under_its_own_word_and_its_switches_are_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (heads, titles) = general_of(cx, handle, &view);
    assert_eq!(heads, ["Startup", "Ask first"], "a card of its own after the first, with a word over it");
    // Mended to the new fact (the stack of the wave): General has six rows before the card now (the language and `Hide emails and custom model names` came to the page while the pack was written),
    // so the card is counted from the end of the page: the rows before it are four or more, and the last three are the card's.
    assert!(titles.len() >= 7, "the rows that General had, and the three of the card: {titles:?}");
    assert_eq!(titles[titles.len() - 3..], THE_THREE.map(|(title, _)| title), "the three, after the rows before them, in the order of the card");
    let boxes = drawn(cx, handle);
    for (title, probe) in THE_THREE {
        assert!(boxes.has(probe), "the switch of `{title}` is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_press_on_each_switch_picks_its_key_the_other_way_from_what_the_file_says(cx: &mut TestAppContext) {
    let picks: [fn(bool) -> Pick; 3] = [Pick::AskBeforeCloseRunning, Pick::AskBeforeUnpin, Pick::AskBeforeArchive];
    let keys = ["ask_before_close_running", "ask_before_unpin", "ask_before_archive"];
    for (n, (title, probe)) in THE_THREE.into_iter().enumerate() {
        // Off as it comes, so a press turns it on; on in the file, so a press turns it off.
        for (text, press) in [("".to_string(), true), (format!("{} = true\n", keys[n]), false)] {
            let (_guard, handle, view) = settings_window(cx, Page::General, &Config::parse(&text).expect("the file is right"));
            let (picked, _listening) = listen(cx, &view);
            // The page is longer than the window now (nine rows), so the switch is brought into view before it is pressed.
            into_view(cx, handle, &view, probe);
            click(cx, handle, probe);
            assert_eq!(*picked.borrow(), [picks[n](press)], "`{title}` with {text:?}: a press picks the key {press}");
        }
    }
}

#[gpui_kit::test]
fn the_search_finds_each_row_on_general_by_what_a_person_types_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    for (typed, title) in [
        ("confirm closing", "Ask before closing a running terminal"),
        ("running terminal", "Ask before closing a running terminal"),
        ("unpin", "Ask before unpinning a tab"),
        ("pinned tab", "Ask before unpinning a tab"),
        ("archive", "Ask before archiving a session"),
        ("delete", "Ask before archiving a session"),
    ] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::General && hit.title == title),
            "{typed:?} finds `{title}` on General; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
    }
}

#[test]
fn the_three_keys_are_off_by_default_and_a_pick_writes_each_both_ways() {
    let defaults = Config::default();
    assert!(!defaults.ask_before_close_running && !defaults.ask_before_unpin && !defaults.ask_before_archive, "off as the window comes");
    let empty = Config::parse("").unwrap();
    assert!(!empty.ask_before_close_running && !empty.ask_before_unpin && !empty.ask_before_archive);
    for on in [true, false] {
        for (pick, key) in [
            (Pick::AskBeforeCloseRunning(on), "ask_before_close_running"),
            (Pick::AskBeforeUnpin(on), "ask_before_unpin"),
            (Pick::AskBeforeArchive(on), "ask_before_archive"),
        ] {
            let text = crate::config_edit::apply("", &pick.changes()).expect("a flat key can be written");
            assert!(text.contains(&format!("{key} = {on}")), "{text}");
            let read = Config::parse(&text).unwrap();
            let got = [read.ask_before_close_running, read.ask_before_unpin, read.ask_before_archive];
            assert_eq!(got.iter().filter(|set| **set == on).count(), if on { 1 } else { 3 }, "{key} = {on} changes its own key and no other: {got:?}");
        }
    }
}
