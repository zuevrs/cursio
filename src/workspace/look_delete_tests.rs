//! Deleting a custom look in the window (the bin on a look's row and ⌘⌫ in the picker, build118 t1): ⌘⌫ on the row of a look of the folder of looks in the picker (and
//! the bin at the end of the row, which asks the same) asks once, takes the file to the bin, reads the folder again and puts a window that
//! wore the look back into Cursio's own, with one quiet line. A look of Cursio's own has no such action. The list and the folder that these
//! tests read are the test's own (`custom::OwnList`), and the bin is a folder of the test's (`delete::set_test_bin`): the program's list and the
//! person's real bin are never touched.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::testkit::chords;
use crate::theme::custom::{self, OwnList, delete};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const MIDNIGHT: &str = "name = \"Midnight Test\"\nextends = \"nord\"\nbackground = \"#0b1020\"\naccent = \"#7aa2f7\"\n";

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// A second window of the same app, beside the first.
fn open_also(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Workspace>) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "only", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a second window")
    });
    settle(cx, handle);
    (handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// A folder of a test's looks with these files in it, and an empty bin beside it.
fn folders(name: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let dir = crate::import::tests_folder(&format!("del-{name}"));
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    (dir, crate::import::tests_folder(&format!("del-{name}-bin")))
}

fn worn(cx: &mut TestAppContext, view: &Entity<Workspace>) -> &'static str {
    cx.update(|cx| view.read(cx).theme.scheme)
}

fn words(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

fn note(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()))
}

fn open_picker(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_themes(window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn keep(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: &'static str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.keep_scheme(id, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn relook(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.relook(window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ask_delete_look(id, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn id_of(id: &str) -> &'static str {
    crate::theme::schemes::find(id).unwrap_or_else(|| panic!("{id} is a look of the list")).id
}

fn in_folder(dir: &Path, name: &str) -> bool {
    dir.join(name).exists()
}

/// What the window asks the shell to write, as picks.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    (heard, listening)
}

#[gpui_kit::test]
fn command_backspace_on_a_custom_look_asks_once_and_the_file_goes_to_the_bin_and_the_window_goes_back_to_cursios_own(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("worn", &[("test-del-midnight.toml", MIDNIGHT)]);
    delete::set_test_bin(Some(bin.clone()));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let id = id_of("test-del-midnight");
    keep(cx, handle, &view, id);
    assert_eq!(worn(cx, &view), id);
    open_picker(cx, handle, &view);
    press(cx, handle, "m i d n i g h t");
    // Typed words keep the field's own ⌘⌫: it clears them and deletes nothing, and the picker is still the picker. The field's is the kit's (the system's
    // chord: Control and Backspace deletes the word before the caret where Control is the main modifier); the picker's own, below, is bound to the Command
    // key itself on every system (`palette.rs`), so it is pressed as that.
    press(cx, handle, &chords::secondary("backspace"));
    assert!(in_folder(&dir, "test-del-midnight.toml"), "a ⌘⌫ with words typed deletes no look");
    assert!(words(cx, &view).contains("palette: themes"), "{}", words(cx, &view));
    // Nothing typed, the look of the folder lit (the field's clear put the first row under the keys; one Up wraps to the last, where the looks of the
    // folder stand after Cursio's own; `describe` tells only the first rows, so the question is what shows that the right row was lit): ⌘⌫ asks.
    press(cx, handle, "up");
    press(cx, handle, "cmd-backspace");
    let asked = words(cx, &view);
    assert!(asked.contains("palette: question"), "{asked}");
    assert!(asked.contains("Delete the look Midnight Test? The file stays in the bin."), "{asked}");
    assert!(in_folder(&dir, "test-del-midnight.toml"), "asked, not done");
    // Escape keeps it, and the window is what it was.
    press(cx, handle, "escape");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the question is gone");
    assert!(in_folder(&dir, "test-del-midnight.toml"));
    assert_eq!(worn(cx, &view), id, "Escape leaves the look worn");
    // Asked again and answered: the picker opens on the look that is worn, so one ⌘⌫ asks.
    open_picker(cx, handle, &view);
    press(cx, handle, "cmd-backspace");
    assert!(words(cx, &view).contains("palette: question"), "{}", words(cx, &view));
    press(cx, handle, "enter");
    assert!(!in_folder(&dir, "test-del-midnight.toml"), "the file left the folder");
    assert!(in_folder(&bin, "test-del-midnight.toml"), "and is in the bin");
    assert!(custom::find("test-del-midnight").is_none(), "the list does not have the look any more");
    let back = worn(cx, &view);
    assert!(back == "dark" || back == "light", "Cursio's own, and not {back}");
    let said = note(cx, &view).expect("one quiet line");
    assert!(said.starts_with("Deleted the look Midnight Test.") && said.contains("The window is back in Cursio"), "{said}");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()));
    // The watcher of the folder wakes a moment later and the window reads the folder again (`relook`): the look went by this window's own hand and
    // was told in the line above, so it is not named a second time as a look that vanished (b543).
    relook(cx, handle, &view);
    assert_eq!(note(cx, &view), Some(said), "the watcher's reading adds no second word for a look that was deleted here");
}

#[gpui_kit::test]
fn a_look_that_is_not_worn_goes_and_the_window_stays_as_it_was_and_says_only_that_it_is_deleted(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("not-worn", &[("test-del-other.toml", MIDNIGHT)]);
    delete::set_test_bin(Some(bin.clone()));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    keep(cx, handle, &view, id_of("nord"));
    ask(cx, handle, &view, "test-del-other");
    press(cx, handle, "enter");
    assert!(!in_folder(&dir, "test-del-other.toml") && in_folder(&bin, "test-del-other.toml"));
    assert_eq!(worn(cx, &view), "nord", "the look that was worn is worn still");
    assert_eq!(note(cx, &view).as_deref(), Some("Deleted the look Midnight Test."));
}

#[gpui_kit::test]
fn a_look_of_cursios_own_has_no_such_action_in_the_picker_and_the_command_is_refused_in_a_line(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("builtin", &[("test-del-other.toml", MIDNIGHT)]);
    delete::set_test_bin(Some(bin.clone()));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    open_picker(cx, handle, &view);
    press(cx, handle, "n o r d");
    assert!(words(cx, &view).contains("> Nord"), "{}", words(cx, &view));
    press(cx, handle, "cmd-backspace");
    assert!(words(cx, &view).contains("palette: themes"), "⌘⌫ on a look of Cursio's own asks nothing: {}", words(cx, &view));
    press(cx, handle, "escape");
    // Asked for by name all the same, it is refused and nothing is touched.
    ask(cx, handle, &view, "nord");
    assert_eq!(note(cx, &view).as_deref(), Some("A look of Cursio's own is not deleted."));
    assert!(in_folder(&dir, "test-del-other.toml"));
    let none: &[&str] = &[];
    assert_eq!(std::fs::read_dir(&bin).unwrap().count(), none.len(), "nothing went to the bin");
}

#[gpui_kit::test]
fn a_name_that_is_a_path_is_refused_and_a_file_outside_the_folder_is_left(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("path", &[]);
    let outside = dir.parent().unwrap().join("test-del-outside.toml");
    std::fs::write(&outside, MIDNIGHT).unwrap();
    delete::set_test_bin(Some(bin));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    for bad in ["../test-del-outside", "..", "a/b", "", "/etc/passwd"] {
        ask(cx, handle, &view, bad);
        assert_eq!(note(cx, &view).as_deref(), Some("That is no look of the folder of looks."), "{bad:?}");
        assert!(cx.update(|cx| view.read(cx).palette.is_none()), "{bad:?} asks nothing");
    }
    assert!(outside.exists(), "a file outside the folder of looks is never touched");
    std::fs::remove_file(outside).ok();
}

#[gpui_kit::test]
fn with_no_bin_the_question_says_the_path_and_that_it_cannot_be_undone_and_enter_removes_the_file(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, _) = folders("nobin", &[("test-del-midnight.toml", MIDNIGHT)]);
    delete::set_test_bin(None);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    ask(cx, handle, &view, "test-del-midnight");
    let asked = words(cx, &view);
    assert!(asked.contains("test-del-midnight.toml") && asked.contains("cannot be undone"), "{asked}");
    press(cx, handle, "enter");
    assert!(!in_folder(&dir, "test-del-midnight.toml"));
    assert!(custom::find("test-del-midnight").is_none());
}

#[gpui_kit::test]
fn a_file_that_is_gone_before_the_answer_is_no_failure_and_the_list_loses_the_look(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("gone", &[("test-del-midnight.toml", MIDNIGHT)]);
    delete::set_test_bin(Some(bin.clone()));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    ask(cx, handle, &view, "test-del-midnight");
    // Another window (or the person) took the file while the question stood.
    std::fs::remove_file(dir.join("test-del-midnight.toml")).unwrap();
    press(cx, handle, "enter");
    assert_eq!(note(cx, &view).as_deref(), Some("The look Midnight Test was already gone."));
    assert!(custom::find("test-del-midnight").is_none(), "the folder was read again");
    // And asked once more of a look that has no file and no row: the same line, with nothing asked.
    ask(cx, handle, &view, "test-del-midnight");
    assert!(note(cx, &view).is_some_and(|said| said.contains("already gone")));
    assert!(cx.update(|cx| view.read(cx).palette.is_none()));
    assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 0);
}

#[gpui_kit::test]
fn the_look_that_the_config_names_is_written_back_to_cursios_own_and_a_side_of_the_pair_to_auto(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("config", &[("test-del-midnight.toml", MIDNIGHT), ("test-del-dawn.toml", "name = \"Dawn Test\"\nextends = \"nord\"\nfamily = \"light\"\nbackground = \"#f4f0e8\"\nforeground = \"#222222\"\n")]);
    delete::set_test_bin(Some(bin));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let (heard, _listening) = listen(cx, &view);
    let (midnight, dawn) = (id_of("test-del-midnight"), id_of("test-del-dawn"));
    // `theme` names the look and the window wears it.
    let named = Config { theme: ThemeChoice::Scheme(midnight), theme_light: ThemeChoice::Scheme(dawn), theme_dark: ThemeChoice::Scheme(midnight), ..Config::default() };
    cx.update(|cx| view.update(cx, |ws, cx| ws.apply_config(&named, cx)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.choose_theme(named.theme, window, cx))).unwrap();
    assert_eq!(worn(cx, &view), midnight);
    ask(cx, handle, &view, "test-del-midnight");
    press(cx, handle, "enter");
    let back = worn(cx, &view);
    assert_eq!(back, "dark", "the look was a dark one: the window goes back to Cursio's dark");
    let picks = heard.borrow().clone();
    assert!(picks.contains(&Pick::Theme(ThemeChoice::Dark)), "theme is written as Cursio's own: {picks:?}");
    assert!(picks.contains(&Pick::ThemeDark(ThemeChoice::Auto)), "the side that named it is let go: {picks:?}");
    assert!(!picks.iter().any(|pick| matches!(pick, Pick::ThemeLight(_))), "the other side is not touched: {picks:?}");
    // The light side's look goes: the window is not wearing it, and only the pair is written.
    heard.borrow_mut().clear();
    ask(cx, handle, &view, "test-del-dawn");
    press(cx, handle, "enter");
    assert_eq!(*heard.borrow(), [Pick::ThemeLight(ThemeChoice::Auto)]);
}

#[gpui_kit::test]
fn a_second_window_that_wore_the_look_goes_back_when_it_hears_the_folder_and_asking_again_is_no_failure(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let (dir, bin) = folders("two", &[("test-del-midnight.toml", MIDNIGHT)]);
    delete::set_test_bin(Some(bin));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let (handle_two, view_two) = open_also(cx);
    let id = id_of("test-del-midnight");
    keep(cx, handle, &view, id);
    keep(cx, handle_two, &view_two, id);
    ask(cx, handle, &view, "test-del-midnight");
    press(cx, handle, "enter");
    // The second window hears the folder change, as the watcher tells it, and does what it does for any file that goes.
    relook(cx, handle_two, &view_two);
    for window in [&view, &view_two] {
        let scheme = worn(cx, window);
        assert!(scheme == "dark" || scheme == "light", "Cursio's own, and not {scheme}");
    }
    // The second window was on the point of asking too: the file is gone and nothing is wrong.
    ask(cx, handle_two, &view_two, "test-del-midnight");
    assert!(note(cx, &view_two).is_some_and(|said| said.contains("already gone")), "{:?}", note(cx, &view_two));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_read_only_folder_keeps_the_file_and_the_window_says_why_after_asking_twice_and_nothing_is_lost(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let own = OwnList::begin();
    let (dir, bin) = folders("readonly", &[("test-del-midnight.toml", MIDNIGHT)]);
    delete::set_test_bin(Some(bin.clone()));
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A program that may write anywhere (root) is not stopped by the mode, and there is nothing to look at.
    let blocked = std::fs::write(dir.join("probe"), "x").is_err();
    ask(cx, handle, &view, "test-del-midnight");
    press(cx, handle, "enter");
    let second = words(cx, &view);
    // The bin could not take it (the folder cannot be written): the question comes again in the words of removing it for good.
    if blocked {
        assert!(second.contains("The bin did not take it: permission was denied") && second.contains("cannot be undone"), "{second}");
        press(cx, handle, "enter");
        let said = note(cx, &view).expect("a line");
        assert!(said.contains("could not delete") && said.contains("permission was denied") && !said.contains("os error"), "{said}");
        assert!(in_folder(&dir, "test-del-midnight.toml"), "the file stays");
        assert!(custom::find("test-del-midnight").is_some(), "and so does the look");
    }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_file(dir.join("probe")).ok();
}

/// The window drawn afresh, so that the controls it names are the ones of this frame and none that an earlier frame had.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_look_of_the_folder_of_looks_wears_the_mark_yours_in_the_picker_and_a_look_of_cursios_own_does_not(cx: &mut TestAppContext) {
    // build185_rex_theme_editor, e3: a look that a person made in the scheme editor, wrote by hand or imported is theirs, and the row says so.
    let own = OwnList::begin();
    let (dir, _bin) = folders("yours", &[("test-del-midnight.toml", MIDNIGHT)]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    open_picker(cx, handle, &view);
    // The looks of the folder stand after Cursio's own, so a word of the name brings the row to the top, where it is drawn.
    press(cx, handle, "m i d n i g h t");
    draw(cx, handle);
    let drawn = crate::probe::all();
    assert!(drawn.contains("theme-yours-test-del-midnight"), "the mark is on the row of the look of the folder:\n{drawn}");
    assert!(drawn.contains("theme-delete-test-del-midnight"), "and the bin is beside it, as it was:\n{drawn}");
    press(cx, handle, &chords::secondary("backspace"));
    press(cx, handle, "n o r d");
    draw(cx, handle);
    let drawn = crate::probe::all();
    assert!(words(cx, &view).contains("> Nord"), "{}", words(cx, &view));
    assert!(!drawn.contains("theme-yours-"), "a look of Cursio's own is nobody's own:\n{drawn}");
}
