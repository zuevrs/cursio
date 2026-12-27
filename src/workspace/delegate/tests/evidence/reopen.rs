//! A result of a helper that is looked at again after the work went on (`workspace/delegate/evidence.rs`): the helper was followed up, its Worktree moved, its Thread was put in another conversation or
//! came back from a session that stopped short, a file was taken away, or Cursio started again. What stands under a result is of its own task, Worktree and Thread as they are when it is looked at, and
//! nothing of another round, another conversation or another project takes its place. Real git repositories in folders of the test's own are read; the helpers are stand-ins that write down what they
//! were asked, so that no agent is started, no check is run and nothing is sent anywhere.

use super::*;
use crate::assistant_tasks::evidence::{Cause, Verdict};

/// An answer that was cut where the words were too many (`Report::cut`): its last sentence is not whole.
const CUT: &str = "Changed the parser. All tests pass. The unit suite passed on linux but the integration tests […]";

/// A command that the Thread of a helper began.
fn began(call: &str, command: &str) -> Event {
    Event::ToolBegan { id: call.into(), title: command.into(), kind: "execute".into(), parent: None, agent: None, args: None }
}

/// The pane that has the keys in the tab that is in front.
fn front(cx: &mut TestAppContext, world: &World) -> PaneId {
    cx.update(|cx| {
        let ws = world.ws.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The tab of Mira's Thread is put in front.
fn to_mira(cx: &mut TestAppContext, world: &World) {
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.active = 0));
}

/// Cursio starts again: the window knows nothing of what it looked at, and the records are what there is.
fn restart(cx: &mut TestAppContext, world: &World) {
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            let (stores, doors, health) = (ws.delegate.stores.clone(), ws.delegate.doors.clone(), ws.delegate.health.clone());
            let mut fresh = Delegate::new(stores.people.clone());
            fresh.stores = stores;
            fresh.doors = doors;
            fresh.health = health;
            ws.delegate = fresh;
        })
    });
}

/// A second project, a repository of its own that holds the file names that the world's holds (`src/parser.rs`), and a Worktree of it called `name`: the commit it was made from, and its folder. None where
/// git is not here.
fn other_project(world: &World, name: &str) -> Option<(String, PathBuf, PathBuf)> {
    let root = crate::testkit::scratch::fresh_project(&format!("evidence-project-{}", world.tag));
    git(&root, &["init", "-q", "-b", "main"])?;
    std::fs::create_dir_all(root.join("src")).ok()?;
    std::fs::write(root.join("src/parser.rs"), "fn parse() {}\n").ok()?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "first"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let path = crate::testkit::scratch::fresh(&format!("evidence-project-trees-{}", world.tag)).join(name);
    git(&root, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &path.to_string_lossy(), "HEAD"])?;
    Some((base, crate::os_fs::canonical(&path).ok()?, crate::os_fs::canonical(&root).ok()?))
}

/// The file that a press on the row `name` of the result `told` of the helper in `pane` opens, with the viewer put away first: none where nothing was opened.
fn opened(cx: &mut TestAppContext, world: &World, pane: PaneId, told: &Evidenced, name: &str) -> Option<PathBuf> {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.preview_close(window, cx));
    let spot = told.result.details.files.rows.iter().find(|row| row.change.path == name).expect("the result names the file").link.clone();
    asks(cx, world, MINE, EvidenceAct::Go { pane, spot });
    cx.update(|cx| world.ws.read(cx).preview_path())
}

#[gpui_kit::test]
fn identical_reports_in_different_rounds_get_separate_evidence(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-identical-rounds");
    let op = begin_by_press(cx, &world, "Check the parser");
    ran(cx, &world, CHILD, "first", "cargo test", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Finished.");
    let before = told_of(cx, &world, CHILD).expect("first assessment");
    assert_eq!(before.result.details.checks.rows.len(), 1);
    hears(cx, &world, CHILD, &[Event::User { text: "Check again".into(), queued: false, files: Vec::new() }]);
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Finished.");
    let next = told_of(cx, &world, CHILD).expect("follow-up assessment");
    assert_ne!(before.key, next.key);
    assert_eq!(next.key, task_of(&world, &op).id.report_key(1));
    assert!(next.result.details.checks.rows.is_empty());
    assert_eq!(next.result.summary.checks.counted(), 0);
    deliver(cx, &world, None, &op, "Check the parser", "Finished.");
    assert_eq!(reports(cx, &world).len(), 2);
    assert!(Rc::ptr_eq(&next.result, &told_of(cx, &world, CHILD).unwrap().result));
}

#[gpui_kit::test]
fn the_answer_to_a_follow_up_stands_from_its_own_first_look_and_not_from_where_the_round_before_it_stood(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-round");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
    let first = told_of(cx, &world, CHILD).expect("a line");
    assert!(!matches!(first.result.summary.standing, Standing::Stale { .. }), "the first answer stands as it was seen: {:?}", first.result.summary.standing);

    // The helper is followed up and works on, as it was asked to: its Worktree is not where the first answer left it, and the answer to the follow-up is a result of its own.
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\nthree\n").expect("a file");
    std::fs::write(trees[0].join("b.txt"), "four\n").expect("a file");
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Fixed.");
    let second = told_of(cx, &world, CHILD).expect("a line");
    let mut paths = paths_of(&second);
    paths.sort();
    assert_eq!((second.said.as_str(), paths), ("Fixed.", vec!["a.txt".to_string(), "b.txt".to_string()]), "the line is of the new answer and the files are the Worktree's as it stands now");
    assert!(
        !matches!(second.result.summary.standing, Standing::Stale { .. }),
        "the Worktree that the helper was asked to move on is not an answer that is out of date: {:?}",
        second.result.summary.standing
    );

    // From there on it is judged as any result is: a file that comes after it makes it out of date.
    std::fs::write(trees[0].join("c.txt"), "five\n").expect("a file");
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let later = told_of(cx, &world, CHILD).expect("a line");
    assert!(matches!(later.result.summary.standing, Standing::Stale { .. }), "{:?}", later.result.summary.standing);
}

#[gpui_kit::test]
fn a_result_that_the_thread_tells_again_when_it_comes_back_from_its_history_is_not_made_current_by_it(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-told-again");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
    let first = told_of(cx, &world, CHILD).expect("a line");
    assert!(!matches!(first.result.summary.standing, Standing::Stale { .. }), "it stands as it was seen: {:?}", first.result.summary.standing);

    // The Worktree stands on another commit after the result, and no file is written: nothing but what the first look kept can say so.
    git(&trees[0], &["add", "-A"]).expect("staged");
    git(&trees[0], &["commit", "-q", "-m", "more"]).expect("committed");
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let on_another_commit = |cx: &mut TestAppContext| match told_of(cx, &world, CHILD).expect("a line").result.summary.standing.clone() {
        Standing::Stale { causes } => causes.iter().any(|cause| matches!(cause, Cause::Revision { .. })),
        _ => false,
    };
    assert!(on_another_commit(cx), "the result says that it stands on another commit now");

    // The Thread of the assistant comes back from its history and tells the row of the same result again, with the report that the record still holds: it is the same result, and it is not made to
    // stand by being told once more.
    deliver(cx, &world, None, &op, "Check the parser", "Three inputs fail.");
    assert!(on_another_commit(cx), "a result that is told again as the very same one is still out of date");
}

#[gpui_kit::test]
fn a_command_that_nobody_told_the_end_of_has_no_result_told_and_only_one_that_a_person_stopped_was_not_run(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-no-end");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    // The Thread of the helper came back from its session, which stopped in the middle of a command: nobody told how that one ended. Another command was stopped by a person, and that is said.
    hears(cx, &world, CHILD, &[began("call-a", "cargo test --release"), Event::Resumed { loaded: true, told: 1 }]);
    let stopped = Event::ToolEnded { id: "call-b".into(), title: "cargo clippy".into(), ok: false, details: Vec::new(), stopped: true };
    hears(cx, &world, CHILD, &[began("call-b", "cargo clippy"), stopped]);
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Stopped before the end.");

    let told = told_of(cx, &world, CHILD).expect("a line");
    let checks = &told.result.summary.checks;
    assert_eq!((checks.unknown, checks.not_run), (1, 1), "no word of how a command ended is not a word that it was not run: {checks:?}");
    assert_eq!(checks.passed + checks.failed, 0, "and it is no pass and no failure either");

    // A word that comes after it is taken: the command ended, and the next look says what it ended with.
    let ended = Event::ToolEnded { id: "call-a".into(), title: "cargo test --release".into(), ok: true, details: vec![Detail::Exit(0)], stopped: false };
    hears(cx, &world, CHILD, &[ended]);
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let now = told_of(cx, &world, CHILD).expect("a line");
    let checks = &now.result.summary.checks;
    assert_eq!((checks.passed, checks.unknown, checks.not_run), (1, 0, 1), "{checks:?}");
}

#[gpui_kit::test]
fn after_a_restart_a_result_that_is_told_is_looked_at_from_the_record_the_worktree_and_the_thread_as_they_come_back(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-restart");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
    assert!(told_of(cx, &world, CHILD).is_some(), "the result was looked at before");

    // Cursio starts again. Nothing of what was looked at is kept, and nothing of it is made up: a result that was told before gets no line until it is told again (not supported).
    restart(cx, &world);
    assert!(told_of(cx, &world, CHILD).is_none(), "no line is held for a result that was told before the restart");
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegate_evidence_held()), 0, "and no result of it");

    // The session of the helper is told again and stops in the middle of the command that it ran last, so nobody tells how that one ended. The answer that the record holds was cut, and the file that the
    // Worktree holds carries a time a good while after it.
    // MENDED TO THE NEW FACT: the answer was put a hundred seconds before now, which made it older than the folder of its own Worktree, and a folder that is younger than the answer is no longer read as
    // the task's (`evidence::look`). The answer is made now, as an answer is made after its Worktree, and it is the file that is later: what the assertions say of it is as it was.
    let hello = Event::Hello { who: "Codex".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("child-1".into()) };
    hears(cx, &world, CHILD, &[Event::Reset, hello, began("call-b", "cargo test --release"), Event::Resumed { loaded: true, told: 2 }]);
    let (at, link) = (world.stores.tasks.now(), serde_json::to_value(link_of(&world, &op)).expect("a link"));
    write_task(&file, &op, |task| {
        task["report"] = serde_json::json!({ "kind": "result", "text": CUT, "at": at, "link": link, "cut": true });
    });
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(100);
    crate::os_fs::set_modified(&trees[0].join("a.txt"), later).expect("the file is given a later time");
    deliver(cx, &world, None, &op, "Check the parser", CUT);

    let told = told_of(cx, &world, CHILD).expect("a result that is told after the restart is looked at");
    let (checks, claims) = (&told.result.summary.checks, &told.result.details.claims);
    // A changed file makes the check stale. The unfinished command still has no known outcome in its detail.
    assert_eq!((checks.unknown, checks.not_run, checks.failed, checks.passed, checks.stale), (0, 0, 0, 0, 1));
    let rows = &told.result.details.checks.rows;
    assert_eq!(rows.len(), 1, "the Thread that was before the restart is not counted");
    assert_eq!(rows[0].check.outcome, CheckOutcome::Unknown);
    assert_eq!(rows[0].check.currency, Currency::Changed);
    assert_eq!(claims.len(), 1, "only the whole sentences of an answer that was cut are read for what it claims: {claims:?}");
    assert_eq!(claims[0].verdict, Verdict::Outdated, "an older check cannot support a claim about the edited file");
    assert_eq!(paths_of(&told), ["a.txt"], "the files are the Worktree's as it is");
    let Standing::Stale { causes } = &told.result.summary.standing else { panic!("a file written after the answer was made: {:?}", told.result.summary.standing) };
    assert!(causes.contains(&Cause::Edited), "the time of the answer is the one thing that tells it: {causes:?}");
}

#[gpui_kit::test]
fn a_worktree_made_again_at_its_path_in_the_second_of_the_result_is_gone_for_a_result_that_is_first_looked_at_after_a_restart(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-kept-folder");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    // The way a person does it: the card of an Edit task is pressed, and the dispatcher makes the Worktree from the commit of the project. What the helper did is a change in it.
    let op = begin_edit(cx, &world, "Fix the parser");
    let tree = tree_of(&world, &op);
    let Some(first) = WorktreeId::of(&tree) else { return println!("SKIPPED: this disk does not tell one folder from another") };
    // Dispatch pins the folder before the first edit. Completion must keep that same identity.
    assert_eq!(task_of(&world, &op).tree, Some(first), "the launch pins the original Worktree");
    change_line(&tree, "src/lib.rs", 9, "changed");
    edit_session(cx, &world, CHILD, &op);

    // The Thread of the helper works, says what it found and rests, as its session would tell it: the window sees it rest, and the records keep the end, with the folder that the Worktree was.
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    hears(cx, &world, CHILD, &[Event::Said { text: "One file changed.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    for _ in 0..8 {
        settle(cx, world.handle);
        if task_of(&world, &op).phase == Phase::Ended {
            break;
        }
    }
    let ended = task_of(&world, &op);
    assert_eq!((ended.phase, ended.tree), (Phase::Ended, Some(first)), "the end is kept, and with it which folder the Worktree was as the disk names it");
    assert_eq!(world.wires.told().len(), 1, "and it was told to the Thread that handed the task out, once");

    // The result is shown in the Thread of the assistant from the record, as the door of the window shows it, and its line names the file that the helper changed.
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_row_for_test(&op, cx)).expect("the Thread of the assistant is open");
    for _ in 0..40 {
        settle(cx, world.handle);
        if told_of(cx, &world, CHILD).is_some() {
            break;
        }
    }
    let before = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(paths_of(&before), ["src/lib.rs"], "the file of the Worktree that the task worked in");
    assert!(!matches!(before.result.summary.standing, Standing::Unavailable { .. }), "{:?}", before.result.summary.standing);

    // The Worktree is taken away and another is made at its place at once, with a file of its own. The record says that the result was written in the very second that the new folder was made in, so that
    // its age cannot say that the folder is another one: which folder it is, as the disk names it, is all there is to go by.
    assert!(git(&world.root, &["worktree", "remove", "--force", &tree.to_string_lossy()]).is_some(), "git took the Worktree away");
    assert!(git(&world.root, &["worktree", "add", "-q", "-b", "cursio/made-again", &tree.to_string_lossy(), "HEAD"]).is_some(), "and made another in its place");
    change_line(&tree, "src/lib.rs", 9, "of the task that came later");
    let born = std::fs::metadata(&tree).and_then(|meta| meta.created()).ok().and_then(|born| born.duration_since(std::time::UNIX_EPOCH).ok()).map(|born| born.as_secs());
    let Some(second) = born else { return println!("SKIPPED: this disk does not say when a folder was made") };
    if WorktreeId::of(&tree).is_none_or(|now| now == first) {
        return println!("SKIPPED: this disk does not tell a folder that was made again from the one before it");
    }
    write_task(&file, &op, |task| task["report"]["at"] = serde_json::json!(second));

    // Cursio starts again, and the result is shown from the record once more: this window never looked at the first folder, so only the record can say which folder the result is of.
    restart(cx, &world);
    assert!(told_of(cx, &world, CHILD).is_none(), "no line is held for a result that was told before the restart");
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_row_for_test(&op, cx)).expect("the Thread of the assistant is open");
    for _ in 0..40 {
        settle(cx, world.handle);
        if told_of(cx, &world, CHILD).is_some() {
            break;
        }
    }
    let after = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(after.result.summary.standing, Standing::Unavailable { why: Why::Gone }, "the folder that stands at the place is not the one that the task ended in, whatever the time of the result says");
    assert!(paths_of(&after).is_empty(), "nothing of the other task's work is shown under the result of this one: {:?}", paths_of(&after));

    // The file that the line named before is not opened from the folder that stands there now.
    assert_eq!(opened(cx, &world, CHILD, &before, "src/lib.rs"), None, "a press for it opens nothing");
}

#[gpui_kit::test]
fn two_projects_that_name_the_same_file_call_and_round_keep_each_result_to_its_own_worktree_and_thread(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-roots");
    let Some((base_a, trees)) = worktrees(&world, &["first"]) else { return println!("SKIPPED: git is not here") };
    let Some((base_b, tree_b, root_b)) = other_project(&world, "first") else { return println!("SKIPPED: git is not here") };
    let tree_a = trees[0].clone();
    // A Project assistant cannot gain another Project through its sheet.
    // Keep both results live, each under its own approved caller and binding.
    let request = Proposal { folder: Some(root_b.clone()), ..proposal("Second check", &[]) };
    assert!(propose(cx, &world, request.clone()).is_err());
    assert!(world.wires.begun().is_empty());
    let one = begin_by_press(cx, &world, "First check");
    let hello = Event::Hello {
        who: "Claude Code".into(), cwd: root_b.to_string_lossy().into_owned(), ready: true, session: Some(format!("{}-other", world.tag)),
    };
    hears(cx, &world, OTHER, &[Event::Reset, hello]);
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.assistant_thread_for_test(OTHER, "Bo", &root_b, None, cx));
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_propose(OTHER, request, window, cx)).expect("a second project");
    settle(cx, world.handle);
    let offer = cx.update(|cx| world.ws.read(cx).delegation_of(OTHER, cx).offers.last().cloned()).expect("a second card");
    let approval = DelegateAct::Approve { key: offer.key, op: offer.op.clone(), digest: offer.digest };
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_event(OTHER, approval, window, cx));
    settle(cx, world.handle);
    settle(cx, world.handle);
    let two = offer.op;
    assert_eq!(Path::new(&task_of(&world, &two).folder), root_b.as_path());
    assert_ne!(task_of(&world, &one).owner, task_of(&world, &two).owner);
    put_in(&file, &one, "first", &tree_a, &base_a);
    put_in(&file, &two, "first", &tree_b, &base_b);
    std::fs::write(tree_a.join("src/parser.rs"), "fn parse() {}\nfn one() {}\n").expect("a file");
    std::fs::write(tree_b.join("src/parser.rs"), "fn parse() {}\nfn one() {}\nfn two() {}\nfn three() {}\n").expect("a file");
    ran(cx, &world, CHILD, "call-1", "cargo test --release", Some(101));
    ran(cx, &world, SECOND, "call-1", "cargo test --release", None);
    let key = |op: &str| {
        let task = task_of(&world, op);
        task.id.report_key(task.round)
    };
    let (key_one, key_two) = (key(&one), key(&two));
    assert_ne!(key_one, key_two, "the first round of one task is not the first round of another");
    deliver(cx, &world, Some(&file), &one, "First check", "The first is done.");
    deliver(cx, &world, Some(&file), &two, "Second check", "The second is done.");

    let first = told_of(cx, &world, CHILD).expect("a line");
    let second = cx.update(|cx| world.ws.read(cx).delegate_evidence_of(OTHER, SECOND)).expect("Bo's line");
    assert!(told_of(cx, &world, SECOND).is_none());
    assert!(cx.update(|cx| world.ws.read(cx).delegate_evidence_of(OTHER, CHILD).is_none()));
    assert_eq!((paths_of(&first), paths_of(&second)), (vec!["src/parser.rs".to_string()], vec!["src/parser.rs".to_string()]), "the same name in both");
    assert_eq!((Path::new(&first.result.binding.path), Path::new(&second.result.binding.path)), (tree_a.as_path(), tree_b.as_path()), "each result is of its own Worktree");
    assert_eq!((first.result.summary.files.added, second.result.summary.files.added), (1, 3), "and holds what that one holds");
    let (a, b) = (&first.result.summary.checks, &second.result.summary.checks);
    assert_eq!((a.failed, a.unknown, b.failed, b.unknown), (1, 0, 0, 1), "each has the command of its own Thread, though the call has the same name in both");

    // The same place is named by both results, and the file that it leads to is the one of the row that it is pressed under.
    assert_eq!(opened(cx, &world, CHILD, &first, "src/parser.rs"), Some(tree_a.join("src/parser.rs")));
    let file_b = second.result.details.files.rows[0].link.clone();
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.preview_close(window, cx));
    asks(cx, &world, MINE, EvidenceAct::Go { pane: SECOND, spot: file_b.clone() });
    assert_eq!(super::opened(cx, &world), None, "Mira cannot open Bo's file");
    asks(cx, &world, OTHER, EvidenceAct::Go { pane: SECOND, spot: file_b });
    assert_eq!(super::opened(cx, &world), Some(tree_b.join("src/parser.rs")));

    // A command is found by the Thread that ran it: a press that is for the other's, with the same name of the call, is not made.
    let output = |told: &Evidenced| told.result.details.checks.rows[0].output.clone().expect("the card of the command");
    let (out_a, out_b) = (output(&first), output(&second));
    assert_ne!(out_a, out_b, "the Thread is a part of the place");
    to_mira(cx, &world);
    let before = front(cx, &world);
    for (pane, spot) in [(CHILD, out_b.clone()), (SECOND, out_a)] {
        asks(cx, &world, MINE, EvidenceAct::Go { pane, spot });
        assert_eq!(front(cx, &world), before, "a command of another Thread brings nothing forward");
    }
    asks(cx, &world, MINE, EvidenceAct::Go { pane: SECOND, spot: out_b.clone() });
    assert_eq!(front(cx, &world), before, "the right call under the wrong assistant is refused");
    asks(cx, &world, OTHER, EvidenceAct::Go { pane: SECOND, spot: out_b });
    assert_eq!(front(cx, &world), SECOND, "and the command of the Thread that ran it comes forward");
}

#[gpui_kit::test]
fn an_earlier_claim_that_is_opened_after_the_worktree_moved_on_and_the_thread_was_recycled_takes_nothing_of_the_new_one(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-recycled");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "All tests pass.");
    let first = told_of(cx, &world, CHILD).expect("a line");
    assert!(matches!(first.result.details.claims[0].verdict, Verdict::Contradicted { .. }), "the command that failed is what the claim is held against: {:?}", first.result.details.claims);

    // The Worktree moves on (a commit, and a file after it), and the pane of the helper holds another conversation now, in which a command passed.
    git(&trees[0], &["add", "-A"]).expect("staged");
    git(&trees[0], &["commit", "-q", "-m", "more"]).expect("committed");
    std::fs::write(trees[0].join("b.txt"), "two\n").expect("a file");
    let hello = Event::Hello { who: "Codex".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("another-conversation".into()) };
    hears(cx, &world, CHILD, &[Event::Reset, hello]);
    ran(cx, &world, CHILD, "call-z", "cargo test --release", Some(0));

    assert_eq!(task_of(&world, &op).report.as_ref().map(|report| report.text.as_str()), Some("All tests pass."), "recycling the pane cannot replace its saved result");
    // The earlier claim is opened now: the line is of the answer that was told, and what stands is what is true now.
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let now = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(now.said, "All tests pass.", "the row says what it said");
    let Standing::Stale { causes } = &now.result.summary.standing else { panic!("the Worktree moved on: {:?}", now.result.summary.standing) };
    assert!(causes.iter().any(|cause| matches!(cause, Cause::Revision { .. })), "and the line says that it stands on another commit: {causes:?}");
    assert!(now.result.summary.gaps.iter().any(|gap| matches!(gap, Gap::ThreadMismatch { .. })), "and that the Thread is not the task's: {:?}", now.result.summary.gaps);
    assert_eq!((now.result.summary.checks.passed, now.result.summary.checks.failed), (0, 0), "no command of the Thread that stands there now is counted, and none of the Thread that was there before");
    assert!(now.result.details.checks.rows.is_empty(), "and none is listed");
    assert_eq!(now.result.details.claims[0].verdict, Verdict::Unsupported, "so the claim is held against nothing, and is not called true by a pass that was not the task's");

    // A press for a command that the earlier look named, or for the one of the Thread that stands there now, is not made. A file that the result names still opens, from the Worktree of the task.
    to_mira(cx, &world);
    for (thread, call) in [("child-1", "call-a"), ("another-conversation", "call-z")] {
        let spot = Spot::Output { thread: thread.into(), call: call.into() };
        asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot });
        assert_eq!(front(cx, &world), MINE, "a command of {thread} is not the result's");
    }
    assert_eq!(opened(cx, &world, CHILD, &now, "a.txt"), Some(trees[0].join("a.txt")));
}

#[gpui_kit::test]
fn a_file_that_was_taken_away_or_replaced_after_the_look_is_not_opened_for_the_result_that_named_it(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-replaced");
    let Some((base, trees)) = worktrees(&world, &["first", "second"]) else { return println!("SKIPPED: git is not here") };
    let one = begin_by_press(cx, &world, "First check");
    let two = begin_by_press(cx, &world, "Second check");
    put_in(&file, &one, "first", &trees[0], &base);
    put_in(&file, &two, "second", &trees[1], &base);
    for name in ["gone.txt", "link.txt", "folder.txt", "kept.txt"] {
        std::fs::write(trees[0].join(name), "of the first\n").expect("a file");
    }
    std::fs::write(trees[1].join("link.txt"), "of the second\n").expect("a file");
    deliver(cx, &world, Some(&file), &one, "First check", "The first is done.");
    deliver(cx, &world, Some(&file), &two, "Second check", "The second is done.");
    let (first, second) = (told_of(cx, &world, CHILD).expect("a line"), told_of(cx, &world, SECOND).expect("a line"));
    assert_eq!(opened(cx, &world, CHILD, &first, "kept.txt"), Some(trees[0].join("kept.txt")), "a file that is where the result said it is opens");
    assert_eq!(opened(cx, &world, SECOND, &second, "link.txt"), Some(trees[1].join("link.txt")), "and the other task's file of the same name is the other task's");

    // Between the look and the press a file is taken away, and another is put in its place by a folder. What the result named is not what the Worktree holds, and nothing is opened.
    std::fs::remove_file(trees[0].join("gone.txt")).expect("the file goes");
    std::fs::remove_file(trees[0].join("folder.txt")).expect("the file goes");
    std::fs::create_dir(trees[0].join("folder.txt")).expect("a folder");
    for name in ["gone.txt", "folder.txt"] {
        assert_eq!(opened(cx, &world, CHILD, &first, name), None, "{name} is no file of that Worktree any more");
    }
    // A link that leads to the file of the other task, which has the same name, is not followed.
    #[cfg(unix)]
    {
        std::fs::remove_file(trees[0].join("link.txt")).expect("the file goes");
        std::os::unix::fs::symlink(trees[1].join("link.txt"), trees[0].join("link.txt")).expect("a link");
        assert_eq!(opened(cx, &world, CHILD, &first, "link.txt"), None, "the file of another task does not stand in for the first's");
    }
    assert_eq!(opened(cx, &world, CHILD, &first, "kept.txt"), Some(trees[0].join("kept.txt")), "a file that is still there opens as before");
    assert_eq!(opened(cx, &world, SECOND, &second, "link.txt"), Some(trees[1].join("link.txt")), "and the other task's file is still its own");

    // The Worktree itself is gone: nothing is opened for any of its rows.
    std::fs::remove_dir_all(&trees[0]).expect("the Worktree goes");
    assert_eq!(opened(cx, &world, CHILD, &first, "kept.txt"), None, "a Worktree that is not there holds no file");
}

#[gpui_kit::test]
fn a_review_survives_reload_but_cannot_be_replayed_after_an_edit(cx: &mut TestAppContext) {
    let (world, _file) = lab(cx, "review-reload");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Check the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 4, "revised");
    edit_session(cx, &world, CHILD, &op);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Finished", window, cx));
    for _ in 0..8 {
        settle(cx, world.handle);
    }
    use crate::assistant_tasks::evidence::saved::Proof;
    use super::super::super::evidence::record_review;
    let ended = task_of(&world, &op);
    let proof = Proof::read(&ended).unwrap();
    assert_eq!(proof.reviewed(&ended), None);
    let before = git(&world.root, &["rev-parse", "HEAD"]).unwrap();
    let contents = std::fs::read(world.root.join("src/lib.rs")).unwrap();
    assert!(record_review(&world.stores, &ended, false));
    let declined = task_of(&world, &op);
    assert_eq!(Proof::read(&declined).unwrap().reviewed(&declined), Some(false));
    assert!(!record_review(&world.stores, &ended, true));
    let mut foreign = declined.clone();
    foreign.account = "different-account".into();
    assert!(!record_review(&world.stores, &foreign, true));
    assert!(record_review(&world.stores, &declined, true));
    let approved = task_of(&world, &op);
    assert_eq!(Proof::read(&approved).unwrap().reviewed(&approved), Some(true));
    change_line(&tree, "src/lib.rs", 4, "another revision");
    assert!(!record_review(&world.stores, &approved, false));
    assert_eq!(task_of(&world, &op), approved);
    assert_eq!(git(&world.root, &["rev-parse", "HEAD"]).unwrap(), before);
    assert_eq!(std::fs::read(world.root.join("src/lib.rs")).unwrap(), contents);
}

#[gpui_kit::test]
fn return_requires_the_current_approval_and_retries_after_local_conflicts(cx: &mut TestAppContext) {
    let (world, _file) = lab(cx, "review-transfer");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let path = world.root.join("src/lib.rs");
    let before = std::fs::read(&path).unwrap();
    change_line(&world.root, "src/lib.rs", 1, "mine");
    let mine = std::fs::read(&path).unwrap();
    let op = begin_edit(cx, &world, "Check the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 4, "revised");
    edit_session(cx, &world, CHILD, &op);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Finished", window, cx));
    for _ in 0..8 {
        settle(cx, world.handle);
    }
    use crate::assistant_tasks::evidence::saved::Proof;
    use super::super::super::evidence::{record_review, decide, destination};
    let receipt = |cx: &mut TestAppContext, task: &crate::assistant_tasks::record::Operation| cx.update(|cx| world.ws.read(cx).home_report(task));
    let ended = task_of(&world, &op);
    assert!(!decide(&world.stores, &ended, None, Some("unapproved")));
    assert!(record_review(&world.stores, &ended, true));
    let approved = task_of(&world, &op);
    let proof = Proof::read(&approved).unwrap();
    use crate::assistant_tasks::evidence::{Facts, assess};
    use crate::assistant_tasks::evidence::saved::ProjectTree;
    let facts = Facts { folder: approved.tree, ..Facts::default() };
    let result = assess(&approved, world.stores.tasks.now(), &world.stores.people, &ProjectTree(&approved), &facts);
    let target = destination(&approved, &proof, &result).unwrap();
    assert!(target.plan().is_none());
    assert_eq!(std::fs::read(&path).unwrap(), mine);
    std::fs::write(&path, before).unwrap();
    let preview = target.plan().unwrap();
    let mut foreign = approved.clone();
    foreign.account = "different-account".into();
    let pending = receipt(cx, &approved).unwrap();
    assert!(receipt(cx, &foreign).is_none());
    let apply = |shown| decide(&world.stores, shown, None, Some(&preview.fingerprint));
    assert!(!apply(&foreign));
    std::fs::write(&path, &mine).unwrap();
    assert!(!apply(&approved));
    assert_eq!(std::fs::read(&path).unwrap(), mine);
    git(&world.root, &["restore", "--", "src/lib.rs"]).unwrap();
    assert!(apply(&approved));
    assert!(!apply(&approved));
    let after = task_of(&world, &op);
    assert!(proof.returned(&after));
    assert_ne!(receipt(cx, &after).unwrap(), pending);
    assert_eq!(receipt(cx, &task_of(&world, &op)), receipt(cx, &after));
    assert_eq!(std::fs::read(&path).unwrap(), std::fs::read(tree.join("src/lib.rs")).unwrap());
}

#[gpui_kit::test]
fn an_untouched_worker_reports_its_own_empty_diff_even_with_local_edits(cx: &mut TestAppContext) {
    let (world, _file) = lab(cx, "empty-receipt");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    change_line(&world.root, "src/lib.rs", 2, "local revision");
    let status = git(&world.root, &["status", "--porcelain"]).unwrap();
    assert!(!status.is_empty());
    let op = begin_edit(cx, &world, "Inspect the current implementation");
    edit_session(cx, &world, CHILD, &op);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Finished", window, cx));
    for _ in 0..8 {
        settle(cx, world.handle);
    }
    use crate::assistant_tasks::evidence::saved::Proof;
    use super::super::super::evidence::record_review;
    let ended = task_of(&world, &op);
    let proof = Proof::read(&ended).unwrap();
    assert!(proof.has_snapshot() && !proof.partial && proof.files == 0 && proof.paths.is_empty());
    assert!(!record_review(&world.stores, &ended, true));
    assert_eq!(task_of(&world, &op), ended);
    assert_eq!(git(&world.root, &["status", "--porcelain"]).unwrap(), status);
}
