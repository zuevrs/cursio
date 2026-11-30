//! The row `Show app icon` of the General page (b3176, his A1065a): where Cursio's icon is, the Dock and the menu bar, the Dock alone, or the menu bar alone. On a Mac it is a choice of three
//! words in the place of the switch of the menu bar icon, and a press on a word picks it (`Pick::AppIcon`, which writes the two keys of `[menubar]`); the page reads the word that the file comes
//! to. On a PC, which has no Dock, the row is the `Tray icon` switch that it has always been. What the window does with the word is the shell's (`shell/app_icon.rs`, `shell/app_icon_tests.rs`).

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::config::ShowAppIcon;

/// The three controls of the row, in the order of the words, by the names a script clicks.
const WORDS: [(&str, ShowAppIcon); 3] = [
    ("app-icon-dock-and-menu-bar", ShowAppIcon::DockAndMenuBar),
    ("app-icon-dock-only", ShowAppIcon::DockOnly),
    ("app-icon-menu-bar-only", ShowAppIcon::MenuBarOnly),
];

fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_press_on_each_word_picks_it_and_the_page_reads_back_the_word_that_the_file_comes_to(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    for (name, _) in WORDS {
        assert!(boxes.has(name), "{name} is a word of the row; what is drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("app-icon-")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("menubar-icon"), "a Mac's row is the three words, not the switch that a PC has");
    assert!(said(cx, &view).contains("app icon: dock-and-menu-bar\n"), "the file says nothing: both icons, as Cursio has always been\n{}", said(cx, &view));

    // A press on a word that is not the chosen one picks it and nothing else; the page is put to the file of the last pick (`Dock only`), and the first word is a press away again.
    let (picked, _listening) = listen(cx, &view);
    for (name, word) in [WORDS[2], WORDS[1]] {
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::AppIcon(word)), "{name}");
    }
    show(cx, handle, &view, &Config::parse("[menubar]\nicon = false\n").unwrap());
    drawn(cx, handle);
    click(cx, handle, WORDS[0].0);
    assert_eq!(picked.borrow().last(), Some(&Pick::AppIcon(WORDS[0].1)), "{}", WORDS[0].0);
    assert_eq!(picked.borrow().len(), 3, "one pick for each press");

    // The page reads the word back from the two keys, as a file that was never written with the row and as one that was.
    for (file, word) in [
        ("", "dock-and-menu-bar"),
        ("[menubar]\nicon = false\n", "dock-only"),
        ("[menubar]\ndock = false\n", "menu-bar-only"),
        ("[menubar]\nicon = false\ndock = false\n", "menu-bar-only"),
        ("[menubar]\nicon = true\ndock = true\n", "dock-and-menu-bar"),
    ] {
        show(cx, handle, &view, &Config::parse(file).unwrap());
        drawn(cx, handle);
        assert!(said(cx, &view).contains(&format!("app icon: {word}\n")), "{file:?} comes to {word}\n{}", said(cx, &view));
    }

    // What a pick writes is read back as the same word by the page.
    for (_, word) in WORDS {
        let written = crate::config_edit::apply("", &Pick::AppIcon(word).changes()).unwrap();
        show(cx, handle, &view, &Config::parse(&written).unwrap());
        drawn(cx, handle);
        assert!(said(cx, &view).contains(&format!("app icon: {}\n", word.word())), "{written}\n{}", said(cx, &view));
    }
}

/// `pack_settings_same_thing_twice_1129`: `Show app icon: Dock only` takes the icon of the menu bar away, so the row `Click on the menu bar icon` of the Keyboard page could never act there. It is not drawn,
/// the search does not find it and the palette has no door to it; with an icon in the menu bar (both icons, or the menu bar alone) it is all three again.
#[gpui_kit::test]
fn the_click_on_the_menu_bar_icon_is_a_row_only_where_there_is_an_icon_to_click(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    for (file, there) in [("", true), ("[menubar]\nicon = false\n", false), ("[menubar]\ndock = false\n", true), ("[menubar]\nicon = false\ndock = false\n", true), ("[menubar]\nicon = true\n", true)] {
        let config = Config::parse(file).unwrap();
        show(cx, handle, &view, &config);
        let drawn_on_the_page = drawn(cx, handle).has("settings-row-click-on-the-menu-bar-icon");
        let found_by_the_search = cx.update(|cx| view.read(cx).searchable_plan(Page::Shortcuts).iter().any(|(title, ..)| *title == "Click on the menu bar icon"));
        let has_a_door = crate::settings_ui::rows::listed_for(&config).iter().any(|door| door.page == Page::Shortcuts && door.title == "Click on the menu bar icon");
        assert_eq!((drawn_on_the_page, found_by_the_search, has_a_door), (there, there, there), "{file:?}: on the page, in the search, as a door");
    }
}

/// A PC has no Dock: where the pages are drawn as Windows draws them the row is the switch of the icon in the tray, with the controls and the title that it had, and none of the three words.
#[gpui_kit::test]
fn a_pc_has_the_switch_of_the_tray_icon_and_no_word_of_the_dock_and_a_mac_has_the_words_and_no_switch(cx: &mut TestAppContext) {
    for windows in [true, false] {
        let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
        let _windows = windows.then(PretendWindows::on);
        let draw = |cx: &mut TestAppContext| super::welcome_settings::narrow(cx, handle, 900.0, 1400.0);
        let boxes = if windows { crate::keymap::windows::as_a_pc(|| draw(cx)) } else { draw(cx) };
        let shown = boxes.0.keys().collect::<Vec<_>>();
        assert_eq!(boxes.has("menubar-icon"), windows, "the switch is a PC's alone (windows: {windows}); drawn: {shown:?}");
        for (name, _) in WORDS {
            assert_eq!(boxes.has(name), !windows, "{name} is a Mac's alone (windows: {windows}); drawn: {shown:?}");
        }
        let title = if windows { "settings-row-tray-icon" } else { "settings-row-show-app-icon" };
        assert!(boxes.has(title), "the row is titled as the system says it, `{title}` (windows: {windows}); drawn: {shown:?}");
    }
}
