//! The row of a new Thread says which agent it starts (`New Thread with Claude Code`, built in `workspace/palette.rs`) and is still what
//! `new thread` finds first: the title it is also found by is the one the table gives the command, so `New Thread with…`, whose title is
//! shorter than the row now has, does not take the first place from it.

use super::*;

/// The row of a new Thread as the window gives it once the rule has named an agent.
fn named(agent: &str) -> Entry {
    Entry { title: format!("New Thread with {agent}"), ..Entry::command(Command::NewChat) }
}

#[test]
fn a_new_thread_row_that_names_its_agent_is_found_as_new_thread_before_the_row_that_asks_which() {
    // The list as the table has it: the row that asks which agent stands before the other.
    let rows = vec![Entry::command(Command::NewChatWith), named("Claude Code")];
    let first = rank(&rows, "new thread").first().map(|hit| hit.entry).expect("the query finds both rows");
    assert_eq!(rows[first].choice, Choice::Command(Command::NewChat));
}

#[test]
fn only_a_retitled_new_thread_row_has_a_second_title_in_english() {
    assert_eq!(english_title(&Entry::command(Command::NewChat)), "", "a row as its table has it is given nothing to be found by");
    assert_eq!(english_title(&named("Codex")), Command::NewChat.title());
    assert_eq!(english_title(&Entry { title: "Anything".into(), ..Entry::command(Command::NewTab) }), "");
}
