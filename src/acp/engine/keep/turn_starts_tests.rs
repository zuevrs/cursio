//! What the git of one turn costs, from the snapshot that is made when the turn begins to the row that says how many files the turn changed (b1603). Each question of
//! git is a program that is started (15 to 45 ms where a Mac has one that watches it), and what the agent asks for its first tool waits for the start's. `start_of` and `end_of` are the work of the
//! engine's thread, so what they ask is what a turn asks. The starts are counted by what `checkpoint::starts` writes down (the word of each, in the order of the calls, by the
//! folder), so the numbers are the same on every machine, which a clock is not.
//!
//! A turn in a repository and a turn in a folder that is none (it has a store of Cursio's own: no HEAD, and it has to be told what it ignores) are counted in the second turn that the
//! folder has, the one that finds everything made. The store's turn asks git once more than the repository's, at the start and at the end: what the store ignores. Real git runs, in
//! folders of their own; the tests are skipped where there is none. The counts were (8, 9) for both before the open asked for HEAD with the folder's top and a later start went on from
//! the number and the tree that this process kept (G09).

use super::*;
use crate::checkpoint::starts;
use crate::testkit::scratch::Scratch;

/// How long the files of a turn age before its end looks at them: more than the 100 ms in which a write can still look like another (`checkpoint::Looks`), as the files of a turn in a Thread
/// that has been going are (its end comes a round trip of the model after the agent's last write). An end that looked sooner would find files that it cannot tell from files that are written
/// again, would keep no tree, and the next start would ask git for the tree again: 6 calls where the pin says 4, on a machine that starts git in a few milliseconds.
const AGED: std::time::Duration = std::time::Duration::from_millis(250);

/// A folder with three files in it, taken away when the test is done: a repository with one commit (`repository`), or none.
struct Folder {
    _place: Scratch,
    dir: PathBuf,
}

/// Runs git in `dir` and fails with what git said where it did not do what it was asked.
fn git(dir: &Path, args: &[&str]) {
    let mut command = std::process::Command::new(crate::disk::git().expect("git"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().expect("git ran");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
}

impl Folder {
    /// None where there is no git.
    fn of(name: &str, repository: bool) -> Option<Folder> {
        crate::disk::git()?;
        let place = Scratch::new(name);
        let dir = crate::os_fs::canonical(place.create()).unwrap();
        if repository {
            git(&dir, &["init", "-q"]);
            git(&dir, &["config", "core.autocrlf", "false"]);
        }
        std::fs::create_dir_all(dir.join("src")).unwrap();
        for (path, text) in [("a.txt", "one\n"), ("b.txt", "two\n"), ("src/c.rs", "fn c() {}\n")] {
            std::fs::write(dir.join(path), text).unwrap();
        }
        if repository {
            git(&dir, &["add", "-A"]);
            git(&dir, &["commit", "-q", "-m", "first"]);
        }
        Some(Folder { _place: place, dir })
    }
}

/// What git was asked at the start and at the end of one turn, and how many files the end said the turn changed.
struct Turn {
    at_start: Vec<String>,
    at_end: Vec<String>,
    changed: usize,
}

/// One turn as the engine's thread makes it: the snapshot of the start, what `work` does to the folder (the agent), and the snapshot of the end.
fn turn_in(folder: &Folder, work: impl FnOnce(&Path)) -> Turn {
    let (scope, limits) = ("chat-turn-starts", Limits::default());
    starts::take(&folder.dir);
    let start = start_of(scope, &folder.dir, &limits).unwrap().expect("a checkpoint at the start");
    let at_start = starts::take(&folder.dir);
    work(&folder.dir);
    std::thread::sleep(AGED);
    let ended = end_of(scope, &folder.dir, &limits, &start).unwrap();
    let at_end = starts::take(&folder.dir);
    let (turn, changed) = ended.expect("the end of the turn that began");
    assert_eq!(turn, start.turn, "the end is of the turn whose start was kept");
    Turn { at_start, at_end, changed }
}

/// The agent changes one file and makes another: two files that the turn changed.
fn edits(n: u32) -> impl FnOnce(&Path) {
    move |dir| {
        std::fs::write(dir.join("a.txt"), format!("one, and what the agent wrote in turn {n}\n")).unwrap();
        std::fs::write(dir.join(format!("made{n}.txt")), "new\n").unwrap();
    }
}

fn count(asked: &[String], word: &str) -> usize {
    asked.iter().filter(|asked| asked.as_str() == word).count()
}

#[test]
fn a_turn_in_a_repository_starts_git_four_times_at_its_start_and_eight_at_its_end() {
    let Some(folder) = Folder::of("turn-starts-repo", true) else {
        println!("SKIPPED: git is not here");
        return;
    };
    // The first turn is not counted: the second is a turn of a Thread that has been going. The files of the first are aged when its end looks at them (`AGED`), so that its tree is kept.
    turn_in(&folder, edits(1));
    let turn = turn_in(&folder, edits(2));
    assert_eq!(turn.changed, 2, "the file that was changed and the one that was made");
    println!("a turn in a repository asked git {} times at its start and {} at its end: {:?}, then {:?}", turn.at_start.len(), turn.at_end.len(), turn.at_start, turn.at_end);
    // Moved from (8, 9) on purpose (G09): HEAD comes with the folder's top, and the start of a later turn has the number from the checkpoint made last and the tree of a folder that looks as it did.
    assert_eq!(
        (turn.at_start.len(), turn.at_end.len()),
        (4, 8),
        "the start: the folder's top with HEAD (open), the list of the files, commit-tree, update-ref (the number and the tree are those that this process made last); the end: the folder's top, the refs of \
         the scope (which turn is open), the list of the files, add, write-tree (the turn changed files), commit-tree, update-ref, and the one diff-tree that tells what the turn changed: {:?}, then {:?}",
        turn.at_start,
        turn.at_end
    );
    assert_eq!(count(&turn.at_end, "rev-parse"), 1, "the folder's top, with HEAD in the same question: {:?}", turn.at_end);
    assert_eq!(count(&turn.at_end, "diff-tree"), 1, "{:?}", turn.at_end);
    assert_eq!(count(&turn.at_end, "for-each-ref"), 1, "{:?}", turn.at_end);
}

#[test]
fn a_turn_in_a_folder_that_is_no_repository_starts_git_once_more_than_one_in_a_repository() {
    let Some(folder) = Folder::of("turn-starts-store", false) else {
        println!("SKIPPED: git is not here");
        return;
    };
    // The first turn makes the folder's store, and is not counted. The files of the first are aged when its end looks at them (`AGED`), so that its tree is kept.
    turn_in(&folder, edits(1));
    let turn = turn_in(&folder, edits(2));
    assert_eq!(turn.changed, 2, "the file that was changed and the one that was made");
    println!("a turn in a folder with no git asked git {} times at its start and {} at its end: {:?}, then {:?}", turn.at_start.len(), turn.at_end.len(), turn.at_start, turn.at_end);
    // Moved from (8, 9) on purpose (G09): the start of a later turn has the number from the checkpoint made last and the tree of a folder that looks as it did.
    assert_eq!(
        (turn.at_start.len(), turn.at_end.len()),
        (5, 9),
        "the start: open (which finds no repository), the files that the store ignores, the files, commit-tree, update-ref (the number and the tree are those that this process made last); the end: open, \
         the refs of the scope (which turn is open), the files that the store ignores, the files, add, write-tree, commit-tree, update-ref, and the one diff-tree: {:?}, then {:?}",
        turn.at_start,
        turn.at_end
    );
    assert_eq!(count(&turn.at_start, "ls-files"), 2, "what the store ignores, and the files of the folder: {:?}", turn.at_start);
    assert_eq!(count(&turn.at_end, "rev-parse"), 1, "a store has no HEAD to ask for: {:?}", turn.at_end);
    assert_eq!(count(&turn.at_end, "diff-tree"), 1, "{:?}", turn.at_end);
}

#[test]
fn a_turn_that_renames_a_file_and_deletes_another_is_still_told_with_its_rename() {
    let Some(folder) = Folder::of("turn-starts-rename", true) else {
        println!("SKIPPED: git is not here");
        return;
    };
    turn_in(&folder, edits(1));
    // Taking a file away is the one change that costs a second look at the diff (a rename is a file that is gone and one that is new): `-M` finds the pair, and the file that is
    // only gone is the second change. A diff that was read once without it would say three.
    let turn = turn_in(&folder, |dir| {
        std::fs::rename(dir.join("b.txt"), dir.join("renamed.txt")).unwrap();
        std::fs::remove_file(dir.join("src").join("c.rs")).unwrap();
    });
    assert_eq!(turn.changed, 2, "b.txt became renamed.txt (one), and src/c.rs is gone (two): {:?}", turn.at_end);
    assert_eq!(count(&turn.at_end, "diff-tree"), 2, "the diff without renames finds a file that is gone, and the one with them says what it was renamed to: {:?}", turn.at_end);
}
