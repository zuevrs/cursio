//! The settings that only a Mac can keep, on Windows (`build177_win_keys_fonts_and_look`, t6): where the pages are drawn as Windows draws them, the
//! glass look, Quick Entry's key and the Dock badge (with what it counts) have one quiet line, `Not available on Windows`, where their control
//! stood, and no control; where the pages are drawn as a Mac draws them, they have their controls and not the line. The Dock icon's bounce has no
//! setting to show either way.

use super::welcome_settings::narrow;
use super::*;
use crate::settings_ui::mac_only::{self, MacOnly};

/// Has the pages drawn as Windows draws them, and puts them back as the system of the test has them whatever a test did before it failed: the
/// window tests of one run share the one flag, and a test holds the window (`settings_window`) while it is set.
struct PretendWindows;

impl PretendWindows {
    fn on() -> PretendWindows {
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
const THEM: [(Page, MacOnly, &[&str]); 4] = [
    (Page::Appearance, MacOnly::Glass, &["style-card-glass", "style-card-classic"]),
    (Page::Shortcuts, MacOnly::QuickEntryKey, &["shortcut-5"]),
    (Page::Notifications, MacOnly::DockBadge, &["dock-badge"]),
    (Page::Notifications, MacOnly::DockBadgeCounts, &["dock-badge-counts-waiting", "dock-badge-counts-waiting-and-done"]),
];

/// What each page draws of the four, once as the system of the test has the pages and once as Windows does: the controls only where they work, the
/// line only where they do not.
fn each_page_draws(cx: &mut TestAppContext, windows: bool) {
    for (page, setting, controls) in THEM {
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        let _windows = windows.then(PretendWindows::on);
        let boxes = narrow(cx, handle, 900.0, 1400.0);
        let shown = boxes.0.keys().collect::<Vec<_>>();
        for name in controls {
            assert_eq!(boxes.has(name), !windows, "{}: {name} is drawn only where it does something (windows: {windows}); drawn: {shown:?}", setting.title());
        }
        let line = format!("not-on-windows-{}", setting.word());
        assert_eq!(boxes.has(&line), windows, "{}: {line} is drawn only on Windows; drawn: {shown:?}", setting.title());
        if windows {
            // The line stands in the row of the setting, which still has its title. `settings-row-NAME` is the title's own box and not the row's (a row with
            // words under its title is taller, and its control starts at the row's top), so the line is looked for on the title's line: its middle is within the
            // title's height.
            let title = format!("settings-row-{}", setting.title().to_lowercase().replace(' ', "-"));
            if boxes.has(&title) {
                let (title, line) = (boxes.at(&title), boxes.at(&line));
                let middle = (line.y + line.bottom()) / 2.0;
                assert!(middle >= title.y && middle <= title.bottom(), "{}: the line {line:?} is on the line of the row's title {title:?}", setting.title());
            }
        }
        if setting == MacOnly::Glass {
            let said = said(cx, &view);
            assert_eq!(said.contains("note: Not available on Windows\n"), windows, "{said}");
            assert_eq!(said.contains("cards: classic only;"), windows, "{said}");
        }
    }
}

#[gpui_kit::test]
fn on_windows_the_glass_the_quick_entry_key_and_the_dock_badge_have_the_one_line_and_no_control(cx: &mut TestAppContext) {
    each_page_draws(cx, true);
}

#[cfg(unix)]
#[gpui_kit::test]
fn on_a_mac_the_same_four_have_their_controls_and_not_the_line(cx: &mut TestAppContext) {
    each_page_draws(cx, false);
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
