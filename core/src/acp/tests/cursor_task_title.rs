//! Cursor Agent's Task row (b782, `fix185`: the real Cursor Agent, the row of a sub-task). The row begins as `Task: Count files in current folder`, and the
//! LAST update of the call, the one that says it is over, carries the title again with a word in front of it that names no kind:
//! `unspecified: Count files in current folder`. The engine took any title that is not a bare placeholder as the better one, so the row ended as the
//! agent's second thought. The Cursor card knows the words that name no kind (`VendorAcpQuirks::kindless_title_words`), and a title that is the
//! earlier one with only such a word put in front of it is the same title: the row keeps the one it had.

use super::*;

/// A Thread of the agent that `command` starts, up and at work on one message.
fn at_work(command: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "count the files".into(), files: vec![] });
    talk.heard();
    talk
}

const CURSOR: [&str; 2] = ["cursor-agent", "acp"];

/// The call begins with `first` and the last update of it says `last`: the title that the end of the call carries.
fn ended_title(command: &[&str], first: &str, last: &str) -> String {
    let mut talk = at_work(command);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "task-1", "title": first, "kind": "other", "status": "pending"}));
    talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "task-1", "title": last, "status": "completed"}));
    let end = talk.heard();
    end.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id, title, .. } if id == "task-1" => Some(title.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the call did not end: {end:?}"))
}

#[test]
fn the_task_row_of_cursor_agent_keeps_the_title_it_began_with_when_the_end_says_it_with_a_word_that_names_no_kind() {
    for word in ["unspecified", "other", "unknown"] {
        let ended = ended_title(&CURSOR, "Task: Count files in current folder", &format!("{word}: Count files in current folder"));
        assert_eq!(ended, "Task: Count files in current folder", "`{word}:` in front of the same words");
    }
}

#[test]
fn a_word_that_names_no_kind_with_nothing_after_it_says_nothing_and_the_row_keeps_its_title() {
    for last in ["unspecified:", "unspecified: ", "other:"] {
        assert_eq!(ended_title(&CURSOR, "Task: Count files in current folder", last), "Task: Count files in current folder", "{last:?}");
    }
}

#[test]
fn a_title_that_really_changes_is_the_new_title_and_so_is_one_with_the_word_somewhere_else() {
    // The file changed: the update is what the agent now says, with the word or without it.
    assert_eq!(ended_title(&CURSOR, "Edit a.rs", "Edit b.rs"), "Edit b.rs");
    // The word is in the middle of the title, not in front of it: it names no kind there either, and it is part of the words.
    assert_eq!(ended_title(&CURSOR, "Edit a.rs", "Edit unspecified: a.rs"), "Edit unspecified: a.rs");
    // A word that is not one of the three is a kind or a name of something: the title is the new one.
    assert_eq!(ended_title(&CURSOR, "Task: Count files in current folder", "Search: Count files in current folder"), "Search: Count files in current folder");
}

#[test]
fn another_agent_s_row_is_not_changed_by_the_cursor_card() {
    // The card of the agent that is not Cursor does not say these words, so the title that comes last is the title, as it always was.
    for command in [&["/opt/fake/agent", "--acp"][..], &["codex-acp"][..], &["claude-agent-acp"][..]] {
        assert_eq!(
            ended_title(command, "Task: Count files in current folder", "unspecified: Count files in current folder"),
            "unspecified: Count files in current folder",
            "{command:?}"
        );
    }
}

#[test]
fn the_card_of_cursor_agent_names_the_words_and_no_other_card_does() {
    use crate::vendors::VendorId;
    for id in VendorId::ALL {
        let words = id.spec().acp_quirks.kindless_title_words();
        if id == VendorId::Cursor {
            assert_eq!(words, ["unspecified", "other", "unknown"], "the Cursor card");
        } else {
            assert!(words.is_empty(), "{id:?}: another card says words that name no kind: {words:?}");
        }
    }
}

#[test]
fn the_helper_says_which_title_is_only_the_kept_one_said_again() {
    use crate::acp::dialect::is_kindless_echo;
    const WORDS: &[&str] = &["unspecified", "other", "unknown"];
    // The kept title, the title that comes, and whether the second is the first with only a word that names no kind in front of it.
    for (kept, new, echo) in [
        ("Task: Count files", "unspecified: Count files", true),
        ("Count files", "unspecified: Count files", true),
        ("Task: Count files", "Unspecified: Count files", true),
        ("Task: Count files", "  other:   Count files  ", true),
        // A word with nothing after it says nothing.
        ("Task: Count files", "unknown:", true),
        ("Task: Count files", "unspecified:  ", true),
        // No colon: the word is a title of its own.
        ("Task: Count files", "unspecified", false),
        ("Task: Count files", "unspecified: Count the folders", false),
        ("Edit a.rs", "Edit b.rs", false),
        // The word stands before the colon and in front of the words: in the middle it is part of them.
        ("Edit a.rs", "Edit unspecified: a.rs", false),
        ("Task: Count files", "Search: Count files", false),
        ("Task: Count files", ": Count files", false),
        ("", "unspecified: Count files", false),
    ] {
        assert_eq!(is_kindless_echo(kept, new, WORDS), echo, "{kept:?} then {new:?}");
    }
    // A card that names no such word never has an echo.
    assert!(!is_kindless_echo("Task: Count files", "unspecified: Count files", &[]));
}
