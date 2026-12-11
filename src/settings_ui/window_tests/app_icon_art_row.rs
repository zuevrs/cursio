//! Settings, General: the row `App icon artwork`, right after `Show app icon`: Automatic, Light, Dark and the three colourways (Ember, Moss, Slate) in a track. A press on a word that is not chosen picks it and nothing else, the
//! file decides which word is lit (and the dump says it), the search finds the row by the words of a person who wants another icon, and a Windows page has no such row, as it has no Dock.

use super::keyboard_page::touch;
use super::mac_only_rows::PretendWindows;
use super::*;
use crate::config::AppIconArt;

/// The six words of the row by the names a script clicks.
const WORDS: [(&str, AppIconArt); 6] = [
    ("app-icon-art-automatic", AppIconArt::Auto),
    ("app-icon-art-light", AppIconArt::Light),
    ("app-icon-art-dark", AppIconArt::Dark),
    ("app-icon-art-ember", AppIconArt::Ember),
    ("app-icon-art-moss", AppIconArt::Moss),
    ("app-icon-art-slate", AppIconArt::Slate),
];

/// The titles of the rows that the page draws, in order.
fn titles_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::General, window, cx))).expect("the window is open");
    // Mended to the new fact (the page in the calm shape): the row is behind `More`, so the rows behind a fold are read too.
    super::titles_of(&items)
}

#[gpui_kit::test]
fn a_press_on_a_word_that_is_not_chosen_picks_it_and_the_file_decides_which_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn_to(cx, handle, &view, WORDS[0].0);
    for (name, _) in WORDS {
        assert!(boxes.has(name), "{name} is a word of the row; what is drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("app-icon")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    // The file says nothing, which is Automatic: the words of Light and Dark pick themselves.
    touch(cx, handle, &view, WORDS[2].0);
    touch(cx, handle, &view, WORDS[1].0);
    assert_eq!(*picked.borrow(), [Pick::AppIconArt(AppIconArt::Dark), Pick::AppIconArt(AppIconArt::Light)]);
    // The file says dark: Automatic is the word to press to be back.
    let said = Config { app_icon_art: AppIconArt::Dark, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    assert!(super::said(cx, &view).contains("app icon art: dark\n"), "{}", super::said(cx, &view));
    picked.borrow_mut().clear();
    touch(cx, handle, &view, WORDS[0].0);
    assert_eq!(*picked.borrow(), [Pick::AppIconArt(AppIconArt::Auto)]);
}

#[gpui_kit::test]
fn the_dump_says_the_artwork_the_file_has(cx: &mut TestAppContext) {
    for art in AppIconArt::ALL {
        let (_guard, _handle, view) = settings_window(cx, Page::General, &Config { app_icon_art: art, ..Config::default() });
        assert!(said(cx, &view).contains(&format!("app icon art: {}\n", art.word())), "{art:?}: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_another_icon_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    for query in ["app icon artwork", "artwork", "dark icon", "light icon", "dock picture", "colourway", "ember", "slate"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::General && *title == "App icon artwork"), "{query:?}: {found:?}");
    }
}

#[gpui_kit::test]
fn a_pc_has_no_row_for_the_artwork_of_a_dock_icon_and_its_search_is_not_given_one(cx: &mut TestAppContext) {
    for windows in [true, false] {
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let _windows = windows.then(PretendWindows::on);
        let titles = titles_of(cx, handle, &view);
        assert_eq!(titles.contains(&"App icon artwork"), !windows, "the row is a Mac's alone (windows: {windows}): {titles:?}");
        let planned: Vec<&str> = cx.update(|cx| view.read_with(cx, |view, _| view.searchable_of(Page::General).iter().map(|row| row.0).collect()));
        assert_eq!(planned.contains(&"App icon artwork"), !windows, "the search is given the row on a Mac alone (windows: {windows}): {planned:?}");
    }
}

#[gpui_kit::test]
fn a_press_on_a_colourway_picks_it_and_the_file_decides_which_colourway_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    drawn(cx, handle);
    let (picked, _listening) = listen(cx, &view);
    for (name, _) in &WORDS[3..] {
        touch(cx, handle, &view, name);
    }
    assert_eq!(*picked.borrow(), [Pick::AppIconArt(AppIconArt::Ember), Pick::AppIconArt(AppIconArt::Moss), Pick::AppIconArt(AppIconArt::Slate)]);
    // The file says moss: the dump says it.
    let said = Config { app_icon_art: AppIconArt::Moss, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&said, ThemeChoice::Auto, cx))).unwrap();
    assert!(super::said(cx, &view).contains("app icon art: moss\n"), "{}", super::said(cx, &view));
}

#[gpui_kit::test]
fn the_six_choices_stand_in_one_line_in_the_order_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn_to(cx, handle, &view, WORDS[0].0);
    for pair in WORDS.windows(2) {
        let (before, after) = (boxes.at(pair[0].0), boxes.at(pair[1].0));
        assert!(before.x < after.x, "{} is left of {}: {before:?} {after:?}", pair[0].0, pair[1].0);
        assert_eq!(before.y, after.y, "{} and {} are in one line: {before:?} {after:?}", pair[0].0, pair[1].0);
    }
}
