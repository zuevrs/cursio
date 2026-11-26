//! `cursio plugin new` with a language: the flags that name one, what it says when two are named or when the one that is asked for has no template, and that it says so before anything is
//! written. What a template writes is `plugin_scaffold_languages_tests.rs`'s.

use super::*;

fn new_with(words: &[&str]) -> Result<i32, String> {
    new_plugin(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[test]
fn a_plugin_is_in_one_language_and_naming_two_is_refused_before_anything_is_written() {
    for (first, second) in [("--rust", "--python"), ("--python", "--node"), ("--node", "--rust")] {
        let said = new_with(&["demo", first, second]).expect_err("two languages are no template");
        assert!(said.contains("one language") && said.contains("--rust") && said.contains("--python") && said.contains("--node"), "{said}");
    }
}

#[test]
fn a_language_that_has_no_template_is_answered_with_the_three_that_have() {
    for flag in ["--ts", "--js", "--wasm"] {
        let said = new_with(&["demo", flag]).expect_err("there is no template of it");
        assert!(said.contains("--rust") && said.contains("--python") && said.contains("--node"), "{flag}: {said}");
    }
}

#[test]
fn a_plugin_new_with_no_id_says_which_plugin_and_names_the_flags_of_the_languages() {
    let said = new_with(&["--python"]).expect_err("which plugin?");
    assert!(said.starts_with("which plugin?") && said.contains("--python") && said.contains("--node"), "{said}");
}
