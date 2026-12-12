//! The step `Install updates` of the row `Update automatically` (b3517; the switch `Install updates automatically` was About's, then a row of the card on General, then a row behind `More` of the Updates
//! page, and his b6167 made it the last step of the one row that took the place of the three switches of the look; the keys `check_updates`, `download_updates` and `install_updates` are what they were).
//! Only a build that can bring a new version in beside itself and start it has the step, a PC's because it runs from the folders of its setup. The page drawn as a Mac draws it has the other steps and
//! not that one; drawn as Windows draws it the list has it, a file that says nothing stands on it (`install_updates` is on until the file says `false`), a press on a step picks what the three keys say
//! for it, and a search finds the row by what a person would type for the install. What the window does with the key is walked in `workspace/update_auto_window_tests.rs`.

use super::cursor_rows::into_view;
use super::keyboard_page::touch;
use super::mac_only_rows::PretendWindows;
use super::*;
use crate::settings_ui::about_page;
use crate::workspace::update_levels::Level;

/// The row of the Updates page that the search reads: the sentence under the title and the words it is found by.
fn row_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, &'static str) {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Updates));
    rows.into_iter().find(|row| row.0 == "Update automatically").map(|row| (row.1, row.2)).expect("the row is in the plan of the page")
}

/// The list under the chip of the row, opened as a script opens it. The fold behind `More` is open already (`updates_rows::open_more`: a second press on it would shut it).
fn list_opened(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    into_view(cx, handle, view, "select-update-automation");
    touch(cx, handle, view, "select-update-automation");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_page_drawn_as_a_mac_draws_it_has_the_other_steps_in_the_list_and_not_the_install(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    super::updates_rows::open_more(cx, handle, &view);
    let boxes = list_opened(cx, handle, &view);
    for step in ["off", "look-for-updates", "download-updates"] {
        assert!(boxes.has(&format!("update-automation-{step}")), "{step} is a step of the list: {:?}", boxes.0.keys().filter(|name| name.contains("update")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("update-automation-install-updates"), "a Mac has no installer of its own: {:?}", boxes.0.keys().filter(|name| name.contains("update")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn drawn_as_windows_draws_it_the_list_has_the_install_step_and_a_press_on_a_step_picks_what_the_three_keys_say_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let _windows = PretendWindows::on();
    let (picked, _listening) = listen(cx, &view);
    super::updates_rows::open_more(cx, handle, &view);
    for (name, level) in [("update-automation-install-updates", Level::Install), ("update-automation-download-updates", Level::Download), ("update-automation-off", Level::Off)] {
        let boxes = list_opened(cx, handle, &view);
        assert!(boxes.has(name), "{name} is a step of the list: {:?}", boxes.0.keys().filter(|name| name.contains("update")).collect::<Vec<_>>());
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&level.pick(true)), "a press on {name} picks what the keys say for the step and nothing else");
    }
    assert_eq!(picked.borrow().len(), 3, "one pick for each press: {:?}", picked.borrow());
    // What the install step says in the file is the three keys together, as the palette's list says them.
    assert_eq!(Level::Install.pick(true), Pick::UpdateAutomation { check: true, download: Some(true), install: Some(true) });
}

#[gpui_kit::test]
fn the_sentence_under_the_row_is_the_one_of_the_step_the_file_stands_on(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let _windows = PretendWindows::on();
    // The file says nothing: an update goes on by itself where the build can do it, so the row stands on the last step.
    assert_eq!(row_of(cx, &view).0, about_page::INSTALL_DETAIL);
    // The file says that it does not: the row stands on the download.
    let off = Config { install_updates: false, ..Config::default() };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config = off;
            cx.notify();
        })
    });
    assert_eq!(row_of(cx, &view).0, about_page::download_detail());
}

#[gpui_kit::test]
fn the_row_has_a_sentence_under_it_and_the_search_finds_it_by_what_a_person_would_type_for_each_step(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let _windows = PretendWindows::on();
    let (said, words) = row_of(cx, &view);
    assert!(!said.is_empty(), "the row says what it does");
    // The words of the three switches that the row took the place of, so that a person who looks for one of them finds it.
    for typed in ["install", "automatic", "restart", "update", "panes", "download", "checksum", "github"] {
        assert!(words.split_whitespace().any(|word| word == typed), "the row is found by `{typed}`: {words}");
    }
}
