//! The card of a permission for a command says the command ONCE (`fix182`, t3, b718). Claude Code titles the call by the command in backticks,
//! and the block under the question has the command again (`$ ls -la ~`): the owner saw the one command twice, a line apart. The block is where
//! the command is read, with what the agent says it is for under it, so the question over it is short; and a command that the block cannot hold
//! whole (the engine keeps 160 letters of a line) is still asked whole, as `b223` has it.
//!
//! How each agent words the title of its ask, which is what the rule is made from: Claude Code `` `ls -la ~` `` (the command in backticks, with
//! a backslash before one that is in the command) and the agent's description of it as the content of the call; Codex the command itself;
//! OpenCode the name of its tool (`bash`) with the command in the call's input; the first notice of a call that has not been told what it runs
//! is `Run` or `Terminal`; omp asks no permission of this kind (its asks are questions, which are not touched here).

use super::*;
use crate::chat::{Ask, AskKind};

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The ask of a permission, as an agent that titled it `title` words it, with the block that the engine makes of `command` and of what the
/// agent says about the call (`acp::ask::Ask::of`: the command's lines, each under a `$` for the first, and then the content of the call).
fn asking(title: &str, command: &str, said: &[&str]) -> Ask {
    let mut details: Vec<Detail> =
        command.lines().enumerate().map(|(at, line)| Detail::Output(if at == 0 { format!("$ {line}") } else { line.to_string() })).collect();
    details.extend(said.iter().map(|line| Detail::Output(line.to_string())));
    Ask {
        id: 3,
        what: AskKind::Permission,
        title: title.to_string(),
        details,
        offers: strings(&["Allow once", "Reject"]),
        shape: chat::Shape::default(),
        answer: None,
    }
}

/// How many times the words are on the card: in its question, its notes and its block.
fn times_on_the_card(spec: &Spec, words: &str) -> usize {
    let mut texts = vec![spec.question.as_str()];
    texts.extend(spec.notes.iter().map(String::as_str));
    texts.extend(spec.code.iter().filter_map(|line| match line {
        Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => Some(text.as_str()),
        _ => None,
    }));
    texts.iter().map(|text| text.matches(words).count()).sum()
}

#[test]
fn a_command_that_the_block_has_is_not_said_again_by_the_question_whatever_the_agent_titled_the_call_with() {
    let command = "ls -la ~";
    let titles = [
        ("Claude Code, the command in backticks", "`ls -la ~`"),
        ("Codex, the command itself", "ls -la ~"),
        ("OpenCode, the name of its tool", "bash"),
        ("a call that has not been told what it runs", "Run"),
        ("a terminal", "Terminal"),
        ("a title of one more word", "Bash command"),
        ("Run and the command", "Run ls -la ~"),
        ("Run and the command in backticks", "Run `ls -la ~`"),
        ("a tool and a colon", "bash: ls -la ~"),
        ("no title", ""),
        ("a call with no name", "a tool call"),
    ];
    for (agent, title) in titles {
        let spec = spec_of(&asking(title, command, &[]), "execute", None, None);
        assert_eq!(spec.question, "Run this command?", "{agent}: {title:?}");
        assert_eq!(times_on_the_card(&spec, command), 1, "{agent}: the command is said once");
        assert_eq!(spec.code, vec![Detail::Output("$ ls -la ~".to_string())], "{agent}: and it is in the block");
    }
}

#[test]
fn the_description_that_an_agent_gives_is_under_the_command_in_the_block() {
    // Claude Code puts the description of a Bash call in the content of the call, and the command in its input.
    let spec = spec_of(&asking("`ls -la ~`", "ls -la ~", &["List the files in the home folder"]), "execute", None, None);
    assert_eq!(spec.question, "Run this command?");
    assert_eq!(
        spec.code,
        vec![Detail::Output("$ ls -la ~".to_string()), Detail::Output("List the files in the home folder".to_string())],
        "the command and then what it is for"
    );
    assert_eq!(times_on_the_card(&spec, "ls -la ~"), 1);
}

#[test]
fn a_command_with_a_backtick_in_it_is_the_same_command_in_the_title_that_wrote_it_with_a_backslash() {
    // Claude Code writes `echo `date`` as `echo \`date\``: the title says the command and nothing else.
    let spec = spec_of(&asking("`echo \\`date\\``", "echo `date`", &[]), "execute", None, None);
    assert_eq!(spec.question, "Run this command?");
}

#[test]
fn a_command_of_several_lines_is_in_the_block_and_the_question_is_short() {
    let spec = spec_of(&asking("`cd /work\ncargo test`", "cd /work\ncargo test", &[]), "execute", None, None);
    assert_eq!(spec.question, "Run this command?");
    assert_eq!(spec.code, vec![Detail::Output("$ cd /work".to_string()), Detail::Output("cargo test".to_string())]);
}

#[test]
fn words_of_the_agents_own_about_the_call_stay_the_question_and_the_command_is_in_the_block_under_them() {
    for (title, question) in [("Install the packages", "Install the packages?"), ("Run it", "Run it?"), ("Run the tests in the foreground.", "Run the tests in the foreground?")] {
        let spec = spec_of(&asking(title, "npm install", &[]), "execute", None, None);
        assert_eq!(spec.question, question, "{title:?}");
        assert_eq!(times_on_the_card(&spec, "npm install"), 1, "{title:?}: the command is in the block and not in the question");
    }
}

#[test]
fn a_command_that_the_block_cannot_hold_whole_is_asked_whole_in_the_question_as_it_was() {
    // The head of a permission is `PERMISSION_HEAD` letters: a command that long is whole in the block, and one letter more is cut there (the
    // engine keeps 160 letters of a line), so the question says it whole and the block's copy is no more than the look at it.
    let fits = format!("echo {}", "x".repeat(PERMISSION_HEAD - 5));
    assert_eq!(fits.chars().count(), PERMISSION_HEAD);
    assert_eq!(spec_of(&asking(&format!("`{fits}`"), &fits, &[]), "execute", None, None).question, "Run this command?");
    let long = format!("echo {}", "x".repeat(PERMISSION_HEAD - 4));
    assert_eq!(long.chars().count(), PERMISSION_HEAD + 1);
    for title in [format!("`{long}`"), long.clone(), "bash".to_string(), String::new()] {
        assert_eq!(spec_of(&asking(&title, &long, &[]), "execute", None, None).question, format!("Run `{long}`?"), "{title:?}");
    }
}

#[test]
fn what_is_no_command_is_asked_as_it_was() {
    // A call on a file is asked by its name, a call with no `$` line in its block is asked by its title, and the list of offers that no button
    // tells is a card with the same short question where its block has the command.
    let edit = Ask { details: vec![Detail::File("src/main.rs".into()), Detail::Added("x".into())], ..asking("Edit src/main.rs", "", &[]) };
    assert_eq!(spec_of(&edit, "edit", None, None).question, "Edit src/main.rs?");
    assert_eq!(spec_of(&asking("cargo test", "", &[]), "execute", None, None).question, "cargo test?", "no `$` line: the title is all there is of it");
    let strays = Ask { offers: strings(&["Allow once", "Allow for a day", "Reject"]), ..asking("`ls`", "ls", &[]) };
    let spec = spec_of(&strays, "execute", None, None);
    assert!(spec.permission_list, "an offer that is no button makes the card a list");
    assert_eq!(spec.question, "Run this command?");
    // Another kind of call that has a command in its block is not one that runs it: its question is its title.
    assert_eq!(spec_of(&asking("`ls`", "ls", &[]), "read", None, None).question, "ls?");
}

#[test]
fn the_line_that_is_left_after_the_answer_still_says_the_command_for_it_has_no_block() {
    let ask = asking("`ls -la ~`", "ls -la ~", &["List the files in the home folder"]);
    assert_eq!(line_question(&ask, "execute"), "Run `ls -la ~`?");
    assert_eq!(skipped_permission_command(&ask), "ls -la ~");
}

#[test]
fn a_command_with_a_character_that_turns_a_line_round_is_said_once_and_without_it() {
    // The title and the block both carry the override of the right-to-left text: they are the same words once it is taken off, and the card
    // shows the command as it is read from the left, in the block (`bidi_doors_tests`).
    let command = "echo ok\u{202e} && rm -rf ~";
    let spec = spec_of(&asking(&format!("`{command}`"), command, &[]), "execute", None, None);
    assert_eq!(spec.question, "Run this command?");
    assert_eq!(spec.code, vec![Detail::Output("$ echo ok && rm -rf ~".to_string())]);
}

#[test]
fn every_agent_card_has_the_rule_for_the_name_of_its_tool_in_one_place() {
    // The names that count as no more than the command are the ones in `TOOL_NAMES`: a word that is not one of them is the agent's own.
    for name in TOOL_NAMES {
        let spec = spec_of(&asking(&name.to_uppercase(), "ls", &[]), "execute", None, None);
        assert_eq!(spec.question, "Run this command?", "{name}");
    }
    assert_eq!(spec_of(&asking("deploy", "ls", &[]), "execute", None, None).question, "deploy?");
}
