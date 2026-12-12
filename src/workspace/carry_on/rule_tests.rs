//! What a restart brings back of the line that an agent was started with, under the rule that the person chose for the agent (`vendors::restart_words::Rule`): a word that widens the agent
//! stays out of the line unless the rule says to keep it, the line that was saved is never touched, and the flags that were left out are named for the pane to say.

use super::*;
use crate::config::Config;
use crate::config_edit::{Pick, apply};
use crate::vendors::restart_words::{Class, Rule, Takes, Word};

fn words(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| part.to_string()).collect()
}

/// The record of an agent on its own screen, started with `command`, in a session it reported.
fn screen(product: Product, command: &str) -> SavedAgent {
    SavedAgent { product: Some(product), agent: product.name().to_string(), command: Some(command.to_string()), session: Some("sess-1".to_string()), chat: false, ..SavedAgent::default() }
}

/// The record of a Thread that was spoken in, started with `command`.
fn thread(product: Product, command: &str) -> SavedAgent {
    SavedAgent { chat: true, spoken: true, ..screen(product, command) }
}

/// What a restart types for `saved` under `rule`, judged as if the program and the session were there.
fn line_under(saved: &SavedAgent, rule: Rule) -> String {
    match decide_under(saved, rule, |_| true, |_, _| true) {
        WhatToDo::Screen { command, .. } | WhatToDo::Chat { command, .. } => command,
        other => panic!("an agent with a session goes back to it: {other:?}"),
    }
}

/// The words that a person types for a row of a card: the flag, and for a flag with a value one that the row names or any word.
fn typed(row: &Word) -> Vec<String> {
    let value = match row.value {
        Some(wanted) => wanted.strip_suffix('*').map_or_else(|| wanted.to_string(), |key| format!("{key}x")),
        None => "x".to_string(),
    };
    match row.takes {
        Takes::Nothing => vec![row.flag.to_string()],
        Takes::One | Takes::Optional | Takes::Many => vec![row.flag.to_string(), value],
    }
}

/// A line of this agent's own flags that widens it and one that does not, as its card names them: the words of the first row of each class that has no quote or space in it, which the
/// agent's line keeps whole (`preserve_native_args`).
fn samples(product: Product) -> Option<(Vec<String>, Vec<String>)> {
    let pick = |class: Class| {
        product
            .spec()
            .restart_words
            .iter()
            .filter(|row| row.class == class && matches!(row.takes, Takes::Nothing | Takes::One))
            .map(typed)
            .find(|words| words.iter().all(|word| !word.contains(char::is_whitespace) && !word.contains(['\'', '"'])) && product.preserve_native_args(words) == *words)
    };
    Some((pick(Class::Power)?, pick(Class::Neutral)?))
}

#[test]
fn a_screen_agent_goes_back_to_its_session_with_what_its_rule_keeps_of_the_line() {
    let line = "claude --dangerously-skip-permissions --model opus --permission-mode plan";
    let saved = screen(Product::Claude, line);
    let back = |kept: &[&str]| Product::Claude.resume_with_args("sess-1", kept).expect("claude goes back to a session");
    assert_eq!(line_under(&saved, Rule::Same), back(&["--dangerously-skip-permissions", "--model", "opus", "--permission-mode", "plan"]), "every word, as it was");
    assert_eq!(line_under(&saved, Rule::Safe), back(&["--model", "opus", "--permission-mode", "plan"]), "what does not widen the agent");
    assert_eq!(line_under(&saved, Rule::Plain), back(&["--permission-mode", "plan"]), "the session, and what only holds the agent back");
}

#[test]
fn a_thread_goes_back_by_the_same_rules() {
    let began = Product::Claude.chat_with_args::<&str>(None, &["--dangerously-skip-permissions", "--model", "opus"]).expect("claude has a Thread");
    let saved = thread(Product::Claude, &began);
    let back = |kept: &[&str]| Product::Claude.chat_with_args(Some("sess-1"), kept).expect("a Thread goes back to its session");
    assert_eq!(line_under(&saved, Rule::Same), back(&["--dangerously-skip-permissions", "--model", "opus"]));
    assert_eq!(line_under(&saved, Rule::Safe), back(&["--model", "opus"]));
    assert_eq!(line_under(&saved, Rule::Plain), back(&[]));
}

#[test]
fn every_agent_that_goes_back_to_a_session_goes_back_by_the_old_line_under_same_and_without_its_power_word_under_safe() {
    let mut tried = 0;
    for product in Product::all() {
        let Some((power, neutral)) = samples(*product) else { continue };
        let Some(base) = product.resume_with_args::<&str>("sess-1", &[]) else { continue };
        let old = |kept: &[&Vec<String>]| -> String {
            let flat: Vec<&str> = kept.iter().flat_map(|part| part.iter().map(String::as_str)).collect();
            product.resume_with_args("sess-1", &flat).expect("the card has a line that goes back")
        };
        let began: Vec<String> = std::iter::once(product.binary().to_string()).chain(power.iter().cloned()).chain(neutral.iter().cloned()).collect();
        let saved = screen(*product, &began.join(" "));
        assert_eq!(line_under(&saved, Rule::Same), old(&[&power, &neutral]), "{product:?}: `same` is the line as it always was");
        assert_eq!(line_under(&saved, Rule::Safe), old(&[&neutral]), "{product:?}: `safe` leaves out {power:?}");
        assert_eq!(line_under(&saved, Rule::Plain), base, "{product:?}: `plain` is the session alone");
        tried += 1;
    }
    assert!(tried >= 8, "the table was walked for {tried} agents only");
}

#[test]
fn the_line_that_was_saved_is_read_and_never_rewritten() {
    let saved = screen(Product::Claude, "claude --dangerously-skip-permissions --model opus");
    let before = saved.clone();
    for rule in Rule::ALL {
        let _ = decide_under(&saved, rule, |_| true, |_, _| true);
        let _ = decide_with_rows_under(&saved, rule, |_| true, |_, _| true, |_| false);
        let _ = left_out_of(&saved, rule);
    }
    assert_eq!(saved, before, "the record keeps the line whole, so that a later restart under another rule brings the word back");
    assert_eq!(left_out_of(&saved, Rule::Same), Vec::<String>::new());
    assert_eq!(left_out_of(&saved, Rule::Safe), words(&["--dangerously-skip-permissions"]));
    assert_eq!(left_out_of(&saved, Rule::Plain), words(&["--dangerously-skip-permissions"]));
}

#[test]
fn a_value_with_spaces_goes_back_as_one_quoted_word_under_every_rule_that_keeps_it() {
    let saved = screen(Product::Claude, "claude --append-system-prompt 'be brief' --model opus");
    let same = line_under(&saved, Rule::Same);
    assert!(same.ends_with(" --append-system-prompt 'be brief' --model opus"), "{same}");
    assert!(!same.contains("\"be") && !same.contains("'\"") && !same.contains("\\'"), "the quotes of the saved line are not typed again as part of the value: {same}");
}

#[test]
fn a_line_with_a_quote_that_is_not_closed_is_cut_at_its_spaces_as_it_always_was() {
    let line = "claude --model 'opus --effort high";
    let saved = screen(Product::Claude, line);
    let old: Vec<&str> = split_command_words(line);
    assert_eq!(line_under(&saved, Rule::Same), Product::Claude.resume_with_args("sess-1", &old).expect("a line"));
}

#[test]
fn a_custom_agents_own_line_is_typed_as_the_person_wrote_it_whatever_the_rule() {
    let own = "\"$CURSIO_BIN\" acp --name \"mine\" -- /opt/bin/my-agent --yolo --model x";
    let saved = SavedAgent { product: None, agent: "mine".to_string(), command: Some(own.to_string()), session: Some("sess-9".to_string()), chat: true, spoken: true, ..SavedAgent::default() };
    let expected = "\"$CURSIO_BIN\" acp --name \"mine\" --resume sess-9 -- /opt/bin/my-agent --yolo --model x";
    for rule in Rule::ALL {
        assert_eq!(line_under(&saved, rule), expected, "{rule:?}");
        assert!(left_out_of(&saved, rule).is_empty(), "{rule:?}: no card says what its flags mean");
    }
}

#[test]
fn a_thread_that_begins_anew_carries_the_same_words_as_one_that_goes_back() {
    let began = Product::Claude.chat_with_args::<&str>(None, &["--dangerously-skip-permissions", "--model", "opus"]).expect("claude has a Thread");
    let saved = SavedAgent { spoken: false, session: Some("gone-1".to_string()), ..thread(Product::Claude, &began) };
    for rule in Rule::ALL {
        let kept: Vec<&str> = match rule {
            Rule::Same => vec!["--dangerously-skip-permissions", "--model", "opus"],
            Rule::Safe => vec!["--model", "opus"],
            Rule::Plain => vec![],
        };
        let expected = Product::Claude.chat_with_args(None, &kept).expect("a Thread");
        match decide_with_rows_under(&saved, rule, |_| true, |_, _| false, |_| false) {
            WhatToDo::Blank { command, .. } => assert_eq!(command, expected, "{rule:?}"),
            other => panic!("a Thread nobody spoke in begins anew: {other:?}"),
        }
    }
}

#[test]
fn the_flags_that_were_left_out_are_named_by_the_note_up_to_three() {
    let flags = |names: &[&str]| words(names);
    assert_eq!(left_out_note(&flags(&[])), None, "nothing left out, nothing said");
    let one = left_out_note(&flags(&["--dangerously-skip-permissions"])).expect("one flag");
    assert!(one.contains("--dangerously-skip-permissions"), "{one}");
    let three = left_out_note(&flags(&["--a-flag", "--b-flag", "--c-flag"])).expect("three flags");
    assert!(three.contains("--a-flag") && three.contains("--b-flag") && three.contains("--c-flag"), "{three}");
    let many = left_out_note(&flags(&["--a-flag", "--b-flag", "--c-flag", "--d-flag", "--e-flag"])).expect("five flags");
    assert!(many.contains("--a-flag") && many.contains("--c-flag"), "{many}");
    assert!(!many.contains("--d-flag") && !many.contains("--e-flag"), "a long list is not said whole: {many}");
}

#[test]
fn the_rule_of_an_agent_is_what_its_table_says_and_safe_where_it_says_nothing() {
    let none = Config::parse("").unwrap();
    for card in crate::testkit::vendors::all() {
        assert_eq!(none.resume_rule_of(*card), Rule::Safe, "{card:?}");
    }
    let said = Config::parse("[agent_start.claude]\nresume = \"same\"\n\n[agent_start.codex]\nresume = \"PLAIN\"\n\n[agent_start.omp]\nresume = \"always\"\nmodel = \"x\"\n").unwrap();
    assert_eq!(said.resume_rule_of(crate::vendors::VendorId::Claude), Rule::Same);
    assert_eq!(said.resume_rule_of(crate::vendors::VendorId::Codex), Rule::Plain, "a word is read in any case");
    assert_eq!(said.resume_rule_of(crate::vendors::VendorId::Omp), Rule::Safe, "a word that is none of the three is not heard");
    assert_eq!(said.resume_rule_of(crate::vendors::VendorId::Pi), Rule::Safe);
    assert_eq!(said.agent_start_of(crate::vendors::VendorId::Omp).and_then(|start| start.model.as_deref()), Some("x"), "and the rest of its table is kept");
    assert!(Config::parse("[agent_start.claude]\nresume = \"always\"\n").unwrap().agent_start.is_empty(), "a table with nothing but a word that is not heard is dropped");
}

#[test]
fn the_rule_is_written_in_the_agents_table_and_the_usual_one_takes_it_out_again() {
    let start = "theme = \"dark\"\n";
    let plain = apply(start, &Pick::AgentResume("claude", Rule::Plain).changes()).unwrap();
    assert_eq!(Config::parse(&plain).unwrap().resume_rule_of(crate::vendors::VendorId::Claude), Rule::Plain, "{plain}");
    assert!(plain.contains("[agent_start.claude]"), "{plain}");
    let same = apply(&plain, &Pick::AgentResume("claude", Rule::Same).changes()).unwrap();
    assert_eq!(Config::parse(&same).unwrap().resume_rule_of(crate::vendors::VendorId::Claude), Rule::Same, "{same}");
    assert_eq!(same.matches("resume").count(), 1, "the key is changed in place:\n{same}");
    let usual = apply(&same, &Pick::AgentResume("claude", Rule::Safe).changes()).unwrap();
    assert!(!usual.contains("resume") && !usual.contains("agent_start"), "`safe` is what a file that says nothing has, and leaves no line of its own:\n{usual}");
    let kept = apply("[agent_start.claude]\nmodel = \"opus\"\nresume = \"same\"\n", &Pick::AgentResume("claude", Rule::Safe).changes()).unwrap();
    assert!(kept.contains("model") && !kept.contains("resume"), "the other words of the table stay:\n{kept}");
}
