//! What a pane's menu says for the link or the path under the pointer (b3453; Rex Beta puts `Show in Finder` for a path and `Preview` for a link first in that menu): a path of a
//! file that is there has `Show in Finder`, a web address has `Preview`, which opens the page in the Browser of the window, and what is neither (text, a mail address, a file that
//! is not there) has no line of its own, so the menu is the one it always was. The window is GPUI's test platform, where the system is asked for nothing: the files that Finder
//! would be asked for are the record of `files::opened`, and the Browser is being reached and never is.

use super::float_window_tests::{open, settle};
use super::menus::{LineDo, LinkDo, MenuLine, PaneFacts, PaneMenuKind, link_lines, pane_menu_lines};
use super::popover_kit::{click, drawn};
use super::*;
use crate::links::{FileAt, Link};
use crate::search::Match;
use alacritty_terminal::index::{Column, Line, Point as Cell};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};

fn link(uri: &str, file: Option<FileAt>) -> Link {
    Link { uri: uri.to_string(), span: Match { start: Cell::new(Line(0), Column(0)), end: Cell::new(Line(0), Column(1)) }, file }
}

fn a_file(name: &str) -> PathBuf {
    let path = crate::testkit::scratch::dir("menus-link-lines").join(name);
    std::fs::write(&path, "x").expect("a file in a scratch folder");
    path
}

fn keys_of(lines: &[MenuLine]) -> Vec<&str> {
    lines.iter().map(|line| line.key.as_str()).collect()
}

/// The keys of a link's lines: the line that the link has of its own, then `Quick Look` where the system has the panel for it (a Mac).
fn with_quick_look(own: &'static str) -> Vec<&'static str> {
    if crate::os_words::windows_words() { vec![own] } else { vec![own, "link-quick-look"] }
}

#[test]
fn a_path_of_a_file_has_show_in_finder_and_a_web_address_has_preview_and_nothing_else_has_a_line() {
    let file = a_file("notes.txt");
    let path = link(&file.to_string_lossy(), Some(FileAt { path: file.clone(), line: Some(3), column: None }));
    let lines = link_lines(&path);
    assert_eq!(keys_of(&lines), with_quick_look("link-show"), "a path that names a file that is there");
    assert!(matches!(&lines[0].what, LineDo::Link(LinkDo::Show(shown)) if *shown == file), "the line shows that very file");
    if !crate::os_words::windows_words() {
        assert!(matches!(&lines[1].what, LineDo::Link(LinkDo::QuickLook(crate::quicklook::Target::File(shown))) if *shown == file), "and Quick Look takes that very file");
    }

    // A `file:` address of a file that is there names it as well: `ls --hyperlink` prints such a link.
    // The address as the engine writes it: a Windows path is `file:///C:/...`, which `file://C:\...` is not.
    let uri = crate::testkit::file_address(&file);
    let lines = link_lines(&link(&uri, None));
    assert_eq!(keys_of(&lines), with_quick_look("link-show"));
    assert!(matches!(&lines[0].what, LineDo::Link(LinkDo::Show(shown)) if *shown == file));
    // And one of a file that is not there names nothing.
    assert!(link_lines(&link("file:///no/such/folder/for/this/test.txt", None)).is_empty());

    let lines = link_lines(&link("https://example.com/docs", None));
    assert_eq!(keys_of(&lines), with_quick_look("link-preview"), "a web address");
    assert!(matches!(&lines[0].what, LineDo::Link(LinkDo::Preview(page)) if page == "https://example.com/docs"));
    if !crate::os_words::windows_words() {
        assert!(matches!(&lines[1].what, LineDo::Link(LinkDo::QuickLook(crate::quicklook::Target::Web(page))) if page == "https://example.com/docs"), "and Quick Look takes its page");
    }
    assert_eq!(keys_of(&link_lines(&link("HTTP://example.com", None))), with_quick_look("link-preview"), "the scheme is told by its letters, not their case");

    // A mail address and an FTP address go to the programs the system has for them, and the Browser shows neither.
    assert!(link_lines(&link("mailto:me@example.com", None)).is_empty());
    assert!(link_lines(&link("ftp://example.com/pub", None)).is_empty());
    assert!(link_lines(&link("shortcuts://run-shortcut?name=x", None)).is_empty(), "an address that starts a program is not offered");
}

#[test]
fn the_lines_of_a_link_stand_first_in_the_menu_of_the_screen_and_the_head_has_none() {
    let facts = PaneFacts { link: link_lines(&link("https://example.com/docs", None)), ..Default::default() };
    let menu = pane_menu_lines(PaneMenuKind::Screen, facts.clone());
    assert_eq!(menu.keys()[0], with_quick_look("link-preview"), "the lines of the link are a group of their own, ahead of the rest");
    let head = pane_menu_lines(PaneMenuKind::Head, facts);
    assert!(!head.keys().into_iter().flatten().any(|key| key.starts_with("link-")), "the head's menu is not asked from a place on the screen");
    let plain = pane_menu_lines(PaneMenuKind::Screen, PaneFacts::default());
    assert_eq!(plain.keys()[0], ["paste", "select-all"], "no link: the menu is as it was");
}

/// What a program printed, on a screen that was cleared first, and the folder that it is in.
fn print(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId, folder: &Path, text: &str) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.cwd = Some(folder.to_path_buf());
            let mut parser = Processor::<StdSyncHandler>::new();
            let mut term = terminal.term.lock();
            parser.advance(&mut *term, b"\x1b[2J\x1b[H");
            parser.advance(&mut *term, text.as_bytes());
        });
    });
}

/// The middle of a cell of the pane's screen, in points of the window.
fn centre(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId, row: usize, column: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
    cx.update(|cx| {
        let geometry = view.read(cx).panes[&id].view.read(cx).geometry;
        gpui_kit::point(geometry.bounds.origin.x + geometry.cell.width * (column as f32 + 0.5), geometry.bounds.origin.y + geometry.cell.height * (row as f32 + 0.5))
    })
}

fn open_menu_at(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_pane_menu(id, at, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_right_button_over_a_path_or_a_web_address_has_its_line_and_over_text_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1]]);
    let folder = crate::testkit::scratch::dir("menus-link-window");
    std::fs::write(folder.join("notes.txt"), "x").expect("a file in a scratch folder");
    print(cx, &view, 1, &folder, "see notes.txt and https://example.com/docs ok\r\n");
    settle(cx, handle);
    // `see ` is four cells, `notes.txt` the nine after it, ` and ` five, and the address starts at the eighteenth.
    let at = centre(cx, &view, 1, 0, 6);
    open_menu_at(cx, handle, &view, 1, at);
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-link-show".to_string()) && !names.contains(&"pane-menu-link-preview".to_string()), "over the path: {names:?}");
    assert_eq!(names.contains(&"pane-menu-link-quick-look".to_string()), !crate::os_words::windows_words(), "a Mac's menu has Quick Look over the path: {names:?}");
    let at = centre(cx, &view, 1, 0, 22);
    open_menu_at(cx, handle, &view, 1, at);
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-link-preview".to_string()) && !names.contains(&"pane-menu-link-show".to_string()), "over the address: {names:?}");
    assert_eq!(names.contains(&"pane-menu-link-quick-look".to_string()), !crate::os_words::windows_words(), "and over the address: {names:?}");
    let at = centre(cx, &view, 1, 0, 1);
    open_menu_at(cx, handle, &view, 1, at);
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-paste".to_string()) && !names.iter().any(|name| name.starts_with("pane-menu-link-")), "over plain text the menu is the one it was: {names:?}");
}

#[gpui_kit::test]
fn show_in_finder_asks_the_system_to_show_the_file_and_preview_opens_the_page_in_the_browser_of_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1]]);
    let folder = crate::testkit::scratch::dir("menus-link-window-press");
    std::fs::write(folder.join("report.txt"), "x").expect("a file in a scratch folder");
    cx.update(|cx| view.update(cx, |ws, _| ws.browser_being_reached()));
    print(cx, &view, 1, &folder, "see report.txt and https://example.com/docs ok\r\n");
    settle(cx, handle);

    let at = centre(cx, &view, 1, 0, 6);
    open_menu_at(cx, handle, &view, 1, at);
    click(cx, handle, "pane-menu-", "pane-menu-link-show");
    let asked = crate::files::opened();
    assert!(asked.iter().any(|line| line.contains("menus-link-window-press") && line.contains("report.txt")), "the system was asked to show the file: {asked:?}");

    // Quick Look over the same file hands that file to the panel (a Mac's menu only: the panel is the system's).
    if !crate::os_words::windows_words() {
        crate::quicklook::shown_in_test();
        open_menu_at(cx, handle, &view, 1, at);
        click(cx, handle, "pane-menu-", "pane-menu-link-quick-look");
        let shown = crate::quicklook::shown_in_test();
        assert!(shown.len() == 1 && shown[0].len() == 1 && shown[0][0].ends_with("report.txt"), "the panel was handed the file: {shown:?}");
    }

    let tabs_before = cx.update(|cx| view.read(cx).tabs.len());
    let at = centre(cx, &view, 1, 0, 23);
    open_menu_at(cx, handle, &view, 1, at);
    click(cx, handle, "pane-menu-", "pane-menu-link-preview");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), tabs_before + 1, "the page has a tab of the Browser");
        assert!(ws.browser_pane().is_some(), "and the window has a pane of the Browser now, which the page is opened in");
    });
}
