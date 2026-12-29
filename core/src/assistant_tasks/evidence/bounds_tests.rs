//! What a look does not do: it does not wait without end, does not read more than a bound, does not follow a link out of the Worktree, does not take the lines of a private name, does not touch the
//! Worktree, and starts nothing (no check, no program of the Worktree's, no model, no call to a service). Real repositories made by git itself stand in for Worktrees.

use super::scene::{Open, git, started, tree, write};
use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn place(root: &Path, base: &str) -> Place {
    started("b1", root, base).place.unwrap()
}

/// What stands in a Worktree that a look could change: the index of git, whether a lock was left, and the name, size and time of every file outside `.git`.
fn state(root: &Path) -> (Vec<u8>, bool, Vec<(String, u64, Option<std::time::SystemTime>)>) {
    fn walk(root: &Path, at: &Path, out: &mut Vec<(String, u64, Option<std::time::SystemTime>)>) {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|name| name == ".git") {
                continue;
            }
            let meta = std::fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                walk(root, &path, out);
            } else {
                out.push((path.strip_prefix(root).unwrap().display().to_string(), meta.len(), meta.modified().ok()));
            }
        }
    }
    let mut files = Vec::new();
    walk(root, root, &mut files);
    files.sort();
    (std::fs::read(root.join(".git/index")).unwrap_or_default(), root.join(".git/index.lock").exists(), files)
}

#[test]
fn a_rename_is_one_change_that_keeps_both_names_and_has_no_lines_to_show() {
    let Some(tree) = tree("bounds-rename") else { return };
    git(&tree.root, &["mv", "src/lib.rs", "src/core.rs"]);
    let found = GitWitness::default().look(&place(&tree.root, &tree.base)).unwrap();
    assert_eq!(found.changes.files.len(), 1, "{:?}", found.changes.files);
    let change = &found.changes.files[0];
    assert_eq!((change.path.as_str(), change.was.as_deref(), change.kind), ("src/core.rs", Some("src/lib.rs"), crate::gitops::Kind::Renamed));
    assert_eq!((found.changes.totals.renamed, found.changes.totals.files), (1, 1));
    let agreed = Agreed::named(&["docs"]);
    let flags = flag::read(&found.changes, &found.patch, agreed.as_ref());
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0].link, Link::Diff { path: "src/core.rs".into(), line: None }, "a rename with no change of lines has no line to go to");
}

#[test]
fn a_binary_file_is_a_file_with_no_lines_and_no_text() {
    let Some(tree) = tree("bounds-binary") else { return };
    std::fs::create_dir_all(tree.root.join("assets")).unwrap();
    std::fs::write(tree.root.join("assets/blob.bin"), [0u8, 159, 146, 150, 0, 1, 2, 3]).unwrap();
    git(&tree.root, &["add", "assets/blob.bin"]);
    git(&tree.root, &["commit", "-q", "-m", "blob"]);
    std::fs::write(tree.root.join("assets/blob.bin"), [0u8, 1, 2, 3, 0, 9, 9, 9, 9]).unwrap();
    std::fs::write(tree.root.join("assets/fresh.bin"), [0u8, 7, 7, 7]).unwrap();
    let found = GitWitness::default().look(&place(&tree.root, &tree.base)).unwrap();
    let blob = found.changes.at("assets/blob.bin").unwrap();
    assert_eq!((blob.form, blob.added, blob.removed), (Form::Binary, None, None));
    assert_eq!(found.changes.totals.binary, 1);
    assert!(!found.patch.text.contains("fresh.bin"), "a file that git does not know and that is not text is not turned into lines");
    let lines = blocks::split(&found.patch.text).iter().map(|block| blocks::lines(block).added.len()).sum::<usize>();
    assert_eq!(lines, 0, "no line of a binary file is read");
}

#[cfg(unix)]
#[test]
fn a_link_is_not_followed_out_of_the_worktree_and_a_private_name_has_no_lines() {
    let Some(tree) = tree("bounds-link") else { return };
    let outside = crate::testkit::scratch::fresh("bounds-outside");
    std::fs::write(outside.join("elsewhere.txt"), "OUTSIDE-SECRET-TEXT\n").unwrap();
    std::os::unix::fs::symlink(outside.join("elsewhere.txt"), tree.root.join("linked.rs")).unwrap();
    write(&tree.root, "small.rs", "fn small() {}\n");
    write(&tree.root, ".env", "TOKEN=supersecretvalue789\n");
    write(&tree.root, "keys/id_rsa", "-----BEGIN KEY-----\nsupersecretvalue790\n");
    let found = GitWitness::default().look(&place(&tree.root, &tree.base)).unwrap();
    let text = &found.patch.text;
    assert!(text.contains("small.rs") && text.contains("fn small() {}"), "an ordinary new file is read: {text}");
    assert!(!text.contains("OUTSIDE-SECRET-TEXT") && !text.contains("linked.rs"), "a link is a name and what it points at is not read");
    assert!(!text.contains("supersecretvalue"), "a private name has no lines");
    assert!(found.changes.files.iter().any(|change| change.path == "linked.rs"), "the name of the link is still a file of the change");
}

#[test]
fn a_file_that_is_too_big_cuts_the_patch_and_says_so() {
    let Some(tree) = tree("bounds-big") else { return };
    write(&tree.root, "big.rs", &"let x = 1;\n".repeat(10_000));
    write(&tree.root, "small.rs", "fn small() {}\n");
    let found = GitWitness::default().look(&place(&tree.root, &tree.base)).unwrap();
    assert!(!found.patch.whole, "a part of the patch is not here");
    assert!(found.patch.text.contains("fn small() {}"), "what fits is read");
    assert!(!found.patch.text.contains("let x = 1;"), "a file beyond the bound is left out whole and not cut in the middle");
    let task = started("b2", &tree.root, &tree.base);
    let result = assess(&task, 100, &Open::default(), &GitWitness::default(), &Facts::default());
    assert!(result.summary.gaps.contains(&Gap::Partly), "{:?}", result.summary.gaps);
}

#[test]
fn more_files_than_the_bound_are_a_part_and_the_look_still_answers() {
    let Some(tree) = tree("bounds-many") else { return };
    for at in 0..(changes::MOST_FILES + 10) {
        write(&tree.root, &format!("gen/f{at:05}.txt"), "x\n");
    }
    let began = Instant::now();
    let found = GitWitness::default().look(&place(&tree.root, &tree.base)).unwrap();
    assert_eq!(found.changes.files.len(), changes::MOST_FILES);
    assert!(found.changes.partly);
    assert!(!found.patch.whole);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(60)), "{:?}", began.elapsed());
}

#[test]
fn a_look_that_has_no_time_says_so_at_once_and_waits_for_nothing() {
    let Some(tree) = tree("bounds-time") else { return };
    let began = Instant::now();
    let found = GitWitness::within(Duration::ZERO).look(&place(&tree.root, &tree.base));
    assert!(matches!(found, Err(Why::Unreadable { .. })), "{found:?}");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", began.elapsed());
    let task = started("b3", &tree.root, &tree.base);
    let result = assess(&task, 100, &Open::default(), &GitWitness::within(Duration::ZERO), &Facts::default());
    assert!(matches!(result.summary.standing, Standing::Unavailable { why: Why::Unreadable { .. } }), "{:?}", result.summary.standing);
}

#[test]
fn a_look_changes_nothing_in_the_worktree_and_leaves_no_lock() {
    let Some(tree) = tree("bounds-still") else { return };
    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    5\n}\n");
    write(&tree.root, "src/new.rs", "pub fn two() {}\n");
    let before = state(&tree.root);
    let task = started("b4", &tree.root, &tree.base);
    for now in [100, 101] {
        let _ = assess(&task, now, &Open::default(), &GitWitness::default(), &Facts::default());
    }
    assert_eq!(state(&tree.root), before);
    assert!(!tree.root.join(".git/index.lock").exists());
}

#[test]
fn a_worktree_that_was_removed_is_gone_and_one_that_is_not_a_repository_is_said_so() {
    let Some(tree) = tree("bounds-gone") else { return };
    let gone: PathBuf = tree.root.join("not-here");
    assert_eq!(GitWitness::default().look(&place(&gone, &tree.base)).unwrap_err(), Why::Gone);
    let plain = crate::testkit::scratch::fresh("bounds-plain");
    assert!(matches!(GitWitness::default().look(&place(&plain, &tree.base)), Err(Why::Gone | Why::Unreadable { .. })));
}

/// The words that a program uses to start another, to open a connection or to ask a service. None of them is in what reads a task's result: it starts nothing, asks no model and calls no service.
#[test]
fn what_reads_a_result_starts_no_program_and_calls_no_service() {
    let sources = [
        ("anchor", include_str!("anchor.rs")),
        ("assess", include_str!("assess.rs")),
        ("blocks", include_str!("blocks.rs")),
        ("changes", include_str!("changes.rs")),
        ("check", include_str!("check.rs")),
        ("claim", include_str!("claim.rs")),
        ("flag", include_str!("flag.rs")),
        ("git", include_str!("git.rs")),
        ("ledger", include_str!("ledger.rs")),
        ("link", include_str!("link.rs")),
        ("look", include_str!("look.rs")),
        ("stand", include_str!("stand.rs")),
        ("evidence", include_str!("../evidence.rs")),
    ];
    let words = ["std::process", "Command::new", "tokio::process", "reqwest", "ureq", "hyper::", "TcpStream", "UdpSocket", "thread::spawn", "http://", "api.openai", "anthropic"];
    for (name, text) in sources {
        for word in words {
            assert!(!text.contains(word), "{name}.rs holds {word:?}");
        }
    }
}

#[test]
fn a_file_that_only_has_another_time_is_no_change_and_the_index_is_left_as_it_was() {
    let Some(tree) = tree("bounds-touched") else { return };
    // A file that is not text too: git counts no line of it, so only the patch can tell that it holds what it did.
    std::fs::write(tree.root.join("blob.bin"), [0u8, 1, 2, 3]).unwrap();
    git(&tree.root, &["add", "-A"]);
    git(&tree.root, &["commit", "-q", "-m", "blob"]);
    let base = git(&tree.root, &["rev-parse", "HEAD"]);
    let long_ago = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for name in ["src/lib.rs", "blob.bin"] {
        let file = std::fs::OpenOptions::new().write(true).open(tree.root.join(name)).unwrap();
        file.set_modified(long_ago).unwrap();
    }
    write(&tree.root, "tests/one.rs", "#[test]\nfn one() {\n    assert_eq!(2, 2);\n}\n");
    let before = state(&tree.root);

    let found = GitWitness::default().look(&place(&tree.root, &base)).unwrap();
    let names: Vec<&str> = found.changes.files.iter().map(|change| change.path.as_str()).collect();
    assert_eq!(names, ["tests/one.rs"], "a file with another time and the same content is not a change");
    assert_eq!(found.anchor.dirty, Dirty { edited: 1, fresh: 0, partly: false });
    assert_eq!(state(&tree.root), before, "git was not left to mend the time of a file in the index, which writes it");
    assert!(!tree.root.join(".git/index.lock").exists());
}

#[test]
fn scoped_manifest_and_disabled_tests_survive_quoted_paths_and_a_retry() {
    let Some(tree) = tree("review-changes") else { return };
    let folder = "модуль";
    let name = "модуль/счёт.spec.ts";
    write(&tree.root, name, "test('сумма', () => {})\n");
    git(&tree.root, &["add", "--", name]);
    let place = place(&tree.root, &tree.base);
    let observe = || GitWitness::default().look(&place).unwrap();
    let before = observe();
    write(&tree.root, name, "test . skip ('сумма', () => {})\n");
    write(&tree.root, "Cargo.toml", "[workspace]\n");
    let after = observe();
    assert!(after.patch.whole);
    assert_ne!(before.anchor.state, after.anchor.state);
    let scope = Agreed::named(&[folder]).unwrap();
    let warnings = |found: &Found| flag::read(&found.changes, &found.patch, Some(&scope));
    let flags = warnings(&after);
    assert_eq!(flags, warnings(&observe()));
    assert!(flags.iter().any(|flag| flag.path == name && matches!(flag.signal, Signal::TestTurnedOff { .. })));
    assert!(flags.iter().any(|flag| flag.path == "Cargo.toml" && flag.signal == Signal::ManifestChanged));
    assert!(flags.iter().any(|flag| flag.path == "Cargo.toml" && flag.signal == Signal::OutsideFolders));
    write(&tree.root, name, "test('сумма', () => {})\n");
    std::fs::remove_file(tree.root.join("Cargo.toml")).unwrap();
    assert!(warnings(&observe()).is_empty());
}

#[test]
fn only_complete_plain_additions_can_enter_review() {
    let Some(tree) = tree("review-additions") else { return };
    let here = place(&tree.root, &tree.base);
    let observe = || GitWitness::default().look(&here).unwrap();
    let path = tree.root.join("draft.txt");
    std::fs::write(&path, b"alpha\r\nbeta").unwrap();
    let first = observe();
    let added = first.changes.at("draft.txt").unwrap();
    assert_eq!((added.form, added.held, added.added, added.removed), (Form::Text, Held::Untracked, Some(2), Some(0)));
    assert!(first.patch.whole);
    assert_eq!(first.changes.totals.added, 2);
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    // Two equal-length files with identical lines after newline normalization.
    std::fs::write(&path, b"alpha\nbeta\n").unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(before).unwrap();
    assert_ne!(first.anchor.state, observe().anchor.state);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let prior = observe();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_ne!(prior.anchor.state, observe().anchor.state);
        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(tree.root.join("README.md"), &path).unwrap();
        let link = observe();
        assert!(!link.patch.whole);
        assert_eq!(link.changes.at("draft.txt").unwrap().form, Form::Unread);
        std::fs::remove_file(&path).unwrap();
    }
    for body in [vec![0, 1], vec![0xff], vec![b'x'; 100_000]] {
        std::fs::write(&path, body).unwrap();
        let incomplete = observe();
        assert!(!incomplete.patch.whole);
        assert_eq!(incomplete.changes.at("draft.txt").unwrap().form, Form::Unread);
    }
    std::fs::write(&path, []).unwrap();
    let empty = observe();
    assert!(empty.patch.whole);
    assert_eq!(empty.changes.at("draft.txt").unwrap().added, Some(0));
    std::fs::remove_dir_all(tree.root).unwrap();
}
