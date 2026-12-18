//! The ways out of a window over text that was changed in `Edit here` and not saved (`edit_leave.rs`), in a window of GPUI's test platform over a folder of the test's own: the first press
//! brings the file with the text into sight and says how many files, the second after the time to read it lets the text go, a save ends the question, and a save that is refused leaves the
//! text where it was. Nothing here reaches a network or a file of a person's.

use super::at_revision_tests::{Opened, open, settle, with};
use super::edit::Mood;
use super::follow_tests::{Folder, show, write};
use super::*;
use gpui_kit::TestAppContext;
use std::fs;
use std::time::Duration;

/// The key that saves: Command-S on a Mac, Control-S where Control is the key of the commands.
fn save_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" }
}

/// A folder of the test's own with a file `a.txt` of this text, and the file.
fn folder_with(name: &str, text: &str) -> (Folder, PathBuf) {
    let folder = Folder::new(name);
    let path = folder.file("a.txt");
    write(&path, text, 1);
    (folder, path)
}

/// A window over the folder, with `path` open in the panel, its text being changed and a letter typed: a text that is not saved.
fn changed(cx: &mut TestAppContext, folder: &Folder, path: &Path) -> Opened {
    let opened = open(cx, &folder.0, &[]);
    change(cx, &opened, path);
    opened
}

/// The file in front is changed with a letter, whatever else is open.
fn change(cx: &mut TestAppContext, opened: &Opened, path: &Path) {
    show(cx, opened, path);
    settle(cx, opened.1);
    with(cx, opened, |ws, window, cx| ws.preview_edit_here(window, cx));
    settle(cx, opened.1);
    cx.simulate_keystrokes(opened.1, "x");
    settle(cx, opened.1);
}

fn unsaved(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| ws.unsaved_texts())
}

/// The path that the panel shows, and whether its text is being changed.
fn in_front(cx: &mut TestAppContext, opened: &Opened) -> Option<(PathBuf, bool)> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().map(|preview| (preview.path.clone(), preview.edit.is_some())))
}

/// How the foot of the file in front tells the last act: as it went well, as trouble, or as nothing in particular.
fn foot_mood(cx: &mut TestAppContext, opened: &Opened) -> Option<Mood> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).and_then(|edit| edit.foot_words()).map(|(_, mood)| mood))
}

/// The question that the window says, if it says one: the words of the note of the pane in front.
fn question(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()))
}

/// A way out is asked for, as the window's own answer to it is: true when it may go on.
fn way_out(cx: &mut TestAppContext, opened: &Opened) -> bool {
    let waiting = unsaved(cx, opened);
    let mut goes = false;
    with(cx, opened, |ws, window, cx| goes = ws.ask_before_dropping_texts(waiting, Some(window), cx));
    goes
}

fn time_to_read(cx: &mut TestAppContext, opened: &Opened) {
    opened.2.update(cx, |ws, _| ws.closing_pinned.age_for_test(Duration::from_secs(1)));
}

#[gpui_kit::test]
fn the_first_press_says_how_many_files_and_keeps_the_text_and_the_second_lets_it_go(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("asks", "one\ntwo\n");
    let opened = changed(cx, &folder, &path);
    assert_eq!(unsaved(cx, &opened), 1, "a text that was changed is counted");

    assert!(!way_out(cx, &opened), "the first press asks and the way out waits");
    let said = question(cx, &opened).expect("the question stands in the window");
    assert!(said.contains('1'), "it counts the files: {said}");
    assert_eq!(unsaved(cx, &opened), 1, "asking lets nothing go");
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n", "and writes nothing");
    assert!(!way_out(cx, &opened), "a double press is no answer");

    time_to_read(cx, &opened);
    assert!(way_out(cx, &opened), "the press after the time to read it goes on");
    assert_eq!(unsaved(cx, &opened), 0, "and the text is let go, as the question said");
    assert!(question(cx, &opened).is_none(), "the question is not left standing");
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n", "the file on the disk is as it was");
}

#[gpui_kit::test]
fn a_text_that_was_not_changed_and_a_text_that_was_saved_ask_nothing(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("clean", "one\n");
    let opened = open(cx, &folder.0, &[]);
    show(cx, &opened, &path);
    settle(cx, opened.1);
    assert_eq!(unsaved(cx, &opened), 0, "a file that is only read holds nothing");
    with(cx, &opened, |ws, window, cx| ws.preview_edit_here(window, cx));
    settle(cx, opened.1);
    assert_eq!(unsaved(cx, &opened), 0, "a text that is the file's own is no loss");

    cx.simulate_keystrokes(opened.1, "x");
    settle(cx, opened.1);
    assert_eq!(unsaved(cx, &opened), 1);
    cx.simulate_keystrokes(opened.1, save_key());
    settle(cx, opened.1);
    assert_eq!(fs::read_to_string(&path).unwrap(), "xone\n");
    assert_eq!(unsaved(cx, &opened), 0, "a text that was written is no loss");
}

#[gpui_kit::test]
fn a_save_after_the_question_ends_it_and_the_text_is_on_the_disk(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("saved", "one\n");
    let opened = changed(cx, &folder, &path);
    assert!(!way_out(cx, &opened));
    assert!(question(cx, &opened).is_some());

    cx.simulate_keystrokes(opened.1, save_key());
    settle(cx, opened.1);
    assert_eq!(fs::read_to_string(&path).unwrap(), "xone\n", "the text is written");
    assert_eq!(foot_mood(cx, &opened), Some(Mood::Good), "the foot tells that it went well");
    assert!(question(cx, &opened).is_none(), "the line does not ask to discard a text that is written");
    assert_eq!(unsaved(cx, &opened), 0, "nothing is left to ask about");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_save_that_is_refused_leaves_the_text_and_the_way_out_asks_again(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    /// The folder is made writable again, whatever the test came to, so that it can be taken away.
    struct Open(PathBuf);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
    let (folder, path) = folder_with("refused", "one\n");
    let _open = Open(folder.0.clone());
    let opened = changed(cx, &folder, &path);
    assert!(!way_out(cx, &opened), "the way out asks");

    // The file is written beside itself and put in place by a rename: a folder that cannot be written to refuses the save.
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o555)).unwrap();
    cx.simulate_keystrokes(opened.1, save_key());
    settle(cx, opened.1);
    assert_eq!(foot_mood(cx, &opened), Some(Mood::Bad), "the foot tells the refusal as trouble");
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\n", "the file is as it was");
    assert_eq!(unsaved(cx, &opened), 1, "the text is where it was");
    // The refusal answered the question: a press that comes after the time to read it is a first press again, and asks, where it would have let the text go if the question had stayed.
    time_to_read(cx, &opened);
    assert!(!way_out(cx, &opened), "the way out asks again over a text that was not written");
    assert_eq!(unsaved(cx, &opened), 1, "and lets nothing go");

    // The folder is open to writing again: the same text is saved by the same key, and nothing is left to ask about.
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o755)).unwrap();
    cx.simulate_keystrokes(opened.1, save_key());
    settle(cx, opened.1);
    assert_eq!(fs::read_to_string(&path).unwrap(), "xone\n");
    assert_eq!(unsaved(cx, &opened), 0);
}

#[gpui_kit::test]
fn the_file_that_was_put_away_with_its_text_is_brought_back_into_sight(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("away", "one\ntwo\n");
    let other = folder.file("b.txt");
    write(&other, "other\n", 2);
    let opened = changed(cx, &folder, &path);
    // Another file is read, and the text of the first is put away with it (`Drafts`).
    show(cx, &opened, &other);
    settle(cx, opened.1);
    assert_eq!(in_front(cx, &opened).map(|(shown, _)| shown), Some(other.clone()));
    assert_eq!(unsaved(cx, &opened), 1, "the text that was put away is still counted");

    with(cx, &opened, |ws, window, cx| ws.show_unsaved_text(window, cx));
    settle(cx, opened.1);
    assert_eq!(in_front(cx, &opened), Some((path.clone(), true)), "its file is open again, with its field");
    let typed = opened.2.read_with(cx, |ws, cx| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(|edit| edit.field.read(cx).value().to_string()));
    assert_eq!(typed.as_deref(), Some("xone\ntwo\n"), "with the text that was typed");
}

#[gpui_kit::test]
fn the_open_file_and_the_files_that_were_put_away_are_counted_together_and_let_go_together(cx: &mut TestAppContext) {
    let (folder, path) = folder_with("two", "one\n");
    let other = folder.file("b.txt");
    write(&other, "other\n", 2);
    let opened = changed(cx, &folder, &path);
    change(cx, &opened, &other);
    assert_eq!(unsaved(cx, &opened), 2, "the file that is open and the one that was put away");
    assert_eq!(in_front(cx, &opened), Some((other.clone(), true)), "the one that was changed last is open");

    assert!(!way_out(cx, &opened));
    let said = question(cx, &opened).expect("asked");
    assert!(said.contains('2'), "it counts both files: {said}");
    time_to_read(cx, &opened);
    assert!(way_out(cx, &opened));
    assert_eq!(unsaved(cx, &opened), 0, "both are let go");
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\n");
    assert_eq!(fs::read_to_string(&other).unwrap(), "other\n");
}
