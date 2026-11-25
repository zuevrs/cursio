//! The tests of checkpoints (`tests.rs`) that have a shell script or an executable bit in them, for a Windows: a hook is a file that git reads for its shell (`shell_script`), and a file
//! that a Windows git records is a file of the mode `100644`, whatever it is called and whatever it starts with, so that what is asserted of an executable bit there is that it is not
//! kept. Each test is the twin of the test of the same name, less `_on_windows`.

use super::*;

#[test]
fn a_hook_that_leaves_something_running_does_not_hold_git_up_on_windows() {
    let Some(project) = Project::new("held") else { return };
    project.write("a.txt", "one\n");
    project.commit_all("first");
    // A hook that starts something in the background that keeps git's output open. (This repository's own hooks are used, whatever the person's git config says.)
    let hooks = project.path(".git/hooks");
    crate::testkit::stage_windows::shell_script(&hooks.join("reference-transaction"), "#!/bin/sh\nsleep 12 &\n");
    project.run(&["config", "core.hooksPath", hooks.to_str().unwrap()]);
    let began = Instant::now();
    let said = Git::new(&project.dir, Duration::from_secs(30)).say(&["update-ref", "refs/cursio/held", "HEAD"], None).unwrap();
    let took = began.elapsed();
    assert_eq!(said.code, 0, "{}", said.err);
    assert!(took < crate::testkit::slack_below(Duration::from_secs(9), Duration::from_secs(12)), "git was waited for after it had ended, for what its hook left running: {took:?}");
}

#[test]
fn a_checkpoint_holds_the_files_git_would_add_and_changes_nothing_of_the_persons_on_windows() {
    let Some(p) = Project::new("holds") else { return };
    p.write(".gitignore", "ignored/\n*.o\n");
    p.write("a.txt", "one\n");
    p.write("b.txt", "two\n");
    p.write("script.sh", "#!/bin/sh\n");
    p.commit_all("first");
    // The person's own state: an edit that is not staged, one that is, a new file, a binary, a big file, a script, and what is ignored.
    p.write("a.txt", "one, edited\n");
    p.write("b.txt", "two, staged\n");
    p.run(&["add", "b.txt"]);
    p.write("new.txt", "new\n");
    let binary: Vec<u8> = (0..=255u8).chain([0, 0, 255]).collect();
    p.write_bytes("bin.dat", &binary);
    p.write_bytes("big.txt", &vec![b'x'; 3 << 20]);
    p.write("run.sh", "#!/bin/sh\n");
    p.write("ignored/x.txt", "x\n");
    p.write("obj.o", "o\n");
    p.run(&["status", "--porcelain"]); // refreshes the index, so that it does not change by itself under the checks below
    let state = |p: &Project| {
        (
            p.run(&["rev-parse", "HEAD"]),
            p.run(&["for-each-ref", "refs/heads", "refs/tags"]),
            p.run(&["--no-optional-locks", "status", "--porcelain", "--ignored"]),
            std::fs::read(p.path(".git/index")).unwrap(),
        )
    };
    let before = state(&p);
    let made = p.snap("pane-1", "1-start");
    assert!(before == state(&p), "HEAD, the branches, the status and the index file are all as they were");

    // What is in it: tracked and untracked files, not what is ignored; content as it is in the tree, and the mode that git of a Windows records for every file, a script too.
    assert_eq!(p.paths_of(&made.commit), [".gitignore", "a.txt", "b.txt", "big.txt", "bin.dat", "new.txt", "run.sh", "script.sh"]);
    assert_eq!(p.show(&format!("{}:a.txt", made.commit)), b"one, edited\n");
    assert_eq!(p.show(&format!("{}:bin.dat", made.commit)), binary);
    assert_eq!(p.show(&format!("{}:big.txt", made.commit)).len(), 3 << 20);
    for file in ["script.sh", "run.sh", "a.txt"] {
        assert_eq!(p.mode_of(&made.commit, file), "100644", "{file}");
    }
    // It is HEAD's child, on no branch, and kept by one ref of its own.
    assert_eq!(p.run(&["rev-parse", &format!("{}^", made.commit)]), before.0);
    assert_eq!(p.run(&["branch", "--contains", &made.commit]), "");
    assert_eq!(p.run(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/cursio"]), format!("refs/cursio/checkpoints/pane-1/1 {}", made.commit));
    assert_eq!((made.scope.as_str(), made.n, made.label.as_str(), made.kind, made.turn), ("pane-1", 1, "1-start", Kind::Start, Some(1)));
    assert!(made.left_out.is_empty() && made.notes.is_empty());
    // Two more are two more refs, counted up.
    assert_eq!(p.snap("pane-1", "manual").n, 2);
    assert_eq!(p.snap("pane-1", "manual").n, 3);
}

/// A project and one turn of an agent in it: the files before, the files after. (The twin of `a_turn_of_an_agent`, with no script that is taken away and no executable bit that is taken off.)
fn a_turn_of_an_agent_on_windows(name: &str) -> Option<(Project, Checkpoint, Checkpoint)> {
    let p = Project::new(name)?;
    p.write("keep.txt", "keep\n");
    p.write("edit.txt", "before\n");
    p.write("gone.txt", "gone\n");
    p.write("src/lib.txt", "lib\n");
    p.commit_all("base");
    p.write("person.txt", "the person's own, not committed\n");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write("edit.txt", "after\n");
    p.remove("gone.txt");
    p.write("made/deep/new.txt", "new\n");
    p.write("src/also.txt", "also\n");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    Some((p, start, end))
}

#[test]
fn undo_puts_back_what_the_agent_changed_and_takes_away_what_it_made_on_windows() {
    let Some((p, start, end)) = a_turn_of_an_agent_on_windows("undo") else { return };
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["edit.txt", "gone.txt"]);
    assert_eq!(report.deleted, ["made/deep/new.txt", "src/also.txt"]);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(p.read("edit.txt"), "before\n");
    assert_eq!(p.read("gone.txt"), "gone\n");
    assert!(!p.exists("made"), "the folders that the agent made, and that are empty now, are gone with its file");
    assert!(p.exists("src/lib.txt") && !p.exists("src/also.txt"));
    assert_eq!(p.read("person.txt"), "the person's own, not committed\n");
    assert_eq!(tree_now(&p.dir).unwrap(), start.tree, "the files are what they were when the turn began");
    // The checkpoints around it, and that they are a turn of their own.
    let (before, after) = (report.before.unwrap(), report.after.unwrap());
    assert_eq!((before.label.as_str(), after.label.as_str()), ("1-before-undo", "1-after-undo"));
    assert_eq!((before.kind, after.kind), (Kind::BeforeUndo, Kind::AfterUndo));
    assert_eq!((before.tree.as_str(), after.tree.as_str()), (end.tree.as_str(), start.tree.as_str()));
    // A plan says the same and writes nothing.
    let plan = undo_plan(&p.dir, &start, &end, &[]).unwrap();
    assert!(plan.restored.is_empty() && plan.deleted.is_empty(), "it is already back");
}

#[test]
fn a_plan_says_what_undo_would_do_and_does_none_of_it_on_windows() {
    let Some((p, start, end)) = a_turn_of_an_agent_on_windows("plan") else { return };
    let checkpoints = list(&p.dir, "s").unwrap().len();
    let plan = undo_plan(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(plan.restored, ["edit.txt", "gone.txt"]);
    assert_eq!(plan.deleted, ["made/deep/new.txt", "src/also.txt"]);
    assert!(plan.before.is_none() && plan.after.is_none());
    assert_eq!(p.read("edit.txt"), "after\n");
    assert!(p.exists("made/deep/new.txt") && !p.exists("gone.txt"));
    assert_eq!(list(&p.dir, "s").unwrap().len(), checkpoints, "no checkpoint is made by a plan");
}

#[test]
fn undo_of_an_undo_brings_the_turn_back_and_still_guards_what_was_done_since_on_windows() {
    let Some((p, start, end)) = a_turn_of_an_agent_on_windows("redo") else { return };
    let first = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(tree_now(&p.dir).unwrap(), start.tree);
    let (before, after) = (first.before.unwrap(), first.after.unwrap());
    let redo = undo(&p.dir, &before, &after, &[]).unwrap();
    assert!(redo.skipped.is_empty(), "{:?}", redo.skipped);
    assert_eq!(tree_now(&p.dir).unwrap(), end.tree, "the agent's turn is back, file for file");
    assert_eq!(p.read("edit.txt"), "after\n");
    assert_eq!(p.read("made/deep/new.txt"), "new\n");
    // Take it back again; now the person edits a file that the redo would put back.
    let second = undo(&p.dir, &start, &end, &[]).unwrap();
    p.write("edit.txt", "the person, after the second undo\n");
    let (before, after) = (second.before.unwrap(), second.after.unwrap());
    let redo = undo(&p.dir, &before, &after, &[]).unwrap();
    assert_eq!(redo.conflicts(), ["edit.txt"]);
    assert_eq!(p.read("edit.txt"), "the person, after the second undo\n");
    assert!(redo.restored.contains(&"made/deep/new.txt".to_string()));
}

#[test]
fn undo_of_a_turn_that_is_back_says_so_and_makes_no_checkpoint_on_windows() {
    let Some((p, start, end)) = a_turn_of_an_agent_on_windows("twice") else { return };
    undo(&p.dir, &start, &end, &[]).unwrap();
    let made = list(&p.dir, "s").unwrap().len();
    let again = undo(&p.dir, &start, &end, &[]).unwrap();
    assert!(again.restored.is_empty() && again.deleted.is_empty());
    assert_eq!(again.skipped.len(), 4);
    assert!(again.skipped.iter().all(|one| one.why == Why::AlreadyBack), "{:?}", again.skipped);
    assert!(again.before.is_none() && again.after.is_none());
    assert_eq!(list(&p.dir, "s").unwrap().len(), made);
}
