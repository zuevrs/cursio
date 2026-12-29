//! What a result says of one task: what it changed, which checks were seen and how they came out, what the assistant claims of them, and what is missing. The doors are stand-ins here (a witness that
//! gives what it is told, allowances that say yes or no); the last test of the file reads a real Worktree of a scratch repository.

use super::scene::{Canned, Open, git, started, tree, write};
use super::*;
use crate::assistant_tasks::record::{Kind, Link as ThreadLink, Report};
use crate::chat::{Detail, Item, Tool, ToolState};
use crate::gitops;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

fn clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn tool(id: &str, kind: &str, title: &str, state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn ran(id: &str, command: &str, state: ToolState, details: Vec<Detail>) -> Item {
    tool(id, "execute", &format!("Run {command}"), state, details)
}

fn edit(id: &str) -> Item {
    tool(id, "edit", "src/lib.rs", ToolState::Done, vec![])
}

fn change(path: &str) -> Change {
    Change { path: path.into(), was: None, kind: gitops::Kind::Modified, form: Form::Text, added: Some(1), removed: Some(1), held: Held::Uncommitted }
}

fn found(files: Vec<Change>, patch: &str) -> Found {
    let totals = Totals { files: files.len(), ..Totals::default() };
    Found {
        anchor: Anchor { revision: "abc".into(), dirty: Dirty { edited: files.len(), fresh: 0, partly: false }, state: "s1".into(), touched: 10 },
        changes: Changes { files, totals, partly: false },
        patch: Patch { text: patch.into(), whole: true },
    }
}

/// A task that has started in a Worktree and reported in `words` (from the Thread `thread`, at `at`).
fn reporting(press: &str, words: &str, at: u64) -> Operation {
    let mut task = started(press, Path::new("/tmp/wt-assess"), "base");
    let thread = format!("thread-{press}");
    task.report = Some(Report { kind: Kind::Result, cut: false, text: words.into(), at, link: ThreadLink { host: String::new(), agent: "codex".into(), thread } });
    task
}

fn with_thread<'a>(thread: &'a str, rows: &'a [Item]) -> Facts<'a> {
    Facts { thread: Some((thread, rows)), ..Facts::default() }
}

fn pull(head: &str, state: gitops::CheckState) -> gitops::Pr {
    gitops::Pr {
        number: 3,
        state: gitops::PrState::Open,
        url: "https://github.com/a/b/pull/3".into(),
        title: "A change".into(),
        draft: false,
        mergeable: gitops::Mergeable::Yes,
        review: None,
        head: "task/x".into(),
        base: "main".into(),
        head_sha: head.into(),
        checks: gitops::Checks { summary: gitops::Summary::Unknown, items: vec![gitops::Check { name: "unit".into(), state, workflow: Some("ci".into()), url: Some("https://github.com/a/b/actions/runs/9".into()) }] },
    }
}

#[test]
fn with_nothing_to_look_at_and_nothing_given_the_result_says_what_is_missing() {
    let task = reporting("a1", "All tests pass.", clock() + 100);
    let result = assess(&task, clock(), &Open::default(), &NoWitness, &Facts::default());
    assert_eq!(result.summary.standing, Standing::Unavailable { why: Why::NoWitness });
    assert_eq!(result.summary.gaps, [Gap::NoThread, Gap::NoChecks]);
    assert_eq!(result.summary.checks, Tally::default());
    assert_eq!(result.summary.files, Totals::default());
    assert_eq!(result.summary.revision, None);
    assert_eq!(result.stamp, None, "nothing was looked at, so nothing is kept to compare a later look with");
    assert_eq!(result.summary.claims.unsupported, 1, "a claim of a pass with no check seen is not supported");
}

#[test]
fn a_green_claim_with_a_failed_process_is_contradicted_and_the_failure_is_counted() {
    let task = reporting("a2", "Changed the parser. All tests pass.", clock() + 100);
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Output("test result: FAILED. 1 failed".into()), Detail::Exit(101)])];
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-a2", &rows));
    assert_eq!((result.summary.checks.failed, result.summary.checks.passed), (1, 0));
    assert_eq!(result.summary.claims.contradicted, 1);
    assert_eq!(result.details.claims[0].verdict, Verdict::Contradicted { by: vec!["cargo test".into()] });
    assert_eq!(result.details.checks.rows[0].output, Some(Link::Output { thread: "thread-a2".into(), call: "a".into() }));
    assert_eq!(result.details.checks.rows[0].check.seen.visible.tail, ["test result: FAILED. 1 failed"], "the output that is relevant is the last lines of the command");
    assert!(result.summary.standing.is_current(), "{:?}", result.summary.standing);
}

#[test]
fn a_green_claim_with_no_check_at_all_is_unsupported_and_the_gap_is_said() {
    let task = reporting("a3", "All tests pass.", clock() + 100);
    let rows = [ran("a", "ls -la", ToolState::Done, vec![]), edit("b")];
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-a3", &rows));
    assert_eq!(result.summary.checks, Tally::default());
    assert_eq!(result.details.claims[0].verdict, Verdict::Unsupported);
    assert!(result.summary.gaps.contains(&Gap::NoChecks));
}

#[test]
fn a_skipped_test_is_counted_apart_and_does_not_make_a_pass() {
    let task = reporting("a4", "All checks pass.", clock() + 100);
    let witness = Canned::new(Ok(found(Vec::new(), "")));
    let pr = pull("abc", gitops::CheckState::Skipped);
    let facts = Facts { pull: Some(&pr), ..Facts::default() };
    let result = assess(&task, clock(), &Open::default(), &witness, &facts);
    assert_eq!((result.summary.checks.skipped, result.summary.checks.passed, result.summary.checks.failed), (1, 0, 0));
    assert_eq!(result.details.claims[0].verdict, Verdict::Unsupported);
    assert_eq!(result.details.checks.rows[0].page, Some(Link::Page { url: "https://github.com/a/b/actions/runs/9".into() }));
}

#[test]
fn a_pass_of_the_pull_request_for_another_commit_is_not_one_for_these_files() {
    let task = reporting("a5", "All checks pass.", clock() + 100);
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let old = pull("def", gitops::CheckState::Passed);
    let result = assess(&task, clock(), &Open::default(), &witness, &Facts { pull: Some(&old), ..Facts::default() });
    assert_eq!((result.summary.checks.passed, result.summary.checks.stale), (0, 1));
    assert_eq!(result.details.claims[0].verdict, Verdict::Outdated);
    let same = pull("abc", gitops::CheckState::Passed);
    let result = assess(&task, clock(), &Open::default(), &witness, &Facts { pull: Some(&same), ..Facts::default() });
    assert_eq!((result.summary.checks.passed, result.summary.checks.stale), (0, 1));
    let clean = Canned::new(Ok(found(Vec::new(), "")));
    let result = assess(&task, clock(), &Open::default(), &clean, &Facts { pull: Some(&same), ..Facts::default() });
    assert_eq!(result.details.claims[0].verdict, Verdict::Supported { by: vec!["ci / unit".into()] });
}

#[test]
fn a_file_changed_after_the_pass_makes_the_pass_older_than_the_files() {
    let task = reporting("a6", "All tests pass.", clock() + 100);
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)]), edit("b")];
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-a6", &rows));
    assert_eq!((result.summary.checks.passed, result.summary.checks.stale), (0, 1));
    assert_eq!(result.details.claims[0].verdict, Verdict::Outdated);
    assert_eq!(result.details.checks.rows[0].check.currency, Currency::AfterEdit);
}

#[test]
fn parallel_tasks_keep_their_own_files_and_checks() {
    let (a, b) = (reporting("pa", "All tests pass.", clock() + 100), reporting("pb", "Lint is clean.", clock() + 100));
    let rows_a = [ran("c1", "cargo test", ToolState::Done, vec![Detail::Exit(101)])];
    let rows_b = [ran("c1", "cargo clippy", ToolState::Done, vec![Detail::Exit(0)])];
    let (witness_a, witness_b) = (Canned::new(Ok(found(vec![change("a.rs")], ""))), Canned::new(Ok(found(vec![change("b.rs"), change("c.rs")], ""))));
    let one = assess(&a, clock(), &Open::default(), &witness_a, &with_thread("thread-pa", &rows_a));
    let other = assess(&b, clock(), &Open::default(), &witness_b, &with_thread("thread-pb", &rows_b));
    assert_eq!((one.summary.checks.failed, one.summary.checks.passed, one.summary.files.files), (1, 0, 1));
    assert_eq!((other.summary.checks.failed, other.summary.checks.passed, other.summary.files.files), (0, 1, 2));
    assert_ne!(one.binding.task, other.binding.task);
    assert_eq!(one.details.claims[0].verdict, Verdict::Contradicted { by: vec!["cargo test".into()] });
    assert_eq!(other.details.claims[0].verdict, Verdict::Supported { by: vec!["cargo clippy".into()] });

    let crossed = assess(&b, clock(), &Open::default(), &witness_b, &with_thread("thread-pa", &rows_a));
    assert_eq!(crossed.summary.gaps.iter().filter(|gap| matches!(gap, Gap::ThreadMismatch { which: Mismatch::Thread })).count(), 1);
    assert_eq!(crossed.summary.checks, Tally::default(), "the rows of the other task's Thread are not taken in at all");
    assert!(crossed.details.checks.rows.is_empty());
}

#[test]
fn a_folder_of_a_project_that_was_not_allowed_is_not_read_and_shows_nothing_of_it() {
    let world = crate::assistant_tasks::fixtures::world("evidence-assess");
    let outside = crate::testkit::scratch::fresh("evidence-assess-other");
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(1)])];

    // Both tasks were made in the Project of the world (the door asks by the Project of the task); only the folder of the second is not one that the assistant was allowed in.
    let project = world.people.clear(&world.owner, "", &world.root).unwrap().project;
    let mut allowed = reporting("x1", "All tests pass.", clock() + 100);
    allowed.owner = world.owner.clone();
    allowed.project = project.clone();
    allowed.folder = world.root.display().to_string();
    let result = assess(&allowed, clock(), &world.people, &witness, &with_thread("thread-x1", &rows));
    assert!(matches!(result.summary.standing, Standing::Current), "{:?}", result.summary.standing);
    assert_eq!(result.summary.checks.failed, 1);
    assert_eq!(witness.asked.load(Ordering::SeqCst), 1);

    let mut other = reporting("x2", "All tests pass.", clock() + 100);
    other.owner = world.owner.clone();
    other.project = project;
    other.folder = outside.display().to_string();
    let result = assess(&other, clock(), &world.people, &witness, &with_thread("thread-x2", &rows));
    assert!(matches!(result.summary.standing, Standing::Unavailable { why: Why::Revoked { .. } }));
    assert_eq!(result.summary.gaps, [Gap::Withheld]);
    assert_eq!(result.summary.checks, Tally::default());
    assert!(result.details.checks.rows.is_empty() && result.details.claims.is_empty() && result.details.files.rows.is_empty());
    assert_eq!(witness.asked.load(Ordering::SeqCst), 1, "the disk was not asked for the folder that was not allowed");
}

#[test]
fn a_task_that_only_reads_is_withheld_when_the_assistant_may_not_be_used_in_its_folder() {
    let world = crate::assistant_tasks::fixtures::world("evidence-assess-reads");
    let outside = crate::testkit::scratch::fresh("evidence-assess-reads-other");
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(1)])];
    let project = world.people.clear(&world.owner, "", &world.root).unwrap().project;

    // A task that only reads has no Worktree, and its Thread is all that is shown of it: it is shown while the assistant may be used in the folder of the task, as it is for a task that changes files.
    let mut reads = reporting("x3", "All tests pass.", clock() + 100);
    reads.place = None;
    reads.owner = world.owner.clone();
    reads.project = project.clone();
    reads.folder = world.root.display().to_string();
    let result = assess(&reads, clock(), &world.people, &NoWitness, &with_thread("thread-x3", &rows));
    assert_eq!(result.summary.standing, Standing::Unavailable { why: Why::NoWorktree });
    assert_eq!(result.details.checks.rows.len(), 1, "the command of its Thread is listed while the assistant may be used");

    // The folder is not one that the assistant was allowed in (the door says the same of a Project that was taken back and of an assistant that was put away): nothing of the Thread is shown, neither the
    // commands that it ran nor what the assistant claims of them.
    let mut away = reporting("x4", "All tests pass.", clock() + 100);
    away.place = None;
    away.owner = world.owner.clone();
    away.project = project;
    away.folder = outside.display().to_string();
    let result = assess(&away, clock(), &world.people, &NoWitness, &with_thread("thread-x4", &rows));
    assert!(matches!(result.summary.standing, Standing::Unavailable { why: Why::Revoked { .. } }), "{:?}", result.summary.standing);
    assert_eq!(result.summary.gaps, [Gap::Withheld]);
    assert_eq!(result.summary.checks, Tally::default());
    assert!(result.details.checks.rows.is_empty() && result.details.claims.is_empty());
}

#[test]
fn a_task_of_another_computer_is_not_read_from_here_and_its_checks_cannot_be_tied_to_files() {
    let mut task = reporting("e1", "All tests pass.", clock() + 100);
    task.host = "box".into();
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)])];
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-e1", &rows));
    assert_eq!(witness.asked.load(Ordering::SeqCst), 0);
    assert_eq!(result.summary.standing, Standing::Unavailable { why: Why::Elsewhere { host: "box".into() } });
    assert_eq!(result.summary.checks.passed, 0, "a pass that cannot be tied to the files is not counted as one for them");
    assert_eq!(result.details.checks.rows[0].check.currency, Currency::Unplaced);
    assert_eq!(result.details.claims[0].verdict, Verdict::Outdated);
}

#[test]
fn one_look_asks_each_door_once_and_starts_nothing() {
    let task = reporting("o1", "All tests pass.", clock() + 100);
    let (reach, witness) = (Open::default(), Canned::new(Ok(found(vec![change("src/lib.rs")], ""))));
    let _ = assess(&task, clock(), &reach, &witness, &Facts::default());
    assert_eq!((reach.asked.load(Ordering::SeqCst), witness.asked.load(Ordering::SeqCst)), (1, 1));
}

#[test]
fn the_details_are_cut_to_a_bound_and_the_summary_counts_what_is_beyond() {
    let task = reporting("b1", "Done.", clock() + 100);
    let mut files: Vec<Change> = (0..250).map(|at| change(&format!("other/f{at:03}.rs"))).collect();
    files.sort_by(|one, other| one.path.cmp(&other.path));
    let witness = Canned::new(Ok(found(files, "")));
    let agreed = Agreed::named(&["app"]);
    let result = assess(&task, clock(), &Open::default(), &witness, &Facts { agreed: agreed.as_ref(), ..Facts::default() });
    assert_eq!(result.summary.files.files, 250);
    assert_eq!((result.details.files.rows.len(), result.details.files.more), (link::MOST_ROWS, 250 - link::MOST_ROWS));
    assert_eq!(result.summary.flags, 250);
    assert_eq!((result.details.flags.rows.len(), result.details.flags.more), (flag::MOST_FLAGS, 250 - flag::MOST_FLAGS));
    assert!(!result.summary.gaps.contains(&Gap::NoScope), "folders were agreed, so paths were compared with them");
}

#[test]
fn where_no_folder_was_agreed_the_result_says_that_no_path_was_compared() {
    let task = reporting("n1", "Done.", clock() + 100);
    let witness = Canned::new(Ok(found(vec![change("anywhere/else.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &Facts::default());
    assert!(result.summary.gaps.contains(&Gap::NoScope));
    assert_eq!(result.summary.flags, 0);
}

#[test]
fn the_folder_a_task_was_set_to_work_in_is_the_scope_when_it_is_below_the_root() {
    let mut task = reporting("n2", "Done.", clock() + 100);
    let place = task.place.as_mut().unwrap();
    place.path = "/work/wt".into();
    place.cwd = "/work/wt/app".into();
    let witness = Canned::new(Ok(found(vec![change("app/a.rs"), change("lib/b.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &Facts::default());
    assert_eq!(result.summary.flags, 1);
    assert_eq!(result.details.flags.rows[0].path, "lib/b.rs");
    assert!(!result.summary.gaps.contains(&Gap::NoScope));
}

#[test]
fn a_result_serialises_for_what_is_kept_and_reads_back_as_it_was() {
    let task = reporting("s1", "All tests pass.", clock() + 100);
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(2)])];
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -2,0 +3,1 @@\n+#[ignore]\n")));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-s1", &rows));
    let text = serde_json::to_string(&result).unwrap();
    assert_eq!(serde_json::from_str::<Assessment>(&text).unwrap(), result);
    assert!(result.details.flags.rows.iter().any(|flag| matches!(flag.signal, Signal::TestTurnedOff { .. })));
}

#[test]
fn a_real_worktree_gives_files_flags_and_checks_and_stays_stale_after_a_change() {
    let Some(tree) = tree("e2e") else { return };
    let mut task = reporting("r1", "Changed the files. All tests pass.", clock() + 3600);
    task.folder = tree.root.display().to_string();
    task.place = started("r1", &tree.root, &tree.base).place;
    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    2\n}\n");
    std::fs::remove_file(tree.root.join("tests/one.rs")).unwrap();
    write(&tree.root, "tests/new.rs", "#[test]\n#[ignore]\nfn later() {}\n");
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(101)])];
    let facts = with_thread("thread-r1", &rows);

    let witness = GitWitness::default();
    // A failed check contradicts the report while the whole patch is visible.
    let complete = assess(&task, clock(), &Open::default(), &witness, &facts);
    assert_eq!(complete.details.claims[0].verdict, Verdict::Contradicted { by: vec!["cargo test".into()] });
    // Private paths deliberately leave the patch incomplete. A check without a
    // snapshot cannot be attributed to the newly observed files in that case.
    write(&tree.root, ".env", "TOKEN=supersecretvalue123\n");
    write(&tree.root, "config/secrets.json", "{\"token\": \"supersecretvalue456\"}\n");
    git(&tree.root, &["add", "config/secrets.json"]);
    git(&tree.root, &["commit", "-q", "-m", "secrets"]);
    let kept = witness.look(task.place.as_ref().unwrap()).unwrap();
    assert!(!kept.patch.text.contains("supersecretvalue"), "no line of a private name is read, committed or not");
    assert!(kept.patch.text.contains("tests/new.rs"), "a file that git does not know yet is in the patch as lines that were put in");
    let first = assess(&task, clock(), &Open::default(), &witness, &facts);
    let summary = &first.summary;
    assert_eq!(summary.revision.as_deref(), Some(git(&tree.root, &["rev-parse", "HEAD"]).as_str()));
    assert_eq!((summary.files.files, summary.files.deleted, summary.files.untracked), (5, 1, 2), "{:?}", first.details.files.rows.iter().map(|row| &row.change.path).collect::<Vec<_>>());
    assert_eq!(summary.dirty.map(|dirty| (dirty.edited, dirty.fresh)), Some((2, 2)));
    assert!(!kept.patch.whole);
    assert_eq!(first.details.checks.rows[0].check.currency, Currency::Unplaced);
    assert_eq!(first.details.claims[0].verdict, Verdict::Outdated);
    assert!(summary.gaps.contains(&Gap::NoScope));
    assert!(summary.standing.is_current(), "{:?}", summary.standing);

    let flags: Vec<(&str, &Signal)> = first.details.flags.rows.iter().map(|flag| (flag.path.as_str(), &flag.signal)).collect();
    assert!(flags.contains(&("tests/one.rs", &Signal::TestFileDeleted)), "{flags:?}");
    assert!(flags.contains(&("tests/new.rs", &Signal::TestTurnedOff { marker: "#[ignore".into() })), "{flags:?}");
    let new = first.details.flags.rows.iter().find(|flag| flag.path == "tests/new.rs").unwrap();
    assert_eq!(new.link, Link::Diff { path: "tests/new.rs".into(), line: Some(2) }, "the line of the new file where the mark stands");
    let lib = first.details.files.rows.iter().find(|row| row.change.path == "src/lib.rs").unwrap();
    assert_eq!(lib.link, Link::Diff { path: "src/lib.rs".into(), line: Some(2) });

    let everything = serde_json::to_string(&first).unwrap();
    assert!(!everything.contains("supersecretvalue"), "no line of a private file is kept");
    assert!(first.details.files.rows.iter().any(|row| row.change.path == ".env"), "its name is shown");

    // The same look again is the same result: a replay takes in nothing new.
    let mut ledger = Ledger::default();
    assert_eq!(ledger.take(first.clone()), Taken::New);
    let again = assess(&task, clock() + 1, &Open::default(), &witness, &Facts { kept: first.stamp.as_ref(), ..facts });
    assert!(again.summary.standing.is_current(), "{:?}", again.summary.standing);
    assert_eq!(ledger.take(again), Taken::Same);

    // A file edited after that is another state, and a commit another commit.
    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    33\n}\n");
    let edited = assess(&task, clock() + 2, &Open::default(), &witness, &Facts { kept: first.stamp.as_ref(), ..facts });
    let Standing::Stale { causes } = &edited.summary.standing else { panic!("{:?}", edited.summary.standing) };
    assert!(causes.contains(&Cause::Files), "{causes:?}");
    assert_eq!(ledger.take(edited.clone()), Taken::Replaced);
    git(&tree.root, &["add", "-A"]);
    git(&tree.root, &["commit", "-q", "-m", "more"]);
    let moved = assess(&task, clock() + 3, &Open::default(), &witness, &Facts { kept: first.stamp.as_ref(), ..facts });
    let Standing::Stale { causes } = &moved.summary.standing else { panic!("{:?}", moved.summary.standing) };
    assert!(causes.iter().any(|cause| matches!(cause, Cause::Revision { .. })), "{causes:?}");
    assert_eq!(moved.summary.dirty.map(|dirty| dirty.is_clean()), Some(true));
}

#[test]
fn saved_evidence_survives_reload_without_the_tool_or_its_output() {
    use super::saved::Proof;
    let mut task = reporting("persist", "Implemented", clock() + 100);
    let home = crate::testkit::scratch::fresh("saved-evidence");
    std::fs::create_dir_all(&home).unwrap();
    let root = home.display().to_string();
    let place = task.place.as_mut().unwrap();
    place.path = root.clone();
    place.cwd = root;
    task.tree = WorktreeId::of_task(&task);
    let rows = [ran("private-call", "cargo test private_argument", ToolState::Done,
        vec![Detail::Output("private_output".into()), Detail::Exit(101)])];
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-persist", &rows));
    let mut unbound = task.clone();
    unbound.tree = None;
    assert!(Proof::collect(&unbound, &result).is_none());
    let again = assess(&unbound, clock(), &Open::default(), &witness, &with_thread("thread-persist", &rows));
    assert!(result.same_as(&again));
    let proof = Proof::collect(&task, &result).unwrap();
    let encoded = serde_json::to_string(&proof).unwrap();
    for secret in ["cargo", "private_argument", "private_output", "private-call"] {
        assert!(!encoded.contains(secret));
    }
    let report = task.report.clone();
    task.other.insert(super::saved::FIELD.into(), serde_json::to_value(proof).unwrap());
    let bytes = serde_json::to_vec(&task).unwrap();
    let mut reopened: Operation = serde_json::from_slice(&bytes).unwrap();
    let proof = Proof::read(&reopened).unwrap();
    assert_eq!(proof.checks.failed, 1);
    assert_eq!(proof.paths, ["src/lib.rs"]);
    assert_eq!(reopened.report, report);
    let later = assess(&reopened, clock(), &Open::default(), &witness, &Facts::default());
    assert!(proof.matches(&later));
    let mut moved = found(vec![change("src/lib.rs")], "");
    moved.anchor.state.push('2');
    let after = assess(&reopened, clock(), &Open::default(), &Canned::new(Ok(moved)), &Facts::default());
    assert!(!proof.matches(&after));
    let denied = assess(&reopened, clock(), &super::scene::Switch::new(false), &witness, &Facts::default());
    assert!(!proof.matches(&denied));
    assert!(Proof::collect(&reopened, &denied).is_none());
    let unavailable = assess(&reopened, clock(), &Open::default(), &NoWitness, &Facts::default());
    assert!(!proof.matches(&unavailable));
    let mut corrupt = reopened.clone();
    corrupt.other.get_mut(super::saved::FIELD).unwrap()["files"] = serde_json::json!(900);
    assert!(Proof::read(&corrupt).is_none());
    let mut foreign = reopened.clone();
    foreign.owner = crate::assistants::id::AssistantId::parse(&format!("asst-{:032x}", u128::MAX)).unwrap();
    assert_ne!(foreign.owner, reopened.owner);
    assert!(Proof::read(&foreign).is_none());
    assert!(Proof::read(&reopened).unwrap().matches(&later));
    let mut changed = reopened.clone();
    changed.folder.push_str("/other");
    assert!(Proof::read(&changed).is_none());
    let mut changed = reopened.clone();
    changed.report.as_mut().unwrap().text.push('!');
    assert!(Proof::read(&changed).is_none());
    let mut changed = reopened.clone();
    changed.child.as_mut().unwrap().native.push('x');
    assert!(Proof::read(&changed).is_none());
    reopened.round += 1;
    assert!(Proof::read(&reopened).is_none());
    let next = assess(&reopened, clock(), &Open::default(), &witness, &Facts::default());
    assert!(matches!(next.summary.standing, Standing::Current));
    assert!(Proof::collect(&reopened, &next).is_some());
}

#[test]
fn shell_success_cannot_turn_a_failed_or_empty_suite_into_proof() {
    let task = reporting("suite", "All tests pass.", clock() + 100);
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    for (output, expected) in [
        ("test result: FAILED. 1 failed", Outcome::Failed),
        ("test result: ok. 0 passed; 0 failed; 1 ignored", Outcome::Skipped),
        ("No tests found, exiting with code 0", Outcome::Skipped),
        ("test result: ok. 1 passed; 0 failed", Outcome::Passed),
    ] {
        let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Output(output.into()), Detail::Exit(0)])];
        let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-suite", &rows));
        assert_eq!(result.details.checks.rows[0].check.outcome, expected);
        assert_eq!(result.summary.checks.passed, usize::from(expected == Outcome::Passed));
    }
}

#[test]
fn a_change_after_completion_invalidates_a_thread_pass_even_without_an_edit_row() {
    let task = reporting("late", "All tests pass.", 20);
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)])];
    let mut files = found(vec![change("src/lib.rs")], "");
    files.anchor.touched = 21;
    let witness = Canned::new(Ok(files));
    let result = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-late", &rows));
    assert_eq!((result.summary.checks.passed, result.summary.checks.stale), (0, 1));
    assert_eq!(result.details.claims[0].verdict, Verdict::Outdated);
}

#[test]
fn refreshed_history_compares_a_real_patch_to_the_completed_turn() {
    use super::saved::{FIELD, Proof};
    let Some(tree) = tree("history-refresh") else { return };
    let mut task = reporting("refresh", "All tests pass.", clock() + 3600);
    task.folder = tree.root.display().to_string();
    task.place = started("refresh", &tree.root, &tree.base).place;
    task.tree = WorktreeId::of_task(&task);
    write(&tree.root, "src/lib.rs", "pub fn value() -> u32 { 2 }\n");
    let rows = [
        ran("one", "cargo test", ToolState::Done, vec![Detail::Exit(101)]),
        ran("two", "pytest", ToolState::Done, vec![Detail::Output("2 skipped in 0.02s".into()), Detail::Exit(0)]),
        ran("three", "cargo check", ToolState::Done, vec![Detail::Exit(0)]),
    ];
    let witness = GitWitness::default();
    let first = assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-refresh", &rows));
    let proof = Proof::collect(&task, &first).unwrap();
    task.other.insert(FIELD.into(), serde_json::to_value(proof).unwrap());
    let reopened: Operation = serde_json::from_slice(&serde_json::to_vec(&task).unwrap()).unwrap();
    let saved = Proof::read(&reopened).unwrap();
    assert_eq!(saved.paths, ["src/lib.rs"]);
    assert_eq!((saved.checks.passed, saved.checks.failed, saved.checks.skipped), (1, 1, 1));
    let refresh = || assess(&reopened, clock(), &Open::default(), &witness, &Facts::default());
    assert!(saved.matches(&refresh()));
    let mut row = refresh();
    row.restore_counts(&reopened);
    assert_eq!(row.summary.checks, saved.checks);
    assert_eq!(row.summary.claims, first.summary.claims);
    assert_eq!(row.summary.claims.contradicted, 1);
    let mut tampered = reopened.clone();
    tampered.other.get_mut(FIELD).unwrap()["claims"]["contradicted"] = serde_json::json!(0);
    assert!(Proof::read(&tampered).is_none());
    assert!(row.summary.gaps.contains(&Gap::NoThread));
    assert!(!row.summary.gaps.contains(&Gap::NoChecks));
    assert!(row.details.checks.rows.is_empty());
    let mut empty = assess(&reopened, clock(), &Open::default(), &witness, &with_thread("thread-refresh", &[]));
    empty.restore_counts(&reopened);
    assert_eq!(empty.summary.checks, saved.checks);
    let mut wrong = assess(&reopened, clock(), &Open::default(), &witness, &with_thread("thread-other", &rows));
    wrong.restore_counts(&reopened);
    assert_eq!(wrong.summary.checks, Tally::default());
    let mut retry = assess(&reopened, clock(), &Open::default(), &witness, &with_thread("thread-refresh", &rows[..1]));
    retry.restore_counts(&reopened);
    assert_eq!(retry.summary.checks, Tally { failed: 1, ..Tally::default() });
    let mut foreign = reopened.clone();
    foreign.owner = crate::assistants::id::AssistantId::parse(&format!("asst-{:032x}", u128::MAX)).unwrap();
    let mut another = refresh();
    another.restore_counts(&foreign);
    assert_eq!(another.summary.checks, Tally::default());
    let mut revoked = assess(&reopened, clock(), &super::scene::Switch::new(false), &witness, &Facts::default());
    revoked.restore_counts(&reopened);
    assert_eq!(revoked.summary.checks, Tally::default());
    write(&tree.root, "src/lib.rs", "pub fn value() -> u32 { 3 }\n");
    write(&tree.root, "later.rs", "fn later() {}\n");
    assert!(!saved.matches(&refresh()));
    let mut changed = refresh();
    changed.restore_counts(&reopened);
    assert_eq!(changed.summary.checks, Tally { stale: 3, ..Tally::default() });
    assert_eq!(changed.summary.claims.outdated, 1);
    let live = assess(&reopened, clock(), &Open::default(), &witness, &with_thread("thread-refresh", &rows));
    assert!(matches!(live.summary.standing, Standing::Stale { .. }));
    assert_eq!((live.summary.checks.passed, live.summary.checks.stale), (0, 3));
    assert_eq!(Proof::read(&reopened).unwrap().paths, ["src/lib.rs"]);
}

#[test]
fn a_retry_in_another_directory_cannot_replace_the_project_check() {
    let task = reporting("scope", "All tests pass.", clock() + 100);
    let witness = Canned::new(Ok(found(vec![change("src/lib.rs")], "")));
    let inspect = |rows: &[Item]| assess(&task, clock(), &Open::default(), &witness, &with_thread("thread-scope", rows));
    let mut rows = vec![ran("local", "go test ./...", ToolState::Done, vec![Detail::Exit(2)])];
    rows.push(ran("away", "sh -c 'cd ../neighbor && go test ./...'", ToolState::Done, vec![Detail::Exit(0)]));
    let mixed = inspect(&rows);
    assert_eq!((mixed.summary.checks.failed, mixed.summary.checks.passed, mixed.summary.checks.stale), (1, 0, 1));
    assert!(matches!(mixed.details.claims[0].verdict, Verdict::Contradicted { .. }));
    rows.push(ran("retry", "go test ./...", ToolState::Done, vec![Detail::Exit(0)]));
    let retry = inspect(&rows);
    assert_eq!((retry.summary.checks.failed, retry.summary.checks.passed, retry.summary.checks.stale), (0, 1, 1));
    assert_eq!(retry.summary.claims.supported, 0);
    let rows = [
        ran("left", "cd clients && npm test", ToolState::Done, vec![Detail::Exit(1)]),
        ran("right", "cd services && npm test", ToolState::Done, vec![Detail::Exit(0)]),
        ran("expanded", "cd \"$WORK\" && npm test", ToolState::Done, vec![Detail::Exit(0)]),
    ];
    let separate = inspect(&rows);
    assert_eq!(separate.summary.checks, Tally { failed: 1, passed: 1, stale: 1, ..Tally::default() });
    let quoted = [
        ran("one", "cd 'group west' && pytest", ToolState::Done, vec![Detail::Exit(1)]),
        ran("two", "cd 'group east' && pytest", ToolState::Done, vec![Detail::Exit(0)]),
    ];
    assert_eq!(inspect(&quoted).summary.checks, Tally { failed: 1, passed: 1, ..Tally::default() });
}

#[test]
fn incomplete_observations_cannot_verify_a_claim() {
    let task = reporting("partial", "All tests pass.", clock() + 100);
    let mut files = found(vec![change("src/lib.rs")], "");
    files.patch.whole = false;
    let rows = [ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)])];
    let result = assess(&task, clock(), &Open::default(), &Canned::new(Ok(files)), &with_thread("thread-partial", &rows));
    assert_eq!(result.summary.checks.passed, 0);
    assert_eq!(result.details.checks.rows[0].check.currency, Currency::Unplaced);
    assert_eq!(result.summary.claims.supported, 0);
}

#[test]
fn reopened_files_require_the_reported_branch_even_at_the_same_commit() {
    use super::saved::{FIELD, ProjectTree, Proof};
    let Some(repo) = tree("project-review") else { return };
    // A delegated checkout must live outside its source repository, including in this fixture.
    let checkout = crate::testkit::scratch::Scratch::new("review-checkout");
    let root = checkout.create().canonicalize().unwrap().join("worker");
    let location = root.to_str().unwrap();
    git(&repo.root, &["worktree", "add", "-qb", "worker", location, "HEAD"]);
    let mut task = reporting("review", "Done", clock() + 100);
    task.folder = repo.root.display().to_string();
    let place = task.place.as_mut().unwrap();
    place.path = root.display().to_string();
    place.cwd = place.path.clone();
    place.branch = "worker".into();
    place.commit = repo.base;
    task.tree = WorktreeId::of_task(&task);
    write(&repo.root, "tests/one.rs", "local");
    write(&root, "src/lib.rs", "pub fn edited() {}\n");
    write(&root, "src/helper.rs", "pub fn helper() {}\n");
    let inspect = |op: &Operation| assess(op, clock(), &Open::default(), &ProjectTree(op), &Facts { folder: op.tree, ..Default::default() });
    let result = inspect(&task);
    assert!(result.details.files.rows.iter().all(|row| row.change.form == Form::Text));
    let proof = Proof::collect(&task, &result).unwrap();
    assert_eq!(proof.files, 2);
    assert_eq!(proof.paths.len(), proof.files);
    let branch = git(&repo.root, &["branch", "--show-current"]);
    let target = crate::gitops::return_edits::Target {
        project: &repo.root, worker: &root, branch: &branch, base: &task.place.as_ref().unwrap().commit, paths: &proof.paths,
    };
    assert!(target.review().is_ok());
    task.other.insert(FIELD.into(), serde_json::to_value(proof).unwrap());
    let saved = serde_json::to_vec(&task).unwrap();
    let review = || {
        let task: Operation = serde_json::from_slice(&saved).unwrap();
        let current = Proof::read(&task).unwrap().matches(&inspect(&task));
        assert_eq!(super::saved::unchanged(&task), current);
        current
    };
    assert!(review());
    git(&root, &["switch", "-qc", "peer"]);
    assert!(!review());
    git(&root, &["switch", "-q", "worker"]);
    assert!(review());
    write(&root, "src/lib.rs", "pub fn newer() {}\n");
    assert!(!review());
    assert_eq!(std::fs::read(repo.root.join("tests/one.rs")).unwrap(), b"local");
    assert_eq!(git(&repo.root, &["diff", "--name-only"]), "tests/one.rs");
    git(&repo.root, &["worktree", "remove", "--force", location]);
    std::fs::remove_dir_all(repo.root).unwrap();
}

#[test]
fn nested_rename_reopens_with_both_preimages_and_the_original_check_result() {
    use super::saved::{FIELD, ProjectTree, Proof};
    use crate::gitops::return_edits::Target;
    let Some(repo) = tree("rename-batch") else { return };
    let scratch = crate::testkit::scratch::Scratch::new("rename-worker");
    let worker = scratch.create().canonicalize().unwrap().join("checkout");
    let location = worker.to_str().unwrap();
    git(&repo.root, &["worktree", "add", "-qb", "topic", location, "HEAD"]);
    let mut task = reporting("move", "Done", clock() + 100);
    task.folder = repo.root.join("src").display().to_string();
    let place = task.place.as_mut().unwrap();
    place.path = location.into();
    place.cwd = worker.join("src").display().to_string();
    place.branch = "topic".into();
    place.commit = repo.base.clone();
    task.tree = WorktreeId::of_task(&task);
    let source = "src/lib.rs";
    let moved = "src/nested/core.rs";
    let extra = "src/nested/check.rs";
    std::fs::create_dir(worker.join("src/nested")).unwrap();
    git(&worker, &["mv", source, moved]);
    write(&worker, extra, "fn check() {}\n");
    let rows = [ran("verify", "cargo check", ToolState::Done, vec![Detail::Exit(1)])];
    let result = assess(&task, clock(), &Open::default(), &ProjectTree(&task), &with_thread("thread-move", &rows));
    assert_eq!(result.summary.files.renamed, 1);
    let proof = Proof::collect(&task, &result).unwrap();
    task.other.insert(FIELD.into(), serde_json::to_value(proof).unwrap());
    let proof = Proof::read(&task).unwrap();
    let inspect = || assess(&task, clock(), &Open::default(), &ProjectTree(&task), &Facts { folder: task.tree, ..Default::default() });
    let fresh = inspect();
    assert!(fresh.summary.gaps.contains(&Gap::NoChecks));
    assert_eq!((proof.checks.failed, proof.checks.passed), (1, 0));
    let safe = |name: &str| name.starts_with("src/");
    assert!(fresh.transfer_paths(&task, &proof, |name| name != source).is_none());
    let paths = fresh.transfer_paths(&task, &proof, safe).unwrap();
    assert!(paths.iter().any(|name| name == source));
    write(&worker, source, "replacement");
    assert!(fresh.transfer_paths(&task, &proof, safe).is_none());
    std::fs::remove_file(worker.join(source)).unwrap();
    let mut other = task.clone();
    other.child.as_mut().unwrap().native.push_str("-other");
    assert!(Proof::read(&other).is_none());
    assert!(fresh.transfer_paths(&other, &proof, safe).is_none());

    let branch = git(&repo.root, &["branch", "--show-current"]);
    let target = Target { project: &repo.root, worker: &worker, branch: &branch, base: &repo.base, paths: &paths };
    let shown = target.review().unwrap();
    write(&worker, extra, "fn newer() {}\n");
    assert!(!target.apply(&shown.fingerprint, || true));
    assert!(inspect().transfer_paths(&task, &proof, safe).is_none());
    assert!(repo.root.join(source).is_file());
    assert!(!repo.root.join(moved).exists());
    git(&repo.root, &["worktree", "remove", "--force", location]);
    std::fs::remove_dir_all(repo.root).unwrap();
}
