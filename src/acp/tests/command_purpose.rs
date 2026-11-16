//! What a command says it is FOR reaches the window (`b2041`, R10 of the study `research105a_thread_work_rows_vs_all`): Claude Code's `Bash` and OpenCode's `bash` carry a
//! `description` beside the `command`, and the window shows it on the row while the command runs. It travels as `Event::Assigned`, the event of what a call was sent
//! to do, so that a key that says it in another way (`_meta.jetbrains.air.commandTitle`) can fill the same place; the other agents say nothing and nothing is told.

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

    let again = |status: &str, description: &str| json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": status, "rawInput": {"command": "cargo build --release", "description": description}});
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
    assert!(assigned(&talk.heard()).is_empty());
}

#[test]
fn the_other_word_that_an_adapter_has_for_it_is_read_and_the_description_comes_first() {
    let mut talk = thread();
    talk.update(run("b1", "execute", "in_progress", json!({"command": "ls", "command_description": "Lists the sources"})));
    talk.update(run("b2", "execute", "in_progress", json!({"command": "ls", "description": "Lists src", "command_description": "Lists the sources"})));
    assert_eq!(assigned(&talk.heard()), [("b1".to_string(), "Lists the sources".to_string()), ("b2".to_string(), "Lists src".to_string())]);
}

#[test]
fn only_a_command_is_for_something_a_read_or_a_search_with_a_description_is_not_one() {
    let mut talk = thread();
    talk.update(run("r1", "read", "in_progress", json!({"path": "src/main.rs", "description": "Reads the entry point"})));
    talk.update(run("s1", "search", "in_progress", json!({"query": "fn main", "description": "Looks for main"})));
    assert!(assigned(&talk.heard()).is_empty(), "a row of another kind says what it says, and nothing here is added to it");
}

#[test]
fn the_words_are_one_line_with_no_control_marks_and_cut_at_two_hundred_characters() {
    let mut talk = thread();
    talk.update(run("b1", "execute", "in_progress", json!({"command": "ls", "description": "Lists the sources\nand then the tests\n\nand more"})));
    let long = "w".repeat(300);
    talk.update(run("b2", "execute", "in_progress", json!({"command": "ls", "description": long})));
    talk.update(run("b3", "execute", "in_progress", json!({"command": "ls", "description": "Lists\u{1b}[31m the\u{7} sources"})));
    let told = assigned(&talk.heard());
    assert_eq!(told[0], ("b1".to_string(), "Lists the sources".to_string()), "the first line, as a row has room for one");
    assert!(told[1].1.chars().count() <= 200, "a description of 300 characters is cut: {}", told[1].1.chars().count());
    assert!(!told[2].1.chars().any(char::is_control), "{:?}", told[2].1);
}

#[test]
fn a_description_that_comes_a_little_after_the_call_is_told_when_it_comes() {
    let mut talk = thread();
    talk.update(call("b1", "ls", "execute", "pending"));
    assert!(assigned(&talk.heard()).is_empty(), "no input yet, nothing to tell");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": "in_progress", "rawInput": {"command": "ls", "description": "Lists the sources"}}));
    assert_eq!(assigned(&talk.heard()), [("b1".to_string(), "Lists the sources".to_string())]);
}
