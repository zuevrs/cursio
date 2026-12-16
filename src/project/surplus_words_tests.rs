//! A word that a verb of `cursio project` does not take is refused. It was dropped: `services api` listed every service, and `files --find x src` searched the whole project
//! and said nothing of `src`, which the tool of the same name (`project_files`) refuses.

use super::*;

fn said(words: &[&str]) -> String {
    run(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>()).err().unwrap_or_default()
}

#[test]
fn a_word_after_a_verb_that_takes_none_is_refused() {
    for verb in ["root", "services", "procs"] {
        let said = said(&[verb, "extra"]);
        assert!(said.starts_with(&format!("cursio project {verb} takes no word")) && said.contains("extra"), "{verb}: {said}");
    }
}

#[test]
fn a_folder_with_find_is_refused_for_find_looks_in_the_whole_project() {
    for verb in ["files", "ls"] {
        let said = said(&[verb, "--find", "main", "src"]);
        assert!(said.starts_with("--find looks in the whole project") && said.contains("src"), "{verb}: {said}");
    }
}
