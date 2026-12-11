//! The row `Mute in Focus` of Notifications (b2336, his A994): the switch of `notifications.focus_mute`. The tone is the grid's Sound column, which has no
//! master, so the row stands in the first card, with the volume, whether the banners are on or not; it is on until the file says not and writes its own key and no other; the search has it;
//! and a window of Windows has no row for it (the Focus is the Mac's). What the switch does to a tone is in `notify/focus_mute_tests.rs`.

use super::mac_only_rows::PretendWindows;
use super::notify_buttons::reach;
use super::welcome_settings::narrow;
use super::*;

fn config(text: &str) -> Config {
    Config::parse(text).expect("a config")
}

#[gpui_kit::test]
fn the_row_stands_in_the_first_card_with_the_banners_on_and_with_them_off_and_is_named_for_the_scripts(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config("[notifications]\nenabled = true\n"));
    let boxes = reach(cx, handle, &view, "told-bell");
    for name in ["told-focus-mute", "settings-row-mute-in-focus"] {
        assert!(boxes.has(name), "{name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (focus, bell) = (boxes.at("settings-row-mute-in-focus"), boxes.at("settings-row-bell"));
    // Mended to the new fact (the Notifications page in the calm shape): the row stands in the first card, over the grid and the folds that hold the rows that hang under the banners.
    assert!(focus.y < bell.y, "the row is over the rows that hang under the banners: {focus:?} {bell:?}");
    // With the banners off the rows under them are gone and this one is not: it is not theirs.
    let off = config("[notifications]\nenabled = false\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    let boxes = reach(cx, handle, &view, "told-focus-mute");
    assert!(boxes.has("told-focus-mute") && !boxes.has("told-buttons"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn it_is_on_until_the_file_says_it_is_not_and_a_press_picks_the_other_end_of_its_own_key_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config("[notifications]\nenabled = true\n"));
    let (picked, _listening) = listen(cx, &view);
    reach(cx, handle, &view, "told-focus-mute");
    click(cx, handle, "told-focus-mute");
    assert_eq!(*picked.borrow(), [Pick::NotifyFocusMute(false)], "one press, one pick, and not another switch's");
    let keys: Vec<String> = picked.borrow()[0].changes().iter().map(|change| format!("{change:?}")).collect();
    assert!(keys.len() == 1 && keys[0].contains("notifications") && keys[0].contains("focus_mute"), "{keys:?}");
    let off = config("[notifications]\nfocus_mute = false\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    reach(cx, handle, &view, "told-focus-mute");
    click(cx, handle, "told-focus-mute");
    assert_eq!(picked.borrow()[1..], [Pick::NotifyFocusMute(true)], "the file says it is off: a press turns it on");
}

#[gpui_kit::test]
fn the_search_has_the_row_with_the_words_that_find_it_and_a_window_of_windows_has_neither_the_row_nor_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config("[notifications]\nenabled = true\n"));
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::Notifications));
    let row = table.iter().find(|(title, ..)| *title == "Mute in Focus").expect("the search has the row");
    assert!(row.2.contains("do not disturb") && row.2.contains("sound") && row.2.contains("mute"), "{row:?}");
    let _windows = PretendWindows::on();
    let table = cx.update(|cx| view.read(cx).searchable_of(Page::Notifications));
    assert!(table.iter().all(|(title, ..)| *title != "Mute in Focus"), "a search on Windows does not find a row that the page does not draw");
    let boxes = narrow(cx, handle, 900.0, 1400.0);
    assert!(!boxes.has("told-focus-mute") && !boxes.has("settings-row-mute-in-focus"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(crate::settings_ui::mac_only::switch_is_a_macs("told-focus-mute"), "and the palette makes no command of the switch there");
}
