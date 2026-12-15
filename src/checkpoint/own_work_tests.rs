//! What a turn counts as the agent's own work. A turn is whatever changed in its folder while it went, so a pull, a rebase or a checkout that git made meanwhile used to be in its list of files,
//! its count, the diff that a reviewer is given and its undo (which took git's own work back). The files that git brought in are told from what the agent changed (`turn_base`), and an undo
//! of a turn in a folder that another agent worked in can put back only the files that this agent edited itself (`undo_only`). Every folder here is a real repository, and a commit that
//! must be older than the turn is dated in 2020, so that it plainly was not made while the turn went.

use super::*;
use std::process::Command;

/// A date long before any turn of a test.
const OLD: &str = "2020-01-01T00:00:00Z";

/// Runs git in `dir` as a person without any settings of their own would, and says what it printed. `dated` is the date of the commit that it makes.
fn git_in(dir: &Path, args: &[&str], dated: Option<&str>) -> String {
    let mut command = Command::new(crate::disk::git().expect("git is here"));
    command
        .args(["-c", "user.name=x", "-c", "user.email=x@x", "-c", "core.autocrlf=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .env("GIT_EDITOR", "true")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    if let Some(date) = dated {
        command.env("GIT_COMMITTER_DATE", date).env("GIT_AUTHOR_DATE", date);
    }
    let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn put(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn text_of(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

/// The paths of a list of changes, in order.
fn paths_of(changes: &[FileChange]) -> Vec<String> {
    let mut paths: Vec<String> = changes.iter().map(|change| change.path.clone()).collect();
    paths.sort();
    paths
}

fn sorted(mut paths: Vec<String>) -> Vec<String> {
    paths.sort();
    paths
}

/// An upstream folder with two files, and a clone of it that the turns of a test are made in.
struct World {
    top: PathBuf,
    up: PathBuf,
    work: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let top = std::env::temp_dir().join(format!("cursio-own-work-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let (up, work) = (top.join("up"), top.join("work"));
        std::fs::create_dir_all(&up).unwrap();
        git_in(&up, &["init", "-q"], None);
        put(&up, "base.txt", "base\n");
        put(&up, "keep.txt", "keep\n");
        git_in(&up, &["add", "."], None);
        git_in(&up, &["commit", "-q", "-m", "first"], Some(OLD));
        git_in(&top, &["clone", "-q", "up", "work"], None);
        World { top, up, work }
    }

    /// What the upstream does after the clone: a new file and a changed one, in a commit that is older than any turn.
    fn upstream_moves(&self) {
        put(&self.up, "theirs.txt", "theirs\n");
        put(&self.up, "base.txt", "base, and what the upstream added\n");
        git_in(&self.up, &["add", "."], None);
        git_in(&self.up, &["commit", "-q", "-m", "second"], Some(OLD));
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

fn the_files_of_the_plain_diff(root: &Path, start: &Checkpoint, end: &Checkpoint) -> Vec<String> {
    paths_of(&turn_diff(root, &start.tree, &end.tree).unwrap())
}

fn the_files_of_the_agent(root: &Path, start: &Checkpoint, end: &Checkpoint) -> Vec<String> {
    paths_of(&turn_diff(root, &turn_base(root, start, end), &end.tree).unwrap())
}

#[test]
fn a_turn_in_which_git_pulls_has_none_of_the_files_that_the_pull_brought_in() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let world = World::new("pull");
    let work = &world.work;
    let scope = "chat-own-pull";
    world.upstream_moves();
    let before = git_in(work, &["rev-parse", "HEAD"], None);
    let start = on_turn_start(scope, work).unwrap().unwrap();
    git_in(work, &["pull", "-q", "--ff-only"], None);
    let after = git_in(work, &["rev-parse", "HEAD"], None);
    let (end, counted) = on_turn_end_counting(scope, work, &Limits::default(), &start).unwrap().unwrap();

    // The two ends of the turn remember the commits that the folder stood on, and a reading of the list of them gives the same.
    assert_eq!((start.head.as_deref(), end.head.as_deref()), (Some(before.as_str()), Some(after.as_str())));
    let turn = turns(work, scope).unwrap().pop().unwrap();
    assert_eq!((turn.start.unwrap().head, turn.end.unwrap().head), (Some(before), Some(after)));

    // What the pull put in is in the plain difference of the two ends, as the list of the turn read it before: and it is not the agent's.
    assert_eq!(the_files_of_the_plain_diff(work, &start, &end), ["base.txt", "theirs.txt"]);
    assert_eq!(counted, Some(0), "the count of the turn leaves out what the pull brought in");
    assert!(the_files_of_the_agent(work, &start, &end).is_empty(), "so does the list of its files");

    // Its undo leaves what the pull brought in where git put it, and says which files those are.
    let plan = undo_plan(work, &start, &end, &[]).unwrap();
    assert_eq!((plan.restored.len(), plan.deleted.len()), (0, 0), "nothing of the agent's is there to put back");
    assert_eq!(sorted(plan.brought_in.clone()), ["base.txt", "theirs.txt"]);
    let done = undo(work, &start, &end, &[]).unwrap();
    assert_eq!(sorted(done.brought_in), ["base.txt", "theirs.txt"]);
    assert_eq!(text_of(work, "theirs.txt").as_deref(), Some("theirs\n"), "the file that the pull made is still there");
    assert_eq!(text_of(work, "base.txt").as_deref(), Some("base, and what the upstream added\n"), "and the one that it changed is as it left it");
}

#[test]
fn where_the_agent_edits_one_file_and_git_brings_in_another_only_the_edit_is_the_turns_and_only_the_edit_is_undone() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let world = World::new("edit-and-pull");
    let work = &world.work;
    let scope = "chat-own-edit";
    world.upstream_moves();
    let start = on_turn_start(scope, work).unwrap().unwrap();
    put(work, "keep.txt", "keep, edited by the agent\n");
    git_in(work, &["pull", "-q", "--ff-only"], None);
    let (end, counted) = on_turn_end_counting(scope, work, &Limits::default(), &start).unwrap().unwrap();

    assert_eq!(the_files_of_the_plain_diff(work, &start, &end), ["base.txt", "keep.txt", "theirs.txt"], "git's work and the agent's are in one difference");
    assert_eq!(counted, Some(1));
    assert_eq!(the_files_of_the_agent(work, &start, &end), ["keep.txt"]);

    // The diff that a reviewer is given is the edit alone.
    let base = turn_base(work, &start, &end);
    let changes = turn_diff(work, &base, &end.tree).unwrap();
    let patch_of_the_edit = patch(work, &base, &end.tree, &changes[0]).unwrap();
    assert!(patch_of_the_edit.contains("+keep, edited by the agent"), "{patch_of_the_edit}");
    assert!(!patch_of_the_edit.contains("theirs"), "{patch_of_the_edit}");

    // Its undo puts the edit back and nothing else.
    let done = undo(work, &start, &end, &[]).unwrap();
    assert_eq!(done.restored, ["keep.txt"]);
    assert!(done.deleted.is_empty());
    assert_eq!(sorted(done.brought_in), ["base.txt", "theirs.txt"]);
    assert_eq!(text_of(work, "keep.txt").as_deref(), Some("keep\n"));
    assert_eq!(text_of(work, "theirs.txt").as_deref(), Some("theirs\n"));
    assert_eq!(text_of(work, "base.txt").as_deref(), Some("base, and what the upstream added\n"));
}

#[test]
fn a_turn_in_which_the_agent_commits_and_git_rebases_it_onto_the_upstream_has_the_agents_file_alone() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let world = World::new("rebase");
    let work = &world.work;
    let scope = "chat-own-rebase";
    // A branch of its own with a commit that is older than the turn, and an upstream that has gone on without it.
    git_in(work, &["checkout", "-q", "-b", "feature"], None);
    put(work, "feat.txt", "feature\n");
    git_in(work, &["add", "."], None);
    git_in(work, &["commit", "-q", "-m", "feature"], Some(OLD));
    world.upstream_moves();
    git_in(work, &["fetch", "-q"], None);

    let start = on_turn_start(scope, work).unwrap().unwrap();
    put(work, "mine.txt", "mine\n");
    git_in(work, &["add", "."], None);
    git_in(work, &["commit", "-q", "-m", "mine"], None);
    git_in(work, &["rebase", "-q", "origin/main"], None);
    let (end, counted) = on_turn_end_counting(scope, work, &Limits::default(), &start).unwrap().unwrap();

    assert_ne!(start.head, end.head, "the rebase made the commits again");
    assert_eq!(the_files_of_the_plain_diff(work, &start, &end), ["base.txt", "mine.txt", "theirs.txt"]);
    assert_eq!(counted, Some(1), "the commit that the agent made is its own work, though the rebase wrote it again");
    assert_eq!(the_files_of_the_agent(work, &start, &end), ["mine.txt"]);

    let done = undo(work, &start, &end, &[]).unwrap();
    assert_eq!(done.deleted, ["mine.txt"]);
    assert_eq!(sorted(done.brought_in), ["base.txt", "theirs.txt"]);
    assert!(text_of(work, "mine.txt").is_none());
    assert_eq!(text_of(work, "theirs.txt").as_deref(), Some("theirs\n"), "what the rebase put under the agent's commit stays");
    assert_eq!(text_of(work, "feat.txt").as_deref(), Some("feature\n"));
}

#[test]
fn a_turn_in_which_git_checks_out_another_branch_has_none_of_the_files_that_the_checkout_changed_or_took_away() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let world = World::new("checkout");
    let work = &world.work;
    let scope = "chat-own-checkout";
    // Another branch: a file more, one changed and one gone.
    git_in(work, &["checkout", "-q", "-b", "other"], None);
    put(work, "other.txt", "other\n");
    put(work, "base.txt", "base, as the other branch has it\n");
    git_in(work, &["rm", "-q", "keep.txt"], None);
    git_in(work, &["add", "."], None);
    git_in(work, &["commit", "-q", "-m", "other"], Some(OLD));
    git_in(work, &["checkout", "-q", "main"], None);

    let start = on_turn_start(scope, work).unwrap().unwrap();
    put(work, "mine.txt", "mine\n");
    git_in(work, &["checkout", "-q", "other"], None);
    let (end, counted) = on_turn_end_counting(scope, work, &Limits::default(), &start).unwrap().unwrap();

    assert_eq!(the_files_of_the_plain_diff(work, &start, &end), ["base.txt", "keep.txt", "mine.txt", "other.txt"]);
    assert_eq!(counted, Some(1));
    assert_eq!(the_files_of_the_agent(work, &start, &end), ["mine.txt"], "the file that the checkout took away is not a deletion of the agent's");

    let done = undo(work, &start, &end, &[]).unwrap();
    assert_eq!(done.deleted, ["mine.txt"]);
    assert_eq!(sorted(done.brought_in), ["base.txt", "keep.txt", "other.txt"]);
    assert!(text_of(work, "keep.txt").is_none(), "the file that the checkout took away is not made again");
    assert_eq!(text_of(work, "other.txt").as_deref(), Some("other\n"), "and the one that it brought is not taken away");
    assert_eq!(text_of(work, "base.txt").as_deref(), Some("base, as the other branch has it\n"));
}

#[test]
fn what_the_agent_commits_itself_during_the_turn_is_still_the_turns_and_a_turn_that_git_did_not_move_is_read_as_it_always_was() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let world = World::new("committed");
    let work = &world.work;
    let scope = "chat-own-committed";
    let start = on_turn_start(scope, work).unwrap().unwrap();
    put(work, "keep.txt", "keep, changed\n");
    put(work, "new.txt", "new\n");
    git_in(work, &["add", "."], None);
    git_in(work, &["commit", "-q", "-m", "the agent's work"], None);
    let (end, counted) = on_turn_end_counting(scope, work, &Limits::default(), &start).unwrap().unwrap();

    assert_ne!(start.head, end.head, "a commit moved the head");
    assert_eq!(counted, Some(2), "what was committed is still the agent's");
    assert_eq!(turn_base(work, &start, &end), start.tree, "nothing was brought in: the turn is counted from its own start");
    let plan = undo_plan(work, &start, &end, &[]).unwrap();
    assert!(plan.brought_in.is_empty() && plan.base.is_empty());
    assert_eq!((sorted(plan.restored), plan.deleted), (vec!["keep.txt".to_string()], vec!["new.txt".to_string()]));

    // A second turn in which nothing was committed or pulled: the head stood where it was.
    let second = on_turn_start(scope, work).unwrap().unwrap();
    put(work, "keep.txt", "keep, changed again\n");
    let (second_end, counted) = on_turn_end_counting(scope, work, &Limits::default(), &second).unwrap().unwrap();
    assert_eq!(second.head, second_end.head);
    assert_eq!(counted, Some(1));
    assert_eq!(turn_base(work, &second, &second_end), second.tree);
}

#[test]
fn a_folder_with_no_commit_yet_has_no_head_to_remember_and_is_counted_as_it_always_was() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let top = std::env::temp_dir().join(format!("cursio-own-work-unborn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    std::fs::create_dir_all(&top).unwrap();
    git_in(&top, &["init", "-q"], None);
    let scope = "chat-own-unborn";
    let start = on_turn_start(scope, &top).unwrap().unwrap();
    put(&top, "first.txt", "first\n");
    let (end, counted) = on_turn_end_counting(scope, &top, &Limits::default(), &start).unwrap().unwrap();
    assert_eq!((start.head.as_deref(), end.head.as_deref()), (None, None));
    assert_eq!(counted, Some(1));
    assert_eq!(turn_base(&top, &start, &end), start.tree);
    let _ = std::fs::remove_dir_all(&top);
}

#[test]
fn the_commit_a_checkpoint_stood_on_is_read_from_its_parent_and_a_list_that_has_none_still_reads() {
    let (stood, other) = ("a".repeat(40), "b".repeat(40));
    let record = |n: u32, parents: &str| format!("refs/cursio/checkpoints/s/{n}\u{1f}cccc\u{1f}tttt\u{1f}100\u{1f}cursio checkpoint s {n}-start\n\u{1f}{parents}\u{1e}\n");
    let found = parse_list(&format!("{}{}{}", record(1, &stood), record(2, &format!("{stood} {other}")), record(3, "")));
    assert_eq!(found.iter().map(|one| one.head.as_deref()).collect::<Vec<_>>(), [Some(stood.as_str()), Some(stood.as_str()), None], "a merge's first parent, and none for a folder with no commit");
    // A list as an older build wrote it has no field for the parent at all.
    let older = "refs/cursio/checkpoints/s/4\u{1f}cccc\u{1f}tttt\u{1f}100\u{1f}cursio checkpoint s 4-start\n\u{1e}\n";
    assert_eq!(parse_list(older).iter().map(|one| one.head.clone()).collect::<Vec<_>>(), [None]);
}

/// Two agents in one folder: the first begins, then the second begins and writes its file, then the first ends. The turn of the first holds the file of the second.
fn two_turns_in_one_folder(name: &str) -> (World, Checkpoint, Checkpoint) {
    let world = World::new(name);
    let work = &world.work;
    let first = on_turn_start("chat-first", work).unwrap().unwrap();
    put(work, "first.txt", "the first agent's\n");
    on_turn_start("chat-second", work).unwrap().unwrap();
    put(work, "second.txt", "the second agent's\n");
    let (first_end, counted) = on_turn_end_counting("chat-first", work, &Limits::default(), &first).unwrap().unwrap();
    assert_eq!(counted, Some(2), "the turn of the first agent holds the file that the second one wrote");
    on_turn_end("chat-second", work).unwrap();
    (world, first, first_end)
}

#[test]
fn an_undo_of_only_the_files_an_agent_edited_itself_leaves_the_file_of_the_agent_that_shared_its_folder() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let (world, first, first_end) = two_turns_in_one_folder("shared-own");
    let work = &world.work;
    let done = undo_only(work, &first, &first_end, &["first.txt".to_string()]).unwrap();
    assert_eq!(done.deleted, ["first.txt"]);
    assert!(!work.join("first.txt").exists(), "what the agent made itself is taken away");
    assert_eq!(text_of(work, "second.txt").as_deref(), Some("the second agent's\n"), "what it did not edit is not written");
    assert_eq!(done.skipped.iter().map(|one| (one.path.as_str(), one.why.clone())).collect::<Vec<_>>(), [("second.txt", Why::Shared)]);
    assert!(done.conflicts().is_empty(), "a file that was left because it is not the agent's is not one that somebody changed since");
}

#[test]
fn an_undo_that_was_asked_for_all_the_files_puts_back_the_other_agents_file_too_and_the_plan_names_it() {
    if crate::disk::git().is_none() {
        println!("SKIPPED: git is not here");
        return;
    }
    let (world, first, first_end) = two_turns_in_one_folder("shared-all");
    let work = &world.work;
    let plan = undo_plan(work, &first, &first_end, &[]).unwrap();
    assert_eq!(sorted(plan.deleted.clone()), ["first.txt", "second.txt"], "this is what the question of the window asks about before it goes on");
    let done = undo(work, &first, &first_end, &[]).unwrap();
    assert_eq!(sorted(done.deleted), ["first.txt", "second.txt"]);
    assert!(!work.join("second.txt").exists());
}
