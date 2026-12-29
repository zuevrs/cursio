//! How Devin's card says a command (`reword_call`): the real first frames of a command, which Devin titles by the names of its programs (`Ran rm`, `Ran ls, test, echo`) or by what it did (`Listed ./` for `ls -la`), with
//! the command only in what the call was given and in a preview block (SEEN on 3000.14, `src/acp/tests/captures/devin-2026-12-11-edit` and `devin-2026-12-11-plan`). Mended to the new fact: the row says the command, as the
//! row of every other agent's command does, where it said the names of the programs, which left out what a command was given (`Ran rm` for `rm /tmp/work/a.txt`).

use super::{CallWords, VendorId};
use serde_json::{Value, json};

fn said(title: &str, kind: &str, meta: Option<&Value>, input: &Value) -> Option<String> {
    VendorId::Devin.spec().acp_quirks.reword_call(&CallWords { title, kind, meta, input: Some(input), places: None }).map(|said| said.title)
}

#[test]
fn a_command_that_devin_titles_by_its_programs_or_by_what_it_did_is_said_as_the_command() {
    let meta = json!({"cognition.ai/commandNames": ["rm"], "cognition.ai/inferenceToolName": "exec"});
    assert_eq!(said("Ran rm", "execute", Some(&meta), &json!({"command": "rm /tmp/work/a.txt"})).as_deref(), Some("rm /tmp/work/a.txt"));
    // Mended to the new fact: `Listed ./` was said as `Ran ls`, the names of the programs, and is said as the command that ran.
    let listed = json!({"cognition.ai/commandNames": ["ls"], "cognition.ai/inferenceToolName": "exec"});
    assert_eq!(said("Listed ./", "execute", Some(&listed), &json!({"command": "ls -la"})).as_deref(), Some("ls -la"));
    // The command as it stands, with the place of its program: it is the command that ran.
    assert_eq!(said("Listed ./", "execute", None, &json!({"command": "/bin/ls -la"})).as_deref(), Some("/bin/ls -la"));
}

#[test]
fn a_command_of_several_programs_is_said_whole_and_not_as_the_first_three_of_them() {
    // Mended to the new fact: a title that began `Ran` was left as it was said, the names of the programs only.
    let meta = json!({"cognition.ai/commandNames": ["cat", "wc"]});
    let command = "cat notes.txt && wc -l notes.txt";
    for title in ["Ran cat, wc", "Ran ls", "ran echo"] {
        assert_eq!(said(title, "execute", Some(&meta), &json!({"command": command})).as_deref(), Some(command), "{title}");
    }
    // A script keeps its line breaks and its tabs: the row says the first line and the card has the rest.
    assert_eq!(said("Ran cd, ls", "execute", None, &json!({"command": "cd /tmp\n\tls -la\n"})).as_deref(), Some("cd /tmp\n\tls -la"));
}

#[test]
fn a_command_that_is_the_title_already_is_left_as_it_was_said() {
    assert_eq!(said("ls -la", "execute", None, &json!({"command": "ls -la"})), None);
    // The space round the words is no difference, as the engine's own title has none of it.
    assert_eq!(said(" ls -la ", "execute", None, &json!({"command": "ls -la\n"})), None);
}

#[test]
fn a_call_that_is_no_command_or_has_none_is_left_alone() {
    assert_eq!(said("Listed ./", "read", None, &json!({"command": "ls -la"})), None);
    assert_eq!(said("Listed ./", "execute", None, &json!({})), None);
    assert_eq!(said("Listed ./", "execute", None, &json!({"command": "   "})), None);
    assert_eq!(said("Listed ./", "execute", None, &json!({"command": ["ls", "-la"]})), None);
}

#[test]
fn a_command_with_a_control_character_that_is_no_line_break_is_left_as_it_was_said() {
    // Mended to the new fact: the names that a hostile list held were cut to three without control characters; the command is what is said now, and a command that carries an escape or a bell is not said.
    assert_eq!(said("Ran ls", "execute", None, &json!({"command": "ls \u{1b}[31m"})), None);
    assert_eq!(said("Ran ls", "execute", None, &json!({"command": "ls \u{7}"})), None);
    assert_eq!(said("Ran ls", "execute", None, &json!({"command": "ls\r\nwc"})), None);
}
