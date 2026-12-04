//! What the picker shows of a project that has a commit (`fix114`, q3). The first picker tests (`turn_pick_tests`) use a folder that was
//! committed to nothing, where a checkpoint has no parent at all, so they could not tell the picker from a reader that asks each checkpoint
//! "what changed against your parent". In a project that has a HEAD the parent is the project's HEAD of that moment (`checkpoint::commit`: the
//! commit of a checkpoint names HEAD, and not the checkpoint of the turn before), so such a reader would give every turn all that is not
//! committed yet, the first turn's files in each later turn. These tests say what the data is and what the picker shows, with a HEAD:
//!
//! - the parent of every checkpoint is the HEAD of its moment, and the reading "commit against its parent" is what the doc of `turn_pick`
//!   says it would be (the files of every turn so far);
//! - the picker reads a turn as the tree at its start against the tree at its end, so each turn is its own, whether the agent committed in
//!   the middle of it, the person committed between two turns, or nobody committed at all.

use super::*;
use crate::testkit::scratch::Scratch;
use std::path::Path;
use std::process::Command;

const SCOPE: &str = "chat-head";

/// What a person's own git says, with an identity and with nothing of their settings.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git is here"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

fn commit_all(dir: &Path, message: &str) -> String {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
    git(dir, &["rev-parse", "HEAD"])
}

/// A project with ONE commit, as a person's is: three files, committed. None where there is no git to make it with.
fn project_with_a_head(scratch: &Scratch) -> Option<&Path> {
    crate::disk::git()?;
    let dir = scratch.create();
    git(dir, &["init", "-q"]);
    write(dir, "a.txt", "1\n2\n3\n");
    write(dir, "b.txt", "b\n");
    write(dir, "c.txt", "c\n");
    commit_all(dir, "base");
    Some(dir)
}

/// One turn as the engine keeps it: a checkpoint, the work, a checkpoint.
fn turn(dir: &Path, work: impl FnOnce(&Path)) {
    crate::testkit::checkpoint::on_turn_start(SCOPE, dir).unwrap();
    work(dir);
    crate::testkit::checkpoint::on_turn_end(SCOPE, dir).unwrap();
}

fn turn_of(dir: &Path, n: u32) -> Turn {
    Turn { root: dir.to_path_buf(), scope: SCOPE.into(), n }
}

fn paths(read: &Read) -> Vec<&str> {
    read.files.iter().map(|file| file.change.path.as_str()).collect()
}

/// The parent of a commit, as git names it.
fn parent_of(dir: &Path, commit: &str) -> String {
    git(dir, &["rev-parse", &format!("{commit}^")])
}

/// The start and the end of turn `n`, as the store keeps them.
fn checkpoints_of(dir: &Path, n: u32) -> (checkpoint::Checkpoint, checkpoint::Checkpoint) {
    let turns = checkpoint::turns(dir, SCOPE).unwrap();
    let turn = turns.into_iter().find(|turn| turn.n == n).expect("the turn is kept");
    (turn.start.expect("it has a start"), turn.end.expect("it has an end"))
}

#[test]
fn with_a_head_and_no_commit_between_the_turns_each_turn_shows_its_own_files_though_every_checkpoint_has_the_same_parent() {
    let scratch = Scratch::new("turn-pick-head-plain");
    let Some(dir) = project_with_a_head(&scratch) else { return println!("SKIPPED: git is not here") };
    let head = git(dir, &["rev-parse", "HEAD"]);
    turn(dir, |dir| write(dir, "a.txt", "1\nTWO\n3\n"));
    turn(dir, |dir| write(dir, "b.txt", "b\nb2\n"));

    // What the data is: the parent of each of the four checkpoints is the project's HEAD, and none is the checkpoint before it.
    for n in [1, 2] {
        let (start, end) = checkpoints_of(dir, n);
        assert_eq!(parent_of(dir, &start.commit), head, "the start of turn {n} has the project's HEAD for its parent");
        assert_eq!(parent_of(dir, &end.commit), head, "the end of turn {n} has the project's HEAD for its parent");
    }
    // What the reading "the commit against its parent" would give for the second turn is what the doc of `turn_pick` says: the files of the
    // first turn as well, since neither is committed.
    let (_, second_end) = checkpoints_of(dir, 2);
    let against_parent = git(dir, &["diff", "--name-only", &format!("{}^", second_end.commit), &second_end.commit]);
    assert_eq!(against_parent.lines().collect::<Vec<_>>(), ["a.txt", "b.txt"], "against its parent, the second turn would show the first one's file");

    // What the picker shows: a turn is its own start against its own end.
    let first = read(&turn_of(dir, 1)).unwrap();
    assert_eq!(paths(&first), ["a.txt"]);
    let second = read(&turn_of(dir, 2)).unwrap();
    assert_eq!(paths(&second), ["b.txt"], "the first turn's file is not in the second");
    let counts: Vec<_> = second.files.iter().map(|file| file.count.map(|count| (count.added, count.removed))).collect();
    assert_eq!(counts, [Some((1, 0))]);
    let patch = second.patcher(&second.files[0])().unwrap();
    assert!(patch.contains("+b2\n") && !patch.contains("TWO"), "the patch of the second turn is its own: {patch}");
}

#[test]
fn a_commit_that_the_agent_makes_in_the_middle_of_a_turn_leaves_the_turn_its_files_and_the_next_turn_its_own() {
    let scratch = Scratch::new("turn-pick-head-agent-commit");
    let Some(dir) = project_with_a_head(&scratch) else { return println!("SKIPPED: git is not here") };
    let base = git(dir, &["rev-parse", "HEAD"]);
    let mut agent_head = String::new();
    turn(dir, |dir| {
        write(dir, "a.txt", "1\nTWO\n3\n");
        agent_head = commit_all(dir, "the agent's own commit");
        write(dir, "b.txt", "b\nb2\n");
    });
    turn(dir, |dir| write(dir, "c.txt", "c\nc2\n"));

    // The head moved in the middle of the first turn: its start names the old one and its end the new one.
    let (start, end) = checkpoints_of(dir, 1);
    assert_eq!(parent_of(dir, &start.commit), base);
    assert_eq!(parent_of(dir, &end.commit), agent_head);
    // The file that was committed is still the turn's change: its two trees differ, whatever HEAD is.
    assert_eq!(paths(&read(&turn_of(dir, 1)).unwrap()), ["a.txt", "b.txt"]);
    assert_eq!(paths(&read(&turn_of(dir, 2)).unwrap()), ["c.txt"], "the second turn did not change what the first one committed");
}

#[test]
fn a_commit_that_the_person_makes_between_two_turns_is_in_neither_of_them() {
    let scratch = Scratch::new("turn-pick-head-person-commit");
    let Some(dir) = project_with_a_head(&scratch) else { return println!("SKIPPED: git is not here") };
    turn(dir, |dir| write(dir, "a.txt", "1\nTWO\n3\n"));
    // The person edits another file and commits all of it, the turn's file with it: HEAD moves, and no checkpoint is made.
    write(dir, "b.txt", "b\nby hand\n");
    let person_head = commit_all(dir, "by hand");
    turn(dir, |dir| write(dir, "c.txt", "c\nc2\n"));

    let (start, _) = checkpoints_of(dir, 2);
    assert_eq!(parent_of(dir, &start.commit), person_head, "the second turn begins on the head that the person made");
    assert_eq!(paths(&read(&turn_of(dir, 1)).unwrap()), ["a.txt"], "the first turn still says what it changed, after the commit");
    assert_eq!(paths(&read(&turn_of(dir, 2)).unwrap()), ["c.txt"], "what the person did between the turns is in none of them");
}
