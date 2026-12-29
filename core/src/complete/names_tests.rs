//! The names that Tab offers.
//!
//! A name is offered as it is read, from the left: the nine characters that set a stretch of text to run the other way round (`wire::is_turning`, CVE-2021-42574) are not in it, as they are not in the text of a
//! page, so a name does not read one way and mean another (b3123).

use super::*;
use crate::testkit::scratch::Scratch;

/// A name that is drawn as `photoexe.jpg` and is a program (`photo`, an override, `gpj.exe`): the override sets what comes after it to run the other way round.
const TROJAN: &str = "photo\u{202e}gpj.exe";

fn words_of(list: &[Candidate]) -> Vec<&str> {
    list.iter().map(|candidate| candidate.word.as_str()).collect()
}

fn turning_in(list: &[Candidate]) -> Vec<String> {
    list.iter()
        .flat_map(|candidate| [&candidate.word, &candidate.note, &candidate.group])
        .filter(|text| text.chars().any(crate::wire::is_turning))
        .map(|text| format!("{text:?}"))
        .collect()
}

#[test]
fn a_file_name_with_a_character_that_turns_the_text_round_is_offered_without_it() {
    let folder = Scratch::new("names-turning");
    let dir = folder.create();
    std::fs::write(dir.join(TROJAN), "").unwrap();
    std::fs::write(dir.join("photo\u{2066}\u{2069}.txt"), "").unwrap();
    std::fs::write(dir.join("photo-plain.txt"), "").unwrap();
    let found = complete_paths(dir, dir, "pho", false);
    assert_eq!(words_of(&found), ["photo-plain.txt", "photo.txt", "photogpj.exe"], "the three files, each as it reads from the left");
    assert!(turning_in(&found).is_empty(), "{:?}", turning_in(&found));
}

#[test]
fn what_zsh_and_the_shell_integration_offer_is_read_from_the_left_too() {
    let said = format!("{TROJAN}\tto run \u{202e}it\t\t-default-\t\n");
    let found = arrange(parse(&said));
    assert_eq!(words_of(&found), ["photogpj.exe"]);
    assert_eq!(found[0].note, "to run it", "the words that say what a name is for are read from the left as well");
    let (_, in_band) = parse_apc_completion(&format!("cursio;complete;line=pho\n{TROJAN}\t\t\t-default-\t\n")).expect("a payload with a name in it");
    assert_eq!(words_of(&in_band), ["photogpj.exe"]);
    let (_, in_json) = parse_apc_completion(&format!("cursio;complete;{{\"line\":\"pho\",\"candidates\":[\"{TROJAN}\"]}}")).expect("a payload with a name in it");
    assert_eq!(words_of(&in_json), ["photogpj.exe"]);
}

#[test]
fn two_names_that_differ_only_by_such_a_character_are_one_row() {
    let found = arrange(vec![Candidate::new("photo\u{2067}.txt", ""), Candidate::new("photo.txt", "a photo"), Candidate::new("\u{202a}photo.txt\u{202c}", "")]);
    assert_eq!(words_of(&found), ["photo.txt"]);
    assert_eq!(found[0].note, "a photo", "the one that says more is kept");
}

#[test]
fn a_name_of_nothing_but_such_characters_is_no_name() {
    let found = arrange(vec![Candidate::new("\u{202e}\u{2069}", "a name that shows nothing"), Candidate::new("kept", "")]);
    assert_eq!(words_of(&found), ["kept"], "a word that is empty is not offered, as it was not when it came with none of them");
}
