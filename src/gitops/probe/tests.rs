use super::*;
use crate::gitops::tests::Place;
use serde_json::Value;
#[cfg(unix)]
use std::path::PathBuf;

// ---- what git said, read by hand ----------------------------------------------------------

#[test]
fn only_a_git_of_2_38_or_newer_can_make_the_merge_in_memory() {
    for (said, can) in [
        ("git version 2.38.0", true),
        ("git version 2.37.9", false),
        ("git version 2.39.5 (Apple Git-154)", true),
        ("git version 2.45.0.windows.1", true),
        ("git version 2.38.0.rc0", true),
        ("  git version 2.40.1\n", true),
        ("git version 2.100.0", true),
        ("git version 3.0.0", true),
        ("git version 2.34.1", false),
        ("git version 1.9.5", false),
        ("git version 2", false),
        ("git version abc", false),
        ("git 2.40.0", false),
        ("", false),
    ] {
        assert_eq!(has_write_tree(said), can, "{said:?}");
    }
}

#[test]
fn the_places_that_clash_are_counted_by_their_markers() {
    let one = "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> abc123\nb\n";
    assert_eq!(count_hunks(one.as_bytes()), 1);
    assert_eq!(count_hunks(b"nothing clashes here\n"), 0);
    assert_eq!(count_hunks(b""), 0);
    let two = format!("{one}middle\n<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> abc123\n");
    assert_eq!(count_hunks(two.as_bytes()), 2);
    // The style that has the base's words too, and a line of a person's own file that looks like a marker.
    let diff3 = "<<<<<<< HEAD\nours\n||||||| base\n=======\nold\n=======\ntheirs\n>>>>>>> abc123\n";
    assert_eq!(count_hunks(diff3.as_bytes()), 1);
    // Line breaks of a file that has them as Windows does.
    assert_eq!(count_hunks(b"<<<<<<< HEAD\r\nours\r\n=======\r\ntheirs\r\n>>>>>>> abc\r\n"), 1);
    // Markers with no name, and lines that are not markers.
    assert_eq!(count_hunks(b"<<<<<<<\nx\n=======\ny\n>>>>>>>\n"), 1);
    assert_eq!(count_hunks(b"<<<<<<<< not\n========\n>>>>>>>> not\n=======\n>>>>>>> alone\n"), 0, "eight letters, and the end of a place that never began");
    // A place that the end of the text cut off is a place.
    assert_eq!(count_hunks(b"<<<<<<< HEAD\nours\n=======\nthe"), 1);
    assert_eq!(count_hunks(b"<<<<<<< HEAD\nours"), 1);
    // A file that is not text is not read as one, and not a panic.
    assert_eq!(count_hunks(&[0, 159, 146, 150, b'\n', 0xff, 0xfe, b'\n']), 0);
}

#[test]
fn a_folder_with_a_colon_in_its_name_is_written_in_quotes_for_the_list_of_alternates() {
    assert_eq!(alternate("/home/me/project/.git/objects"), "/home/me/project/.git/objects");
    assert_eq!(alternate("/home/me/a:b/.git/objects"), "\"/home/me/a:b/.git/objects\"");
    assert_eq!(alternate("/odd \"name\"/o"), "\"/odd \\\"name\\\"/o\"");
    assert_eq!(alternate("/back\\slash:/o"), "\"/back\\\\slash:/o\"");
    assert_eq!(alternate("/line\nbreak/o"), "\"/line\\nbreak/o\"");
}

#[test]
fn what_the_merge_says_is_a_tree_and_then_the_paths_that_clash() {
    let tree = "0123456789abcdef0123456789abcdef01234567";
    let said = format!("{tree}\0a.txt\0src/b c.txt\0odd\nname\0");
    assert_eq!(tree_and_paths(said.as_bytes()), Some((tree.to_string(), vec!["a.txt".to_string(), "src/b c.txt".to_string(), "odd\nname".to_string()])));
    assert_eq!(tree_and_paths(format!("{tree}\0").as_bytes()), Some((tree.to_string(), Vec::new())));
    assert_eq!(tree_and_paths(tree.as_bytes()), Some((tree.to_string(), Vec::new())));
    assert_eq!(tree_and_paths(b"merge-tree: nosuch - not something we can merge\0"), None);
    assert_eq!(tree_and_paths(b""), None);
    assert_eq!(tree_and_paths(b"\0a.txt\0"), None);
}

#[test]
fn the_commit_that_changed_a_file_last_is_the_first_that_names_it() {
    let (new, old) = ("1".repeat(40), "2".repeat(40));
    let said = format!("\x1e{new}\x1f1111111\x1fSam<300\x1fNewer\0\na.txt\0b.txt\0\x1e{old}\x1f2222222\x1fLena<200\x1fOlder\0\nb.txt\0c.txt\0other.txt\0");
    let wanted = ["a.txt", "b.txt", "c.txt", "d.txt"].map(String::from);
    let found = last_touched(said.as_bytes(), &wanted);
    assert_eq!(found["a.txt"].subject, "Newer");
    assert_eq!(found["b.txt"].subject, "Newer", "the newest of the two that name it");
    assert_eq!((found["c.txt"].author.as_str(), found["c.txt"].time, found["c.txt"].short.as_str()), ("Lena", 200, "2222222"));
    assert_eq!(found["c.txt"].oid, old);
    assert!(!found.contains_key("d.txt") && !found.contains_key("other.txt"), "only what was asked for");
    // A piece that is not a commit is passed over.
    assert!(last_touched(b"\x1enonsense\x1ealso\0\nnot", &wanted).is_empty());
    assert!(last_touched(b"", &wanted).is_empty());
}

fn commit_of(author: &str) -> Commit {
    Commit { oid: "3".repeat(40), short: "3333333".into(), subject: "Rotate keys".into(), author: author.into(), time: 7 }
}

#[test]
fn the_words_of_a_probe_are_a_line_that_a_card_can_show() {
    let base = || "main".to_string();
    let conflicts = |hunks: usize, many: bool| Probe::Conflicts { base: base(), files: vec![Clash { path: "a.txt".into(), hunks, by: None, sides: Vec::new() }], hunks, many };
    assert_eq!(Probe::Clean { base: base() }.line(), "merges cleanly with main");
    assert_eq!(conflicts(1, false).line(), "1 conflict with main");
    assert_eq!(conflicts(3, false).line(), "3 conflicts with main");
    assert_eq!(conflicts(1_234, false).line(), "1,234 conflicts with main");
    assert_eq!(conflicts(20, true).line(), "many conflicts with main");
    assert_eq!(conflicts(1, true).line(), "many conflicts with main");
    assert_eq!(Probe::Unknown { base: base() }.line(), "cannot tell whether it conflicts with main");
    assert_eq!(Probe::Clean { base: "origin/release".into() }.line(), "merges cleanly with origin/release");
}

#[test]
fn the_probe_is_json_with_a_state_and_no_flag_that_is_off() {
    let clean = Probe::Clean { base: "main".into() };
    assert_eq!(serde_json::to_value(&clean).unwrap(), serde_json::json!({"state": "clean", "base": "main"}));
    let unknown = Probe::Unknown { base: "main".into() };
    assert_eq!(serde_json::to_value(&unknown).unwrap(), serde_json::json!({"state": "unknown", "base": "main"}));
    let conflicts = Probe::Conflicts { base: "main".into(), files: vec![Clash { path: "a.txt".into(), hunks: 2, by: Some(commit_of("Sam")), sides: Vec::new() }, Clash { path: "b.txt".into(), hunks: 1, by: None, sides: Vec::new() }], hunks: 3, many: false };
    let json = serde_json::to_value(&conflicts).unwrap();
    assert_eq!((json["state"].as_str(), json["base"].as_str(), json["hunks"].as_u64()), (Some("conflicts"), Some("main"), Some(3)));
    assert!(json.get("many").is_none(), "{json}");
    assert_eq!((json["files"][0]["path"].as_str(), json["files"][0]["hunks"].as_u64(), json["files"][0]["by"]["author"].as_str()), (Some("a.txt"), Some(2), Some("Sam")));
    assert!(json["files"][1].get("by").is_none(), "{json}");
    for probe in [clean, unknown, conflicts] {
        let back: Probe = serde_json::from_value(serde_json::to_value(&probe).unwrap()).unwrap();
        assert_eq!(back, probe);
    }
    let many = Probe::Conflicts { base: "main".into(), files: Vec::new(), hunks: 20, many: true };
    assert_eq!(serde_json::to_value(&many).unwrap()["many"], true);
}

// ---- a git that is a script ----------------------------------------------------------------

/// A `git` of the test's own, a script.
#[cfg(unix)]
fn stand_in(place: &Place, name: &str, script: &str) -> PathBuf {
    crate::testkit::stage::executable(&place.dir.join(name), format!("#!/bin/sh\n{script}\n"))
}

/// Runs the script once, so that the system has looked at it before a time is counted (macOS looks at a program the first time that it is
/// run), and forgets what that run was asked.
#[cfg(unix)]
fn warm(program: &Path, forget: &[&Path]) {
    let _ = std::process::Command::new(program).arg("--version").output();
    for file in forget {
        let _ = std::fs::remove_file(file);
    }
}

#[cfg(unix)]
#[test]
fn a_git_older_than_2_38_is_asked_its_version_and_nothing_else() {
    let Some(place) = Place::new("probe_old") else { return };
    let log = place.dir.join("old.log");
    let script = format!("echo \"$@\" >> '{}'\ncase \"$*\" in *--version*) echo 'git version 2.34.1';; *) echo 'fatal: not for me' >&2; exit 129;; esac", log.display());
    let program = stand_in(&place, "old-git", &script);
    warm(&program, &[log.as_path()]);
    let found = probe_with(&program, &place.dir, "main", Duration::from_secs(30)).unwrap();
    assert_eq!(found, Probe::Unknown { base: "main".into() });
    let asked = std::fs::read_to_string(&log).unwrap();
    assert_eq!(asked.lines().count(), 1, "nothing else was asked of it: {asked}");
    assert!(asked.contains("--version"), "{asked}");
    // A git that says nothing about itself is no better.
    let program = stand_in(&place, "mute-git", "exit 1");
    assert_eq!(probe_with(&program, &place.dir, "main", Duration::from_secs(30)).unwrap(), Probe::Unknown { base: "main".into() });
    // And a program that is not git at all.
    let program = stand_in(&place, "other-program", "echo 'hello'");
    assert_eq!(probe_with(&program, &place.dir, "main", Duration::from_secs(30)).unwrap(), Probe::Unknown { base: "main".into() });
}

#[cfg(unix)]
#[test]
fn a_git_that_does_not_answer_in_time_is_unknown_and_its_quarantine_is_gone() {
    let Some(place) = Place::new("probe_slow") else { return };
    let script = [
        "case \"$*\" in",
        "  *--version*) echo 'git version 2.39.5';;",
        "  *rev-parse*) printf '%s\\n%s\\n%s\\n%s\\n' /nowhere/objects \"$PWD\" 1111111111111111111111111111111111111111 2222222222222222222222222222222222222222;;",
        "  *merge-tree*) printf '%s|%s' \"$GIT_OBJECT_DIRECTORY\" \"$GIT_ALTERNATE_OBJECT_DIRECTORIES\" > \"$0.seen\"; sleep 60;;",
        "esac",
    ]
    .join("\n");
    let program = stand_in(&place, "slow-git", &script);
    warm(&program, &[]);
    let began = Instant::now();
    let found = probe_with(&program, &place.dir, "main", Duration::from_secs(5)).unwrap();
    let took = began.elapsed();
    assert_eq!(found, Probe::Unknown { base: "main".into() });
    assert!(
        took >= Duration::from_secs(4) && took < crate::testkit::slack_below(Duration::from_secs(30), Duration::from_secs(60)),
        "it was given 5 s and took {took:?}"
    );
    let seen = std::fs::read_to_string(place.dir.join("slow-git.seen")).expect("the merge was started, with the folders the probe made");
    let (folder, alternates) = seen.split_once('|').unwrap();
    assert!(Path::new(folder).starts_with(std::env::temp_dir()) && folder.contains("cursio-probe-"), "{folder}");
    assert_eq!(alternates, "/nowhere/objects", "the repository's own objects are to be read");
    assert!(!Path::new(folder).exists(), "the quarantine is removed also when the call was ended");
}

#[cfg(unix)]
#[test]
fn a_merge_that_git_cannot_make_is_unknown_and_not_a_guess() {
    let Some(place) = Place::new("probe_cannot") else { return };
    let rev = "*rev-parse*) printf '%s\\n%s\\n%s\\n%s\\n' /nowhere/objects \"$PWD\" 1111111111111111111111111111111111111111 2222222222222222222222222222222222222222;;";
    for (name, merge) in [
        ("usage", "*merge-tree*) echo 'usage: git merge-tree' >&2; exit 129;;"),
        ("fatal", "*merge-tree*) echo 'fatal: refusing to merge unrelated histories' >&2; exit 128;;"),
        ("no-tree", "*merge-tree*) echo 'merge-tree: nosuch - not something we can merge' >&2; exit 1;;"),
        ("no-paths", "*merge-tree*) printf '%s\\0' 1111111111111111111111111111111111111111; exit 1;;"),
        ("killed", "*merge-tree*) kill -9 $$;;"),
    ] {
        let script = format!("echo \"$*\" >> \"$0.calls\"\ncase \"$*\" in\n  *--version*) echo 'git version 2.39.5';;\n  {rev}\n  {merge}\nesac");
        let program = stand_in(&place, &format!("{name}-git"), &script);
        assert_eq!(probe_with(&program, &place.dir, "main", Duration::from_secs(30)).unwrap(), Probe::Unknown { base: "main".into() }, "{name}");
        // It was the merge that failed: a probe that gave up sooner would pass this test for the wrong reason.
        let asked = std::fs::read_to_string(place.dir.join(format!("{name}-git.calls"))).unwrap();
        // Mended to the new fact (b439): the base's name is looked for among the branches first (`for-each-ref`), so that a tag of its name is not
        // read for it, and that is a call more than the three there were.
        assert_eq!(asked.lines().count(), 4, "{name}: the version, the branches of the base's name, the commits, and the merge: {asked}");
        assert!(asked.lines().nth(1).unwrap().contains("for-each-ref --format=%(refname) refs/heads/main refs/remotes/main"), "{name}: {asked}");
        assert!(asked.lines().last().unwrap().contains("merge-tree --write-tree --name-only --no-messages -z"), "{name}: {asked}");
    }
}

// ---- real repositories --------------------------------------------------------------------

/// A commit of everything that changed, by a person, at a time: a test cannot wait for the clock to tell its commits apart.
fn save_at(place: &Place, repo: &Path, who: &str, when: i64, message: &str) -> Oid {
    place.git(repo, &["add", "-A"]);
    let program = disk::git().unwrap();
    let date = format!("@{when} +0000");
    let (name, email) = (format!("user.name={who}"), format!("user.email={who}@example.com"));
    let ran = run(&program, repo, &["-c", &name, "-c", &email, "commit", "-q", "-m", message], &[("GIT_AUTHOR_DATE", &date), ("GIT_COMMITTER_DATE", &date)], None, Duration::from_secs(180)).unwrap();
    assert!(ran.ok(), "{}", ran.said());
    place.git(repo, &["rev-parse", "HEAD"])
}

/// A project that Sam started, and that Lena's branch `feat` and `main` then changed, each in one commit: `(path, at the start, on the
/// branch, on main)`. The folder is left on `feat`. What it gives is the commit of the branch and the commit of `main`.
fn two_sides(place: &Place, repo: &Path, files: &[(&str, &str, &str, &str)]) -> (Oid, Oid) {
    for (path, start, _, _) in files {
        place.write(repo, path, start);
    }
    save_at(place, repo, "Sam", 1_000, "Start");
    place.git(repo, &["checkout", "-q", "-b", "feat"]);
    for (path, _, branch, _) in files {
        place.write(repo, path, branch);
    }
    let feat = save_at(place, repo, "Lena", 2_000, "On the branch");
    place.git(repo, &["checkout", "-q", "main"]);
    for (path, _, _, main) in files {
        place.write(repo, path, main);
    }
    let main = save_at(place, repo, "Sam", 3_000, "On main");
    place.git(repo, &["checkout", "-q", "feat"]);
    (feat, main)
}

/// What a probe found when it found conflicts: the files as `(path, hunks)`, the number of hunks in all, and whether there were more files.
fn clashes(found: &Probe) -> (Vec<(String, usize)>, usize, bool) {
    match found {
        Probe::Conflicts { files, hunks, many, .. } => (files.iter().map(|file| (file.path.clone(), file.hunks)).collect(), *hunks, *many),
        other => panic!("not conflicts: {other:?}"),
    }
}

fn by_of(found: &Probe, path: &str) -> Option<Commit> {
    match found {
        Probe::Conflicts { files, .. } => files.iter().find(|file| file.path == path).unwrap_or_else(|| panic!("{path} is not in {files:?}")).by.clone(),
        other => panic!("not conflicts: {other:?}"),
    }
}

/// A numbered text of twenty lines, with two of them changed to what is given: two places apart.
fn twenty(three: &str, seventeen: &str) -> String {
    (1..=20).map(|number| format!("{}\n", match number { 3 => three.to_string(), 17 => seventeen.to_string(), n => format!("line {n}") })).collect()
}

#[test]
fn changes_in_different_files_merge_cleanly() {
    let Some(place) = Place::new("probe_clean") else { return };
    let repo = place.repo("p");
    two_sides(&place, &repo, &[("a.txt", "1\n", "1\nbranch\n", "1\n"), ("b.txt", "1\n", "1\n", "1\nmain\n")]);
    let found = probe(&repo, "main").unwrap();
    assert_eq!(found, Probe::Clean { base: "main".into() });
    assert_eq!(found.line(), "merges cleanly with main");
    // The folder on `main` itself is as clean as can be.
    place.git(&repo, &["checkout", "-q", "main"]);
    assert_eq!(probe(&repo, "main").unwrap(), Probe::Clean { base: "main".into() });
}

#[test]
fn a_change_of_the_same_line_on_both_sides_is_one_conflict_and_the_commit_of_the_base_that_made_it_is_named() {
    let Some(place) = Place::new("probe_one") else { return };
    let repo = place.repo("p");
    let (_, main) = two_sides(&place, &repo, &[("a.txt", "one\ntwo\nthree\n", "one\nTWO branch\nthree\n", "one\nTWO main\nthree\n")]);
    let found = probe(&repo, "main").unwrap();
    assert_eq!(clashes(&found), (vec![("a.txt".to_string(), 1)], 1, false));
    assert_eq!(found.line(), "1 conflict with main");
    let by = by_of(&found, "a.txt").expect("main changed the file");
    assert_eq!((by.oid.as_str(), by.author.as_str(), by.subject.as_str(), by.time), (main.as_str(), "Sam", "On main", 3_000));
    assert!(by.oid.starts_with(&by.short));
}

#[test]
fn three_hunks_in_two_files_are_three_conflicts_in_two_rows_in_the_order_of_their_paths() {
    let Some(place) = Place::new("probe_three") else { return };
    let repo = place.repo("p");
    let start = twenty("line 3", "line 17");
    two_sides(&place, &repo, &[("src/two.txt", &start, &twenty("3 branch", "17 branch"), &twenty("3 main", "17 main")), ("one.txt", "x\n", "x branch\n", "x main\n")]);
    let found = probe(&repo, "main").unwrap();
    assert_eq!(clashes(&found), (vec![("one.txt".to_string(), 1), ("src/two.txt".to_string(), 2)], 3, false));
    assert_eq!(found.line(), "3 conflicts with main");
}

#[test]
fn each_file_is_named_after_the_commit_of_the_base_that_touched_it_last() {
    let Some(place) = Place::new("probe_by") else { return };
    let repo = place.repo("p");
    for name in ["a", "b", "c"] {
        place.write(&repo, &format!("{name}.txt"), "start\n");
    }
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    for name in ["a", "b", "c"] {
        place.write(&repo, &format!("{name}.txt"), "branch\n");
    }
    save_at(&place, &repo, "Lena", 2_000, "On the branch");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "a.txt", "main one\n");
    place.write(&repo, "c.txt", "main one\n");
    let first = save_at(&place, &repo, "Sam", 3_000, "Main one");
    place.write(&repo, "b.txt", "main two\n");
    place.write(&repo, "c.txt", "main two\n");
    let second = save_at(&place, &repo, "Kim", 4_000, "Main two");
    place.git(&repo, &["checkout", "-q", "feat"]);
    let found = probe(&repo, "main").unwrap();
    assert_eq!(clashes(&found), (vec![("a.txt".to_string(), 1), ("b.txt".to_string(), 1), ("c.txt".to_string(), 1)], 3, false));
    assert_eq!(by_of(&found, "a.txt").map(|commit| (commit.oid, commit.author)), Some((first.clone(), "Sam".to_string())));
    assert_eq!(by_of(&found, "b.txt").map(|commit| (commit.oid, commit.author)), Some((second.clone(), "Kim".to_string())));
    assert_eq!(by_of(&found, "c.txt").map(|commit| commit.oid), Some(second.clone()), "the newest of the two that changed it");
}

#[test]
fn a_unit_separator_in_the_name_of_the_author_is_part_of_the_name_that_a_conflict_is_told_with() {
    let Some(place) = Place::new("probe_author_mark") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\ntwo\nthree\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "a.txt", "one\nTWO branch\nthree\n");
    save_at(&place, &repo, "Lena", 2_000, "On the branch");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "a.txt", "one\nTWO main\nthree\n");
    // A name with a time between two marks: what follows the name is not what a stranger's name says.
    let name = "Mo\u{1f}1700000000\u{1f}Kay";
    let main = save_at(&place, &repo, name, 3_000, "On main");
    place.git(&repo, &["checkout", "-q", "feat"]);
    let by = by_of(&probe(&repo, "main").unwrap(), "a.txt").expect("main changed the file");
    assert_eq!((by.oid.as_str(), by.author.as_str(), by.subject.as_str(), by.time), (main.as_str(), name, "On main", 3_000));
}

#[test]
fn a_file_that_is_not_text_a_deleted_file_and_a_rename_each_count_one_place() {
    let Some(place) = Place::new("probe_kinds") else { return };
    let repo = place.repo("p");
    place.write(&repo, "r.txt", "r\n");
    place.write(&repo, "gone.txt", "x\n");
    place.write(&repo, "bin.dat", "\0\u{1}\u{2}base");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.git(&repo, &["mv", "r.txt", "rf.txt"]);
    place.git(&repo, &["rm", "-q", "gone.txt"]);
    place.write(&repo, "bin.dat", "\0\u{1}\u{2}feat");
    save_at(&place, &repo, "Lena", 2_000, "On the branch");
    place.git(&repo, &["checkout", "-q", "main"]);
    place.git(&repo, &["mv", "r.txt", "rm.txt"]);
    place.write(&repo, "gone.txt", "edited\n");
    place.write(&repo, "bin.dat", "\0\u{1}\u{2}main");
    let main = save_at(&place, &repo, "Sam", 3_000, "On main");
    place.git(&repo, &["checkout", "-q", "feat"]);
    let found = probe(&repo, "main").unwrap();
    // Not text: no markers in it. Deleted on one side, changed on the other: no markers. One file renamed to two names: the old name is not in
    // the result at all, and the two new ones have no markers.
    let paths = ["bin.dat", "gone.txt", "r.txt", "rf.txt", "rm.txt"].map(|path| (path.to_string(), 1)).to_vec();
    assert_eq!(clashes(&found), (paths, 5, false));
    for path in ["bin.dat", "gone.txt", "r.txt", "rm.txt"] {
        assert_eq!(by_of(&found, path).map(|commit| commit.oid), Some(main.clone()), "{path}");
    }
    assert_eq!(by_of(&found, "rf.txt"), None, "main never touched the name that the branch gave");
}

#[test]
fn more_files_than_the_cap_are_many_and_only_the_first_twenty_are_read() {
    let Some(place) = Place::new("probe_many") else { return };
    let repo = place.repo("p");
    let names: Vec<String> = (1..=25).map(|number| format!("f{number:02}.txt")).collect();
    let files: Vec<(&str, &str, &str, &str)> = names.iter().map(|name| (name.as_str(), "a\nb\nc\n", "a\nbranch\nc\n", "a\nmain\nc\n")).collect();
    two_sides(&place, &repo, &files);
    let found = probe(&repo, "main").unwrap();
    let (paths, hunks, many) = clashes(&found);
    assert_eq!((paths.len(), hunks, many), (20, 20, true));
    assert_eq!((paths[0].0.as_str(), paths[19].0.as_str()), ("f01.txt", "f20.txt"));
    assert_eq!(found.line(), "many conflicts with main");
    assert!(by_of(&found, "f20.txt").is_some());
}

#[test]
fn exactly_the_cap_is_not_many() {
    let Some(place) = Place::new("probe_cap") else { return };
    let repo = place.repo("p");
    let names: Vec<String> = (1..=20).map(|number| format!("f{number:02}.txt")).collect();
    let files: Vec<(&str, &str, &str, &str)> = names.iter().map(|name| (name.as_str(), "a\nb\nc\n", "a\nbranch\nc\n", "a\nmain\nc\n")).collect();
    two_sides(&place, &repo, &files);
    let found = probe(&repo, "main").unwrap();
    let (paths, hunks, many) = clashes(&found);
    assert_eq!((paths.len(), hunks, many), (20, 20, false));
    assert_eq!(found.line(), "20 conflicts with main");
}

#[cfg(unix)]
#[test]
fn the_probe_writes_no_object_into_the_repository_and_leaves_no_folder_of_its_own() {
    let Some(place) = Place::new("probe_quarantine") else { return };
    let repo = place.repo("p");
    let start = twenty("line 3", "line 17");
    two_sides(&place, &repo, &[("two.txt", &start, &twenty("3 branch", "17 branch"), &twenty("3 main", "17 main")), ("clean.txt", "1\n", "1\nbranch\n", "1\n"), ("other.txt", "1\n", "1\n", "1\nmain\n")]);
    let objects = |place: &Place| {
        place.git(&repo, &["count-objects", "-v"]).lines().filter(|line| line.starts_with("count:") || line.starts_with("in-pack:")).collect::<Vec<_>>().join(" ")
    };
    let before = objects(&place);
    // A git that tells where the merge was made, and then is git.
    let real = disk::git().unwrap();
    let script = format!("case \"$*\" in *merge-tree*) echo \"$GIT_OBJECT_DIRECTORY\" >> \"$0.seen\";; esac\nexec '{}' \"$@\"", real.display());
    let program = stand_in(&place, "watching-git", &script);
    let found = probe_with(&program, &repo, "main", Duration::from_secs(120)).unwrap();
    assert_eq!(clashes(&found).1, 2);
    assert_eq!(objects(&place), before, "what the merge wrote went into the quarantine");
    let seen = std::fs::read_to_string(place.dir.join("watching-git.seen")).unwrap();
    let folder = seen.trim();
    assert!(folder.contains("cursio-probe-"), "{folder}");
    assert!(!Path::new(folder).exists(), "and the quarantine is gone");
    // The check is worth something only if the merge does write when it is not told where: it does.
    let said = place.raw(&repo, &["merge-tree", "--write-tree", "--no-messages", "HEAD", "main"]);
    assert_eq!(said.status.code(), Some(1));
    assert_ne!(objects(&place), before, "a merge with no quarantine leaves its objects behind");
}

#[cfg(unix)]
#[test]
fn a_probe_that_cannot_say_who_changed_a_file_still_says_what_clashes() {
    let Some(place) = Place::new("probe_nolog") else { return };
    let repo = place.repo("p");
    two_sides(&place, &repo, &[("a.txt", "one\ntwo\nthree\n", "one\nTWO branch\nthree\n", "one\nTWO main\nthree\n")]);
    let real = disk::git().unwrap();
    let script = format!("for word in \"$@\"; do [ \"$word\" = log ] && exit 1; done\nexec '{}' \"$@\"", real.display());
    let program = stand_in(&place, "no-log-git", &script);
    let found = probe_with(&program, &repo, "main", Duration::from_secs(120)).unwrap();
    assert_eq!(clashes(&found), (vec![("a.txt".to_string(), 1)], 1, false));
    assert_eq!(by_of(&found, "a.txt"), None);
}

#[test]
fn a_person_with_another_way_of_writing_conflicts_gets_the_same_count() {
    let Some(place) = Place::new("probe_style") else { return };
    let repo = place.repo("p");
    let start = twenty("line 3", "line 17");
    two_sides(&place, &repo, &[("two.txt", &start, &twenty("3 branch", "17 branch"), &twenty("3 main", "17 main"))]);
    for style in ["diff3", "zdiff3", "merge"] {
        place.git(&repo, &["config", "--global", "merge.conflictStyle", style]);
        assert_eq!(clashes(&probe(&repo, "main").unwrap()), (vec![("two.txt".to_string(), 2)], 2, false), "{style}");
    }
}

#[cfg(unix)]
#[test]
fn a_project_in_a_folder_with_a_colon_in_its_name_is_probed() {
    let Some(place) = Place::new("probe_colon") else { return };
    let repo = place.repo("a:b \"c\"");
    two_sides(&place, &repo, &[("a.txt", "one\ntwo\nthree\n", "one\nTWO branch\nthree\n", "one\nTWO main\nthree\n")]);
    assert_eq!(clashes(&probe(&repo, "main").unwrap()), (vec![("a.txt".to_string(), 1)], 1, false));
}

#[test]
fn a_linked_worktree_is_probed_against_the_objects_that_all_its_folders_share() {
    let Some(place) = Place::new("probe_linked") else { return };
    let repo = place.repo("p");
    two_sides(&place, &repo, &[("a.txt", "one\ntwo\nthree\n", "one\nTWO branch\nthree\n", "one\nTWO main\nthree\n")]);
    let linked = place.dir.join("linked");
    place.git(&repo, &["worktree", "add", "-q", &linked.display().to_string(), "-b", "feat2", "feat"]);
    assert_eq!(clashes(&probe(&linked, "main").unwrap()), (vec![("a.txt".to_string(), 1)], 1, false));
}

#[test]
fn a_repository_that_borrows_its_objects_from_another_is_probed() {
    let Some(place) = Place::new("probe_shared") else { return };
    let repo = place.repo("p");
    two_sides(&place, &repo, &[("a.txt", "one\ntwo\nthree\n", "one\nTWO branch\nthree\n", "one\nTWO main\nthree\n")]);
    place.git(&place.dir, &["clone", "-q", "--shared", &repo.display().to_string(), "shared"]);
    let shared = place.dir.join("shared");
    assert!(shared.join(".git/objects/info/alternates").exists());
    place.git(&shared, &["checkout", "-q", "-b", "mine", "origin/feat"]);
    assert_eq!(clashes(&probe(&shared, "origin/main").unwrap()), (vec![("a.txt".to_string(), 1)], 1, false));
}

#[test]
fn a_folder_inside_the_project_is_asked_about_the_whole_of_it() {
    let Some(place) = Place::new("probe_subfolder") else { return };
    let repo = place.repo("p");
    let (_, main) = two_sides(&place, &repo, &[("sub/a.txt", "one\ntwo\nthree\n", "one\nTWO branch\nthree\n", "one\nTWO main\nthree\n")]);
    let found = probe(&repo.join("sub"), "main").unwrap();
    assert_eq!(clashes(&found), (vec![("sub/a.txt".to_string(), 1)], 1, false));
    assert_eq!(by_of(&found, "sub/a.txt").map(|commit| commit.oid), Some(main));
}

#[test]
fn two_histories_with_nothing_in_common_cannot_be_told() {
    let Some(place) = Place::new("probe_unrelated") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    place.git(&repo, &["checkout", "-q", "--orphan", "other"]);
    place.git(&repo, &["rm", "-q", "-rf", "."]);
    place.write(&repo, "b.txt", "other\n");
    save_at(&place, &repo, "Lena", 2_000, "Other start");
    assert_eq!(probe(&repo, "main").unwrap(), Probe::Unknown { base: "main".into() });
}

#[test]
fn a_question_that_is_wrong_is_an_error_and_not_an_unknown() {
    let Some(place) = Place::new("probe_wrong") else { return };
    let repo = place.repo("p");
    assert!(matches!(probe(&repo, "main"), Err(Error::Failed { .. })), "no commit yet");
    place.write(&repo, "a.txt", "one\n");
    save_at(&place, &repo, "Sam", 1_000, "Start");
    for bad in ["", "--all", "-n1", "a b", "main..x", "x@{1}", "x/"] {
        assert!(matches!(probe(&repo, bad), Err(Error::BadName { .. })), "{bad:?}");
    }
    match probe(&repo, "nosuch") {
        Err(Error::Failed { output, .. }) => assert!(output.starts_with("fatal: ") && output.contains("unknown revision") && !output.contains('\n'), "{output}"),
        other => panic!("{other:?}"),
    }
    let plain = place.dir.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(probe(&plain, "main"), Err(Error::NotARepo));
    assert_eq!(probe(&place.dir.join("missing"), "main"), Err(Error::NotARepo));
}

// ---- through the command line --------------------------------------------------------------

fn cli(repo: &Path, words: &[&str]) -> (i32, String, String) {
    let root = repo.display().to_string();
    let mut all = vec!["--root", root.as_str()];
    all.extend_from_slice(words);
    super::super::cli::answer(&all.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_probe_is_said_as_json_to_a_program_and_as_lines_to_a_person() {
    let Some(place) = Place::new("probe_cli") else { return };
    let repo = place.repo("p");
    let start = twenty("line 3", "line 17");
    two_sides(&place, &repo, &[("two.txt", &start, &twenty("3 branch", "17 branch"), &twenty("3 main", "17 main")), ("one.txt", "x\n", "x branch\n", "x main\n")]);
    let (code, out, err) = cli(&repo, &["probe", "--json"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out.lines().count(), 1, "{out:?}");
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((said["ok"].as_bool(), said["probe"]["state"].as_str(), said["probe"]["hunks"].as_u64()), (Some(true), Some("conflicts"), Some(3)));
    assert_eq!((said["probe"]["base"].as_str(), said["probe"]["files"][0]["path"].as_str(), said["probe"]["files"][0]["by"]["author"].as_str()), (Some("main"), Some("one.txt"), Some("Sam")));
    let back: Probe = serde_json::from_value(said["probe"].clone()).unwrap();
    assert_eq!(back, probe(&repo, "main").unwrap(), "what a program is told comes back as the types of `gitops`");
    let (code, out, err) = cli(&repo, &["probe"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let short = |path: &str| by_of(&back, path).unwrap().short;
    let expected = format!(
        "3 conflicts with main\n  one.txt: 1 hunk, last changed by Sam in {}: On main\n  two.txt: 2 hunks, last changed by Sam in {}: On main\n",
        short("one.txt"),
        short("two.txt")
    );
    assert_eq!(out, expected);
    // Clean, against another base that is named.
    place.git(&repo, &["branch", "release", "feat"]);
    let (code, out, err) = cli(&repo, &["probe", "--base", "release"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "merges cleanly with release\n", ""));
    let (code, out, _) = cli(&repo, &["probe", "--base=release", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["probe"], serde_json::json!({"state": "clean", "base": "release"}));
}

#[test]
fn a_probe_that_cannot_be_asked_for_says_how_and_a_missing_base_is_a_failure() {
    let Some(place) = Place::new("probe_cli_wrong") else { return };
    let repo = place.repo("p");
    two_sides(&place, &repo, &[("a.txt", "1\n", "1\nbranch\n", "1\nmain\n")]);
    let (code, out, err) = cli(&repo, &["probe", "a.txt"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("probe: it names no files"), "{err}");
    let (code, out, err) = cli(&repo, &["probe", "--base", "nosuch", "--json"]);
    assert_eq!((code, err.as_str()), (1, ""));
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((said["ok"].as_bool(), said["error"]["kind"].as_str()), (Some(false), Some("failed")));
    place.git(&repo, &["branch", "-m", "main", "trunk"]);
    let (code, _, err) = cli(&repo, &["probe"]);
    assert_eq!(code, 2);
    assert!(err.contains("probe: this branch has no base to tell"), "{err}");
}

#[test]
fn a_probe_that_could_not_be_told_says_so_to_a_person() {
    let text = super::super::cli::probe_text(&Probe::Unknown { base: "main".into() });
    assert_eq!(text, "cannot tell whether it conflicts with main\n");
    let many = Probe::Conflicts { base: "main".into(), files: vec![Clash { path: "a\u{1b}[31m.txt".into(), hunks: 1, by: Some(commit_of("Sam\tT")), sides: Vec::new() }], hunks: 1, many: true };
    assert_eq!(super::super::cli::probe_text(&many), "many conflicts with main\n  a.txt: 1 hunk, last changed by Sam T in 3333333: Rotate keys\n  and more files than the 1 that were read\n");
}

// ---- how long ------------------------------------------------------------------------------

/// Not run with the others: how long a probe takes in a repository that `big_repo.py` made
/// (a script of the study `research10_branch_card`), with the time it is given and with a minute. `CURSIO_PROBE_REPO` is the folder, on the
/// branch, and `CURSIO_PROBE_BASE` the base (`main`). Run with `cargo test ... how_long_the_probe -- --ignored --nocapture`.
#[test]
#[ignore = "measures a repository that big_repo.py made: CURSIO_PROBE_REPO=DIR [CURSIO_PROBE_BASE=main]"]
fn how_long_the_probe_takes_in_a_big_repository() {
    let Ok(dir) = std::env::var("CURSIO_PROBE_REPO") else { return };
    let base = std::env::var("CURSIO_PROBE_BASE").unwrap_or_else(|_| "main".to_string());
    let program = disk::git().unwrap();
    for patience in [DEADLINE, Duration::from_secs(60)] {
        let began = Instant::now();
        let found = probe_with(&program, Path::new(&dir), &base, patience).unwrap();
        println!("PROBE given {patience:?}: {} in {:?}", found.line(), began.elapsed());
    }
}
