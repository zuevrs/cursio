//! What a command's card says of how it ended (`rich::exit_code`): its exit code when that is not zero, as the last line of what it printed, and nothing for one that went
//! well, was stopped or is still at work. The row of the command says nothing of it (it was a word at the end of the row once, and is no longer).

use super::*;
use rich::exit_code;

fn said(text: &str) -> Detail {
    Detail::Output(text.to_string())
}

#[test]
fn a_command_that_ended_with_a_code_says_it_and_the_others_say_nothing() {
    let cases: [(&str, ToolState, Vec<Detail>, Option<i32>); 9] = [
        ("a failed command with a code", ToolState::Failed, vec![said("boom"), Detail::Exit(101)], Some(101)),
        ("a command that finished with a code and said nothing", ToolState::Done, vec![Detail::Exit(1)], Some(1)),
        ("a code the shell gives to what a signal ended", ToolState::Failed, vec![Detail::Exit(137)], Some(137)),
        ("a code below zero", ToolState::Failed, vec![Detail::Exit(-1)], Some(-1)),
        ("a command that went well", ToolState::Done, vec![said("ok")], None),
        ("a command that went well and has a code of zero", ToolState::Done, vec![said("ok"), Detail::Exit(0)], None),
        ("a command that was stopped has the stop as its sign", ToolState::Stopped, vec![Detail::Exit(143)], None),
        ("a command that is at work has no end yet", ToolState::Running, vec![Detail::Exit(1)], None),
        ("a command that printed nothing and has no code", ToolState::Failed, Vec::new(), None),
    ];
    for (name, state, details, expected) in cases {
        assert_eq!(exit_code(&details, state), expected, "{name}");
    }
}

// The code is the last entry of a call's details (the card puts it after the cut), so a line that only looks like one is not read as it.
#[test]
fn only_the_last_entry_is_read_as_the_code() {
    let details = vec![Detail::Exit(2), said("exit 2"), Detail::Added("exit 3".into())];
    assert_eq!(exit_code(&details, ToolState::Failed), None);
}
