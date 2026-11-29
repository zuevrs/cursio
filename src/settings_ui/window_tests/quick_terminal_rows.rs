//! The rows of the Quick Terminal on the Keyboard page (`quick_terminal_rows.rs`): the switch stands alone while the panel is off, the seven rows come under it with the panel on, each control picks
//! what its row says and nothing else, its key is refused where another shortcut has it, the search finds the rows by what a person would call the panel, and a page drawn as Windows draws it
//! has none of them. Nothing here pins a size, a colour, a word of the window or a gap: the rows are told apart by the names a script clicks and by the pick each makes.

use super::cursor_rows::into_view;
use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;
use crate::config::{QuickDisplay, QuickEdge};
use crate::quick_terminal;
use crate::settings_ui::quick_terminal_rows as words;

/// The titles of the eight rows, as the page says them: the page's own functions, so that no word of the window is typed here a second time.
fn own_titles() -> [&'static str; 8] {
    [
        words::switch_title(),
        shortcut_name(Shortcut::QuickTerminal),
        words::display_title(),
        words::edge_title(),
        words::width_title(),
        words::height_title(),
        words::blur_title(),
        words::sharing_title(),
    ]
}

/// The panel switched on, as the file says it, with the edge pinned to the left so that the width and the height are not the same two numbers.
fn on() -> Config {
    Config::parse("[quick_terminal]\nenabled = true\nedge = \"left\"\n").expect("a config the test wrote")
}

/// The controls of the seven rows under the switch, by the names a script clicks: the well of the key, the three words of the display, the chip of the edge, the two steppers and the two switches.
const UNDER: [&str; 10] = [
    "shortcut-7",
    "quick-terminal-display-mouse",
    "quick-terminal-display-active-window",
    "quick-terminal-display-menu-bar",
    "select-quick-terminal-edge",
    "quick-terminal-width-down",
    "quick-terminal-width-up",
    "quick-terminal-height-up",
    "quick-terminal-hide-on-blur",
    "quick-terminal-hide-during-sharing",
];

/// The titles of the rows of the page of the keys, in the order the page draws them.
fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::Shortcuts, window, cx).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn while_the_panel_is_off_the_page_has_its_switch_and_no_row_under_it_and_says_nothing_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let boxes = narrow(cx, handle, 900.0, 1400.0);
    let shown = boxes.0.keys().collect::<Vec<_>>();
    assert!(boxes.has("quick-terminal"), "the switch is drawn; drawn: {shown:?}");
    for name in UNDER {
        assert!(!boxes.has(name), "{name} is drawn only while the panel is on; drawn: {shown:?}");
    }
    assert_eq!(titles(cx, handle, &view).iter().filter(|title| own_titles().contains(title)).count(), 1, "one row of its own while it is off");
    let told = said(cx, &view);
    assert!(!told.contains("quick terminal:"), "a page that has the panel off says what it said before the panel was there: {told}");
}

#[gpui_kit::test]
fn with_the_panel_on_the_seven_rows_come_under_the_switch_and_a_script_is_told_how_they_stand(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &on());
    let boxes = narrow(cx, handle, 900.0, 1400.0);
    let shown = boxes.0.keys().collect::<Vec<_>>();
    assert!(boxes.has("quick-terminal"), "the switch is drawn; drawn: {shown:?}");
    for name in UNDER {
        assert!(boxes.has(name), "{name} is drawn while the panel is on; drawn: {shown:?}");
    }
    assert_eq!(titles(cx, handle, &view).iter().filter(|title| own_titles().contains(title)).count(), 8, "the switch and the seven rows under it");
    let (across, down) = quick_terminal::shares(QuickEdge::Left, None, None);
    let told = said(cx, &view);
    assert!(
        told.contains(&format!("  quick terminal: key off, opens on mouse, pinned to left, {across}% by {down}%, hide when focus is lost true, out of screen sharing false\n")),
        "the page says how the panel stands to a script: {told}"
    );
}

#[gpui_kit::test]
fn each_control_picks_what_its_row_says_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &on());
    let (picked, _listening) = listen(cx, &view);
    narrow(cx, handle, 900.0, 1400.0);
    // Against a side the panel is a fifth of the width and the whole of the height: the width has a step up and the height has one down.
    let (across, down) = quick_terminal::shares(QuickEdge::Left, None, None);
    assert_eq!((across, down), (20, 100));

    click(cx, handle, "quick-terminal-display-active-window");
    click(cx, handle, "quick-terminal-width-up");
    click(cx, handle, "quick-terminal-height-down");
    click(cx, handle, "quick-terminal-hide-on-blur");
    click(cx, handle, "quick-terminal-hide-during-sharing");
    assert_eq!(
        *picked.borrow(),
        [
            Pick::QuickDisplay(QuickDisplay::Window),
            Pick::QuickWidth(across + 5),
            Pick::QuickHeight(down - 5),
            Pick::QuickHideOnBlur(false),
            Pick::QuickHideDuringSharing(true),
        ],
        "a press is one pick, of the word or the number that its row says"
    );
    // The chip of the edge opens a list of five, and a press on a word of it is the pick of that edge.
    picked.borrow_mut().clear();
    into_view(cx, handle, &view, "select-quick-terminal-edge");
    click(cx, handle, "select-quick-terminal-edge");
    let open = drawn(cx, handle);
    for word in ["off", "top", "left", "right", "bottom"] {
        assert!(open.has(&format!("quick-terminal-edge-{word}")), "{word} is one of the five edges; what is: {:?}", open.0.keys().filter(|name| name.contains("quick-terminal-edge")).collect::<Vec<_>>());
    }
    click(cx, handle, "quick-terminal-edge-bottom");
    assert_eq!(*picked.borrow(), [Pick::QuickEdge(QuickEdge::Bottom)], "a press on an edge is the one pick");
}

#[gpui_kit::test]
fn the_switch_picks_the_panel_and_touches_no_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    narrow(cx, handle, 900.0, 1400.0);
    click(cx, handle, "quick-terminal");
    assert_eq!(*picked.borrow(), [Pick::QuickTerminal(true)], "a press on the switch is the one pick; the key is the person's to set");
}

#[gpui_kit::test]
fn a_key_that_is_recorded_is_the_pick_and_one_that_another_shortcut_has_is_refused_by_the_name_of_its_row(cx: &mut TestAppContext) {
    // The key that drops the whole window is the window's own, set by the file, and is not touched by the panel.
    let config = Config::parse("[hotkey]\nenabled = true\nkey = \"ctrl-alt-c\"\n[quick_terminal]\nenabled = true\n").expect("a config the test wrote");
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    let (picked, _listening) = listen(cx, &view);
    narrow(cx, handle, 900.0, 1400.0);
    click(cx, handle, "shortcut-7");
    assert!(said(cx, &view).contains("recording QuickTerminal"), "the key well listens: {}", said(cx, &view));
    let press_key = |cx: &mut TestAppContext, keys: &str| {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
        })
        .expect("the window is open");
        drawn(cx, handle);
    };
    // The key of the window is refused by the name of its row: the well goes on listening and picks nothing.
    press_key(cx, "ctrl-alt-c");
    assert!(picked.borrow().is_empty(), "no pick for a key that is taken: {:?}", picked.borrow());
    assert!(said(cx, &view).contains("recording QuickTerminal (refused: "), "and it goes on listening, and says why: {}", said(cx, &view));
    press_key(cx, "ctrl-alt-j");
    assert_eq!(*picked.borrow(), [Pick::Shortcut(Shortcut::QuickTerminal, Some("ctrl-alt-j".to_string()))], "a key that is free is the pick");
}

#[gpui_kit::test]
fn the_key_of_the_panel_is_one_that_another_shortcut_may_not_take_while_the_panel_is_on_and_has_a_key(cx: &mut TestAppContext) {
    let mut config = on();
    config.quick_terminal.key = "ctrl-alt-j".to_string();
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    drawn(cx, handle);
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.used_by(Shortcut::Region, "ctrl-alt-j"), Some(shortcut_name(Shortcut::QuickTerminal)), "pointing at the screen is told whose key it is");
        assert_eq!(view.used_by(Shortcut::QuickTerminal, "ctrl-alt-j"), None, "a shortcut is not refused its own keys");
    });
    // Off, the key is not asked of the system, so it is nobody's: another shortcut may have it.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.config.quick_terminal.enabled = false;
            cx.notify();
        })
    })
    .expect("the window is open");
    cx.update(|cx| assert_eq!(view.read(cx).used_by(Shortcut::Region, "ctrl-alt-j"), None, "a panel that is off holds no key"));
}

#[gpui_kit::test]
fn the_search_finds_the_rows_by_what_a_person_would_call_the_panel(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &on());
    for (query, title) in [
        ("quick terminal", words::switch_title()),
        ("quake", words::switch_title()),
        ("dropdown", words::switch_title()),
        ("floating terminal", words::switch_title()),
        ("pin edge", words::edge_title()),
        ("screen sharing", words::sharing_title()),
    ] {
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
        assert!(found.iter().any(|(page, found, ..)| *page == Page::Shortcuts && *found == title), "{query:?} finds {title:?}: {found:?}");
    }
}

#[gpui_kit::test]
fn a_page_drawn_as_windows_draws_it_has_none_of_the_rows_even_with_the_panel_on(cx: &mut TestAppContext) {
    for windows in [true, false] {
        let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &on());
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        let shown = boxes.0.keys().collect::<Vec<_>>();
        for name in UNDER.iter().chain(["quick-terminal"].iter()) {
            assert_eq!(boxes.has(name), !windows, "{name}: a panel of the system's own kind is a Mac's, so a PC draws no row for it (windows: {windows}); drawn: {shown:?}");
        }
        assert_eq!(said(cx, &view).contains("quick terminal:"), !windows, "and a script is told of it only where it is (windows: {windows})");
        assert_eq!(titles(cx, handle, &view).iter().any(|title| own_titles().contains(title)), !windows, "and the page lists no row of it (windows: {windows})");
    }
}
