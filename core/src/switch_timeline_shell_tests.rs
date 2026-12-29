//! Whether the shell that starts the agent was slow, as the notes of the server say it: `ShellSlow` where `ShellUp` would stand (`Stage::of_shell`), read back
//! without taking the notes away (`shell_was_slow_in`), which is what the window does while a start goes on.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn the_end_of_the_wait_for_a_shell_notes_slow_where_it_notes_up_and_the_two_stand_in_one_place_of_a_start() {
    assert_eq!(Stage::of_shell(false), Stage::ShellUp);
    assert_eq!(Stage::of_shell(true), Stage::ShellSlow);
    assert_eq!(Stage::ShellSlow.word(), "shell_slow");
    assert_eq!(Stage::from_word("shell_slow"), Some(Stage::ShellSlow));
    assert!(Stage::FieldReady < Stage::ShellSlow && Stage::ShellSlow < Stage::ShellUp && Stage::ShellUp < Stage::LineTyped);
    assert_eq!(Stage::ALL.iter().filter(|stage| matches!(stage, Stage::ShellSlow | Stage::ShellUp)).count(), 2);
}

#[test]
fn the_notes_say_whether_the_shell_was_slow_and_nothing_while_they_say_neither() {
    let home = Scratch::new("timeline_shell_slow");
    let dir = home.join("switch-marks");
    assert_eq!(shell_was_slow_in(&dir, 5), None, "no notes at all");
    note_in(&dir, 5, &[], Some("direct")).unwrap();
    note_in(&dir, 5, &[(Stage::AcpStarted, 40)], None).unwrap();
    assert_eq!(shell_was_slow_in(&dir, 5), None, "notes of the adapter say nothing of the shell");
    // The server notes the end of the wait for the shell together with the typing of the line.
    note_in(&dir, 6, &[(Stage::ShellSlow, 2_600), (Stage::LineTyped, 2_610)], None).unwrap();
    note_in(&dir, 7, &[(Stage::ShellUp, 300), (Stage::LineTyped, 310)], None).unwrap();
    assert_eq!(shell_was_slow_in(&dir, 6), Some(true));
    assert_eq!(shell_was_slow_in(&dir, 7), Some(false));
    // Looking does not take them: the window takes them when the start ends, and the doctor reads them after.
    assert_eq!(shell_was_slow_in(&dir, 6), Some(true), "asked again");
    assert_eq!(take_in(&dir, 6).stages, [(Stage::ShellSlow, 2_600), (Stage::LineTyped, 2_610)]);
    assert_eq!(shell_was_slow_in(&dir, 6), None, "taken");
}

#[test]
fn a_line_that_is_junk_or_names_a_stage_from_a_newer_build_is_let_go_of() {
    let home = Scratch::new("timeline_shell_junk");
    let dir = home.join("switch-marks");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("9.jsonl"), "not json\n{\"stage\":\"no_such_stage\",\"at\":1}\n{\"stage\":\"shell_slow\",\"at\":2}\n").unwrap();
    assert_eq!(shell_was_slow_in(&dir, 9), Some(true));
}
