//! A verb of `cursio git` that takes no word did not say so for a word that was typed: `push origin main` pushed the branch that the folder is on and not main, `undo-commit HEAD~3`
//! took off the last commit alone and `pr create "Fix it"` asked for a pull request with no title. The word is refused, with a two, before anything is asked of git.

use super::*;

fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    cli::answer(&all)
}

fn folder(name: &str) -> std::path::PathBuf {
    let root = crate::testkit::scratch::fresh(&format!("git-extra-word-{name}"));
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn a_word_after_a_verb_that_takes_none_is_refused_before_anything_is_done() {
    // The folder is no repository: a line that is understood would end with a one, and the two is what the line itself earns.
    let root = folder("refused");
    for (words, verb, extra) in [
        (&["status", "extra"][..], "status", "extra"),
        (&["branch-status", "extra"], "branch-status", "extra"),
        (&["push", "origin", "main"], "push", "origin"),
        (&["pull", "origin"], "pull", "origin"),
        (&["branches", "main"], "branches", "main"),
        (&["halfway", "--old", "a", "--new", "b", "extra"], "halfway", "extra"),
        (&["undo-commit", "HEAD~3"], "undo-commit", "HEAD~3"),
        (&["check-log", "--name", "x", "extra"], "check-log", "extra"),
        (&["ci-report", "extra"], "ci-report", "extra"),
        (&["pr-comments", "extra"], "pr-comments", "extra"),
        (&["pr", "create", "Fix it"], "pr create", "Fix it"),
        (&["base", "extra"], "base", "extra"),
        (&["checks", "extra"], "checks", "extra"),
        (&["author", "extra"], "author", "extra"),
        (&["message", "extra"], "message", "extra"),
    ] {
        let (code, out, err) = git_in(&root, words);
        assert_eq!((code, out.as_str()), (2, ""), "{words:?}: {err}");
        let first = format!("cursio git: {verb}: takes no words, and {extra} is not wanted");
        assert_eq!(err.lines().next(), Some(first.as_str()), "{words:?}");
    }
}

#[test]
fn the_options_of_those_verbs_are_still_taken() {
    let root = folder("taken");
    for words in [&["status"][..], &["branch-status", "--against", "develop"], &["message"]] {
        let (code, _, err) = git_in(&root, words);
        assert_ne!(code, 2, "{words:?}: {err}");
    }
}
