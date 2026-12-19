//! One Worktree is one working tree, however its folder is written: a task is never given the working tree that another task is working in, and a folder that only begins with the same words is another one. On
//! Windows the letters of a folder, its slash, a separator at its end and the long form that starts with `\\?\` are not told apart; a Unix tells folders by their words alone.

use super::Fault;
use super::fixtures::{claimed, empty_book};
use super::phase::Phase;
use super::record::Place;

fn place(path: &str) -> Place {
    Place { name: "check-the-parser".into(), branch: "cursio/check-the-parser".into(), path: path.into(), cwd: path.into(), from: "main".into(), commit: "0123456".into() }
}

#[test]
fn a_worktree_that_a_task_is_working_in_is_the_same_working_tree_in_every_writing_of_its_folder() {
    let mut book = empty_book();
    let first = claimed(&mut book, "press-1", "run-a");
    let second = claimed(&mut book, "press-2", "run-a");
    book.placed(&first, place(r"C:\trees\Check-The-Parser"), 20).unwrap();

    // The folder of the first task in other letters, with the other slash, with a separator at its end and in the long form. On Windows each is that folder, so it is taken; a Unix has other folders by those
    // words, and gives each.
    for words in [r"c:\TREES\check-the-parser", "C:/trees/Check-The-Parser", r"C:\trees\Check-The-Parser\", r"\\?\C:\trees\Check-The-Parser"] {
        let got = book.placed(&second, place(words), 21);
        if cfg!(windows) {
            assert_eq!(got.unwrap_err(), Fault::PlaceTaken, "{words}");
            assert!(book.get(&second).unwrap().place.is_none(), "{words}: nothing was written for the second task");
        } else {
            got.unwrap();
        }
    }

    // A folder that only begins as the first one does, and the same name in another folder, are other working trees everywhere.
    for words in [r"C:\trees\Check-The-Parser-2", r"C:\other\Check-The-Parser"] {
        book.placed(&second, place(words), 22).unwrap();
    }
}

#[test]
fn the_folder_of_a_task_that_has_ended_is_free_again_in_any_writing() {
    let mut book = empty_book();
    let first = claimed(&mut book, "press-1", "run-a");
    let second = claimed(&mut book, "press-2", "run-a");
    book.placed(&first, place(r"C:\trees\Check-The-Parser"), 20).unwrap();
    let at = book.slot(&first).unwrap();
    book.go(at, Phase::Ended, "ended", 21).unwrap();
    book.placed(&second, place("c:/TREES/check-the-parser"), 22).unwrap();
}
