//! A file that says it is a Thread theme, given to `Import theme file...` of the palette: the window hands it to the shell (`WorkspaceEvent::ThreadThemeFile`, tried in `workspace::theme_file_import_tests`),
//! and the shell brings the settings forward on Appearance with the sheet over the page that says what the file holds, and what is not in it, before anything is added (`settings_ui::thread_theme_sheet`; what the
//! sheet does from there is tried in `settings_ui::window_tests::thread_theme_sheet`). The shell is GPUI's test platform over a session that is closed; the settings add a theme in a home of the test's own, and
//! nothing is started or asked. The settings are open before the file comes, for a window that opens the settings for a door is the same `show_in_settings` that every other door of the palette uses.

use super::settings_window_tests::{Opened, bring_the_first_window_forward, in_front, open_the_settings, open_view, opened, settle, the_window, windows};
use super::*;
use crate::testkit::theme_files::{Home, home, small_file, small_file_with, snapshot};
use gpui_kit::TestAppContext;

/// The settings, open and adding in a home of the test's own, left behind the first window as a person leaves them to work in it.
fn settings_at_home(cx: &mut TestAppContext, o: &Opened, name: &str) -> Home {
    let home = home(name);
    open_the_settings(cx, o);
    let view = open_view(cx, o).expect("the settings are open");
    let places = home.places.clone();
    cx.update(|cx| view.update(cx, |view, _| view.thread_theme_places_under(places)));
    bring_the_first_window_forward(cx, o);
    home
}

/// The palette's door as the first window opens it for a file that says it is a Thread theme: the window tells the shell.
fn hand_over(cx: &mut TestAppContext, o: &Opened, path: &std::path::Path) {
    let path = path.to_path_buf();
    cx.update(|cx| {
        let local = o.shell.read(cx).local();
        local.update(cx, |_, cx| cx.emit(WorkspaceEvent::ThreadThemeFile(path)));
    });
    settle(cx, o);
}

/// What the open settings say of themselves, as a script reads it.
fn said(cx: &mut TestAppContext, o: &Opened) -> String {
    let view = open_view(cx, o).expect("the settings are open");
    view.read_with(cx, |view, cx| view.describe(cx))
}

/// A file in the home of the test, where a person keeps the files that they are given.
fn file(home: &Home, name: &str, text: &str) -> std::path::PathBuf {
    let path = home.root().join(name);
    std::fs::write(&path, text).expect("the file is written");
    path
}

#[gpui_kit::test]
fn a_thread_theme_from_the_palette_brings_the_settings_forward_on_appearance_with_the_sheet_over_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    let home = settings_at_home(cx, &o, "thread-theme-door");
    let path = file(&home, "share.cursio-theme", &small_file_with("left_out = [\"code\"]\n"));
    let before = snapshot(home.root());
    assert_eq!(in_front(cx), Some(o.handle), "the first window is in front: the palette was over it");
    assert!(!said(cx, &o).contains("thread theme sheet"), "no sheet before the file comes: {}", said(cx, &o));
    hand_over(cx, &o, &path);
    assert_eq!(windows(cx), 2, "the settings that stood open took the file: there is not a second window");
    assert_eq!(in_front(cx), the_window(cx), "and they came forward");
    let seen = said(cx, &o);
    assert!(seen.contains("page: appearance"), "the sheet is over the page that the Thread's scenes belong to: {seen}");
    assert!(seen.contains("thread theme sheet: asking; file share.cursio-theme"), "the sheet asks, and names the file and not the folder: {seen}");
    assert!(seen.contains("\n    lost item: "), "and it says what the file leaves out: {seen}");
    assert_eq!(snapshot(home.root()), before, "nothing is written while the sheet asks, and the file is as it was");
}

#[gpui_kit::test]
fn a_file_that_is_not_taken_is_said_by_the_sheet_over_appearance_and_the_next_file_is_asked(cx: &mut TestAppContext) {
    let o = opened(cx);
    let home = settings_at_home(cx, &o, "thread-theme-door-refused");
    let code = file(&home, "code.cursio-theme", &small_file_with("kind = \"luau\"\n"));
    let good = file(&home, "good.cursio-theme", &small_file());
    let before = snapshot(home.root());
    hand_over(cx, &o, &code);
    let seen = said(cx, &o);
    assert!(seen.contains("page: appearance") && seen.contains("thread theme sheet: refused; file code.cursio-theme"), "a file that names code is said not to be taken, over the page: {seen}");
    assert_eq!(snapshot(home.root()), before, "and nothing is written");
    // The sheet has said its last word, and the file that the person gives next is not turned away by it.
    bring_the_first_window_forward(cx, &o);
    hand_over(cx, &o, &good);
    let seen = said(cx, &o);
    assert!(seen.contains("thread theme sheet: asking; file good.cursio-theme"), "{seen}");
    assert_eq!(in_front(cx), the_window(cx), "the settings came forward again");
    assert_eq!(windows(cx), 2);
    assert_eq!(snapshot(home.root()), before, "and the second file is not written either until it is added");
}
