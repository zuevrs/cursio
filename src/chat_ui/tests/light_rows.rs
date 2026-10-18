//! What the rows of the tools say of how they ended, and when they open: the logic of the light line (`turn::ended`, `failure_line`,
//! `opens`). The drawing of it is in `window_tests/light_rows.rs`.

use super::*;
use turn::{Ended, ended, failure_line, opens};

fn said(text: &str) -> Detail {
    Detail::Output(text.to_string())
}

#[test]
fn a_tool_that_did_not_go_well_ended_by_its_code_or_else_by_the_word_of_its_agent() {
    let cases: [(&str, ToolState, Vec<Detail>, Option<Ended>); 9] = [
        ("went well", ToolState::Done, vec![said("fine")], None),
        ("at work", ToolState::Running, vec![said("so far")], None),
        ("failed with no word of why", ToolState::Failed, vec![], Some(Ended::Failed)),
        ("failed with its code", ToolState::Failed, vec![said("boom"), Detail::Exit(101)], Some(Ended::Code(101))),
        // OpenCode says `completed` of a command that ended with 1: the code is what tells.
        ("completed with a code", ToolState::Done, vec![said("boom"), Detail::Exit(1)], Some(Ended::Code(1))),
        ("stopped", ToolState::Stopped, vec![said("half")], None),
        ("stopped with the code of a signal", ToolState::Stopped, vec![Detail::Exit(143)], Some(Ended::Code(143))),
        ("failed after a diff", ToolState::Failed, vec![Detail::Added("x".into())], Some(Ended::Failed)),
        ("nothing at all", ToolState::Done, vec![], None),
    ];
    for (name, state, details, expected) in cases {
        assert_eq!(ended(state, &details), expected, "{name}");
    }
}

#[test]
fn the_line_under_a_row_that_did_not_go_well_is_the_last_line_it_printed_that_has_a_word_in_it() {
    let end = "error: test failed, to rerun pass `--bin cursio`";
    let cases: [(&str, ToolState, Vec<Detail>, Option<&str>); 10] = [
        ("the end and not the start", ToolState::Failed, vec![said("running 3 tests"), said("test a ... FAILED"), said(end), Detail::Exit(101)], Some(end)),
        ("empty lines at the end are no words", ToolState::Failed, vec![said("boom"), said(""), said("   ")], Some("boom")),
        ("a line is cut of its edges", ToolState::Failed, vec![said("   indented, with a tail   ")], Some("indented, with a tail")),
        ("the escapes of a terminal are not words", ToolState::Failed, vec![said("\u{1b}[31merror\u{1b}[0m: no such file")], Some("error: no such file")),
        ("the note of what was left out is no line", ToolState::Failed, vec![said("a"), Detail::Left(30)], Some("a")),
        ("a command with a code that the agent called completed", ToolState::Done, vec![said("boom"), Detail::Exit(1)], Some("boom")),
        ("a tool that went well says nothing", ToolState::Done, vec![said("all fine")], None),
        ("a tool that was stopped says nothing", ToolState::Stopped, vec![said("^C"), Detail::Exit(130)], None),
        ("a tool that failed and printed nothing has no line", ToolState::Failed, vec![Detail::Exit(2)], None),
        ("a tool that failed with no details has no line", ToolState::Failed, vec![], None),
    ];
    for (name, state, details, expected) in cases {
        assert_eq!(failure_line(state, &details).as_deref(), expected, "{name}");
    }
}

#[test]
fn a_row_opens_only_to_what_its_line_does_not_say_and_a_row_that_does_not_has_no_chevron() {
    let cases: [(&str, ToolState, Vec<Detail>, bool); 11] = [
        ("nothing was printed", ToolState::Done, vec![], false),
        ("only empty lines were", ToolState::Done, vec![said(""), said("  ")], false),
        // At rest a row says nothing of what went well, so one line of it is more.
        ("a line that went well", ToolState::Done, vec![said("test result: ok")], true),
        ("a diff", ToolState::Done, vec![Detail::File("a.rs".into()), Detail::Added("x".into())], true),
        ("at work, with what it has printed so far", ToolState::Running, vec![said("compiling")], true),
        // The line of a failure is the last line it printed: one line is all there is.
        ("one line, failed", ToolState::Failed, vec![said("boom")], false),
        ("one line and a code, failed", ToolState::Failed, vec![said("boom"), Detail::Exit(1)], false),
        ("one line that the agent called completed, with a code", ToolState::Done, vec![said("boom"), Detail::Exit(1)], false),
        ("two lines, failed", ToolState::Failed, vec![said("one"), said("two")], true),
        ("a line and some that were left out, failed", ToolState::Failed, vec![said("boom"), Detail::Left(3)], true),
        ("nothing to say a line of, but a head of a file", ToolState::Failed, vec![Detail::File("a.rs".into())], true),
    ];
    for (name, state, details, expected) in cases {
        assert_eq!(opens(state, &details), expected, "{name}");
    }
}
