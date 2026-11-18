//! The switch that begins a PC's Keyboard page (`SettingsView::pc_keys_row`, b1929): none of the three keys that work from any app is set at the start on Windows, and this one
//! switch sets the three or takes them away. A Mac has the keys from the start and no such row. The page is drawn as Windows draws it (`PretendWindows`) and the config is the
//! one a test says, so what is read here is the same on every system.

use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;

const SWITCH: &str = "keys-from-any-app";
const TITLE: &str = "Keys that work from any app";

/// The three keys as a Mac has them from the start (`on`) or as a PC does (off).
fn keys(on: bool) -> Config {
    let text = if on {
        "[hotkey]\nenabled = true\n[rail]\nkey = \"ctrl-alt-i\"\n[quick_entry]\nkey = \"ctrl-alt-q\"\n"
    } else {
        "[hotkey]\nenabled = false\n[rail]\nkey = \"\"\n[quick_entry]\nkey = \"\"\n"
    };
    Config::parse(text).unwrap()
}

#[gpui_kit::test]
fn the_switch_is_on_a_pc_page_and_not_on_a_mac_one_and_the_search_finds_it_only_there(cx: &mut TestAppContext) {
    for windows in [true, false] {
        let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &keys(false));
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        let shown = boxes.0.keys().collect::<Vec<_>>();
        assert_eq!(boxes.has(SWITCH), windows, "the switch is drawn only where the keys start off (windows: {windows}); drawn: {shown:?}");
        let titles: Vec<&str> = cx.read(|cx| view.read(cx).searchable_of(Page::Shortcuts)).into_iter().map(|(title, ..)| title).collect();
        assert_eq!(titles.contains(&TITLE), windows, "the search lists it only where it is drawn (windows: {windows}): {titles:?}");
    }
}

#[gpui_kit::test]
fn the_switch_begins_the_page_and_is_on_while_any_of_the_three_keys_is_set(cx: &mut TestAppContext) {
    let only_the_bar = Config::parse("[hotkey]\nenabled = false\n[rail]\nkey = \"\"\n[quick_entry]\nkey = \"ctrl-alt-q\"\n").unwrap();
    // What a press writes: on where all three are off, off where all three are set and where one of them is.
    for (config, writes) in [(keys(false), Pick::PcKeys(true)), (keys(true), Pick::PcKeys(false)), (only_the_bar, Pick::PcKeys(false))] {
        let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
        let _windows = PretendWindows::on();
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        // Above the first of the keys it sets.
        assert!(boxes.at(SWITCH).y < boxes.at("shortcut-0").y, "the switch stands over the rows of the keys: {:?}", boxes.0.keys().collect::<Vec<_>>());
        let (picked, _listening) = listen(cx, &view);
        click(cx, handle, SWITCH);
        assert_eq!(*picked.borrow(), std::slice::from_ref(&writes), "a press on the switch writes {writes:?}");
    }
}
