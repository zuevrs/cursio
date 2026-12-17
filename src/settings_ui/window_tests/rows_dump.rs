//! The rows of every page of the settings, as a window of each system lists them, one line for a row, in the order of its page (`build208_win_words_and_dead_rows`, w7).
//!
//! The list is made from the rows the page is drawn from (`SettingsView::items`, flattened as the search reads them) and not from a picture: for Windows twice, with the
//! rows that only a Mac has drawn (`before`: the pages as they were) and left out (`after`), and once as the system of the test has them. The words are said as Windows
//! says them (`os_words`, the pairs of whole lines). `CURSIO_ROWS_DUMP` names a folder, and the lists are written there (`rows_before.txt`, `rows_after.txt`,
//! `rows_mac.txt`) so that a person can read what a change did to each page, and the Mac's can be compared byte for byte with what it was.

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::os_words::{file_words_as, system_words_as};
use crate::settings_ui::mac_only;

/// Has the rows of `ABSENT` drawn on a Windows page too, as the pages were before they were left out; put back to off whatever a test did before it failed.
struct WithAbsent;

impl WithAbsent {
    fn on() -> WithAbsent {
        mac_only::show_absent(true);
        WithAbsent
    }
}

impl Drop for WithAbsent {
    fn drop(&mut self) {
        mac_only::show_absent(false);
    }
}

/// What a row says in the words of the system: a line that goes through `os_words` says it so already where the pages were mended to ask, and is said so here for a
/// page that was not (the pairs are whole lines, so a line that is not one is not touched).
fn said_as(windows: bool, line: &str) -> String {
    file_words_as(windows, system_words_as(windows, line)).to_string()
}

/// A row of a page: the page, the title of the row as the page says it, and the line that the list has for it (the group of advanced settings it is in, if any, its
/// title and the words under it, as the system says them).
type Row = (Page, String, String);

/// Every row of every page, for a window of Windows (`windows`, with the rows that only a Mac has when `with_absent`) or of the system of the test.
fn rows_of_every_page(cx: &mut TestAppContext, windows: bool, with_absent: bool) -> Vec<Row> {
    let mut all = Vec::new();
    for page in Page::ALL {
        // The window is held while the flags are set, and they are put back before it is let go.
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        let _windows = windows.then(PretendWindows::on);
        let _absent = (windows && with_absent).then(WithAbsent::on);
        let mut rows = Vec::new();
        // The Agents page is drawn a tab at a time: the tabs that hold rows for every agent are read each as the page draws it (the tab of one agent has a card that hangs on the agent that is picked).
        let tabs: &[Option<crate::settings_ui::agent_card::Tab>] = if page == Page::Agents {
            &[None, Some(crate::settings_ui::agent_card::Tab::Thread), Some(crate::settings_ui::agent_card::Tab::Workers)]
        } else {
            &[None]
        };
        for tab in tabs {
            if let Some(tab) = tab {
                super::agents_calm::open_tab(cx, handle, &view, *tab);
            }
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| searchable(&view.items(page, window, cx), None, &mut rows))).expect("the window is open");
        }
        for (title, detail, _words, group) in rows {
            let group = group.map(|group| format!("[{group}] ")).unwrap_or_default();
            let (said_title, detail) = (said_as(windows, title), said_as(windows, &detail));
            let line = if detail.is_empty() { format!("{group}{said_title}") } else { format!("{group}{said_title} -- {detail}") };
            all.push((page, title.to_string(), line));
        }
    }
    all
}

/// The list as a text: a heading for each page, and a line for each row under it.
fn text_of(rows: &[Row]) -> String {
    let mut out = String::new();
    for page in Page::ALL {
        out.push_str(&format!("== {} ==\n", page.title()));
        for (_, _, line) in rows.iter().filter(|(there, ..)| *there == page) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[gpui_kit::test]
fn the_rows_of_every_page_are_listed_before_and_after_for_windows_and_for_the_system_of_the_test(cx: &mut TestAppContext) {
    let before = rows_of_every_page(cx, true, true);
    let after = rows_of_every_page(cx, true, false);
    let mac = rows_of_every_page(cx, false, false);
    for list in [&before, &after, &mac] {
        let text = text_of(list);
        for page in Page::ALL {
            assert!(text.contains(&format!("== {} ==\n", page.title())), "the page {} is listed", page.title());
        }
        assert!(list.len() > 100, "the pages have rows to list: {}", list.len());
    }
    // What changed on Windows is the rows that only a Mac has, and nothing else: every row of `after` was in `before`, and each that is not in `after` is one of them.
    let gone: Vec<&Row> = before.iter().filter(|row| !after.contains(row)).collect();
    for (page, title, line) in &gone {
        assert!(mac_only::absent_on(true, *page, title), "`{line}` is gone from the {} page and is not one of the rows that only a Mac has", page.title());
    }
    // Mended to the new fact (build274, build275): the keys of the rail's tiles and the taps for its pull are asked of the Mac's own calls, so their rows are a sixth and a seventh that a Windows page does not have.
    // Mended to the NEW fact (build300, items 1 and 3): the row of the menu bar icon (the tray icon on a PC) and the login item are drawn on Windows now, so they are no longer two of the rows that go: five are left.
    // Mended to the NEW fact (b2336): the row `Stay quiet in a Focus` is a Mac's own too (a Focus is what `INFocusStatusCenter` tells, `macos::focus_is_on`; Windows has none to ask), so it is a sixth that a Windows page does not have.
    // Mended to the NEW fact (b3493): the row `Show window on launch` is a Mac's own key too (a PC always opens the window), so it is a seventh that a Windows page does not have.
    // Mended to the NEW fact (b3305): the row `Pane glass` is a Mac's own too (the layer of glass under a pane is the system's liquid glass, `macos::place_pane_glass`; Windows has none to ask), so it is an eighth that a Windows page does not have (seven on the stack before the pack).
    // Mended to the NEW fact: the row `App icon artwork` (the Dock's artwork, `dock_icon.rs`) is a Mac's own too, so it is a ninth that a Windows page does not have.
    // Mended to the NEW fact (b3498): the row `Use Display P3` is a Mac's own too (the colour space of the window's layer is a Mac's to tag, `macos::set_display_p3`), so it is a tenth that a Windows page does not have.
    // Mended to the NEW fact (b4258): the row `Fence OpenCode, omp and Pi` is a Mac's own too (the fence is the profile of `sandbox-exec`, `fence.rs`, and `mac_only::ABSENT` holds the row since the row was added), so it is an eleventh that a Windows page does not have.
    // Mended to the NEW fact (the Quick Terminal): the switch `Quick Terminal` is a Mac's own too (the panel is a window of the system's own kind, `quick_terminal.rs`), so it is a twelfth that a Windows page does not
    // have. The seven rows under it are drawn only while it is on, which the settings of this list never have, so they are not counted here (`mac_only_rows` has them).
    // Mended to the NEW fact: the row `Remove Cursio` of About is no longer a Mac's own. Its sheet takes the program off a PC as well (the Recycle Bin, or the uninstaller that Setup left,
    // `uninstall::pc`), so `mac_only::ABSENT` does not hold it and a Windows page draws it in the words of a PC: the thirteenth that a Windows page did not have is gone from the count.
    // A computer that cannot show the desktop through a window draws no glass row: `Pane glass` hangs on the glass look (`hung.rs`) and is in neither list there, so one row fewer goes.
    let glass_row_is_drawn = before.iter().any(|(page, title, _)| *page == Page::Appearance && title == "Pane glass");
    // Mended to the NEW fact (the pack of fewer rows): `Protect password prompts` is one choice with `Secure Keyboard Entry` now, so one of the rows that only a Mac has is gone from the count.
    // Mended to the NEW fact (a spoken conversation on a PC): the page `Dictation` is a PC's too (`pc_dictation.rs`), so its rows are drawn there, and the three that only typed dictation reads (`Key mode`,
    // `Send with Return`, `Words that send`) are three more that a Windows page does not have, and so is its key (`Dictation key`: a PC holds no key for talking, `hotkey::holds_the_talk_key`; the way
    // to it from the page of the keys is a pointer, which the list does not hold): fifteen, and fourteen where no glass row is drawn.
    let expected = if glass_row_is_drawn { 15 } else { 14 };
    assert_eq!(gone.len(), expected, "the rows that only a Mac has are the ones that go (fifteen, and fourteen where no glass row is drawn): {:?}", gone.iter().map(|row| &row.2).collect::<Vec<_>>());
    assert!(after.iter().all(|row| before.contains(row)), "a row of Windows that was not there before");
    assert_ne!(text_of(&after), text_of(&mac), "a Windows window says some rows in its own words");
    if let Some(folder) = std::env::var_os("CURSIO_ROWS_DUMP") {
        let folder = std::path::PathBuf::from(folder);
        std::fs::create_dir_all(&folder).expect("the folder of the lists");
        std::fs::write(folder.join("rows_before.txt"), text_of(&before)).expect("the list before");
        std::fs::write(folder.join("rows_after.txt"), text_of(&after)).expect("the list after");
        std::fs::write(folder.join("rows_mac.txt"), text_of(&mac)).expect("the list for the Mac");
    }
}
