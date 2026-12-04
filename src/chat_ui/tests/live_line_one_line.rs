//! What the line says of a command that is a script: ONE line, the way the row of the Thread says it (`Ran python3 - <<'EOF' …`). A script that goes on is many lines, and the line over the
//! field is a row of one line's height: text with a break in it was laid out as lines in that row, so the words of a real run grew to the height of the script and were drawn over the rows above
//! them and the chips under them (the owner's recording of 2026-12-06, a Python script that read a cache). All of it is data over the items of a Thread, with no window.

use crate::chat::{Item, Tool, ToolState};
use crate::chat_ui::live_line::{doing_of, words};

/// What the line says while a command with this text goes on, as an agent without a purpose for it tells it (the title of the call is the command line).
fn says_of_command(text: &str) -> String {
    let user = Item::User { text: "go".into(), queued: false, files: Vec::new() };
    let call = Item::Tool(Tool {
        id: "c1".into(),
        title: text.into(),
        kind: "execute".into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    });
    doing_of(&[user, call]).expect("a command that goes on is said")
}

#[test]
fn a_script_that_goes_on_is_said_on_one_line_with_the_mark_that_more_follows() {
    let said = says_of_command("python3 - <<'EOF'\nimport json\nprint(json.dumps({'a': 1}))\nEOF");
    assert!(!said.contains('\n'), "the line is one line, as the row of the call is: {said:?}");
    assert!(said.ends_with(" \u{2026}"), "the mark that the script goes on: {said:?}");
    let line = words(true, Some(&said), 3).expect("the words of the line");
    assert!(!line.rest.contains('\n') && !line.verb.contains('\n'), "{line:?}");
    assert!(line.rest.starts_with("python3 - <<'EOF'"), "the first line of the script is what is said: {line:?}");
}

#[test]
fn a_command_of_one_line_is_said_as_it_was_and_a_command_that_begins_with_a_break_is_said_from_its_first_line() {
    assert_eq!(says_of_command("cargo test --release"), "Running cargo test --release");
    assert_eq!(says_of_command("\n\ncargo build\ncargo test"), "Running cargo build \u{2026}", "the blank lines before the script are not its first line");
}
