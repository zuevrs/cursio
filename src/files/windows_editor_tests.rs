//! The program that a person's own `editor` names, when a file is opened with it (`files::open_told`, the door of the viewer's Open and of the menu of a file): found where the person
//! put it, and told in words when it is not there. Before `build263` a name with its place in it was never run (`find` looks for bare names only), and a program that was not found was
//! skipped with no word, so that Open in `Notepad++` on a PC that had none was a press that did nothing.
//!
//! What is tried here is the choice of the program and the words, which are the same on every system: nothing is run, because the arguments that the tests give name no real file and the
//! program of the one test that starts is not there.

use super::*;
use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
use crate::testkit::programs_first::{asked_by_this_thread, with};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_below;
use std::time::{Duration, Instant};

/// How long the code is told to wait for the folders: a moment, which is the code's own.
const MOMENT: Duration = Duration::from_millis(300);

/// A name that lives as long as the process, as the viewer's `app_name` makes the name of an editor that the config gave.
fn named(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

#[test]
fn an_editor_that_the_config_gives_with_its_place_is_run_as_it_was_written() {
    // A place with a space in it, as `C:\Program Files\Notepad++\notepad++.exe` has.
    let dir = Scratch::new("files-editor-place");
    let program = dir.create().join("My Editor.exe");
    std::fs::write(&program, "").unwrap();
    let way = named(&program.to_string_lossy());
    assert_eq!(windows_program(WindowsProgram::Named(way)), Some(program.clone()), "the person said where it is, and that is where it is run from");
    // The program that is named by its place and is not there is still that place: the system says it is not there when it is started, and that is said (the next test).
    let gone = named(&dir.join("Gone Editor.exe").to_string_lossy());
    assert_eq!(windows_program(WindowsProgram::Named(gone)).as_deref(), Some(Path::new(gone)));
}

#[test]
fn an_editor_that_is_not_on_the_path_is_told_and_not_skipped() {
    let said = start(Some(WindowsProgram::Named("no-such-editor-b263")), vec!["a.txt".into()]).expect_err("a program that is not there is not started");
    assert_eq!(said, "no-such-editor-b263 was not found", "what is said when the program is not there");
}

#[test]
fn an_editor_that_the_system_will_not_start_is_told_with_the_name_it_was_given() {
    let dir = Scratch::new("files-editor-gone");
    let gone = dir.join("Gone Editor.exe");
    let way = named(&gone.to_string_lossy());
    let said = start(Some(WindowsProgram::Named(way)), vec!["a.txt".into()]).expect_err("a program that is gone is not started");
    assert!(said.contains(way) && said.contains("was not found"), "the program that was named is the one that is said: {said}");
}

/// The press of Open with the program that the person named is made on the thread of the window, and a folder of the PATH on a share that is gone holds a plain walk of the folders for half a minute. The folders
/// here hold their question for seconds: the press asks none of them on its own thread, and a name that they have not answered for is not found yet, which is said as a name that is not there is (the next press finds it).
#[test]
fn an_editor_that_is_named_is_not_looked_for_in_the_folders_of_the_path_on_the_thread_of_the_press() {
    let _dead = DeadFolder::in_path();
    let before = asked_by_this_thread();
    let began = Instant::now();
    let found: Vec<Option<PathBuf>> = (0..20).map(|_| windows_program_within(WindowsProgram::Named("an-editor-the-folders-did-not-answer-for-b4"), MOMENT)).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "twenty presses waited {took:?} for folders that hold their question for {HELD_FOR:?}");
    assert_eq!(asked_by_this_thread(), before, "the folders of the PATH were walked on the thread of the press");
    assert!(found.iter().all(Option::is_none), "a name that the folders have not answered for is not found yet: {found:?}");
    // What is a place of the person's own asks no folder at all.
    let dir = Scratch::new("files-editor-press-place");
    let way = named(&dir.create().join("An Editor.exe").to_string_lossy());
    assert_eq!(windows_program_within(WindowsProgram::Named(way), MOMENT), Some(PathBuf::from(way)));
    assert_eq!(asked_by_this_thread(), before, "a way with its place in it is no walk either");
}

#[test]
fn an_editor_that_the_folders_of_the_path_have_is_found_by_its_name() {
    let editors = with(&["an-editor-of-the-press-b4"]);
    let found = windows_program_within(WindowsProgram::Named("an-editor-of-the-press-b4"), MOMENT).expect("a program of the folders is found by its name");
    assert_eq!(found.parent(), Some(editors.folder()), "{found:?}");
    assert_eq!(windows_program_within(WindowsProgram::Named("an-editor-that-no-folder-has-b4"), MOMENT), None, "a name that no folder has is not found");
}
