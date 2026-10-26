//! A command that a person is asked to allow is shown whole (`b223`): the question of the card says all of it however the agent titled the
//! call, and nothing of it is cut at a number of letters of the card's own or put in other words. A command that is too long for three lines
//! of the card's head is cut there, by the card's `more`, which has the rest one press away (`the_question_of_a_long_command_has_the_rest_of_it_one_press_away` in `window_tests/ask_command_whole.rs`).

use super::*;
use crate::chat::{Ask, AskKind};

/// A command of more than 400 letters on one line, made of words that are long enough for a cut at 70 or at 90 letters to fall inside one.
fn long_command() -> String {
    let command = format!("cd /Users/someone/Projects/a-project && {}", "cargo test --release --package cursio --lib ".repeat(10));
    let command = command.trim_end().to_string();
    assert!(command.chars().count() > 400, "{}", command.chars().count());
    command
}

#[test]
fn a_long_command_is_asked_whole_however_the_agent_titled_the_call() {
    let command = long_command();
    // By nothing, by the words of a call that has no title, by the command itself, by the command in backticks and by `Run` and the command.
    let titles = [String::new(), "a tool call".to_string(), command.clone(), format!("`{command}`"), format!("Run {command}")];
    for title in titles {
        let said = permission_question("execute", &title, Some(&command));
        assert!(said.contains(&command), "a call titled {title:?} is asked as {said:?}");
        assert!(!said.contains('\u{2026}'), "nothing of the command is left out for an ellipsis: {said:?}");
    }
}

#[test]
fn one_word_that_is_longer_than_the_card_is_asked_whole_too() {
    let word = "x".repeat(400);
    assert_eq!(permission_question("execute", &word, Some(&word)), format!("Run `{word}`?"));
    assert_eq!(permission_question("execute", "a tool call", Some(&word)), format!("Run `{word}`?"));
}

#[test]
fn a_chain_of_commands_is_asked_as_it_was_written_and_not_taken_apart() {
    let chain = "a && b && c";
    assert_eq!(permission_question("execute", chain, Some(chain)), "Run `a && b && c`?");
    assert_eq!(permission_question("execute", "a tool call", Some(chain)), "Run `a && b && c`?");
    let long = format!("cd /work && {} && echo done", "cargo build --release".repeat(20));
    assert_eq!(permission_question("execute", &long, Some(&long)), format!("Run `{long}`?"), "a chain that is long is no more cut than a word is");
}

#[test]
fn what_is_no_command_is_not_cut_either() {
    let long = "x".repeat(300);
    assert_eq!(permission_question("edit", &format!("Edit {long}"), None), format!("Edit {long}?"));
}

#[test]
fn a_card_for_a_long_command_has_the_command_whole_in_its_question_and_in_its_block() {
    let command = long_command();
    let ask = Ask {
        id: 7,
        what: AskKind::Permission,
        title: command.clone(),
        details: vec![Detail::Output(format!("$ {command}"))],
        offers: strings(&["Allow once", "Reject"]),
        shape: chat::Shape::default(),
        answer: None,
    };
    let spec = spec_of(&ask, "execute", None, None);
    assert_eq!(spec.question, format!("Run `{command}`?"));
    assert_eq!(spec.code, vec![Detail::Output(format!("$ {command}"))], "the block has the line as the agent said it, to the byte");
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn the_last_dot_or_colon_of_a_command_is_not_taken_for_the_full_stop_of_a_sentence() {
    // `git add .` asked as `git add?` is a command that is not the one that runs: its dot is part of it.
    for command in ["git add .", "ls ..", "echo hi:", "grep -rn what ?"] {
        assert_eq!(permission_question("execute", command, Some(command)), format!("Run `{command}`?"));
        assert_eq!(permission_question("execute", &format!("`{command}`"), Some(command)), format!("Run `{command}`?"));
    }
    assert!(permission_question("execute", "Run git add .", Some("git add .")).contains("git add ."), "an agent's words that end in the command have it whole");
    // What an agent says in a sentence still loses the full stop that ends the sentence.
    assert_eq!(permission_question("execute", "Run cargo test.", Some("cargo test")), "Run cargo test?");
    assert_eq!(permission_question("edit", "Edit src/main.rs.", None), "Edit src/main.rs?");
}

#[test]
fn what_a_refused_command_leaves_in_the_thread_is_the_command_whole() {
    let command = long_command();
    let ask = Ask {
        id: 4,
        what: AskKind::Permission,
        title: command.clone(),
        details: vec![Detail::Output(format!("$ {command}"))],
        offers: strings(&["Allow once", "Reject"]),
        shape: chat::Shape::default(),
        answer: None,
    };
    assert_eq!(skipped_permission_command(&ask), command);
    assert_eq!(skipped_permission_command(&Ask { details: Vec::new(), ..ask }), command, "and the same when it is only the title that says it");
}
