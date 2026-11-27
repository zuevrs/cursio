//! The run of the program of a key (`scripts_run::run_in`) with a stand-in of the test's own in a folder with a space in its name. A program that is a path from the root is started as it stands, a
//! bare name is found in the folders that are given (on Windows by the ending that a program has there: the stand-in is a `.cmd`, which is what npm's shims of `claude` and `codex` are), and the words
//! that follow it reach it as the words they are (`a b` is one). Nothing is told by system: the stand-in is a script on a Unix and a batch file on Windows (`testkit::stage_windows::program`), and it
//! writes down what it was given. The other tests of the run (`scripts_run_tests`) are a Unix's own, so this is what the run of a key meets of Windows.

use super::scripts_run::{Job, Outcome, run_in};
use std::path::{Path, PathBuf};

/// A stand-in that writes down its first three words, each in brackets, in the file `args.txt` of the folder it runs in.
fn stand_in(dir: &Path) -> PathBuf {
    crate::testkit::stage_windows::program(dir, "standin", "#!/bin/sh\nprintf '[%s][%s][%s]' \"$1\" \"$2\" \"$3\" > args.txt\n", "echo [%~1][%~2][%~3]> args.txt")
}

#[test]
fn a_program_of_a_key_is_started_from_a_folder_with_a_space_in_its_name_and_its_words_reach_it_as_the_words_they_are() {
    let scratch = crate::testkit::scratch::Scratch::new("key run shim");
    scratch.create();
    let place = scratch.join("My Tools (x86)");
    let work = scratch.join("work");
    std::fs::create_dir_all(&place).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let program = stand_in(&place);
    let told = || std::fs::read_to_string(work.join("args.txt")).unwrap_or_default().trim().to_string();
    // By its path from the root, as it stands.
    let by_path = Job { argv: vec![program.to_string_lossy().into_owned(), "a b".to_string(), "c".to_string()], folder: Some(work.clone()), env: Vec::new() };
    assert_eq!(run_in(&by_path, &[]), Outcome::Fine);
    assert_eq!(told(), "[a b][c][]");
    std::fs::remove_file(work.join("args.txt")).unwrap();
    // By its bare name, in the folder it is given.
    let by_name = Job { argv: vec!["standin".to_string(), "d e".to_string()], ..by_path };
    assert_eq!(run_in(&by_name, std::slice::from_ref(&place)), Outcome::Fine);
    assert_eq!(told(), "[d e][][]");
}
