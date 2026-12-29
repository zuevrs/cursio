//! A session that begins with a slash command is named by Claude Code's adapter after the command's own text: a real run began `/mcp` and the session's title was `/mcp`
//! from the first moment until the next turn that had an answer of the model's gave it `Single-word OK reply` (the first words of `titled`, 2026-12-05). The text of a command
//! is the person's typing and says nothing of the work, so the engine does not take it for the name: the pane keeps what it had, and the name that comes after is taken.
//! A path that begins with a slash and a word that is no command of this Thread (neither listed by the agent nor typed) are names as they were.

use super::hostile::ends_turn;
use super::*;

/// What the Thread was told of the session's name since it last looked.
fn names(talk: &mut Talk) -> Vec<Option<String>> {
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::Titled { title } => Some(title),
            _ => None,
        })
        .collect()
}

/// A Thread whose first turn is the person's first message, as typed.
fn begun_with(first: &str) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

#[test]
fn a_title_that_is_the_command_the_person_began_with_names_nothing_and_the_real_name_after_it_is_taken() {
    let mut talk = begun_with("/mcp");
    talk.update(titled(json!("/mcp")));
    assert_eq!(names(&mut talk), Vec::<Option<String>>::new());
    assert!(titles_of(&talk.screen).is_empty(), "{:?}", talk.screen);
    // The same title said again changes nothing either, and the name that the next turn gives is the pane's.
    talk.update(titled(json!("/mcp")));
    talk.update(titled(json!("Single-word OK reply")));
    assert_eq!(names(&mut talk), [Some("Single-word OK reply".to_string())]);
    assert_eq!(titles_of(&talk.screen), ["Single-word OK reply"]);
}

#[test]
fn a_command_with_words_after_it_is_the_same_and_a_name_the_thread_had_is_kept() {
    let mut talk = begun_with("/goal make the tests pass");
    talk.update(titled(json!("/goal make the tests pass")));
    assert_eq!(names(&mut talk), Vec::<Option<String>>::new());
    talk.update(titled(json!("Make the tests pass")));
    assert_eq!(names(&mut talk), [Some("Make the tests pass".to_string())]);
    // A command typed after the first turn ended, and its text sent as the title, does not take the name away.
    ends_turn(&mut talk, 3);
    talk.says(chat::Input::Say { text: "/mcp".into(), files: Vec::new() });
    talk.heard();
    talk.update(titled(json!("/mcp")));
    assert_eq!(names(&mut talk), Vec::<Option<String>>::new());
    assert_eq!(titles_of(&talk.screen), ["Make the tests pass"]);
}

#[test]
fn a_title_that_is_a_command_of_the_agents_own_list_is_no_name_though_nothing_was_typed_in_this_window() {
    // A session that is read again: the first message was typed in another window, and the agent says its commands as it opens.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "review", "description": "Review the changes."}]}));
    talk.update(titled(json!("/review the diff")));
    assert_eq!(names(&mut talk), Vec::<Option<String>>::new());
}

#[test]
fn a_path_and_a_word_that_is_no_command_here_are_names_as_they_were() {
    let mut talk = begun_with("go");
    talk.update(titled(json!("/etc/hosts has a wrong entry")));
    talk.update(titled(json!("/frobnicate the widgets")));
    assert_eq!(names(&mut talk), [Some("/etc/hosts has a wrong entry".to_string()), Some("/frobnicate the widgets".to_string())]);
}

#[test]
fn the_name_of_a_command_is_the_word_after_the_slash_and_nothing_that_is_not_a_word() {
    for (text, word) in [("/mcp", Some("mcp")), (" /goal make it ", Some("goal")), ("/mcp reconnect scratch", Some("mcp")), ("/review-branch", Some("review-branch")), ("/ns:run", Some("ns:run"))] {
        assert_eq!(crate::thread_titles::command_word(text), word, "{text}");
    }
    for text in ["", "/", "//", "/ x", "/etc/hosts", "/tmp/a b", "mcp", "go /mcp", "/\u{202e}mcp", "/a\u{0}b"] {
        assert_eq!(crate::thread_titles::command_word(text), None, "{text:?}");
    }
}
