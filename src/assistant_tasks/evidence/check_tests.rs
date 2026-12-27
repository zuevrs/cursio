//! Which commands are checks, how a check is told to have ended, and when it stops standing. What is pinned is what is counted as what: no test here pins a word, a size or a look.

use super::scene::started;
use super::*;
use crate::chat::{Detail, Item, Tool, ToolState};
use crate::gitops::{self, CheckState};
use std::path::Path;

fn item(id: &str, kind: &str, title: &str, state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn ran(id: &str, command: &str, state: ToolState, details: Vec<Detail>) -> Item {
    item(id, "execute", &format!("Run {command}"), state, details)
}

fn edit(id: &str) -> Item {
    item(id, "edit", "src/lib.rs", ToolState::Done, vec![])
}

fn binding() -> Binding {
    Binding::of(&started("one", Path::new("/tmp/wt-one"), "base"))
}

fn told(items: &[Item]) -> Told {
    from_thread(items, "thread-one", &binding()).expect("the Thread of the task")
}

fn now(revision: &str, state: &str) -> Anchor {
    Anchor { revision: revision.into(), dirty: Dirty::default(), state: state.into(), touched: 0 }
}

fn out(line: &str) -> Detail {
    Detail::Output(line.to_string())
}

fn settled(told: Told, anchor: &Anchor) -> Vec<Check> {
    settle(told.checks, &told.edits, Some(anchor))
}

fn observed(key: &str, name: &str, source: Source, ended: Ended, order: usize) -> Observed {
    Observed { key: key.into(), name: name.into(), source, ended, order, visible: Visible::default(), page: None }
}

#[test]
fn commands_that_only_look_are_no_checks_and_commands_that_test_are() {
    let checks = [
        "cargo test",
        "cargo test --release -p one -- --nocapture",
        "cargo +nightly test",
        "RUSTFLAGS=-Dwarnings cargo clippy --all-targets",
        "env FOO=1 cargo check",
        "time cargo build --release",
        "npm test",
        "npm run lint",
        "pnpm run test:unit",
        "yarn test",
        "pytest -q",
        "python3 -m pytest tests",
        "go test ./...",
        "make test",
        "cd app && npm test",
        "cargo fmt --check",
        "cargo fmt -- --check",
        "prettier --check .",
        "gofmt -l .",
        "ruff check .",
        "tsc --noEmit",
        "./gradlew test",
        "cargo test | tail -5",
        "git status; cargo test",
    ];
    for command in checks {
        assert!(is_check(command), "{command} runs a check");
    }
    let others = [
        "",
        "   ",
        "ls -la",
        "git status",
        "echo cargo test",
        "cat Makefile",
        "cargo fmt",
        "cargo run",
        "prettier --write .",
        "npm install",
        "npm run dev",
        "make",
        "git commit -m \"run cargo test\"",
        "grep -r pytest .",
        "rg \"cargo test\" src",
        "sed -i 's/a/b/' src/lib.rs",
    ];
    for command in others {
        assert!(!is_check(command), "{command} runs no check");
    }
}

#[test]
fn a_command_that_ended_without_a_told_code_has_not_passed() {
    let told = told(&[ran("a", "cargo test", ToolState::Done, vec![out("test result: ok. 3 passed; 0 failed")])]);
    assert_eq!(told.checks.len(), 1);
    assert_eq!(told.checks[0].ended, Ended::NoCode);
    assert_eq!(told.checks[0].ended.outcome(), Outcome::Unknown, "absence of an error is not a pass, and the lines it printed are the program's words");
}

#[test]
fn a_zero_exit_cannot_hide_a_failed_check_when_the_thread_is_replayed() {
    let first = ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)]);
    let failed = ran("a", "cargo test", ToolState::Failed, vec![Detail::Exit(0)]);
    let mut mixed = ran("b", "npm test", ToolState::Done, vec![Detail::Exit(0)]);
    let Item::Tool(tool) = &mut mixed else { unreachable!() };
    tool.whole.push(Detail::Exit(101));
    let mut passed = ran("c", "cargo check", ToolState::Done, vec![Detail::Exit(0)]);
    let Item::Tool(tool) = &mut passed else { unreachable!() };
    tool.whole.push(Detail::Exit(0));
    let seen = told(&[first, failed, mixed, passed]);
    let ends: Vec<_> = seen.checks.iter().map(|check| check.ended).collect();
    assert_eq!(ends, [Ended::Failed, Ended::Code(101), Ended::Zero]);
}

#[test]
fn each_way_that_a_command_ends_comes_to_one_outcome() {
    let items = [
        ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(101)]),
        ran("b", "cargo clippy", ToolState::Failed, vec![]),
        ran("c", "npm test", ToolState::Stopped, vec![]),
        ran("d", "go test ./...", ToolState::Running, vec![]),
        ran("e", "pytest -q", ToolState::Done, vec![Detail::Exit(0)]),
        ran("f", "make check", ToolState::Failed, vec![Detail::Exit(2)]),
    ];
    let outcomes: Vec<Outcome> = told(&items).checks.iter().map(|check| check.ended.outcome()).collect();
    assert_eq!(outcomes, [Outcome::Failed, Outcome::Failed, Outcome::NotRun, Outcome::Unknown, Outcome::Passed, Outcome::Failed]);
}

#[test]
fn what_is_no_check_is_not_taken_in_and_edits_are_noted_by_their_place() {
    let items = [
        ran("a", "ls -la", ToolState::Done, vec![]),
        edit("b"),
        ran("c", "cargo test", ToolState::Done, vec![]),
        item("d", "read", "Read src/lib.rs", ToolState::Done, vec![]),
        edit("e"),
        item("f", "edit", "src/other.rs", ToolState::Failed, vec![]),
    ];
    let told = told(&items);
    assert_eq!(told.checks.len(), 1);
    assert_eq!(told.checks[0].order, 2);
    assert_eq!(told.edits, [1, 4], "a change that failed is no change of the files");
}

#[test]
fn a_check_inside_a_shell_that_was_started_for_it_is_seen() {
    let told = told(&[ran("a", "bash -lc 'cd app && npm test'", ToolState::Done, vec![])]);
    assert_eq!(told.checks.len(), 1);
    assert_eq!(told.checks[0].name, "npm test", "the name is what the command does, not the shell around it");
}

#[test]
fn rows_of_another_thread_are_refused_whole() {
    let items = [ran("a", "cargo test", ToolState::Done, vec![])];
    assert_eq!(from_thread(&items, "thread-two", &binding()).unwrap_err(), Mismatch::Thread);
    assert_eq!(from_thread(&items, "", &binding()).unwrap_err(), Mismatch::Thread);
    let mut unstarted = started("one", Path::new("/tmp/wt-one"), "base");
    unstarted.child = None;
    assert_eq!(from_thread(&items, "thread-one", &Binding::of(&unstarted)).unwrap_err(), Mismatch::Thread, "a task that has no Thread has said nothing");
}

#[test]
fn a_call_told_again_is_one_check_as_it_was_told_last() {
    let items = [
        ran("a", "cargo test", ToolState::Running, vec![]),
        ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(1)]),
        ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(1)]),
    ];
    let told = told(&items);
    assert_eq!(told.checks.len(), 1);
    assert_eq!(told.checks[0].ended, Ended::Code(1));
}

#[test]
fn what_a_command_printed_is_cut_to_its_last_lines_and_has_no_secret() {
    let mut lines: Vec<Detail> = (0..40).map(|at| out(&format!("line {at}"))).collect();
    lines.push(out("Authorization: Bearer abcdef0123456789"));
    lines.push(Detail::Left(500));
    lines.push(Detail::Exit(1));
    let told = told(&[ran("a", "cargo test", ToolState::Done, lines)]);
    let visible = &told.checks[0].visible;
    assert!(visible.tail.len() <= check::MOST_TAIL);
    assert!(visible.tail.iter().all(|line| !line.contains("abcdef0123456789")), "a secret is taken out of what is shown: {:?}", visible.tail);
    assert!(visible.tail.last().is_some_and(|line| line.contains("Bearer")), "the last lines are the ones kept");
    assert_eq!(visible.lines, 41 + 500, "lines that the Thread left out are counted among those that were printed");
}

#[test]
fn a_service_says_passed_and_that_is_the_only_pull_request_pass() {
    let states = [
        (CheckState::Passed, Outcome::Passed),
        (CheckState::Failed, Outcome::Failed),
        (CheckState::Pending, Outcome::Unknown),
        (CheckState::Skipped, Outcome::Skipped),
        (CheckState::Cancelled, Outcome::NotRun),
        (CheckState::Unknown, Outcome::Unknown),
    ];
    for (state, want) in states {
        let pull = pull_with("abc", vec![gitops::Check { name: "unit".into(), state, workflow: None, url: None }]);
        let seen = from_pull(&pull);
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].ended.outcome(), want, "{state:?}");
    }
}

fn pull_with(head: &str, items: Vec<gitops::Check>) -> gitops::Pr {
    gitops::Pr {
        number: 7,
        state: gitops::PrState::Open,
        url: "https://github.com/a/b/pull/7".into(),
        title: "A change".into(),
        draft: false,
        mergeable: gitops::Mergeable::Yes,
        review: None,
        head: "task/one".into(),
        base: "main".into(),
        head_sha: head.into(),
        checks: gitops::Checks { summary: gitops::Summary::Unknown, items },
    }
}

#[test]
fn only_a_web_page_is_made_a_link_and_a_workflow_is_part_of_the_name() {
    let pull = pull_with(
        "abc",
        vec![
            gitops::Check { name: "unit".into(), state: CheckState::Failed, workflow: Some("ci".into()), url: Some("https://github.com/a/b/actions/runs/1".into()) },
            gitops::Check { name: "lint".into(), state: CheckState::Passed, workflow: None, url: Some("file:///etc/passwd".into()) },
            gitops::Check { name: "docs".into(), state: CheckState::Passed, workflow: None, url: Some("javascript:alert(1)".into()) },
        ],
    );
    let seen = from_pull(&pull);
    assert_eq!(seen[0].name, "ci / unit");
    assert_eq!(seen[0].page.as_deref(), Some("https://github.com/a/b/actions/runs/1"));
    assert_eq!(seen[1].page, None);
    assert_eq!(seen[2].page, None);
}

#[test]
fn a_check_of_the_pull_request_is_tied_to_the_commit_github_had() {
    let pulled = |head: &str| from_pull(&pull_with(head, vec![gitops::Check { name: "unit".into(), state: CheckState::Passed, workflow: None, url: None }]));
    let same = settle(pulled("abc"), &[], Some(&now("abc", "s")));
    assert_eq!(same[0].currency, Currency::Current);
    let other = settle(pulled("def"), &[], Some(&now("abc", "s")));
    assert_eq!(other[0].currency, Currency::OtherRevision { was: "def".into() });
    let none = settle(pulled(""), &[], Some(&now("abc", "s")));
    assert_eq!(none[0].currency, Currency::Unplaced, "a result that says no commit cannot be tied to this one");
}

#[test]
fn a_kept_run_stands_only_for_the_commit_and_files_it_ran_against() {
    let run = |revision: &str, state: &str, code: Option<i32>| RunRecord { key: "r1".into(), name: "cargo test".into(), code, revision: revision.into(), state: state.into(), tail: vec!["ok".into()] };
    let here = now("abc", "s1");
    let current = settle(from_runs(&[run("abc", "s1", Some(0))]), &[], Some(&here));
    assert_eq!((current[0].outcome, &current[0].currency), (Outcome::Passed, &Currency::Current));
    let moved = settle(from_runs(&[run("def", "s1", Some(0))]), &[], Some(&here));
    assert_eq!(moved[0].currency, Currency::OtherRevision { was: "def".into() });
    let edited = settle(from_runs(&[run("abc", "s0", Some(0))]), &[], Some(&here));
    assert_eq!(edited[0].currency, Currency::Changed);
    let signalled = settle(from_runs(&[run("abc", "s1", None)]), &[], Some(&here));
    assert_eq!(signalled[0].outcome, Outcome::NotRun, "a run that a signal ended did not come to an end of its own");
    let failed = settle(from_runs(&[run("abc", "s1", Some(3))]), &[], Some(&here));
    assert_eq!(failed[0].outcome, Outcome::Failed);
}

#[test]
fn a_file_edited_after_a_check_makes_the_check_older_than_the_files() {
    let items = [
        ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)]),
        edit("b"),
        ran("c", "cargo clippy", ToolState::Done, vec![Detail::Exit(0)]),
    ];
    let checks = settled(told(&items), &now("abc", "s"));
    assert_eq!(checks[0].currency, Currency::AfterEdit);
    assert_eq!(checks[1].currency, Currency::Current);
    let counted = tally(&checks);
    assert_eq!((counted.passed, counted.stale), (1, 1), "the pass from before the edit is not one that counts");
}

#[test]
fn a_later_run_of_the_same_check_is_the_one_that_counts() {
    let items = [
        ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(1)]),
        ran("b", "cargo test", ToolState::Done, vec![Detail::Exit(0)]),
        ran("c", "cargo clippy", ToolState::Done, vec![Detail::Exit(2)]),
        ran("d", "cargo clippy", ToolState::Done, vec![Detail::Exit(2)]),
    ];
    let checks = settled(told(&items), &now("abc", "s"));
    let currencies: Vec<&Currency> = checks.iter().map(|check| &check.currency).collect();
    assert_eq!(currencies, [&Currency::Superseded, &Currency::Current, &Currency::Superseded, &Currency::Current]);
    let counted = tally(&checks);
    assert_eq!((counted.passed, counted.failed, counted.stale), (1, 1, 0), "a replaced check is neither counted nor stale");
}

#[test]
fn a_pass_does_not_hide_a_failure_of_another_check_and_nothing_is_merged() {
    let items = [
        ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(0)]),
        ran("b", "cargo clippy", ToolState::Done, vec![Detail::Exit(1)]),
        ran("c", "npm test", ToolState::Stopped, vec![]),
        ran("d", "go test ./...", ToolState::Done, vec![]),
        ran("e", "pytest -q", ToolState::Running, vec![]),
    ];
    let checks = settled(told(&items), &now("abc", "s"));
    let counted = tally(&checks);
    assert_eq!((counted.passed, counted.failed, counted.skipped, counted.not_run, counted.unknown), (1, 1, 0, 1, 2));
    assert_eq!(counted.counted(), 5);
}

#[test]
fn skipped_is_neither_passed_nor_failed() {
    let skipped = observed("k", "ci / docs", Source::Pull { number: 1, head: Some("abc".into()) }, Ended::Skipped, 0);
    let checks = settle(vec![skipped], &[], Some(&now("abc", "s")));
    let counted = tally(&checks);
    assert_eq!((counted.passed, counted.failed, counted.skipped), (0, 0, 1));
}

#[test]
fn the_same_check_told_twice_by_its_key_is_counted_once() {
    let one = observed("pull:7:unit", "unit", Source::Pull { number: 7, head: Some("abc".into()) }, Ended::Green, 0);
    let checks = settle(vec![one.clone(), one], &[], Some(&now("abc", "s")));
    assert_eq!(checks.len(), 1);
    assert_eq!(tally(&checks).passed, 1);
}

#[test]
fn checks_of_a_thread_and_of_a_pull_request_with_one_name_do_not_replace_each_other() {
    let thread = observed("a", "cargo test", Source::Thread { call: "a".into() }, Ended::Code(1), 3);
    let pull = observed("pull:7:cargo test", "cargo test", Source::Pull { number: 7, head: Some("abc".into()) }, Ended::Green, 0);
    let checks = settle(vec![thread, pull], &[], Some(&now("abc", "s")));
    assert!(checks.iter().all(|check| check.currency == Currency::Current));
}

#[test]
fn a_check_serializes_and_reads_back_as_it_was() {
    let checks = settled(told(&[ran("a", "cargo test", ToolState::Done, vec![Detail::Exit(2)])]), &now("abc", "s"));
    let text = serde_json::to_string(&checks).unwrap();
    let back: Vec<Check> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, checks);
}

#[test]
fn a_partial_run_cannot_verify_a_report_and_a_complete_retry_can() {
    let partial = ran("a", "npm test", ToolState::Done, vec![out("Tests: 1 skipped, 4 passed"), Detail::Exit(0)]);
    let retry = ran("b", "npm test", ToolState::Done, vec![out("Tests: 5 passed"), Detail::Exit(0)]);
    let here = now("abc", "files");
    let items = [partial, retry];
    let first = settled(told(&items[..1]), &here);
    assert_eq!((tally(&first).unknown, tally(&first).failed), (1, 0));
    let again = settled(told(&items), &here);
    assert_eq!((tally(&again).passed, tally(&again).unknown), (1, 0));
}

#[test]
fn a_service_and_a_call_can_share_a_key_without_replacing_one_another() {
    let call = observed("shared", "unit", Source::Thread { call: "shared".into() }, Ended::Failed, 1);
    let run = observed("shared", "unit", Source::Run { revision: "abc".into(), state: "files".into() }, Ended::Zero, 0);
    let checks = settle(vec![call, run], &[], Some(&now("abc", "files")));
    assert_eq!((tally(&checks).passed, tally(&checks).failed), (1, 1));
}

#[test]
fn quoted_examples_and_wrappers_are_not_successful_checks() {
    for command in ["echo 'try ; cargo test ; now'", "rg \"x && npm test\" .", "echo ok # ; pytest"] {
        assert!(!is_check(command), "{command}");
    }
    for command in ["cargo test --no-run", "pytest | tail", "cargo test || true", "cargo test && echo ok"] {
        let checks = settled(told(&[ran("job", command, ToolState::Done, vec![Detail::Exit(0)])]), &now("abc", "files"));
        assert_eq!(tally(&checks).unknown, 1, "{command}");
    }
}

#[test]
fn a_truncated_log_and_a_filtered_saved_run_do_not_certify_the_suite() {
    let calls = [ran("c", "cargo test", ToolState::Done, vec![Detail::Left(10), Detail::Exit(0)])];
    assert_eq!(tally(&settled(told(&calls), &now("head", "state"))).unknown, 1);
    let mut run = RunRecord {
        key: "key".into(), name: "pytest".into(), code: Some(0), revision: "head".into(), state: "state".into(),
        tail: vec!["1 passed, 1 deselected in 0.1s".into()],
    };
    let outcome = |record: &RunRecord| from_runs(std::slice::from_ref(record))[0].ended.outcome();
    assert_eq!(outcome(&run), Outcome::Unknown);
    run.tail = vec!["1 failed in 0.1s".into()];
    assert_eq!(outcome(&run), Outcome::Failed);
    run.tail = vec!["2 passed in 0.1s".into()];
    assert_eq!(outcome(&run), Outcome::Passed);
}
