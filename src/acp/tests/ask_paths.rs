//! Which file an agent asks to read, write, edit or delete (b628). The card of a permission is what a person decides on, and a card that says
//! `Read File?` with nothing under it gives no way to tell a source file from a key. For each agent the ask is worded the way its adapter words it
//! (the shapes that its adapter sends and that this engine's own fixtures hold; none of it is a live capture: the matrix of real checks has what
//! the real agents did) and what a person is GIVEN, the question, the lines under it and the dim line of the file that the window adds (`Shape::path`),
//! must name the file. A call that is a command says its command, which names the files it takes (`dialects.rs`, `agent_pipes.rs`), so it is not here.

use super::*;
use crate::acp::transcript::Detail;

/// What a person is given to decide on: the question (the title of the ask), and the lines under it as the window and the terminal draw them.
struct Given {
    title: String,
    lines: Vec<String>,
    /// The file that the window says in a dim line of its own, where the question and the lines do not (`Shape::path`).
    path: Option<String>,
}

impl Given {
    /// Whether the person can read which file it is: its name stands in the question or in a line under it.
    fn names(&self, file: &str) -> bool {
        self.title.contains(file) || self.lines.iter().any(|line| line.contains(file)) || self.path.as_deref().is_some_and(|path| path.contains(file))
    }

    /// What they are given, for the words of a failed check.
    fn said(&self) -> String {
        format!("{:?} over {:?} and the dim line {:?}", self.title, self.lines, self.path)
    }
}

/// The text of a line of an ask.
fn line_of(detail: &Detail) -> Option<String> {
    match detail {
        Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => Some(text.clone()),
        _ => None,
    }
}

/// What the Thread is given when an agent asks about a call. `announced` is the call as an agent says it BEFORE it asks (Claude Code does, as a
/// `tool_call` of the session); `asked` is the `toolCall` of the request itself.
fn given(announced: Option<Value>, asked: Value) -> Given {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "look at the sources".into(), files: vec![] });
    talk.heard();
    if let Some(call) = announced {
        talk.update(call);
        talk.heard();
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 77, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": asked,
        "options": [
            {"optionId": "once", "name": "Allow once", "kind": "allow_once"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"},
        ],
    }}));
    let told = talk.heard();
    let (title, details, path) = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Ask { title, details, shape, .. } => Some((title.clone(), details.clone(), shape.path.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("it was asked: {told:?}"));
    Given { title, lines: details.iter().filter_map(line_of).collect(), path }
}

const FILE: &str = "/work/project/src/main.rs";

#[test]
fn claude_code_says_which_file_it_asks_to_read_write_and_edit() {
    // `claude-agent-acp`: the call is announced with its kind, its input and its places, and the request carries the title and the input.
    let read = given(
        Some(json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_01", "title": format!("Read {FILE}"), "kind": "read", "status": "pending",
            "rawInput": {"file_path": FILE}, "locations": [{"path": FILE, "line": 0}]})),
        json!({"toolCallId": "toolu_01", "title": format!("Read {FILE}"), "rawInput": {"file_path": FILE}}),
    );
    assert!(read.names("main.rs"), "a read: {}", read.said());
    let write = given(
        Some(json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_02", "title": "Write /work/project/notes.txt", "kind": "edit", "status": "pending",
            "rawInput": {"file_path": "/work/project/notes.txt", "content": "hello\n"},
            "content": [{"type": "diff", "path": "/work/project/notes.txt", "oldText": null, "newText": "hello\n"}],
            "locations": [{"path": "/work/project/notes.txt"}]})),
        json!({"toolCallId": "toolu_02", "title": "Write /work/project/notes.txt", "rawInput": {"file_path": "/work/project/notes.txt", "content": "hello\n"}}),
    );
    assert!(write.names("notes.txt"), "a write: {}", write.said());
    let edit = given(
        Some(json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_03", "title": format!("Edit `{FILE}`"), "kind": "edit", "status": "pending",
            "rawInput": {"file_path": FILE, "old_string": "fn old() {}", "new_string": "fn new() {}"},
            "content": [{"type": "diff", "path": FILE, "oldText": "fn old() {}", "newText": "fn new() {}"}],
            "locations": [{"path": FILE}]})),
        json!({"toolCallId": "toolu_03", "title": format!("Edit `{FILE}`"), "rawInput": {"file_path": FILE, "old_string": "fn old() {}", "new_string": "fn new() {}"}}),
    );
    assert!(edit.names("main.rs"), "an edit: {}", edit.said());
}

#[test]
fn codex_says_which_file_it_asks_to_edit_and_to_delete() {
    // `codex-acp`: a patch is asked about as an edit with the diff of each file; the freeform `apply_patch` tool names only the tool, with the patch as input.
    let edit = given(
        None,
        json!({"toolCallId": "call_1", "title": format!("Edit {FILE}"), "kind": "edit", "status": "pending",
            "content": [{"type": "diff", "path": FILE, "oldText": "fn old() {}\n", "newText": "fn new() {}\n"}], "locations": [{"path": FILE}]}),
    );
    assert!(edit.names("main.rs"), "an edit by diff: {}", edit.said());
    let bare = given(
        None,
        json!({"toolCallId": "call_2", "title": "apply_patch", "kind": "edit", "status": "pending",
            "rawInput": {"input": "*** Begin Patch\n*** Update File: src/main.rs\n@@\n-fn old() {}\n+fn new() {}\n*** End Patch\n"},
            "_meta": {"codex": {"toolName": "apply_patch"}}}),
    );
    assert!(bare.names("main.rs"), "an apply_patch that names the tool only: {}", bare.said());
    let delete = given(
        None,
        json!({"toolCallId": "call_3", "title": "apply_patch", "kind": "edit", "status": "pending",
            "rawInput": {"input": "*** Begin Patch\n*** Delete File: old_notes.txt\n*** End Patch\n"},
            "_meta": {"codex": {"toolName": "apply_patch"}}}),
    );
    assert!(delete.names("old_notes.txt"), "a patch that deletes a file: {}", delete.said());
}

#[test]
fn omp_says_which_file_it_asks_to_read_and_to_edit() {
    // omp names its tools bare, with the path in the input (`dialect.rs` reads `path`).
    let read = given(None, json!({"toolCallId": "omp_1", "title": "read", "kind": "read", "status": "pending", "rawInput": {"path": FILE}}));
    assert!(read.names("main.rs"), "a read: {}", read.said());
    let edit = given(
        None,
        json!({"toolCallId": "omp_2", "title": "edit", "kind": "edit", "status": "pending",
            "rawInput": {"path": FILE, "edits": [{"old_text": "fn old() {}", "new_text": "fn new() {}"}]}}),
    );
    assert!(edit.names("main.rs"), "an edit: {}", edit.said());
}

#[test]
fn cursor_agent_says_which_file_it_asks_to_read_edit_and_delete() {
    // Cursor Agent titles its calls as a phrase (`Read File`) and keeps the file in the places and the input.
    let read = given(
        None,
        json!({"toolCallId": "cur_1", "title": "Read File", "kind": "read", "status": "pending", "rawInput": {"path": FILE}, "locations": [{"path": FILE}]}),
    );
    let edit = given(
        None,
        json!({"toolCallId": "cur_2", "title": "Edit File", "kind": "edit", "status": "pending", "rawInput": {"path": FILE}, "locations": [{"path": FILE}]}),
    );
    let delete = given(
        None,
        json!({"toolCallId": "cur_3", "title": "Delete File", "kind": "delete", "status": "pending", "rawInput": {"path": "/work/project/old_notes.txt"},
            "locations": [{"path": "/work/project/old_notes.txt"}]}),
    );
    // All three are looked at before the first failure is told, so that one run says which of them drop the file.
    let missing: Vec<String> = [("a read", &read, "main.rs"), ("an edit", &edit, "main.rs"), ("a delete", &delete, "old_notes.txt")]
        .into_iter()
        .filter(|(_, given, file)| !given.names(file))
        .map(|(what, given, _)| format!("{what}: {}", given.said()))
        .collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn opencode_says_which_file_it_asks_to_read_and_to_edit() {
    // OpenCode asks with the name of the permission as the title (`read`, `edit`), the file in its metadata as `filepath`, and the place of the file.
    let read = given(
        None,
        json!({"toolCallId": "oc_1", "title": "read", "kind": "read", "status": "pending", "rawInput": {"filepath": FILE}, "locations": [{"path": FILE}]}),
    );
    assert!(read.names("main.rs"), "a read: {}", read.said());
    let edit = given(
        None,
        json!({"toolCallId": "oc_2", "title": "edit", "kind": "edit", "status": "pending",
            "rawInput": {"filepath": FILE, "diff": "--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1 @@\n-fn old() {}\n+fn new() {}\n"},
            "locations": [{"path": FILE}]}),
    );
    assert!(edit.names("main.rs"), "an edit: {}", edit.said());
}

#[test]
fn the_dim_line_is_added_where_the_question_does_not_name_the_file_and_only_there() {
    // Claude Code words the call with the path: nothing is added to it.
    let whole = given(None, json!({"toolCallId": "c1", "title": format!("Read {FILE}"), "kind": "read", "status": "pending", "rawInput": {"file_path": FILE}}));
    assert_eq!(whole.path, None, "{}", whole.said());
    // The name in quotes is the file as well, and so is the name with the lines that were read.
    let quoted = given(None, json!({"toolCallId": "c2", "title": "Read `main.rs`", "kind": "read", "status": "pending", "locations": [{"path": FILE}]}));
    assert_eq!(quoted.path, None, "{}", quoted.said());
    // A phrase names no file: the file is the dim line, as it is, and a file of ONE letter is no word of the phrase `Read File`.
    let phrase = given(None, json!({"toolCallId": "c3", "title": "Read File", "kind": "read", "status": "pending", "locations": [{"path": "/work/project/a"}]}));
    assert_eq!(phrase.path.as_deref(), Some("/work/project/a"), "{}", phrase.said());
    // A change that carries its diff shows the file in its block, and a command is not a call on a file.
    let change = given(None, json!({"toolCallId": "c4", "title": "Edit File", "kind": "edit", "status": "pending", "locations": [{"path": FILE}],
        "content": [{"type": "diff", "path": FILE, "oldText": "a\n", "newText": "b\n"}]}));
    assert_eq!(change.path, None, "{}", change.said());
    let command = given(None, json!({"toolCallId": "c5", "title": "Run it", "kind": "execute", "status": "pending", "rawInput": {"command": "cat main.rs"}, "locations": [{"path": FILE}]}));
    assert_eq!(command.path, None, "{}", command.said());
}

// MENDED to the new fact: this pin said that a path longer than a line is cut at its END, which was the cut that hid the file that a person allows the call on, and the card never saw the end of the path
// that it was given. The middle is taken out and the end stays (`a_path_that_is_longer_than_a_line_keeps_the_file_at_its_end`).
#[test]
fn a_path_that_is_longer_than_a_line_is_cut_where_a_letter_ends() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let long = format!("/work/{}", family.repeat(400));
    let said = given(None, json!({"toolCallId": "c6", "title": "Delete File", "kind": "delete", "status": "pending", "locations": [{"path": long}]}));
    let path = said.path.expect("the file is told");
    assert!(path.contains('\u{2026}'), "it says that it is cut");
    assert!(path.chars().count() <= 160, "no more than a line");
    assert!(
        path.strip_prefix("/work/").is_some_and(|rest| rest.split('\u{2026}').flat_map(|part| part.split(family)).all(str::is_empty)),
        "only whole families are left, at both ends of the cut"
    );
}

#[test]
fn a_path_that_is_longer_than_a_line_keeps_the_file_at_its_end() {
    let long = format!("/work/{}src/deep/place/.env", "folder/".repeat(60));
    let said = given(None, json!({"toolCallId": "c7", "title": "Delete File", "kind": "delete", "status": "pending", "locations": [{"path": long}]}));
    let path = said.path.expect("the file is told");
    assert!(path.starts_with("/work/folder/") && path.contains('\u{2026}'), "the start stays and the mark says where the middle went: {path}");
    assert!(path.ends_with("/src/deep/place/.env"), "the file that the call is on is what is not cut off: {path}");
    assert!(path.chars().count() <= 160, "no more than a line");
}
