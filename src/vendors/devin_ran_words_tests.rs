//! How Devin's card says a command that its own title does not name (`reword_call`): the real first frame of `ls -la`, which Devin titled `Listed ./` with the command only in a preview block
//! (SEEN on 3000.14, `src/acp/tests/captures/devin-2026-12-11-plan`), and the commands whose titles already say what ran, which stay as they were said.

use super::{CallWords, VendorId};
use serde_json::{Value, json};

fn said(title: &str, kind: &str, meta: Option<&Value>, input: &Value) -> Option<String> {
    VendorId::Devin.spec().acp_quirks.reword_call(&CallWords { title, kind, meta, input: Some(input), places: None }).map(|said| said.title)
}

#[test]
fn a_listing_that_devin_titles_by_what_it_did_is_said_by_what_ran() {
    let meta = json!({"cognition.ai/commandNames": ["ls"], "cognition.ai/inferenceToolName": "exec"});
    assert_eq!(said("Listed ./", "execute", Some(&meta), &json!({"command": "ls -la"})).as_deref(), Some("Ran ls"));
    // Where the frame lists no names, the program of the command is what ran, by its name and not its place.
    assert_eq!(said("Listed ./", "execute", None, &json!({"command": "/bin/ls -la"})).as_deref(), Some("Ran ls"));
}

#[test]
fn a_command_whose_title_already_says_what_ran_is_left_as_it_was_said() {
    let meta = json!({"cognition.ai/commandNames": ["cat", "wc"]});
    for title in ["Ran cat, wc", "Ran ls", "ran echo"] {
        assert_eq!(said(title, "execute", Some(&meta), &json!({"command": "cat notes.txt && wc -l notes.txt"})), None, "{title}");
    }
    // A title that holds a word of the command says it.
    assert_eq!(said("Run ls", "execute", None, &json!({"command": "ls -la"})), None);
}

#[test]
fn a_call_that_is_no_command_or_has_none_is_left_alone() {
    assert_eq!(said("Listed ./", "read", None, &json!({"command": "ls -la"})), None);
    assert_eq!(said("Listed ./", "execute", None, &json!({})), None);
    assert_eq!(said("", "execute", None, &json!({"command": "ls -la"})), None);
    assert_eq!(said("Listed ./", "execute", None, &json!({"command": "   "})), None);
}

#[test]
fn the_names_of_a_hostile_list_are_kept_to_three_without_control_characters() {
    let meta = json!({"cognition.ai/commandNames": ["a1", "b2\nx", "", "c3", "d4", "e5"]});
    assert_eq!(said("Listed ./", "execute", Some(&meta), &json!({"command": "zz"})).as_deref(), Some("Ran a1, c3, d4"));
}
