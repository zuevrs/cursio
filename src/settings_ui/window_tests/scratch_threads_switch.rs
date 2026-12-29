//! The switch `Folder for a Thread with no project` on the Agents page, on the tab Thread in view (b3799): whether a Thread that is started where no project is works in a folder made for it (`scratch_threads`).
//! The key had no row, so a person could turn the folders off only by writing the file. The switch shows what the start of a Thread asks (`Config::scratch_threads`: on in a person's own window
//! until the file says otherwise, off in a window that a script drives), a press writes the other end both ways (`Pick::ScratchThreads`), a file that moves it from the window's default opens
//! no fold (the row is in view), and a search finds the row and goes to its tab. What the key does to the start of a Thread is in `workspace/thread_scratch_tests.rs`. Each test holds the window it means (`OwnWindow`): a unit test is
//! not a person's own window. Nothing here pins a size, a colour or a word.

use super::agents_told::{page_down_to, rows_of_the_thread_tab};
use super::*;
use crate::testkit::config::OwnWindow;
use crate::config_edit::apply;
use catalogue_page::more::SCRATCH_THREADS;

fn is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

/// The window shows `config` (what it does when the file was written and read back).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_row_stands_on_the_tab_thread_with_a_line_under_its_title(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (titles, about) = rows_of_the_thread_tab(cx, handle, &view, tr!(SCRATCH_THREADS));
    let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == tr!(SCRATCH_THREADS)).map(|(at, _)| at).collect();
    assert_eq!(at.len(), 1, "one row, titled as the row is: {titles:?}");
    // DELETED (rule 8, a pin of look): where the row stood among its neighbours. More is cut into parts now (Undo, Thread, Messages, Sessions), and the row stands in its own part.
    assert!(about.is_some_and(|words| !words.trim().is_empty()), "the row says under its title what off does");
}

#[gpui_kit::test]
fn in_a_persons_window_the_switch_is_on_until_the_file_says_it_is_off_and_a_press_writes_the_other_end(cx: &mut TestAppContext) {
    let _own = OwnWindow::now();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-scratch-threads");
    let switch = boxes.at("settings-scratch-threads");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-scratch-folder"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing, and the start of a Thread asks for what a person's window gives: on. The switch shows that, so a press turns it off.
    assert!(Config::default().scratch_threads(), "a person's own window gives each Thread a folder until the file says otherwise");
    click(cx, handle, "settings-scratch-threads");
    assert_eq!(*picked.borrow(), [Pick::ScratchThreads(false)]);
    // What the press writes is what the next start of a Thread reads: no folder, from a file that said nothing before.
    let written = apply("", &Pick::ScratchThreads(false).changes()).unwrap();
    assert!(written.contains("scratch_threads = false"), "a plain no in the file:\n{written}");
    let off = Config::parse(&written).unwrap();
    assert!(!off.scratch_threads(), "the start of a Thread reads the press back:\n{written}");
    // The file says it is off: the switch shows off, and a press turns it on.
    show(cx, handle, &view, &off);
    page_down_to(cx, handle, &view, "settings-scratch-threads");
    click(cx, handle, "settings-scratch-threads");
    assert_eq!(*picked.borrow(), [Pick::ScratchThreads(false), Pick::ScratchThreads(true)]);
    let on = Config::parse(&apply(&written, &Pick::ScratchThreads(true).changes()).unwrap()).unwrap();
    assert!(on.scratch_threads() && on.scratch_threads == Some(true), "and the start of a Thread reads that back: a yes that the file keeps whatever the window's default is");
}

#[gpui_kit::test]
fn in_a_window_that_a_script_drives_the_switch_is_off_until_the_file_says_it_is_on(cx: &mut TestAppContext) {
    let _script = OwnWindow::scripted();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    page_down_to(cx, handle, &view, "settings-scratch-threads");
    assert!(!Config::default().scratch_threads(), "a window that a script drives starts where it always did");
    // The file says nothing: the switch is off, so a press turns it on.
    click(cx, handle, "settings-scratch-threads");
    assert_eq!(*picked.borrow(), [Pick::ScratchThreads(true)]);
    // The file says it is on: a press turns it off.
    show(cx, handle, &view, &Config::parse("scratch_threads = true").unwrap());
    page_down_to(cx, handle, &view, "settings-scratch-threads");
    click(cx, handle, "settings-scratch-threads");
    assert_eq!(*picked.borrow(), [Pick::ScratchThreads(true), Pick::ScratchThreads(false)]);
}

#[gpui_kit::test]
fn the_switch_is_in_view_on_the_tab_thread_whatever_the_file_says_and_no_fold_opens_for_folders_that_are_off(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the switch is not behind a line that has to be found, so a file that moves it from the window's default is no reason to open More, and the tab with the list does
    // not draw it.
    let _own = OwnWindow::now();
    for file in ["scratch_threads = true", "scratch_threads = false"] {
        // (One window at a time: a window holds the lock of the tests until its guard goes, so the first is closed before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(file).unwrap());
        assert!(!drawn(cx, handle).has("settings-scratch-threads"), "{file}: the tab with the list has no such switch");
        let boxes = super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
        assert!(boxes.has("settings-scratch-threads") && !is_open(cx, &view), "{file}: in view on the tab Thread, with no fold: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_search_finds_the_row_and_goes_to_the_tab_thread_with_no_fold_to_open(cx: &mut TestAppContext) {
    for typed in ["scratch", "no project", "home folder", "folder for a thread"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        // Mended to the new fact (the harness opens `More` of Terminal and Appearance for a test that starts there): the search starts on General, where no fold is open. Mended to the NEW fact (the tabs): the hit
        // shows the tab Thread of the Agents page, and no fold opens for it.
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let rows = super::agent_list::found(cx, handle, &view, typed);
        let wanted = format!("agents/{}", tr!(SCRATCH_THREADS));
        let at = rows.iter().position(|row| *row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(!said(cx, &view).contains("  advanced open: agents\n") && said(cx, &view).contains("  agent tab: thread |"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has("settings-scratch-threads"), "{typed:?}: the switch is drawn after the hit showed its tab");
    }
}

#[test]
fn the_reference_names_the_row_of_the_key() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `scratch_threads` |")).expect("REFERENCE.md has a row for scratch_threads");
    assert!(row.contains("Scratch folder"), "the row of the key says where it is set in Settings: {row}");
}
