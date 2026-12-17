//! What a search of the list of corrected words finds (`terms::book`): words, in any case, anywhere in a word, among the words heard, the words typed and the name of the
//! project. Logic only: no look and no window.

use super::book::find;
use super::*;

fn term(heard: &str, text: &str, project: Option<&str>) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: project.map(str::to_string), machine: None }
}

fn list() -> Vec<VoiceTerm> {
    vec![
        term("курсио", "Cursio", None),
        term("курсио код", "Cursio Code", Some("/work/app")),
        term("check in", "check-in", Some("/work/other")),
        term("gpt five", "GPT-5", None),
    ]
}

/// The name that Settings gives a project: the last name of its folder.
fn named(term: &VoiceTerm) -> String {
    term.project.as_deref().and_then(|folder| folder.rsplit('/').next()).unwrap_or("").to_string()
}

#[test]
fn a_search_finds_words_in_the_words_heard_the_words_typed_and_the_name_of_the_project() {
    let terms = list();
    assert_eq!(find(&terms, "курсио", named), [0, 1], "heard");
    assert_eq!(find(&terms, "Cursio", named), [0, 1], "typed");
    assert_eq!(find(&terms, "other", named), [2], "the name of the project");
    assert_eq!(find(&terms, "gpt-5", named), [3], "the marks between the words are no part of them");
    assert_eq!(find(&terms, "КУРСИО", named), [0, 1], "in any case");
}

#[test]
fn every_word_of_a_search_must_be_found_and_a_part_of_a_word_is_enough() {
    let terms = list();
    assert_eq!(find(&terms, "курс код", named), [1]);
    assert_eq!(find(&terms, "кур app", named), [1], "a word of the project and a part of a word heard");
    assert_eq!(find(&terms, "курсио gpt", named), Vec::<usize>::new());
    assert_eq!(find(&terms, "ур", named), [0, 1], "the middle of a word");
}

#[test]
fn a_search_with_no_words_finds_all_and_one_that_is_nowhere_finds_none() {
    let terms = list();
    assert_eq!(find(&terms, "", named), [0, 1, 2, 3]);
    assert_eq!(find(&terms, "  ...  ", named), [0, 1, 2, 3], "marks are no words");
    assert_eq!(find(&terms, "zzz", named), Vec::<usize>::new());
    assert_eq!(find(&[], "курсио", named), Vec::<usize>::new());
}
