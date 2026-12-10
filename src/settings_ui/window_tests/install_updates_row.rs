//! The switch `Install updates automatically` (b3517; it was About's, then a row of the card on General, and is a row behind `More` of the Updates page now; key `install_updates`, probe `settings-install-updates`): a PC's alone, because only a build that runs from the folders of its
//! setup can bring a new version in beside itself and start it. The page drawn as a Mac draws it has no row and the search finds none; drawn as Windows draws it the row has its switch, on until the
//! file says `install_updates = false`, found by a search, and a press picks the other end. Mended to the new fact (the key was off until the file said `true`): the test of the switch starts from
//! the default, which is on, and so asks for off first. What the window does with it is walked in `workspace/update_auto_window_tests.rs`.

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::config_edit::Pick;
use crate::settings_ui::about_page::INSTALL_TITLE;

/// The row of the Updates page that the search reads: the title (as the page says it), the sentence under it, and the words it is found by.
fn row_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<(String, &'static str)> {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Updates));
    rows.into_iter().find(|row| row.0 == crate::i18n::text(INSTALL_TITLE)).map(|row| (row.1, row.2))
}

#[gpui_kit::test]
fn the_page_drawn_as_a_mac_draws_it_has_no_row_for_it_and_the_search_finds_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let boxes = super::updates_rows::open_more(cx, handle, &view);
    assert!(!boxes.has("settings-install-updates"), "a Mac has no installer of its own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(row_of(cx, &view).is_none(), "the search reads the rows that are drawn");
}

#[gpui_kit::test]
fn drawn_as_windows_draws_it_the_row_has_a_switch_that_is_on_until_the_file_says_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let _windows = PretendWindows::on();
    let (picked, _listening) = listen(cx, &view);
    let boxes = super::updates_rows::open_more(cx, handle, &view);
    assert!(boxes.has("settings-install-updates"), "the switch is named for a script: {:?}", boxes.0.keys().filter(|name| name.contains("update")).collect::<Vec<_>>());
    // The file says nothing: an update goes on by itself, so a press asks for the other end.
    click(cx, handle, "settings-install-updates");
    assert_eq!(*picked.borrow(), [Pick::InstallUpdates(false)]);
    // The file says that it does not: a press asks for the other end.
    let off = Config { install_updates: false, ..Config::default() };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config = off;
            cx.notify();
        })
    });
    click(cx, handle, "settings-install-updates");
    assert_eq!(*picked.borrow(), [Pick::InstallUpdates(false), Pick::InstallUpdates(true)]);
}

#[gpui_kit::test]
fn the_row_has_a_sentence_under_it_and_the_search_finds_it_by_what_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let _windows = PretendWindows::on();
    let (said, words) = row_of(cx, &view).expect("the row is in the plan of the page");
    assert!(!said.is_empty(), "the row says what it does");
    for typed in ["install", "automatic", "restart", "update", "panes"] {
        assert!(words.split_whitespace().any(|word| word == typed), "the row is found by `{typed}`: {words}");
    }
}
