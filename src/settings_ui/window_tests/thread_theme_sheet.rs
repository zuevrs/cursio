//! The sheet that a Thread theme file comes to when it is chosen on `Import theme` (`thread_theme_sheet.rs`): what the file holds and what is not in it (the code of the plugin it was made from) is
//! said before anything is added, `Cancel`, Escape and a press beside the card leave every file as it was, `Add` writes the theme as a plugin that starts off and nothing else, and a file that is not
//! taken says why and offers `Close` only. Every window has a home of the test's own (`thread_theme_places_under`), so that no theme is written among a person's plugins; the files are data only
//! and nothing is run.

use super::*;
use crate::plugin_customize::record;
use crate::plugin_host::ApprovalStore;
use crate::thread_theme::lost;
use crate::testkit::theme_files::{Home, home, small_file, small_file_with, snapshot};

/// A window on Appearance whose sheet works in a home of the test's own, and what the tests hear of it.
struct Room {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<SettingsView>,
    home: Home,
}

fn the_room(cx: &mut TestAppContext, name: &str) -> Room {
    let home = home(name);
    let (guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let places = home.places.clone();
    cx.update(|cx| view.update(cx, |view, _| view.thread_theme_places_under(places)));
    Room { _guard: guard, handle, view, home }
}

/// A file in the home of the test, where a person keeps the files that they are given.
fn file(room: &Room, name: &str, text: &str) -> std::path::PathBuf {
    let path = room.home.root().join(name);
    std::fs::write(&path, text).expect("the file is written");
    path
}

/// The file that the panel of `Import theme` answers, and the sheet as it is once the file has been looked at (off the window's thread) and drawn.
fn choose(cx: &mut TestAppContext, room: &Room, path: &std::path::Path) {
    cx.update(|cx| room.view.update(cx, |view, cx| view.theme_file_chosen(path, cx)));
    cx.run_until_parked();
    drawn(cx, room.handle);
}

/// A press on a button of the sheet, and what it does run to its end.
fn press_button(cx: &mut TestAppContext, room: &Room, name: &str) {
    click(cx, room.handle, name);
    cx.run_until_parked();
    drawn(cx, room.handle);
}

fn hit_key(cx: &mut TestAppContext, room: &Room, name: &'static str) {
    cx.update_window(room.handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

fn said_of(cx: &mut TestAppContext, room: &Room) -> String {
    said(cx, &room.view)
}

/// Everything that a theme could be added to: the folder of the person's plugins and the folder of what is kept of them, with every file's bytes.
fn kept(room: &Room) -> (Vec<(String, Vec<u8>)>, Vec<(String, Vec<u8>)>) {
    (snapshot(&room.home.places.plugins_dir), snapshot(&room.home.places.data_dir))
}

/// A theme made from a plugin that did more than show scenes: its code and the chip that it drew in a pane are not in the file, and the file says so.
fn with_code_left_out() -> String {
    small_file_with("left_out = [\"code\", \"chip\"]\n")
}

#[gpui_kit::test]
fn a_thread_theme_is_shown_with_what_is_not_in_it_and_nothing_is_written_while_the_sheet_asks(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-asks");
    let (picked, _listening) = listen(cx, &room.view);
    let path = file(&room, "share.cursio-theme", &with_code_left_out());
    let before = snapshot(room.home.root());
    choose(cx, &room, &path);
    let seen = said_of(cx, &room);
    assert!(seen.contains("thread theme sheet: asking; file share.cursio-theme"), "{seen}");
    assert!(seen.contains("line: Thread theme: Demo theme") && seen.contains("Scene dawn"), "the sheet says what the theme is and holds: {seen}");
    assert!(seen.contains(&format!("lost: {}", lost::heading())), "what is not in the theme is said under a heading of its own: {seen}");
    for code in ["code", "chip"] {
        assert!(seen.contains(&format!("lost item: {}", lost::words(code))), "{code} is told: {seen}");
    }
    assert!(!seen.contains("\n  problem: "), "the file was not read for colours, so there is nothing to complain of: {seen}");
    let boxes = drawn(cx, room.handle);
    for name in ["thread-theme-sheet", "thread-theme-add", "thread-theme-cancel", "thread-theme-lost", "thread-theme-lost-0", "thread-theme-lost-1"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(picked.borrow().is_empty(), "no look is picked by a file that has none");
    assert_eq!(snapshot(room.home.root()), before, "nothing is written while the sheet asks");
}

#[gpui_kit::test]
fn a_theme_that_left_nothing_out_says_nothing_of_it(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-whole");
    let path = file(&room, "whole.cursio-theme", &small_file());
    choose(cx, &room, &path);
    let seen = said_of(cx, &room);
    assert!(seen.contains("thread theme sheet: asking") && !seen.contains("\n    lost: ") && !seen.contains("\n    lost item: "), "{seen}");
    assert!(!drawn(cx, room.handle).has("thread-theme-lost"));
}

#[gpui_kit::test]
fn cancel_escape_and_a_press_beside_the_card_put_the_sheet_away_and_leave_every_file_as_it_was(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-cancel");
    let path = file(&room, "share.cursio-theme", &with_code_left_out());
    let before = snapshot(room.home.root());
    // Cancel.
    choose(cx, &room, &path);
    assert!(said_of(cx, &room).contains("thread theme sheet: asking"));
    press_button(cx, &room, "thread-theme-cancel");
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
    assert_eq!(snapshot(room.home.root()), before);
    // Escape, from a sheet that is opened again.
    choose(cx, &room, &path);
    assert!(said_of(cx, &room).contains("thread theme sheet: asking"));
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
    assert_eq!(snapshot(room.home.root()), before);
    // A press on the scrim, at a corner of the window and not on the card.
    choose(cx, &room, &path);
    let sheet = drawn(cx, room.handle).at("thread-theme-sheet");
    super::press(cx, room.handle, sheet.x + 6.0, sheet.y + sheet.h - 6.0);
    cx.run_until_parked();
    drawn(cx, room.handle);
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
    assert_eq!(snapshot(room.home.root()), before, "no way out of the sheet adds the theme");
    assert!(!room.home.places.plugins_dir.join("demo-theme").exists());
}

#[gpui_kit::test]
fn a_sheet_that_is_cut_off_while_the_file_is_read_writes_nothing_and_leaves_no_sheet(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-cut-off");
    let path = file(&room, "share.cursio-theme", &small_file());
    let before = snapshot(room.home.root());
    // The file is chosen and the frame is drawn, but the reading is not run on purpose: the sheet is open and has not heard of the file yet.
    cx.update(|cx| room.view.update(cx, |view, cx| view.theme_file_chosen(&path, cx)));
    drawn(cx, room.handle);
    assert!(said_of(cx, &room).contains("thread theme sheet: reading"), "the sheet opens at once: {}", said_of(cx, &room));
    press_button(cx, &room, "thread-theme-cancel");
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
    // What the reading would have said comes to nobody.
    cx.run_until_parked();
    drawn(cx, room.handle);
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
    assert_eq!(snapshot(room.home.root()), before);
}

#[gpui_kit::test]
fn add_puts_the_theme_in_as_a_plugin_that_starts_off_and_changes_nothing_else(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-adds");
    let (picked, _listening) = listen(cx, &room.view);
    let path = file(&room, "share.cursio-theme", &with_code_left_out());
    let before = snapshot(room.home.root());
    choose(cx, &room, &path);
    press_button(cx, &room, "thread-theme-add");
    let seen = said_of(cx, &room);
    assert!(seen.contains("thread theme sheet: done") && seen.contains("added: demo-theme"), "{seen}");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("thread-theme-done") && !boxes.has("thread-theme-add") && !boxes.has("thread-theme-cancel"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // It is a plugin of its own beside the person's, with no approval, no turn-on and no word in the settings file, and a note that it came from a file and starts off.
    let folder = room.home.places.plugins_dir.join("demo-theme");
    assert!(folder.join("plugin.toml").is_file(), "the plugin is in its own folder");
    assert!(ApprovalStore::load(&room.home.places.data_dir).plugins.is_empty(), "nothing was approved");
    assert!(!room.home.places.config_file.as_ref().expect("a settings file is named").exists(), "the settings file was not written");
    let note = record::load(&room.home.places.data_dir, "demo-theme").expect("the note is kept");
    assert_eq!((note.from.as_str(), note.background.as_str()), (record::FROM_FILE, "glyphs"), "it came from a file, and the note keeps the Thread's background that the person has now");
    // Of everything that was there before, nothing was changed; what is new is the plugin and its note.
    let after = snapshot(room.home.root());
    for (path, bytes) in &before {
        assert_eq!(after.iter().find(|(then, _)| then == path).map(|(_, now)| now), Some(bytes), "{path} is as it was");
    }
    assert!(picked.borrow().is_empty(), "the window was told of no choice: the theme is not turned on here");
    // Done puts the sheet away.
    press_button(cx, &room, "thread-theme-done");
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
}

#[gpui_kit::test]
fn a_file_that_is_not_taken_says_why_and_offers_close_only_and_writes_nothing(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-refused");
    // A theme file that carries code is refused whole.
    let text = small_file_with("kind = \"luau\"\n");
    let path = file(&room, "code.cursio-theme", &text);
    let before = kept(&room);
    choose(cx, &room, &path);
    let why = crate::thread_theme::read::check(text.as_bytes()).expect_err("a theme that names code is not taken");
    let seen = said_of(cx, &room);
    assert!(seen.contains("thread theme sheet: refused; file code.cursio-theme"), "{seen}");
    assert!(seen.contains(&format!("refused: {why}")), "the words are the ones that the command says, without the file's name in front of them: {seen}");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("thread-theme-close") && !boxes.has("thread-theme-add"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(kept(&room), before, "a file that is not taken writes nothing");
    press_button(cx, &room, "thread-theme-close");
    assert!(!said_of(cx, &room).contains("thread theme sheet"), "{}", said_of(cx, &room));
    // A file that is not a theme at all, with the ending that a theme has, is told the same way, and the sheet names the file and never the folder that it lies in.
    let notes = file(&room, "notes.cursio-theme", "nothing to do with themes\n");
    choose(cx, &room, &notes);
    let seen = said_of(cx, &room);
    assert!(seen.contains("thread theme sheet: refused; file notes.cursio-theme"), "{seen}");
    assert!(!seen.contains(&room.home.root().display().to_string()), "the sheet does not say where the file lies: {seen}");
    press_button(cx, &room, "thread-theme-close");
    assert_eq!(kept(&room), before);
}

#[gpui_kit::test]
fn a_file_that_names_the_format_up_front_is_a_theme_whatever_its_ending_and_a_second_file_does_not_replace_the_sheet(cx: &mut TestAppContext) {
    let room = the_room(cx, "theme-sheet-claims");
    let by_head = file(&room, "from-a-friend.toml", &small_file());
    let other = file(&room, "other.cursio-theme", &with_code_left_out());
    choose(cx, &room, &by_head);
    let seen = said_of(cx, &room);
    assert!(seen.contains("thread theme sheet: asking; file from-a-friend.toml"), "{seen}");
    // A file that is chosen while a sheet stands is not looked at: the sheet that was asked for is the one that is answered.
    choose(cx, &room, &other);
    let seen = said_of(cx, &room);
    assert!(seen.contains("file from-a-friend.toml") && !seen.contains("other.cursio-theme"), "{seen}");
    press_button(cx, &room, "thread-theme-cancel");
    assert!(!said_of(cx, &room).contains("thread theme sheet"));
}
