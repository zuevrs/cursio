//! The answer of Claude Code's `/list-agents` (a command that Claude Code answers by itself, with no turn of the model: the study of 2026-12-05 typed it and got ONE message, `This
//! session: NAME [id]` and `Other Claude sessions (13):` with a row for each, `[state]  ·  name  ·  FOLDER  ·  started AGE`). The folders are other projects' paths, so the Thread tells the
//! rows without them and keeps the count and every other word; a Thread that is not Claude Code's, and a turn that began with other words (a model that quotes the rows), are told as they came.
//! The shape of the message is the one of the recording, with other folders; no agent runs here.

use super::*;

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// The answer as Claude Code worded it, with three sessions: one folder with a space in it, one of Windows.
const ANSWER: &str = "This session: x1-a7 [10d00d] (the name other sessions use to message it)\n\nOther Claude sessions (3):\n  [idle]  \u{b7}  2026-12-05-0134-794119-b3  \u{b7}  /Users/alex/work/shop/scratch/2026-12-05-0134  \u{b7}  started 15h ago\n  [busy]  \u{b7}  api-helper  \u{b7}  /private/tmp/live/api helper  \u{b7}  started 2d ago\n  [idle]  \u{b7}  win-box  \u{b7}  C:\\Users\\alex\\code\\app  \u{b7}  started 3h ago";

/// The same, as the Thread tells it.
const WITHOUT: &str = "This session: x1-a7 [10d00d] (the name other sessions use to message it)\n\nOther Claude sessions (3):\n  [idle]  \u{b7}  2026-12-05-0134-794119-b3  \u{b7}  started 15h ago\n  [busy]  \u{b7}  api-helper  \u{b7}  started 2d ago\n  [idle]  \u{b7}  win-box  \u{b7}  started 3h ago";

/// A Thread whose first turn began with `first`, and what it was told of the answer.
fn told_answer(program: &str, first: &str) -> String {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(said(ANSWER));
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn the_answer_of_list_agents_in_a_claude_thread_is_told_without_the_folders_of_the_sessions() {
    let told = told_answer(CLAUDE, "/list-agents");
    assert_eq!(told, WITHOUT);
    for folder in ["/Users/alex", "/private/tmp", "C:\\Users"] {
        assert!(!told.contains(folder), "{folder}: {told}");
    }
    assert!(told.contains("Other Claude sessions (3):") && told.contains("[busy]") && told.contains("started 2d ago"), "{told}");
}

#[test]
fn the_same_rows_after_other_words_and_in_another_agents_thread_are_told_as_they_came() {
    assert_eq!(told_answer(CLAUDE, "show me what the list of agents looks like"), ANSWER, "a model that quotes rows is not the command's answer");
    assert_eq!(told_answer("/opt/fake/agent --acp", "/list-agents"), ANSWER, "the command is Claude Code's own");
}
