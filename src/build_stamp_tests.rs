//! The id that `build.rs` stamps a build with (`release/stamp.rs`, which `build.rs` includes and this file includes too), asked of a repository that the test makes,
//! with a worktree beside it. A tree that nothing was changed in is its commit, in a worktree as in the checkout; what git counts as a change makes it
//! `+` and seven digits, and a file that git ignores does not; and cargo is told to watch a file that a commit in the worktree changes. The worktree is
//! the place that matters: its `.git` is a file, so `.git/HEAD`, `.git/refs` and `.git/packed-refs`, which were the files that were watched, are not
//! there, and a build that was made with changes and then committed went on saying the id of the changes (17 digits) for a tree that had none.
//!
//! And what `build.rs` tells cargo to watch, read as text. The script is a program of its own that no test of this crate can run, so what matters about its
//! lists is pinned where they are written, as the other tests that read a file of the package do (`include_str!`).

use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../release/stamp.rs"]
mod stamp;

/// Git, with the identity of the test and none of the settings of whoever runs it, asked something in `dir`: what it printed, trimmed.
fn git_in(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    crate::testkit::git::hermetic(&mut command);
    let out = command
        .args(["-c", "user.name=Cursio", "-c", "user.email=c@example.invalid", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?} in {}: {}", dir.display(), String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// What is in the files that are watched, one entry for each (none for a folder, which has no words of its own).
fn words_of(watched: &[PathBuf]) -> Vec<Option<Vec<u8>>> {
    watched.iter().map(|path| std::fs::read(path).ok()).collect()
}

#[test]
fn a_worktree_that_nothing_was_changed_in_is_its_commit_what_git_counts_as_a_change_is_a_hash_and_a_commit_of_the_worktree_is_watched() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("SKIPPED: git is not on the PATH");
        return;
    }
    let scratch = Scratch::new("build-stamp");
    let main = scratch.create().join("main");
    let tree = scratch.path().join("tree");
    std::fs::create_dir_all(&main).unwrap();
    git_in(&main, &["init", "-q"]);
    std::fs::write(main.join(".gitignore"), "ignored/\n*.log\n").unwrap();
    std::fs::write(main.join("a.txt"), "one\n").unwrap();
    git_in(&main, &["add", "-A"]);
    git_in(&main, &["commit", "-q", "-m", "first"]);
    git_in(&main, &["worktree", "add", "-q", "-b", "side", tree.to_str().unwrap()]);
    let head = git_in(&tree, &["rev-parse", "--short=9", "HEAD"]);
    assert_eq!(head.len(), 9, "{head}");

    // The place that matters: `.git` is a file here, and the three paths that were watched before are none of them.
    assert!(tree.join(".git").is_file(), "a worktree has a file for `.git`");
    for before in [".git/HEAD", ".git/refs", ".git/packed-refs"] {
        assert!(!tree.join(before).exists(), "{before} is not in a worktree");
    }

    // Nothing was changed: the nine digits of the commit.
    assert_eq!(stamp::id(&tree), head);

    // A file that is ignored (a log, a folder of builds) is no change.
    std::fs::create_dir_all(tree.join("ignored")).unwrap();
    std::fs::write(tree.join("ignored").join("x"), "x\n").unwrap();
    std::fs::write(tree.join("run.log"), "x\n").unwrap();
    assert_eq!(stamp::id(&tree), head, "a file that is ignored is not a change");

    // A file of the commit that is changed: `+` and seven digits, the same for the same change and another for another.
    std::fs::write(tree.join("a.txt"), "two\n").unwrap();
    let two = stamp::id(&tree);
    assert!(two.starts_with(&format!("{head}+")) && two.len() == 17 && two[10..].chars().all(|ch| ch.is_ascii_hexdigit()), "{two}");
    std::fs::write(tree.join("a.txt"), "three\n").unwrap();
    assert_ne!(stamp::id(&tree), two, "another change, another id");
    std::fs::write(tree.join("a.txt"), "two\n").unwrap();
    assert_eq!(stamp::id(&tree), two, "the same change, the same id");

    // A file that is new and not ignored is a change too: the change of `a.txt` is put back first, so that the new file is the only one.
    git_in(&tree, &["checkout", "--", "a.txt"]);
    std::fs::write(tree.join("new.txt"), "a\n").unwrap();
    let with_new = stamp::id(&tree);
    assert!(with_new.starts_with(&format!("{head}+")) && with_new.len() == 17 && with_new != two, "{with_new} {two}");
    std::fs::remove_file(tree.join("new.txt")).unwrap();

    // Nothing of it is left: the tree is its commit again, whatever was done to it.
    assert_eq!(stamp::id(&tree), head);

    // The files that cargo is told to watch are there, a commit of another branch (the checkout's) changes none of them, and a commit in the worktree changes one.
    let watched = stamp::watched(&tree);
    assert!(!watched.is_empty() && watched.iter().all(|path| path.exists()), "{watched:?}");
    let before = words_of(&watched);
    std::fs::write(main.join("a.txt"), "elsewhere\n").unwrap();
    git_in(&main, &["commit", "-q", "-a", "-m", "on the other branch"]);
    assert_eq!(words_of(&watched), before, "a commit of another branch is no reason to build again: {watched:?}");
    std::fs::write(tree.join("a.txt"), "four\n").unwrap();
    git_in(&tree, &["commit", "-q", "-a", "-m", "second"]);
    assert_ne!(words_of(&watched), before, "a commit in the worktree changes a file that cargo watches: {watched:?}");
    let second = git_in(&tree, &["rev-parse", "--short=9", "HEAD"]);
    assert_ne!(second, head);
    assert_eq!(stamp::id(&tree), second, "committed, the tree is clean and says its new commit");
}

/// The text of `build.rs`, as the package has it.
const BUILD_RS: &str = include_str!("../build.rs");

/// `build.rs` with its comment lines taken out, so that a pin reads what the script does and not what it says of itself.
fn code() -> String {
    BUILD_RS.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

/// One function of the script, from its name to the next function: the functions of `build.rs` start a line with `fn `.
fn body_of<'a>(code: &'a str, name: &str) -> &'a str {
    code.split("\nfn ").find(|part| part.starts_with(&format!("{name}("))).unwrap_or_else(|| panic!("build.rs has no `fn {name}` any more"))
}

/// The words in quotes of a list that the script declares as `const NAME: &[&str] = &[...];`, in the order they stand in.
fn list_of<'a>(code: &'a str, name: &str) -> Vec<&'a str> {
    let opening = format!("const {name}: &[&str] = &[");
    let from = code.find(&opening).unwrap_or_else(|| panic!("build.rs has no `{opening}` any more")) + opening.len();
    let to = code[from..].find("];").unwrap_or_else(|| panic!("the list {name} of build.rs does not end")) + from;
    code[from..to].split(',').map(|word| word.trim().trim_matches('"')).filter(|word| !word.is_empty()).collect()
}

/// A cache of builds that keys the units of the package on what the script watches took a window-only edit, made in a second checkout, for a change of every
/// unit of the build with no window, and an id that the environment says cannot change with the tree, so then the script watches none of the sources and none of git.
#[test]
fn a_build_that_is_told_its_id_watches_neither_the_sources_nor_git_and_one_that_asks_git_watches_what_it_did() {
    let code = code();

    // ONE function says whether the environment gives the id, and `main` asks it ONCE: the list that is watched, the files of git and the id that is stamped
    // all follow the same answer, so they cannot disagree about what a said id is.
    assert_eq!(code.matches("fn said_by_the_environment()").count(), 1, "build.rs has one function that says whether the environment gives the id");
    assert_eq!(code.matches(r#"env::var("CURSIO_BUILD")"#).count(), 1, "build.rs reads the id of the environment in one place");
    assert!(body_of(&code, "said_by_the_environment").contains(r#"env::var("CURSIO_BUILD")"#), "`said_by_the_environment` reads CURSIO_BUILD");
    let main = body_of(&code, "main");
    assert_eq!(main.matches("said_by_the_environment()").count(), 1, "`main` asks the environment once and chooses what to watch by that answer");
    assert!(main.contains("said.is_some()"), "`main` chooses what to watch by whether the id is said");
    assert!(main.contains("WATCHED_WHEN_SAID") && main.contains("WATCHED_WHEN_ASKED"), "`main` chooses between the two lists");
    // Whichever list it is: cargo is told that the script is made again when the id of the environment changes, and the compiler is told the id. The id is
    // made in `release/stamp.rs` now (the first test tries it on repositories), so what is pinned here is that the said one comes first and git is asked
    // only where it is not said: this line was `CURSIO_BUILD={}", id()` while the script made the id itself.
    assert!(main.contains(r#"println!("cargo:rerun-if-env-changed=CURSIO_BUILD");"#), "a said id that changes is no longer made again");
    assert!(
        main.contains(r#"println!("cargo:rustc-env=CURSIO_BUILD={}", said.unwrap_or_else(|| stamp::id(&root)));"#),
        "the compiler is no longer told the id that is said, or else the id that git gives"
    );

    let said = list_of(&code, "WATCHED_WHEN_SAID");
    assert!(said.iter().all(|path| !path.starts_with("src") && !path.starts_with(".git")), "a said id cannot change with the tree, so none of it is watched: {said:?}");
    assert_eq!(said, ["build.rs", "Cargo.toml", "Cargo.lock", "assets", "extensions"]);

    // The id that is asked of git follows the tree as it did, so that a build of a person's own is stamped again after an edit. The three paths of `.git` that
    // stood in this list are gone from it (in a worktree none of them is there: the first test shows it), and the files of git are the ones that
    // `stamp::watched` asks git for, only where the id is not said.
    let asked = list_of(&code, "WATCHED_WHEN_ASKED");
    assert_eq!(asked, ["build.rs", "Cargo.toml", "Cargo.lock", "src", "assets", "extensions"]);
    assert!(asked.iter().all(|path| !path.starts_with(".git")), "the paths of git are asked of git, never named: `.git` is a file in a worktree: {asked:?}");
    let not_said = main.find("if said.is_none()").expect("`main` watches the files of git only where the id is not said");
    assert!(main[not_said..].contains("stamp::watched(&root)"), "the files of git that are watched are the ones that `stamp::watched` names");
    assert!(!main[..not_said].contains("stamp::watched"), "a said id watches nothing of git: no file of it is named before the id is known not to be said");
}
