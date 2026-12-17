//! What a plugin is given when a person picks one of its lines: the chosen words, cut where they are long, and nothing of the Thread around them.

use super::anchors::mask;
use super::material::{API, Given, MAX_TEXT, Material, Unfit};
use crate::plugin_message::Role;
use crate::scrollsave::SavedChip;

#[test]
fn an_excerpt_and_a_message_are_given_as_their_words_with_whose_they_are_and_no_more() {
    let excerpt = Material::excerpt(Role::Agent, "Plan:\n1. read the log\n2. fix it").expect("words");
    let said = excerpt.argument("task");
    assert_eq!(said["api"], API);
    assert_eq!(said["action"], "task");
    assert_eq!(said["on"], "selection");
    assert_eq!(said["role"], "agent");
    assert_eq!(said["text"], "Plan:\n1. read the log\n2. fix it");
    assert_eq!(said["cut"], false);
    let mut keys: Vec<&str> = said.as_object().expect("a table").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["action", "api", "cut", "on", "role", "text"], "nothing of the Thread is in what a plugin is given: no id, no number, no path, no neighbour");

    let message = Material::message(Role::User, "fix the build").expect("words");
    assert_eq!((message.argument("note")["on"].as_str(), message.argument("note")["role"].as_str()), (Some("message"), Some("user")));
    assert_eq!(message.given(), Given::Message(Role::User));
}

#[test]
fn blank_words_are_never_given() {
    assert_eq!(Material::excerpt(Role::Agent, ""), Err(Unfit::Blank));
    assert_eq!(Material::message(Role::Agent, " \n\t "), Err(Unfit::Blank));
    let masked = mask("   ", 0..3, &[]).expect("masked");
    assert_eq!(Material::draft(masked, true), Err(Unfit::Blank));
}

#[test]
fn a_long_message_is_cut_at_a_character_and_the_plugin_is_told_that_it_was() {
    let long = "Я".repeat(MAX_TEXT);
    let material = Material::message(Role::Agent, &long).expect("words");
    assert!(material.cut());
    assert!(material.text().len() <= MAX_TEXT && material.text().len() > MAX_TEXT - 4, "{}", material.text().len());
    assert!(material.text().chars().all(|letter| letter == 'Я'), "cut on a letter, never in the middle of one");
    assert_eq!(material.argument("x")["cut"], true);
    let whole = Material::message(Role::Agent, "short").expect("words");
    assert!(!whole.cut());
}

#[test]
fn a_draft_is_given_with_a_mark_for_each_chip_and_never_cut_and_one_that_is_too_long_is_not_given() {
    let text = "see @src/main.rs now";
    let at = text.find('@').expect("a mention");
    let chips = vec![SavedChip { start: at, end: at + "@src/main.rs ".len(), id: "file:src/main.rs".into(), label: "main.rs".into() }];
    let masked = mask(text, 0..text.len(), &chips).expect("masked");
    let material = Material::draft(masked, true).expect("a draft");
    let said = material.argument("bug");
    assert_eq!((said["transform"].as_str(), said["on"].as_str()), (Some("bug"), Some("draft")));
    assert_eq!(said["text"], "see \u{e000}now");
    assert_eq!(said["cut"], false);
    let anchors = said["anchors"].as_array().expect("a list");
    assert_eq!(anchors.len(), 1);
    assert_eq!((anchors[0]["mark"].as_str(), anchors[0]["kind"].as_str(), anchors[0]["label"].as_str()), (Some("\u{e000}"), Some("file"), Some("main.rs")));
    assert!(!said.to_string().contains("src/main.rs"), "the path of a chip is not told: {said}");
    assert_eq!(material.size_words(), "8 characters");

    let selection = Material::draft(mask("one two", 4..7, &[]).expect("masked"), false).expect("a selection");
    assert_eq!(selection.argument("bug")["on"], "selection");
    assert_eq!(selection.text(), "two");

    let long = "x".repeat(MAX_TEXT + 1);
    let too_long = mask(&long, 0..long.len(), &[]).expect("masked");
    assert_eq!(Material::draft(too_long, true), Err(Unfit::TooLong), "the answer would replace the draft, so a draft that was cut would lose what was left out");
}
