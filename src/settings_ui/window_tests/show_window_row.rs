//! Settings, General: the row `Show window on launch` (b3493, after Rex Beta): the switch of `show_window_on_launch`. The window opens when Cursio starts until the file says not; a press writes
//! its own key and no other; the search has the row; and a window of Windows has no row for it (the key is a Mac's: a PC always opens the window, `shell/launch.rs`).

use super::mac_only_rows::PretendWindows;
use super::notify_buttons::reach;
use super::welcome_settings::narrow;
use super::*;

#[gpui_kit::test]
fn the_page_has_the_switch_under_the_login_item_and_names_it_for_the_scripts(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["show-window-on-launch", "settings-row-show-window-on-launch", "settings-row-open-cursio-at-login"] {
        assert!(boxes.has(name), "{name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (login, launch) = (boxes.at("settings-row-open-cursio-at-login"), boxes.at("settings-row-show-window-on-launch"));
    assert!(login.y < launch.y, "the two rows are what happens when the Mac starts Cursio, the login item first: {login:?} {launch:?}");
}

#[gpui_kit::test]
fn it_is_on_until_the_file_says_it_is_not_and_a_press_picks_the_other_end_of_its_own_key_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "show-window-on-launch");
    click(cx, handle, "show-window-on-launch");
    assert_eq!(*picks.borrow(), [Pick::ShowWindowOnLaunch(false)], "on to begin with, so the press turns it off");
    let keys: Vec<String> = picks.borrow()[0].changes().iter().map(|change| format!("{change:?}")).collect();
    assert!(keys.len() == 1 && keys[0].contains("show_window_on_launch"), "one key and no other: {keys:?}");
    let off = Config::parse("show_window_on_launch = false\n").expect("a file of the test");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).expect("the window is open");
    reach(cx, handle, &view, "show-window-on-launch");
    click(cx, handle, "show-window-on-launch");
    assert_eq!(picks.borrow().last(), Some(&Pick::ShowWindowOnLaunch(true)), "a file that says off has it off, and the press turns it on");
}

#[gpui_kit::test]
fn the_search_has_the_row_with_the_words_that_find_it_and_a_window_of_windows_has_neither_the_row_nor_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    let row = table.iter().find(|(title, ..)| *title == "Show window on launch").expect("the search has the row");
    for word in ["startup", "background", "hidden"] {
        assert!(row.2.contains(word), "{word} does not find the row: {row:?}");
    }
    let _windows = PretendWindows::on();
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::General));
    assert!(table.iter().all(|(title, ..)| *title != "Show window on launch"), "a search on Windows does not find a row that the page does not draw");
    let boxes = narrow(cx, handle, 900.0, 1400.0);
    assert!(!boxes.has("show-window-on-launch") && !boxes.has("settings-row-show-window-on-launch"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}
