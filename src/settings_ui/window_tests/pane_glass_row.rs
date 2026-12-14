//! The switch `Pane glass` of the Appearance page (`pane_glass`, off until the file says it is on): the page draws it, a press on it writes the key and nothing else, and the key read
//! back turns the switch the other way. What the window does with the key is in `workspace/pane_glass_tests.rs`.

use super::cursor_rows::into_view;
use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;

// MENDED to the new fact: the row hangs on the look of the interface (`hung.rs`: `Pane glass` is left out while the look is Classic, which is what a file that says nothing has), so these windows
// are opened on the Glass look.
fn glass() -> Config {
    Config::parse("interface_style = \"glass\"\n").unwrap()
}

#[gpui_kit::test]
fn the_switch_of_the_glass_under_the_panes_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &glass());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "pane-glass");
    assert!(boxes.has("settings-row-pane-glass"), "the row is named for the scripts: {:?}", boxes.0.keys().filter(|name| name.starts_with("settings-row-")).collect::<Vec<_>>());
    // The file says nothing: the panes keep the one glass of the window, so a press turns the layer on.
    click(cx, handle, "pane-glass");
    assert_eq!(picked.borrow().len(), 1, "one pick for one press");
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("pane_glass = true"), "{written}");
    assert!(!written.contains("interface_style"), "a press on the switch writes the one key and nothing else: {written}");
    drop(_guard);

    // The file says it is on: a press turns it off.
    let on = Config::parse("pane_glass = true\ninterface_style = \"glass\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "pane-glass");
    click(cx, handle, "pane-glass");
    let written = crate::config_edit::apply("pane_glass = true\n", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("pane_glass = false"), "{written}");
}

#[gpui_kit::test]
fn the_row_is_a_macs_alone_and_a_page_drawn_as_windows_draws_it_has_neither_the_row_nor_a_hit_in_the_search(cx: &mut TestAppContext) {
    for windows in [true, false] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &glass());
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        let shown = boxes.0.keys().collect::<Vec<_>>();
        assert!(boxes.has("settings-row-text-contrast"), "the page is drawn down to the row that stands after it (windows: {windows}); drawn: {shown:?}");
        assert_eq!(boxes.has("settings-row-pane-glass"), !windows, "the row is drawn only where the system has a glass of its own to put under a pane (windows: {windows}); drawn: {shown:?}");
        let titles: Vec<&str> = cx.read(|cx| view.read(cx).searchable_of(Page::Appearance)).into_iter().map(|(title, ..)| title).collect();
        assert_eq!(titles.contains(&"Pane glass"), !windows, "the search lists it only where it is drawn (windows: {windows}): {titles:?}");
    }
}
