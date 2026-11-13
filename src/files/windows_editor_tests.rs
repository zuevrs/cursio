//! The program that a person's own `editor` names, when a file is opened with it (`files::open_told`, the door of the viewer's Open and of the menu of a file): found where the person
//! put it, and told in words when it is not there. Before `build263` a name with its place in it was never run (`find` looks for bare names only), and a program that was not found was
//! skipped with no word, so that Open in `Notepad++` on a PC that had none was a press that did nothing.
//!
//! What is tried here is the choice of the program and the words, which are the same on every system: nothing is run, because the arguments that the tests give name no real file and the
//! program of the one test that starts is not there.

use super::*;
use crate::testkit::scratch::Scratch;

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
