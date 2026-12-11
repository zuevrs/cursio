//! The line `Copy output` of the menu of a command's row: what a command printed goes on the clipboard as its box prints it, after the lines that copy and open the command itself, and a command
//! that printed no words has no such line.

use super::*;
use crate::chat::Detail;

fn command(title: &str, printed: &[&str]) -> Tool {
    Tool {
        id: "c1".into(),
        title: title.into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: printed.iter().map(|line| Detail::Output((*line).to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

#[test]
fn a_command_that_printed_words_has_them_to_copy_after_the_lines_that_are_about_the_command() {
    let found = entries(&command("git status --short", &[" M src/a.rs", "?? notes.txt"]), false);
    assert_eq!(
        found,
        [Entry::OpenInTerminal("git status --short".into()), Entry::CopyCommand("git status --short".into()), Entry::CopyOutput(" M src/a.rs\n?? notes.txt".into())],
        "the way in of the first line is a part of what it printed"
    );
}

#[test]
fn a_command_that_is_not_typed_has_its_output_to_copy_all_the_same() {
    let found = entries(&command("echo one\necho two", &["one", "two"]), false);
    assert_eq!(found, [Entry::CopyCommand("echo one\necho two".into()), Entry::CopyOutput("one\ntwo".into())]);
}

#[test]
fn a_command_that_printed_nothing_or_blanks_has_no_line_for_its_output() {
    for printed in [&[][..], &[""][..], &["  ", "", "\t"][..]] {
        let found = entries(&command("ls", printed), false);
        assert!(found.iter().all(|entry| !matches!(entry, Entry::CopyOutput(_))), "{printed:?}: {found:?}");
    }
}

#[test]
fn the_code_a_command_ended_with_and_the_escapes_of_the_terminal_are_no_part_of_its_output() {
    let mut tool = command("cargo test", &["\u{1b}[32mok\u{1b}[0m", "done"]);
    tool.details.push(Detail::Exit(101));
    assert_eq!(entries(&tool, false).last(), Some(&Entry::CopyOutput("ok\ndone".into())));
}

#[test]
fn a_command_whose_whole_print_the_thread_holds_copies_the_whole_of_it() {
    let mut tool = command("cat log.txt", &["first"]);
    tool.whole = vec![Detail::Output("first".into()), Detail::Output("second".into()), Detail::Output("third".into())];
    assert_eq!(entries(&tool, false).last(), Some(&Entry::CopyOutput("first\nsecond\nthird".into())));
}

#[test]
fn a_command_that_printed_bytes_has_no_words_to_copy_and_its_row_says_how_many_bytes_instead() {
    let found = entries(&command("cat a.out", &["\u{0}\u{1}\u{2}\u{fffd}\u{fffd}"]), false);
    assert!(found.iter().all(|entry| !matches!(entry, Entry::CopyOutput(_))), "{found:?}");
    assert!(found.contains(&Entry::CopyCommand("cat a.out".into())), "the command itself is still copied");
}

#[test]
fn a_picture_that_a_command_sent_is_drawn_as_one_and_is_not_among_the_words_that_are_copied() {
    let found = entries(&command("screencapture shot.png", &["captured", "![image](file:///tmp/shot.png)", "288x376"]), false);
    assert_eq!(found.last(), Some(&Entry::CopyOutput("captured\n288x376".into())));
    let only_a_picture = entries(&command("screencapture shot.png", &["![image](file:///tmp/shot.png)"]), false);
    assert!(only_a_picture.iter().all(|entry| !matches!(entry, Entry::CopyOutput(_))), "{only_a_picture:?}");
}
