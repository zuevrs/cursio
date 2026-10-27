//! Tests only (fix102 s3): what an agent's hook can make the rail say, read with a hostile eye. A hook is a program that the agent
//! runs with a report on standard input, and the report may carry text that somebody else wrote (a file's name, a command line, an
//! answer the agent was given by a web page): what the rail, the tab and a notification say of it is cut to one short line, and it
//! must not be put in an order that the text itself chose.

use super::*;
use serde_json::json;

/// The nine characters of "Trojan Source" (CVE-2021-42574): they set a stretch of text to run the other way round, or apart from its
/// line, and the eye reads a different line than the one that is there. `tabs::tidy` has always left them out of a tab's name.
const TURNING: [char; 9] =
    ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

fn with_turning(text: &str) -> String {
    let mut line = String::new();
    for ch in TURNING {
        line.push_str(text);
        line.push(ch);
    }
    line.push_str(text);
    line
}

#[test]
fn the_words_an_agent_says_of_itself_are_not_set_to_run_the_other_way_round() {
    let said = with_turning("run cargo");
    for (what, kept) in [
        ("a message", crate::wire::tidy_message(&said)),
        ("a task", crate::wire::tidy_task(&said)),
        ("a name of an agent", crate::wire::tidy_name_of_agent(&said)),
        ("a line", crate::wire::tidy(&said, 400)),
        ("the name of a pane", crate::wire::tidy_name(&said)),
    ] {
        let kept = kept.unwrap_or_else(|| panic!("{what}: there is text in it"));
        assert!(!kept.chars().any(|ch| TURNING.contains(&ch)), "{what} keeps a character that turns the text round: {kept:?}");
        assert!(kept.contains("run") && kept.contains("cargo"), "{what}: the words themselves stay: {kept:?}");
    }
}

#[test]
fn what_a_tool_call_is_said_to_be_done_to_is_not_set_to_run_the_other_way_round_either() {
    // `cat evil<RLO>gpj.sh` reads as a picture, and the person is told what the agent runs (the first line of its command).
    for verb in [crate::activity::Verb::Run, crate::activity::Verb::Read, crate::activity::Verb::Edit, crate::activity::Verb::Search] {
        let act = crate::activity::Act::new(verb, &with_turning("cat evil"));
        assert!(!act.what.chars().any(|ch| TURNING.contains(&ch)), "{verb:?}: {:?}", act.what);
        assert!(act.what.contains("cat evil"), "{verb:?}: {:?}", act.what);
    }
}

#[test]
fn a_hook_that_says_a_command_with_such_a_character_in_it_tells_the_rail_the_command_without_it() {
    let report = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": { "command": with_turning("echo hi") },
        "session_id": "s-1",
    });
    let note = note_of(&report).expect("a call that begins is a note");
    let crate::activity::Note::Begin(act) = note else { panic!("a tool call begins: {note:?}") };
    assert!(!act.what.chars().any(|ch| TURNING.contains(&ch)), "{:?}", act.what);
}
