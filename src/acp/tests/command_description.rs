//! What a command says it is FOR reaches the window (b2311, and his A1038a): Claude Code's `Bash` and OpenCode's `bash` carry a `description` beside the `command`. It travels as
//! `Event::Assigned`, the event of what a call was sent to do, and the log puts it on the call (`Tool::purpose`, `chat_ui::tests::purpose_table`), where the row of the command and the
//! live line read it. It is told in every state of the call: a session that is told again has its calls over already. The other agents say nothing of the kind, and then nothing is told.
//! The two wire pins that carry one are `claude_rows` and `opencode_bash`; what lands on the `Tool` is `command_purpose`.

use super::*;

/// A conversation of a Thread, begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// What the window was told of what calls were for, as `(call, words)`.
fn assigned(told: &[chat::Event]) -> Vec<(String, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Assigned { id, text } => Some((id.clone(), text.clone())),
            _ => None,
        })
        .collect()
}

/// A call of a tool of the given kind, as an adapter says it, with its input.
fn run(id: &str, kind: &str, status: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "ls -la src", "kind": kind, "status": status, "rawInput": input})
}

#[test]
fn a_command_that_says_what_it_is_for_tells_the_window_those_words_once_and_again_only_if_they_change() {
    let mut talk = thread();
    talk.update(run("b1", "execute", "in_progress", json!({"command": "cargo build --release", "description": "Builds the binary the e2e run needs"})));
    let told = talk.heard();
    let began = told.iter().position(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "b1")).expect("the call began");
    let words = told.iter().position(|event| matches!(event, chat::Event::Assigned { id, .. } if id == "b1")).expect("and what it is for came");
    assert!(began < words, "the words come after the call: {told:?}");
    assert_eq!(assigned(&told), [("b1".to_string(), "Builds the binary the e2e run needs".to_string())]);

    let again = |status: &str, description: &str| {
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": status, "rawInput": {"command": "cargo build --release", "description": description}})
    };
    talk.update(again("in_progress", "Builds the binary the e2e run needs"));
    assert!(assigned(&talk.heard()).is_empty(), "the same words, said again, tell nothing");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": "in_progress"}));
    assert!(assigned(&talk.heard()).is_empty(), "an update that says no input tells nothing");
    talk.update(again("in_progress", "Builds the release binary"));
    assert_eq!(assigned(&talk.heard()), [("b1".to_string(), "Builds the release binary".to_string())], "words that changed are told again");
}

#[test]
fn a_command_that_has_no_description_tells_nothing_and_its_command_line_is_never_taken_for_one() {
    let mut talk = thread();
    talk.update(run("b1", "execute", "in_progress", json!({"command": "ls -la src"})));
    talk.update(run("b2", "execute", "in_progress", json!({"command": "ls", "description": "   "})));
    talk.update(run("b3", "execute", "in_progress", json!({"command": "ls", "description": ""})));
    talk.update(run("b4", "execute", "in_progress", json!({"command": "ls", "description": 7})));
    talk.update(run("b5", "execute", "in_progress", json!({"command": "ls", "description": null})));
    talk.update(run("b6", "execute", "in_progress", json!({"command": "ls", "description": ["Lists"]})));
    talk.update(run("b7", "execute", "in_progress", Value::Null));
    assert!(assigned(&talk.heard()).is_empty());
}

#[test]
fn only_a_command_is_for_something_a_read_or_a_search_with_a_description_is_not_one() {
    let mut talk = thread();
    talk.update(run("r1", "read", "in_progress", json!({"path": "src/main.rs", "description": "Reads the entry point"})));
    talk.update(run("s1", "search", "in_progress", json!({"query": "fn main", "description": "Looks for main"})));
    talk.update(run("o1", "other", "in_progress", json!({"command": "ls", "description": "Lists the sources"})));
    assert!(assigned(&talk.heard()).is_empty(), "a row of another kind says what it says, and nothing here is added to it");
}

#[test]
fn the_words_are_one_line_with_no_control_marks_and_cut_at_two_hundred_characters() {
    let mut talk = thread();
    talk.update(run("b1", "execute", "in_progress", json!({"command": "ls", "description": "Lists the sources\nand then the tests\n\nand more"})));
    let long = "w".repeat(300);
    talk.update(run("b2", "execute", "in_progress", json!({"command": "ls", "description": long})));
    talk.update(run("b3", "execute", "in_progress", json!({"command": "ls", "description": "Lists\u{1b}[31m the\u{7} sources"})));
    talk.update(run("b4", "execute", "in_progress", json!({"command": "ls", "description": "\n\n  Lists the tests  \n"})));
    let told = assigned(&talk.heard());
    assert_eq!(told[0], ("b1".to_string(), "Lists the sources".to_string()), "the first line, as the live line has room for one");
    assert!(told[1].1.chars().count() <= 200, "a description of 300 characters is cut: {}", told[1].1.chars().count());
    assert!(!told[2].1.chars().any(char::is_control), "{:?}", told[2].1);
    assert_eq!(told[3], ("b4".to_string(), "Lists the tests".to_string()), "the first line that says something, without its space");
}

#[test]
fn a_description_that_comes_a_little_after_the_call_is_told_when_it_comes() {
    let mut talk = thread();
    talk.update(call("b1", "ls", "execute", "pending"));
    assert!(assigned(&talk.heard()).is_empty(), "no input yet, nothing to tell");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": "in_progress", "rawInput": {"command": "ls", "description": "Lists the sources"}}));
    assert_eq!(assigned(&talk.heard()), [("b1".to_string(), "Lists the sources".to_string())]);
}

#[test]
fn the_words_of_a_command_are_told_in_every_state_of_the_call() {
    // MENDED to his A1038a: a command that is over had no words told for it, for only the live line read them and had nothing at work to say; the row of the command says them now
    // (`Ran <purpose>`), and a session that is replayed tells its calls over already, so the words are told whatever state the call is in.
    let mut talk = thread();
    talk.update(run("b1", "execute", "in_progress", json!({"command": "ls", "description": "Lists the sources"})));
    assert_eq!(assigned(&talk.heard()).len(), 1);
    // OpenCode says the input again in the update that ends a call: the same words tell nothing, and words that changed are told again.
    let ending = |description: &str| {
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": "completed", "rawInput": {"command": "ls", "description": description}})
    };
    talk.update(ending("Lists the sources"));
    assert!(assigned(&talk.heard()).is_empty(), "the same words, said again as the call ends, tell nothing");
    talk.update(ending("Lists the sources, again"));
    assert_eq!(assigned(&talk.heard()), [("b1".to_string(), "Lists the sources, again".to_string())], "words that changed as the call ended are told");
    talk.update(run("b2", "execute", "completed", json!({"command": "ls", "description": "A command that was over when it was first told"})));
    assert_eq!(
        assigned(&talk.heard()),
        [("b2".to_string(), "A command that was over when it was first told".to_string())],
        "and for one that comes already over, as a replayed session tells them"
    );
    talk.update(run("b3", "execute", "failed", json!({"command": "ls", "description": "A command that failed"})));
    assert_eq!(assigned(&talk.heard()), [("b3".to_string(), "A command that failed".to_string())], "a failed one too");
}
