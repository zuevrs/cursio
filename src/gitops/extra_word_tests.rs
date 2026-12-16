//! A verb of `cursio git` that takes no word did not say so for a word that was typed: `push origin main` pushed the branch that the folder is on and not main, `undo-commit HEAD~3`
//! took off the last commit alone and `pr create "Fix it"` asked for a pull request with no title. The word is refused, with a two, before anything is asked of git.
//! The same holds for an option that no verb knows, and for what stands after two dashes: it is words, and none of it is an option or a project to work on.

use super::tests::Place;
use super::*;

fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    cli::answer(&all)
}

/// The command line as it is given, with no `--root` put in front of it.
fn answer_of(words: &[&str]) -> (i32, String, String) {
    cli::answer(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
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

#[test]
fn an_option_that_a_verb_does_not_know_is_refused_before_anything_is_done() {
    // The folder is no repository, and none of these is a line that stands alone: a verb that began its work would end with a one.
    let root = folder("unknown-option");
    for words in [
        &["status", "--bogus"][..],
        &["branch-status", "--bogus"],
        &["stage", "a.txt", "--bogus"],
        &["stage", "--all", "--bogus"],
        &["unstage", "a.txt", "--bogus"],
        &["stage-hunk", "--head", "h", "a.txt", "--bogus"],
        &["unstage-hunk", "--head", "h", "a.txt", "--bogus"],
        &["revert-hunk", "--head", "h", "a.txt", "--bogus"],
        &["discard", "--yes", "a.txt", "--bogus"],
        &["commit", "-m", "msg", "--bogus"],
        &["push", "--bogus"],
        &["pull", "--bogus"],
        &["branches", "--bogus"],
        &["branches", "delete", "x", "--bogus"],
        &["branches", "restore", "--bogus"],
        &["switch", "main", "--bogus"],
        &["halfway", "--old", "a", "--new", "b", "--bogus"],
        &["undo-commit", "--bogus"],
        &["stash", "--bogus"],
        &["stash", "list", "--bogus"],
        &["stash", "save", "-m", "x", "--bogus"],
        &["stash", "apply", "0", "--bogus"],
        &["stash", "drop", "0", "--bogus"],
        &["tag", "--bogus"],
        &["tag", "list", "--bogus"],
        &["tag", "new", "v1", "--bogus"],
        &["tag", "delete", "v1", "--bogus"],
        &["check-log", "--name", "x", "--bogus"],
        &["ci-report", "--bogus"],
        &["pr-comments", "--bogus"],
        &["log", "--bogus"],
        &["pr", "--bogus"],
        &["pr", "view", "3", "--bogus"],
        &["pr", "create", "--title", "t", "--bogus"],
        &["pr", "merge", "3", "--bogus"],
        &["pr", "ready", "3", "--bogus"],
        &["pr", "edit", "3", "--bogus"],
        &["issue", "3", "--bogus"],
        &["base", "--bogus"],
        &["remotes", "--bogus"],
        &["checks", "--bogus"],
        &["author", "--bogus"],
        &["message", "--bogus"],
        &["diff", "--bogus"],
        &["diff", "--commit", "abc1234", "--bogus"],
        &["graph", "--bogus"],
        &["probe", "--bogus"],
        &["clone", "x", "--bogus"],
    ] {
        let (code, out, err) = git_in(&root, words);
        assert_eq!((code, out.as_str()), (2, ""), "{words:?}: {err}");
        assert!(err.lines().next().is_some_and(|first| first.contains("--bogus")), "{words:?} does not say which option it refused: {err}");
    }
}

#[test]
fn a_help_word_after_two_dashes_is_a_word_and_asks_for_nothing() {
    let root = folder("help-after-dashes");
    // Before them it asks for the usage, and nothing is done.
    let (code, out, err) = git_in(&root, &["status", "--help"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, cli::answer(&["--help".to_string()]).1);
    // After them it is a word like the others, which a verb that takes none refuses, as it does of any other.
    for verb in ["status", "push", "pull"] {
        let (code, out, err) = git_in(&root, &[verb, "--", "--help"]);
        assert_eq!((code, out.as_str()), (2, ""), "{verb}: {err}");
        assert!(err.lines().next().is_some_and(|first| first.contains("--help")), "{verb} does not name the word it refused: {err}");
    }
}

#[test]
fn a_pull_request_that_is_given_a_word_is_refused_before_its_body_file_is_read() {
    let Some(place) = Place::new("cli-pr-word") else { return };
    let repo = place.repo("p");
    place.fake_gh();
    place.gh_says("https://github.com/o/r/pull/9\n", "", 0);
    let file = repo.join("body.md");
    std::fs::write(&file, "Why, from a file.\n").unwrap();
    let (file, gone) = (file.display().to_string(), repo.join("gone.md").display().to_string());
    // A file that is not there is refused in words about the file; the word that was not wanted is what the line is refused for, whichever file it names.
    for body in [&file, &gone] {
        let (code, out, err) = git_in(&repo, &["pr", "create", "--title", "T", "--body-file", body.as_str(), "extra"]);
        assert_eq!((code, out.as_str()), (2, ""), "{body}: {err}");
        assert!(err.lines().next().is_some_and(|first| first.contains("extra")), "{body}: {err}");
    }
    assert!(place.gh_args().is_empty(), "nothing was asked of gh: {:?}", place.gh_args());
    // With no word the file is the body, as it was.
    let (code, out, err) = git_in(&repo, &["pr", "create", "--title", "T", "--body-file", file.as_str()]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "https://github.com/o/r/pull/9\n", ""));
    assert!(place.gh_stdin().contains("Why, from a file."), "the body that gh was given: {:?}", place.gh_stdin());
}

#[test]
fn a_root_that_stands_after_two_dashes_is_a_word_and_chooses_no_project() {
    let root = folder("root-word");
    let there = root.display().to_string();
    // Before them it is the project, wherever in the line it stands: the line is understood, and what ends it is what the folder is.
    let (code, _, err) = answer_of(&["status", "--root", &there]);
    assert_ne!(code, 2, "{err}");
    // After them it is a word like the others, and the verb that takes none refuses it before any project is looked at.
    let (code, out, err) = answer_of(&["status", "--", "--root", &there]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.lines().next().is_some_and(|first| first.contains("--root")), "{err}");
    // Two ways to name the project are one too many, whatever else is in the line.
    let (code, out, err) = answer_of(&["--root", &there, "--pane", "p", "status"]);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.lines().next().is_some_and(|first| first.contains("--root") && first.contains("--pane")), "{err}");
}

#[test]
fn a_destination_that_is_an_option_cannot_move_the_folder_off_its_branch() {
    let Some(place) = Place::new("cli-switch-word") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "first");
    place.git(&repo, &["branch", "other"]);
    let standing = || (place.git(&repo, &["symbolic-ref", "HEAD"]), place.git(&repo, &["for-each-ref", "--format=%(refname) %(objectname)"]));
    let before = standing();
    for words in [
        &["switch", "--detach"][..],
        &["switch", "--orphan"],
        &["switch", "--force"],
        &["switch", "other", "--detach"],
        &["switch", "--create", "--detach"],
        &["switch", "-c", "-x"],
        &["switch", "-"],
        &["switch", "--", "--detach"],
        &["switch", "--", "-"],
        &["switch", "--create", "--", "--orphan"],
    ] {
        let (code, out, err) = git_in(&repo, words);
        assert_ne!(code, 0, "{words:?} was not refused: {err}");
        assert_eq!(out, "", "{words:?}");
        assert_eq!(standing(), before, "{words:?} moved the folder");
    }
    // A name that is one is still gone to.
    let (code, out, err) = git_in(&repo, &["switch", "other"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "on other\n", ""));
    assert_eq!(place.git(&repo, &["symbolic-ref", "HEAD"]), "refs/heads/other");
}

#[test]
fn a_word_after_two_dashes_that_looks_like_an_option_is_a_path_that_git_is_never_given() {
    let Some(place) = Place::new("cli-dashes-path") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "first");
    place.write(&repo, "a.txt", "changed\n");
    place.write(&repo, "new.txt", "new\n");
    let standing = || (place.git(&repo, &["status", "--porcelain"]), place.git(&repo, &["rev-list", "--count", "HEAD"]));
    let before = standing();
    for words in [
        &["stage", "--", "--all"][..],
        &["stage", "--", "-A"],
        &["unstage", "--", "--all"],
        &["discard", "--yes", "--", "--all"],
        &["commit", "-m", "x", "--", "--all"],
    ] {
        let (code, out, err) = git_in(&repo, words);
        assert_ne!(code, 0, "{words:?} was not refused: {err}");
        assert_eq!(out, "", "{words:?}");
        assert_eq!(standing(), before, "{words:?} changed the project");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "changed\n", "{words:?} touched the file");
    }
    // The paths that are meant are still taken, with or without the two dashes.
    let (code, out, err) = git_in(&repo, &["stage", "--", "a.txt"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "staged 1 path\n", ""));
    assert!(place.git(&repo, &["status", "--porcelain"]).contains("M  a.txt"));
}

#[test]
fn a_verb_that_names_one_thing_refuses_two_before_anything_is_done() {
    // The folder is no repository: a verb that began its work would end with a one.
    let root = folder("two-things");
    for words in [
        &["stage"][..],
        &["unstage"],
        &["stage", "--all", "a.txt"],
        &["stage-hunk", "--head", "h", "a.txt", "b.txt"],
        &["unstage-hunk", "--head", "h", "a.txt", "b.txt"],
        &["revert-hunk", "--head", "h", "a.txt", "b.txt"],
        &["switch", "a", "b"],
        &["branches", "restore", "a", "b"],
        &["stash", "apply", "0", "1"],
        &["stash", "drop", "0", "1", "--yes"],
        &["tag", "new", "a", "b"],
        &["tag", "delete", "a", "b", "--yes"],
        &["log", "a", "b"],
        &["diff", "a", "b"],
        &["clone", "a", "b", "c"],
        &["pr", "merge", "1", "2", "--yes"],
        &["pr", "ready", "1", "2"],
        &["pr", "edit", "1", "2", "--title", "x"],
        &["issue", "1", "2"],
    ] {
        let (code, out, err) = git_in(&root, words);
        assert_eq!((code, out.as_str()), (2, ""), "{words:?}: {err}");
    }
}
