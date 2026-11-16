//! A command that a person is asked to allow is shown whole (`b223`): the question of the card says all of it however the agent titled the
//! call, and nothing of it is cut at a number of letters of the card's own or put in other words. What the card draws of a question that is
//! longer than `PERMISSION_HEAD` letters is its head, with the ellipsis, and the card's `more` has the rest one press away at any width of the
//! card (`question_shown`; `the_question_of_a_long_command_has_the_rest_of_it_one_press_away` in `window_tests/ask_command_whole.rs`).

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

/// The card of a permission for `command`, as `spec_of` makes it.
fn spec_for(command: &str) -> Spec {
    let ask = Ask {
        id: 9,
        what: AskKind::Permission,
        title: command.to_string(),
        details: vec![Detail::Output(format!("$ {command}"))],
        offers: strings(&["Allow once", "Reject"]),
        shape: chat::Shape::default(),
        answer: None,
    };
    spec_of(&ask, "execute", None, None)
}

#[test]
fn a_permission_is_cut_by_its_letters_with_a_press_for_the_rest_and_never_by_the_width_of_the_card() {
    let spec = spec_for(&long_command());
    assert!(spec.permits());
    let (head, press, clamped) = question_shown(&spec, false);
    // The head is the first of the question to the letter, with the ellipsis in the last place of the count: the same in a card of any width.
    assert_eq!(head.chars().count(), PERMISSION_HEAD, "{head:?}");
    let kept = head.trim_end_matches('\u{2026}');
    assert!(head.ends_with('\u{2026}') && spec.question.starts_with(kept), "{head:?}");
    assert!(press && !clamped, "a press for the rest, and no clamp of lines that would cut it again");
    // After the press all of it, to the byte; the press stays, to say `less`.
    assert_eq!(question_shown(&spec, true), (spec.question.clone(), true, false));
}

#[test]
fn a_permission_that_is_all_in_the_head_has_no_press_that_gives_nothing() {
    for letters in [0usize, 1, 40, PERMISSION_HEAD - 1, PERMISSION_HEAD] {
        let mut spec = spec_for("ls");
        spec.question = "x".repeat(letters);
        assert_eq!(question_shown(&spec, false), (spec.question.clone(), false, false), "{letters} letters");
    }
    let mut spec = spec_for("ls");
    spec.question = "x".repeat(PERMISSION_HEAD + 1);
    let (head, press, _) = question_shown(&spec, false);
    assert!(press && head.chars().count() == PERMISSION_HEAD && head.ends_with('\u{2026}'), "one letter more than the head has the press");
}

#[test]
fn the_head_of_a_permission_is_cut_between_whole_letters_and_never_in_the_middle_of_one() {
    // A family of emoji is seven `char`s that are one letter to the eye; a cut inside it would draw a different picture.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    assert_eq!(family.chars().count(), 7);
    let mut spec = spec_for("ls");
    spec.question = family.repeat(40);
    let (head, press, _) = question_shown(&spec, false);
    let kept = head.trim_end_matches('\u{2026}');
    assert!(press && !kept.is_empty() && kept.chars().count() % 7 == 0 && kept.chars().count() < PERMISSION_HEAD, "{:?}", kept.chars().count());
    assert!(kept.chars().count() >= PERMISSION_HEAD - 7, "the head is not cut shorter than the count needs: {}", kept.chars().count());
}

#[test]
fn a_question_of_the_agent_is_clamped_by_lines_as_it_was() {
    let mut spec = spec_for("ls");
    spec.foot = Foot::Pick;
    spec.question = "word ".repeat(60);
    // 300 letters: three lines of 80 are 240, so it has the press and the clamp, and the whole text under them.
    assert_eq!(question_shown(&spec, false), (spec.question.clone(), true, true));
    assert_eq!(question_shown(&spec, true), (spec.question.clone(), true, false));
    spec.question = "short\nlines\nthat\nare\nfour".to_string();
    assert_eq!(question_shown(&spec, false), (spec.question.clone(), true, true), "four lines are more than three");
    spec.question = "one short line".to_string();
    assert_eq!(question_shown(&spec, false), (spec.question.clone(), false, false));
}

/// A line of the block is drawn whole up to `MOST_BLOCK_LINE` chars and to that many and an ellipsis beyond it, on a whole letter, and what a block is given to lay
/// out is counted in bytes (`block_text_laid_out`), which a text of megabytes does not add to: the engine's own cut is at 160 letters, and this one is for a line that
/// comes by another way.
#[test]
fn a_line_of_the_block_is_drawn_whole_up_to_the_most_and_cut_with_an_ellipsis_beyond_it() {
    let at_the_most = "a".repeat(MOST_BLOCK_LINE);
    assert_eq!(drawn_line(&at_the_most), at_the_most);
    assert_eq!(drawn_line(&"a".repeat(MOST_BLOCK_LINE + 1)), format!("{}\u{2026}", "a".repeat(MOST_BLOCK_LINE)));
    // Letters of two bytes are counted as letters: the most of them, and the ellipsis.
    let drawn = drawn_line(&"\u{e9}".repeat(MOST_BLOCK_LINE + 5));
    assert_eq!(drawn.chars().count(), MOST_BLOCK_LINE + 1);
    assert!(drawn.ends_with('\u{2026}'));
    // A text of five megabytes is given to the block as its first 20,000 letters, and that is what is counted.
    let before = block_text_laid_out();
    let drawn = drawn_line(&"word ".repeat(1 << 20));
    let after = block_text_laid_out();
    assert_eq!((after.0 - before.0, after.1 - before.1), (1, drawn.len()), "one line, and its bytes");
    assert_eq!(drawn.len(), MOST_BLOCK_LINE + "\u{2026}".len());
    assert!(drawn.starts_with("word word "));
}

/// The card is made from the details of an ask with each text cut to the most of a line (`shown_details`): the question that is said of a command, the block and the clean-up
/// of every text are made of that, and the lines that are not text, the texts that are short and the number of lines are as they were.
#[test]
fn the_card_of_an_ask_is_made_of_details_that_are_cut_to_the_most_of_a_line() {
    let huge = "word ".repeat(1 << 20);
    let ask = Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Run it?".into(),
        details: vec![Detail::Output(format!("$ {huge}")), Detail::Exit(1), Detail::Same("short".into()), Detail::File("src/a.rs".into())],
        offers: vec!["Allow".into(), "Reject".into()],
        shape: crate::chat::Shape::default(),
        answer: None,
    };
    let spec = spec_of(&ask, "execute", None, None);
    assert_eq!(spec.code.len(), 4, "no line is dropped");
    let Detail::Output(first) = &spec.code[0] else { panic!("the first line is the command") };
    assert_eq!(first.chars().count(), MOST_BLOCK_LINE + 1, "the most of a line, and the ellipsis");
    assert!(first.starts_with("$ word word ") && first.ends_with('\u{2026}'));
    assert_eq!(spec.code[1..], [Detail::Exit(1), Detail::Same("short".into()), Detail::File("src/a.rs".into())], "the others are as they were");
    assert_eq!(ask.details[0], Detail::Output(format!("$ {huge}")), "the ask itself is not changed: a rule that answers for the person reads it as it is");
}
