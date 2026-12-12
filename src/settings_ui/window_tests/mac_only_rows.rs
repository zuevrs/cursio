//! The settings that only a Mac can keep, on Windows (`build177_win_keys_fonts_and_look`, t6): where the pages are drawn as Windows draws them, the
//! keys that work from any app (Quick Entry's until item 5 of `build300_win_long_tail_window_place`, and p4-2 of `build199_win_one_row_native`: Point at screen) and dictation have one quiet line,
//! `Not available on Windows`, where their control stood, and no control; where the pages are drawn as a Mac draws them, they have their controls and not the line. The click on
//! the menu bar icon, and Secure Keyboard Entry with the form of it at a password prompt (the call is the Mac's, `secure_input.rs`; t7 of `build218_win_thread_comes_up` had these
//! two show the line) have no row at all on Windows: all three are hidden there (w1 of `build208_win_words_and_dead_rows`, `hidden_rows.rs`), and `each_page_draws` holds them
//! to that. The Dock icon's bounce has no setting to show either way.
//!
//! Mended to the NEW fact (`build300_win_long_tail_window_place`, items 1 to 3): Show Cursio, Answer agents and Next waiting agent (keys that Windows holds for the program from any
//! app), the icon of the program (the tray's on a PC) and the login item are not a Mac's alone, so they are not in `THEM` (it was ten, it is six) and a test of their own says they
//! have their controls where the pages are drawn as Windows draws them.
//!
//! The Dock badge (with what it counts) was the other two of eight until `build209_win_notifications_taskbar` (n5): on Windows the number is laid over
//! the button of the window on the taskbar, so its two rows work there, and a test of their own says they have their controls where the pages are
//! drawn as Windows draws them.
//!
//! The glass look was on this list until Windows could show the desktop through its window too (`build213`): its row is the same on both, and says why
//! when a computer cannot.

use super::welcome_settings::narrow;
use super::*;
use crate::settings_ui::mac_only::{self, MacOnly};

/// Has the pages drawn as Windows draws them, and puts them back as the system of the test has them whatever a test did before it failed: the
/// window tests of one run share the one flag, and a test holds the window (`settings_window`) while it is set.
pub(super) struct PretendWindows;

impl PretendWindows {
    pub(super) fn on() -> PretendWindows {
        mac_only::pretend_windows(true);
        PretendWindows
    }
}

impl Drop for PretendWindows {
    fn drop(&mut self) {
        mac_only::pretend_windows(false);
    }
}

/// Each of them: the page that holds it, and the controls that a Mac draws for it, by the names a script clicks.
// Mended to the NEW fact (build209, n6): the two rows of the Dock badge are not a Mac's alone any more (the number is on the button of the taskbar), and the row of
// the Interface style is not either since `build213` (its cards are drawn on Windows too), so they were eight and not eleven, and
// `the_number_on_the_button_has_its_two_rows_...` below holds the other two. The last two are the rows of the Terminal page that keep other programs from reading the
// keys (`build218_win_thread_comes_up`, t7): a Mac draws their controls, and a Windows page draws no row for either (`ABSENT`), so they are ten. Mended to the NEW fact (build300,
// items 1 to 3): `Show Cursio`, `Answer agents`, `Next waiting agent` and the row of the icon are not a Mac's alone now (`the_four_keys_...` below holds them), so they are six.
// And (item 5) `Quick Entry`'s key is not either: a PC brings the small bar with it, so they are five.
const THEM: [(Page, MacOnly, &[&str]); 5] = [
    (Page::Shortcuts, MacOnly::MenuBarClick, &["menubar-click-quick-entry", "menubar-click-menu"]),
    (Page::Shortcuts, MacOnly::RegionKey, &["shortcut-3", "region-talk"]),
    // MENDED to the new fact: the row `Language` has a fourth word, `Automatic`, so it is a list under the chip `select-voice-language` and not a segment (`voice-language-system`), and the
    // row `Input device` is a button, `voice-input-open`, that only a Mac draws.
    (
        Page::Dictation,
        MacOnly::Dictation,
        &["dictation", "voice-mode-hold", "voice-mode-toggle", "voice-send", "voice-device", "select-voice-language", "voice-input-open", "shortcut-1"],
    ),
    (Page::Terminal, MacOnly::SecureKeyboardEntry, &["secure-keyboard-entry"]),
    (Page::Terminal, MacOnly::PasswordPrompts, &["auto-secure-input"]),
];

/// What each page draws of the four, once as the system of the test has the pages and once as Windows does: the controls only where they work, the
/// line only where they do not.
fn each_page_draws(cx: &mut TestAppContext, windows: bool) {
    for (page, setting, controls) in THEM {
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        // The rows that Dictation and the Keyboard page keep behind `More` are drawn once it is open.
        if page == Page::Dictation {
            open_more(cx, handle, &view, dictation_page::MORE_ID);
        }
        if page == Page::Shortcuts {
            open_more(cx, handle, &view, crate::settings_ui::keyboard_page::MORE_ID);
        }
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        let shown = boxes.0.keys().collect::<Vec<_>>();
        for name in controls {
            assert_eq!(boxes.has(name), !windows, "{}: {name} is drawn only where it does something (windows: {windows}); drawn: {shown:?}", setting.title());
        }
        let line = format!("not-on-windows-{}", setting.word());
        // The menu bar icon, the click on it and the two rows of the lock on what is typed are not drawn on Windows, with or without a line (`mac_only::ABSENT`, w1 of
        // `build208_win_words_and_dead_rows`).
        let hidden = windows && mac_only::absent_on(true, page, setting.title());
        assert_eq!(boxes.has(&line), windows && !hidden, "{}: {line} is drawn only on Windows, and not for a row that is hidden there; drawn: {shown:?}", setting.title());
        let title = format!("settings-row-{}", setting.title().to_lowercase().replace(' ', "-"));
        if hidden {
            assert!(!boxes.has(&title), "{}: a Windows page has no row for it; drawn: {shown:?}", setting.title());
        } else if windows {
            // The line stands in the row of the setting, which still has its title. `settings-row-NAME` is the title's own box and not the row's (a row with
            // words under its title is taller, and its control starts at the row's top), so the line is looked for on the title's line: its middle is within the
            // title's height.
            if boxes.has(&title) {
                let (title, line) = (boxes.at(&title), boxes.at(&line));
                let middle = (line.y + line.bottom()) / 2.0;
                assert!(middle >= title.y && middle <= title.bottom(), "{}: the line {line:?} is on the line of the row's title {title:?}", setting.title());
            }
        }
    }
}

#[gpui_kit::test]
fn on_windows_the_key_of_the_screen_and_dictation_have_the_one_line_and_no_control_and_the_click_on_the_menu_bar_icon_and_secure_keyboard_entry_have_no_row(cx: &mut TestAppContext) {
    each_page_draws(cx, true);
}

#[gpui_kit::test]
fn on_a_mac_the_same_five_have_their_controls_and_not_the_line(cx: &mut TestAppContext) {
    each_page_draws(cx, false);
}

/// The rows that were a Mac's alone until `build300_win_long_tail_window_place` (items 1 to 3), each with the page that holds it, the control that a script clicks, the word that named its
/// line, and its title as a PC says it and as a Mac does: the four keys that work from any app (the fourth is the small bar's, item 5) and the login item. (The icon of the program was
/// a sixth: its row is `Tray icon` on a PC and `Show app icon` on a Mac since b3176, with a control of its own on each, so it is no row of this table: `app_icon_row.rs` holds both.)
const THE_NEW_ONES: [(Page, &str, &str, &str, &str); 5] = [
    (Page::Shortcuts, "shortcut-0", "summon", "Show Cursio", "Show Cursio"),
    (Page::Shortcuts, "shortcut-2", "agents-key", "Answer the waiting agent", "Answer the waiting agent"),
    (Page::Shortcuts, "shortcut-4", "next-waiting", "Go to the waiting agent", "Go to the waiting agent"),
    (Page::Shortcuts, "shortcut-5", "quick-entry", "Quick entry", "Quick entry"),
    (Page::General, "login-item", "login-item", "Open at login", "Open at login"),
];

// The NEW fact (build300, items 1 to 3): where the pages are drawn as Windows draws them, the three keys have the wells that set them (a key that Windows holds from any app is
// registered by `hotkey/win32.rs`), the icon has its switch (it is the tray's: `tray.rs`), and the login item has its switch (a value of the person's own `Run` key: `login_item/run.rs`),
// and none of the five has the line `Not available on Windows` that stood in their place. The words are the PC's: the icon's row is the `Tray icon` (held in `app_icon_row.rs` since b3176).
#[gpui_kit::test]
fn the_four_keys_and_the_login_item_have_their_controls_and_not_the_line_on_windows_as_on_a_mac(cx: &mut TestAppContext) {
    for windows in [true, false] {
        for (page, control, word, on_a_pc, on_a_mac) in THE_NEW_ONES {
            let (_guard, handle, _view) = settings_window(cx, page, &Config::default());
            let _windows = windows.then(PretendWindows::on);
            let draw = |cx: &mut TestAppContext| narrow(cx, handle, 900.0, 1400.0);
            let boxes = if windows { crate::keymap::windows::as_a_pc(|| draw(cx)) } else { draw(cx) };
            let shown = boxes.0.keys().collect::<Vec<_>>();
            assert!(boxes.has(control), "{on_a_mac}: {control} is drawn where it works, on Windows too (windows: {windows}); drawn: {shown:?}");
            let line = format!("not-on-windows-{word}");
            assert!(!boxes.has(&line), "{line} says a thing that is no longer so (windows: {windows}); drawn: {shown:?}");
            let title = format!("settings-row-{}", (if windows { on_a_pc } else { on_a_mac }).to_lowercase().replace(' ', "-"));
            assert!(boxes.has(&title), "the row is titled as the system says it, `{title}` (windows: {windows}); drawn: {shown:?}");
        }
    }
}

/// What goes with a key that only a Mac has goes with it: the way to the key of dictation, which sends the person to a page that has no key to set, is not on the
/// page of the keys on Windows (and is, where dictation is). `Talk after picture` is a control of the entry above, which is in `THEM`.
fn the_way_to_the_key_of_dictation(cx: &mut TestAppContext, windows: bool) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    open_more(cx, handle, &view, crate::settings_ui::keyboard_page::MORE_ID);
    let _windows = windows.then(PretendWindows::on);
    let boxes = narrow(cx, handle, 900.0, 1400.0);
    let shown = boxes.0.keys().collect::<Vec<_>>();
    assert_eq!(boxes.has("link-dictation-key"), !windows, "the way to the dictation key is drawn only where there is a key to set (windows: {windows}); drawn: {shown:?}");
}

#[gpui_kit::test]
fn on_windows_the_page_of_the_keys_has_no_way_to_the_key_of_dictation(cx: &mut TestAppContext) {
    the_way_to_the_key_of_dictation(cx, true);
}

#[gpui_kit::test]
fn on_a_mac_the_page_of_the_keys_has_the_way_to_the_key_of_dictation(cx: &mut TestAppContext) {
    the_way_to_the_key_of_dictation(cx, false);
}

/// The row of the number on the icon, with the control that a Mac draws for it, by the name a script clicks (the row `Dock badge counts` that stood beside it is gone: the Badge cells of the grid say what the number counts).
const THE_NUMBER: [(&str, &[&str]); 1] = [("dock-badge", &["dock-badge"])];

// The NEW fact (build209, n5 and n6): the number is on the button of the window on the taskbar (`os_taskbar`), so where the pages are drawn as Windows draws them
// the Dock badge and what it counts have their controls, as on a Mac, and neither has the line that said `Not available on Windows`.
#[gpui_kit::test]
fn on_windows_the_number_on_the_button_has_its_row_with_its_control_and_not_the_line(cx: &mut TestAppContext) {
    for windows in [true, false] {
        let (_guard, handle, _view) = settings_window(cx, Page::Notifications, &Config::default());
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        let shown = boxes.0.keys().collect::<Vec<_>>();
        for (word, controls) in THE_NUMBER {
            for name in controls {
                assert!(boxes.has(name), "{name} is drawn where the number is on the taskbar button (windows: {windows}); drawn: {shown:?}");
            }
            let line = format!("not-on-windows-{word}");
            assert!(!boxes.has(&line), "{line} says a thing that is no longer so (windows: {windows}); drawn: {shown:?}");
        }
    }
}

// What the window says when the system would not give a key (`Shell::problems`, from `shell/place.rs` on a PC) is drawn on the page of the keys as a line of its own, on Windows too: a key
// that another program already holds is told in words and is never silent. (The shell's side of it is `shell::place_tests`.)
#[gpui_kit::test]
fn a_key_that_another_program_holds_is_told_in_words_on_the_page_of_the_keys_on_windows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let _windows = PretendWindows::on();
    let said = "Show Cursio: Ctrl+Alt+C is not available: another program already uses that shortcut";
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_trouble(vec![said.to_string()], cx))).expect("the window is open");
    let lines: Vec<String> = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.items(Page::Shortcuts, window, cx).into_iter().filter_map(|item| if let Item::Trouble(line) = item { Some(line.to_string()) } else { None }).collect())
        })
        .expect("the window is open");
    assert_eq!(lines, [said], "the page of the keys says what the system said, once, on Windows");
}

/// The title of the row of a key that works from any app is the name of its shortcut (`shortcut_name`, which the message of a taken key says too), so that the
/// list of `MacOnly` and the page cannot say two names.
#[test]
fn the_rows_of_the_keys_from_any_app_that_a_mac_keeps_are_titled_as_their_shortcuts_are_named() {
    use crate::settings_ui::{shortcut_name, Shortcut};
    // Mended to the NEW fact (build300, items 2 and 5): the other four keys are drawn on a PC too, and their rows are titled by `shortcut_name` itself (`shortcut_items`), so only
    // one is left in `MacOnly` to be held to it.
    assert_eq!(MacOnly::RegionKey.title(), shortcut_name(Shortcut::Region), "{:?}", MacOnly::RegionKey);
}

#[gpui_kit::test]
fn the_dock_icons_bounce_has_no_row_in_any_page_so_there_is_no_control_of_it_to_stand_for(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let mut found = Vec::new();
    for page in Page::ALL {
        for (title, _, words, _) in cx.update(|cx| view.read(cx).searchable_of(page)) {
            let said = format!("{title} {words}").to_lowercase();
            if said.contains("dock") && said.contains("bounce") {
                found.push(title);
            }
        }
    }
    assert!(found.is_empty(), "a row for the Dock icon's bounce is in the settings now, and it is a Mac's alone: add it to `MacOnly`, and to the list above: {found:?}");
}
