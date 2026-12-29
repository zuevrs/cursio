//! What the checkpoint verbs say when the scope does not have what was asked for (fix132 r6, F23): not `manual has no such turn`, but what
//! the scope has instead, and what to type. The exit codes are the same as before: 1 for a verb that could not do it, 2 for one that was
//! not understood. A scope is a name that the tests make themselves (`--scope`), so that the pane of whoever runs them is never asked.

use super::*;

/// A project of its own with a file in it, taken away when the thread of the test ends (`testkit::scratch::fresh`: no system cleans the temporary folder for a test, b2560). None where there is no git.
fn project(name: &str) -> Option<PathBuf> {
    let Some(git) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return None;
    };
    let dir = crate::os_fs::canonical(crate::testkit::scratch::fresh(&format!("scope-words-{name}"))).unwrap();
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        let mut command = Command::new(&git);
        command.args(args).current_dir(&dir);
        assert!(crate::testkit::git::hermetic(&mut command).output().unwrap().status.success(), "git {args:?}");
    }
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    Some(dir)
}

/// What the verb `words[0]` says when it cannot do it, as the command line would print it after `cursio: checkpoint: `.
fn said(root: &Path, words: &[&str]) -> String {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let cli = parse_cli(&words[1..]).unwrap();
    match run_command(&words[0], &cli, root) {
        Err(error) => error.to_string(),
        Ok(code) => panic!("{words:?} went on, and ended with {code}"),
    }
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn a_sentence_names_what_a_scope_has_with_the_latest_five_and_how_many_more() {
    assert_eq!(sentence_list(&names(&[]), 5), "");
    assert_eq!(sentence_list(&names(&["a"]), 5), "a");
    assert_eq!(sentence_list(&names(&["a", "b"]), 5), "a and b");
    assert_eq!(sentence_list(&names(&["a", "b", "c"]), 5), "a, b and c");
    assert_eq!(sentence_list(&names(&["a", "b", "c", "d", "e"]), 5), "a, b, c, d and e", "five is not more than five");
    assert_eq!(sentence_list(&names(&["a", "b", "c", "d", "e", "f"]), 5), "b, c, d, e, f and 1 more (cursio checkpoint list)");
    let twelve: Vec<String> = (1..=12).map(|n| format!("save-{n}")).collect();
    assert_eq!(sentence_list(&twelve, 5), "save-8, save-9, save-10, save-11, save-12 and 7 more (cursio checkpoint list)");
}

#[test]
fn a_label_that_was_made_again_is_named_once_where_its_latest_stands() {
    let make = |n: u32, label: &str| Checkpoint {
        scope: "manual".to_string(),
        n,
        label: label.to_string(),
        kind: Kind::Other,
        turn: None,
        commit: String::new(),
        tree: String::new(),
        at: 0,
        head: None,
        left_out: Vec::new(),
        notes: Vec::new(),
    };
    let all = [make(1, "manual"), make(2, "before"), make(3, "manual")];
    assert_eq!(distinct_labels(&all), ["before", "manual"], "find takes the latest manual, so the list ends with it");
}

#[test]
fn a_scope_with_no_turn_says_what_it_has_and_what_to_type_for_diff_and_for_undo() {
    let Some(root) = project("no-turn") else { return };
    snapshot(&root, "manual", "manual").unwrap();
    assert_eq!(
        said(&root, &["diff", "--scope", "manual"]),
        "manual has no turn (a turn is made by an agent's turn); its checkpoints are manual: use diff A B, or diff A now"
    );
    assert_eq!(
        said(&root, &["undo", "--scope", "manual"]),
        "manual has no turn (a turn is made by an agent's turn); its checkpoints are manual: use undo A B"
    );
    snapshot(&root, "manual", "second").unwrap();
    assert_eq!(
        said(&root, &["diff", "last", "--scope", "manual"]),
        "manual has no turn (a turn is made by an agent's turn); its checkpoints are manual and second: use diff A B, or diff A now"
    );
}

#[test]
fn a_number_of_the_list_is_no_name_and_the_scope_says_which_names_it_has() {
    let Some(root) = project("numbers") else { return };
    snapshot(&root, "manual", "first").unwrap();
    snapshot(&root, "manual", "second").unwrap();
    assert_eq!(said(&root, &["diff", "1", "2", "--scope", "manual"]), "no checkpoint called 1 in manual; its checkpoints are first and second");
    assert_eq!(said(&root, &["diff", "first", "2", "--scope", "manual"]), "no checkpoint called 2 in manual; its checkpoints are first and second");
    assert_eq!(said(&root, &["undo", "9", "first", "--scope", "manual"]), "no checkpoint called 9 in manual; its checkpoints are first and second");
    // The words that were right are still right: `diff A now` and `diff A B` go on, to what they show.
    assert!(run_command("diff", &parse_cli(&names(&["first", "second", "--scope", "manual"])).unwrap(), &root).is_ok());
    assert!(run_command("diff", &parse_cli(&names(&["first", "now", "--scope", "manual"])).unwrap(), &root).is_ok());
}

#[test]
fn a_scope_with_many_checkpoints_names_the_latest_five_and_counts_the_rest() {
    let Some(root) = project("many") else { return };
    for n in 1..=12 {
        snapshot(&root, "manual", &format!("save-{n}")).unwrap();
    }
    assert_eq!(
        said(&root, &["diff", "nope", "now", "--scope", "manual"]),
        "no checkpoint called nope in manual; its checkpoints are save-8, save-9, save-10, save-11, save-12 and 7 more (cursio checkpoint list)"
    );
}

#[test]
fn a_turn_that_is_not_there_says_which_turns_are_and_a_turn_that_has_not_ended_is_said_so() {
    let Some(root) = project("turns") else { return };
    for label in ["1-start", "1-end", "2-start", "2-end"] {
        snapshot(&root, "pane-4", label).unwrap();
    }
    assert_eq!(said(&root, &["diff", "7", "--scope", "pane-4"]), "pane-4 has no turn 7; its turns are 1 and 2");
    assert_eq!(said(&root, &["undo", "7", "--scope", "pane-4"]), "pane-4 has no turn 7; its turns are 1 and 2");
    // A turn that is still going is a turn: `last` wants one that ended, and says that the others have not.
    snapshot(&root, "pane-5", "3-start").unwrap();
    assert_eq!(said(&root, &["diff", "--scope", "pane-5"]), "pane-5 has no turn that has ended yet; its turns are 3");
    assert_eq!(said(&root, &["undo", "3", "--scope", "pane-5"]), "turn 3 has not ended: there is nothing to take back yet", "this one was already right");
}

#[test]
fn a_word_that_is_a_label_and_not_a_turn_number_says_what_to_type_and_any_other_says_what_the_scope_has() {
    let Some(root) = project("words") else { return };
    snapshot(&root, "manual", "first").unwrap();
    snapshot(&root, "manual", "second").unwrap();
    assert_eq!(said(&root, &["diff", "first", "--scope", "manual"]), "`first` is a checkpoint and not a turn number: use diff first now, or diff first B");
    assert_eq!(said(&root, &["undo", "first", "--scope", "manual"]), "`first` is a checkpoint and not a turn number: use undo A B");
    assert_eq!(
        said(&root, &["diff", "zzz", "--scope", "manual"]),
        "`zzz` is not a turn number or a checkpoint of manual; its checkpoints are first and second"
    );
}

#[test]
fn a_scope_with_nothing_says_so_and_where_to_look() {
    let Some(root) = project("nothing") else { return };
    let words = "has no checkpoints (cursio checkpoint list shows what the project has)";
    assert_eq!(said(&root, &["diff", "--scope", "ghost"]), format!("ghost {words}"));
    assert_eq!(said(&root, &["undo", "--scope", "ghost"]), format!("ghost {words}"));
    assert_eq!(said(&root, &["diff", "a", "b", "--scope", "ghost"]), format!("ghost {words}"));
    assert_eq!(said(&root, &["diff", "zzz", "--scope", "ghost"]), format!("`zzz` is not a turn number, and ghost {words}"));
}

#[test]
fn the_exit_codes_are_what_they_were_one_for_what_could_not_be_done_and_two_for_what_was_not_understood() {
    let Some(root) = project("codes") else { return };
    snapshot(&root, "manual", "manual").unwrap();
    let at = |words: &[&str]| {
        let mut all: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        all.extend(["--root".to_string(), root.display().to_string()]);
        command(&all)
    };
    assert_eq!(at(&["diff", "--scope", "manual"]), 1, "no turn in the scope");
    assert_eq!(at(&["diff", "1", "2", "--scope", "manual"]), 1, "no such checkpoint");
    assert_eq!(at(&["undo", "7", "--scope", "manual"]), 1, "no such turn");
    assert_eq!(at(&["diff", "--scope", "a/b"]), 2, "a scope that is not a plain word");
    assert_eq!(at(&["diff", "--nonsense"]), 2, "an option that is not understood");
}

#[test]
fn the_project_of_a_test_is_gone_when_the_test_is_over_and_not_left_in_the_temporary_folder() {
    // b2560: the helper made `cursio-scope-words-NAME-PID-N` under the temporary folder and said that the system would clean it up. The system does not (a Windows keeps what is there until
    // a person clears it, and a Mac until a boot), so each run of the tests left a folder for every test of this file.
    let made = std::thread::spawn(|| project("goes-with-its-test")).join().unwrap();
    let Some(made) = made else { return };
    assert!(!made.exists(), "{} is left in the temporary folder when the test is over", made.display());
}
