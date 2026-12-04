//! The row of ONE read of `notes.txt`, as five real agents worded it and as each card says it (b5377, b5359): what Devin, Antigravity and Hermes sent names no file in a way that the row can set (a dead link,
//! plain words), and the title that the card makes of them is the row that a read has everywhere, `Read` and a path with its folder said quietly. Pure words, no window: `vendors::reword_tests` pins what each
//! card says, `acp::trace_tests` the replay of each whole wire.

use crate::chat::{Tool, ToolState};
use crate::chat_tools as tools;
use crate::chat_ui::rich::{Object, object_of};
use crate::vendors::{CallWords, VendorId};
use serde_json::json;

fn tool(title: &str) -> Tool {
    Tool {
        id: "r1".into(),
        title: title.into(),
        kind: "read".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

/// The verb and the object of the row of a read with this title.
fn row(title: &str) -> (String, Object) {
    let (verb, said) = tools::words(&tool(title), ToolState::Done);
    let object = object_of(&said, None);
    (verb, object)
}

/// What each agent sent for the read of `notes.txt`, with the places and the arguments of the call as it sent them (Droid 1.25.0, Devin 3000.14.30821, Antigravity 1.5.14, Gemini CLI 0.68.0 and Hermes
/// Agent 0.23.2, whose `locations` is the relative name that its tool was given), and the path that the row of the card's words names.
fn real_reads() -> Vec<(VendorId, &'static str, serde_json::Value, Option<serde_json::Value>, &'static str)> {
    let places = json!({"locations": [{"path": "/work/project/notes.txt"}]});
    vec![
        (VendorId::Droid, "Read notes.txt", places.clone(), Some(json!({"file_path": "/work/project/notes.txt"})), "notes.txt"),
        (VendorId::Devin, "Read file", places.clone(), Some(json!({"file_path": "/work/project/notes.txt"})), "/work/project/notes.txt"),
        (VendorId::Antigravity, "File notes.txt", places.clone(), Some(json!({"Path": "/work/project/notes.txt"})), "/work/project/notes.txt"),
        (VendorId::Gemini, "notes.txt", places, None, "/work/project/notes.txt"),
        (VendorId::Hermes, "read_file: notes.txt", json!({"locations": [{"path": "notes.txt"}]}), None, "notes.txt"),
    ]
}

#[test]
fn what_devin_antigravity_and_hermes_sent_is_no_row_that_names_the_file_and_what_their_cards_say_is() {
    let path = |object: &Object| match object {
        Object::Path { path, note } => Some((path.clone(), note.clone())),
        Object::Words(_) => None,
    };
    for (id, title, places, input, wants) in real_reads() {
        let sent = row(title);
        let call = CallWords { title, kind: "read", meta: None, input: input.as_ref(), places: Some(&places) };
        let said = id.spec().acp_quirks.reword_call(&call).map(|said| said.title);
        match id {
            // Droid names the file in its title, and its card leaves the title as it is.
            VendorId::Droid => {
                assert_eq!(said, None);
                assert_eq!((sent.0.as_str(), path(&sent.1)), ("Read", Some(("notes.txt".to_string(), String::new()))));
            }
            // Devin's title is `Read file`: the row is `Read` and a path called `file`, a link to nothing.
            VendorId::Devin => {
                assert_eq!((sent.0.as_str(), path(&sent.1)), ("Read", Some(("file".to_string(), String::new()))), "the fault that was there");
                assert_eq!(said.as_deref(), Some("Read /work/project/notes.txt"));
            }
            // Antigravity's is `File notes.txt`: plain words after `Read`, which are no path.
            VendorId::Antigravity => {
                assert_eq!((sent.0.as_str(), sent.1.clone()), ("Read", Object::Words("File notes.txt".to_string())), "the fault that was there");
                assert_eq!(said.as_deref(), Some("Read /work/project/notes.txt"));
            }
            // Hermes's is `read_file: notes.txt`, the name of its own tool and the file: plain words after `Read` that begin with that name.
            VendorId::Hermes => {
                assert_eq!((sent.0.as_str(), sent.1.clone()), ("Read", Object::Words("read_file: notes.txt".to_string())), "the fault that was there");
                assert_eq!(said.as_deref(), Some("Read notes.txt"));
            }
            // Gemini's is the file's name alone, which a row opens under the Thread's folder, wherever the file was.
            _ => assert_eq!(said.as_deref(), Some("Read /work/project/notes.txt")),
        }
        let after = row(said.as_deref().unwrap_or(title));
        assert_eq!((after.0.as_str(), path(&after.1)), ("Read", Some((wants.to_string(), String::new()))), "{id:?}: the row names the file");
    }
}
