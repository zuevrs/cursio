//! What `.gitignore` keeps out of git: the build folders of every shape (b691). `/target` is the one that cargo makes. The build shapes are given a folder of their
//! own (`--target-dir target-headless`, `target-default`, ... at the top of the repository, the way builds of different shapes are alternated), and a `git add -A`
//! took 715 files of one of them into a commit (`fe7e0c62`, found by the pack `pack_round_guards`). The names are asked of git itself, in a repository made for the
//! test with the real `.gitignore` copied into it, so that a pattern that reads right and does not work (a missing slash, a pattern for folders met by a file) is a
//! red: `git check-ignore` for the names, and `git add -A --dry-run` for what a commit would take of folders that really have files in them.
//!
//! The folder of the workshop is kept out the same way (`fix296_workshop_words_out_of_the_repo`, c3): the workshop stands above the checkout, and a copy that is put inside by hand is never the
//! repository's. The pattern is for the top of the repository only, so a folder of that name deeper down is still the repository's to keep.

use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `git ARGS` in `repo`, reading none of the settings of whoever runs the test and none of the variables that would point it at another repository.
fn git(binary: &Path, repo: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(binary);
    crate::testkit::git::hermetic(&mut command);
    command
        .arg("-C")
        .arg(repo)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git runs")
}

/// Whether git says that `path` is ignored: `check-ignore -q` answers 0 for a name that is and 1 for one that is not, and anything else is a fault of the test.
fn ignored(binary: &Path, repo: &Path, path: &str) -> bool {
    let ran = git(binary, repo, &["check-ignore", "-q", "--", path]);
    match ran.status.code() {
        Some(0) => true,
        Some(1) => false,
        other => panic!("git check-ignore {path} answered {other:?}: {}", String::from_utf8_lossy(&ran.stderr)),
    }
}

/// The `.gitignore` of the repository, which is the folder of `Cargo.toml`.
fn real_gitignore() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".gitignore");
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("cannot read {}: {why}", path.display()))
}

#[test]
fn the_build_folders_of_every_shape_are_ignored_and_the_names_that_only_look_like_them_are_not() {
    let Some(binary) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let keep = Scratch::new("gitignore");
    let repo = keep.create().to_path_buf();
    assert!(git(&binary, &repo, &["init", "-q"]).status.success(), "a repository for the test");
    std::fs::write(repo.join(".gitignore"), real_gitignore()).expect("the real .gitignore, copied");
    // The names that a build leaves, in the folders that its shapes are given: none of them is the repository's to keep.
    for path in [
        "target/release/cursio",
        "target-headless/release/x",
        "target-default/x",
        "target-offscreen/release/deps/libcursio.rlib",
        "target-bundle-r160/Cursio.app/Contents/MacOS/cursio",
    ] {
        assert!(ignored(&binary, &repo, path), "{path} is a build and git must ignore it");
    }
    // What only has a name like it is kept: the pattern is for folders at the top of the repository, as `/target` is.
    for path in ["src/target-notes/x", "docs/target/x", "target-notes.md", "targets.txt"] {
        assert!(!ignored(&binary, &repo, path), "{path} is not a build folder and git must not ignore it");
    }
    // The folder of the workshop at the top of the repository is not the repository's, and one of its name that lies deeper down is.
    for path in [".par/tools/x", ".par/wt/y/src/main.rs"] {
        assert!(ignored(&binary, &repo, path), "{path} is the workshop's and git must ignore it");
    }
    assert!(!ignored(&binary, &repo, "docs/.par/x"), "a folder of that name that is not at the top is not the workshop's and git must not ignore it");
    // And as a commit meets it: folders that really have files in them, and `git add -A` taking what is left.
    for path in ["target/release/a", "target-headless/release/b", "target-default/c", ".par/tools/z", "src/target-notes/d", "target-notes.md"] {
        let file = repo.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        std::fs::write(file, "x").expect("a file");
    }
    let ran = git(&binary, &repo, &["add", "-A", "--dry-run"]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let mut taken: Vec<String> =
        String::from_utf8_lossy(&ran.stdout).lines().filter_map(|line| line.strip_prefix("add '")?.strip_suffix('\'')).map(str::to_string).collect();
    taken.sort();
    assert_eq!(taken, [".gitignore", "src/target-notes/d", "target-notes.md"], "`git add -A` takes what is the repository's and nothing of a build");
}
