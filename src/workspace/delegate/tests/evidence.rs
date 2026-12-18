//! What stands under the result of a task that a helper did (`workspace/delegate/evidence.rs`, `chat_ui/evidence.rs`), as a real window carries it: the files and the checks are the ones of that task and of no
//! other, a result that is told again is one line and one result, the details open and lead to the file and the card of the command, and what is out of date or is not that row's is never put in its place.
//! The engine's own rules (what a check is, how a result goes stale, the ledger) are tested where they are made. A real git repository in a folder of the test's own is read; the helpers are stand-ins that
//! write down what they were asked, so that no agent is started, no check is run and nothing is sent anywhere.

use super::*;
use crate::assistant_tasks::evidence::{Gap, Link as Spot, Standing};
use crate::chat::Detail;
use crate::chat_ui::{EvidenceAct, Evidenced};
use std::process::Command;
use std::rc::Rc;

mod reopen;

/// Runs git in `dir` with none of the person's own configuration: what it printed, or none where it failed (or is not here).
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let git = crate::disk::git()?;
    let mut command = Command::new(git);
    command.current_dir(dir).args(["-c", "user.name=test", "-c", "user.email=test@example.com"]).args(args);
    crate::testkit::git::hermetic(&mut command);
    let out = command.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The project of the world as a repository with one commit, and a Worktree of it for each name, where a helper that changes files works: the commit they were made from, and their folders. None
/// where git is not here, and the test says it was skipped.
fn worktrees(world: &World, names: &[&str]) -> Option<(String, Vec<PathBuf>)> {
    git(&world.root, &["init", "-q", "-b", "main"])?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "first"])?;
    let base = git(&world.root, &["rev-parse", "HEAD"])?;
    let folder = crate::testkit::scratch::fresh(&format!("evidence-trees-{}", world.tag));
    let mut made = Vec::new();
    for name in names {
        let path = folder.join(name);
        git(&world.root, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &path.to_string_lossy(), "HEAD"])?;
        made.push(crate::os_fs::canonical(&path).ok()?);
    }
    Some((base, made))
}

/// A world whose tasks are kept in a file that the test knows, so that the Worktree of a task can be written into its record as the dispatcher writes it for a task that changes files.
fn lab(cx: &mut TestAppContext, tag: &str) -> (World, PathBuf) {
    cx.executor().allow_parking();
    let mut world = world(cx, tag);
    let file = crate::testkit::scratch::fresh(&format!("evidence-{tag}")).join("tasks.json");
    let stores = Stores { tasks: Tasks::at(file.clone()), ..world.stores.clone() };
    let put = stores.clone();
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.stores = put));
    world.stores = stores;
    (world, file)
}

/// What is written into the record of the task `op` by the hand of the test, as the dispatcher writes it.
fn write_task(file: &Path, op: &str, change: impl FnOnce(&mut serde_json::Value)) {
    let text = std::fs::read_to_string(file).expect("the tasks are kept");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("a file of tasks");
    let tasks = doc["operations"].as_array_mut().expect("the tasks");
    let task = tasks.iter_mut().find(|task| task["id"] == op).expect("the task is there");
    change(task);
    std::fs::write(file, serde_json::to_string_pretty(&doc).expect("json")).expect("the tasks are written");
}

/// The Worktree that the task `op` worked in is written into its record.
fn put_in(file: &Path, op: &str, name: &str, path: &Path, base: &str) {
    write_task(file, op, |task| {
        task["place"] = serde_json::json!({ "name": name, "branch": format!("cursio/{name}"), "path": path, "cwd": path, "from": "main", "commit": base });
    });
}

/// What the helper reported is written into the record of the task `op`, as the dispatcher writes it when the Thread of the helper ends: the words, the moment and the Thread that said them.
fn report_in(file: &Path, world: &World, op: &str, text: &str) {
    let (at, link) = (world.stores.tasks.now(), serde_json::to_value(link_of(world, op)).expect("a link"));
    write_task(file, op, |task| {
        task["report"] = serde_json::json!({ "kind": "result", "text": text, "at": at, "link": link });
    });
}

/// A command that the Thread of a helper ran and saw end: with the code `code` where it ended with one, and with none where it ended with no word of how.
fn ran(cx: &mut TestAppContext, world: &World, pane: PaneId, call: &str, command: &str, code: Option<i32>) {
    let mut details = vec![Detail::Output("test result: the odd inputs".into())];
    details.extend(code.map(Detail::Exit));
    let began = Event::ToolBegan { id: call.into(), title: command.into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let ended = Event::ToolEnded { id: call.into(), title: command.into(), ok: code.is_none(), details, stopped: false };
    hears(cx, world, pane, &[began, ended]);
}

/// The result of the task `op` is told in Mira's Thread as the window's own door tells it, and the looks that come of it are waited for. Where the tasks are kept in a file of the test's own (`lab`),
/// the report is written into the record first, as the dispatcher does before it tells.
fn deliver(cx: &mut TestAppContext, world: &World, file: Option<&Path>, op: &str, title: &str, key: &str, text: &str) {
    if let Some(file) = file {
        report_in(file, world, op, text);
    }
    let (_, caller) = cx.update(|cx| world.ws.read(cx).delegate_caller(MINE, cx)).expect("Mira's Thread");
    let job = TellJob {
        to: caller,
        task: OperationId::try_from(op.to_string()).expect("the id of a task"),
        title: title.to_string(),
        key: key.to_string(),
        kind: ReportKind::Result,
        text: text.to_string(),
        cut: false,
        link: link_of(world, op),
    };
    let told = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job, cx));
    assert!(told.is_ok(), "{told:?}");
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// What Mira's Thread is told of the result of the helper in `pane`.
fn told_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Option<Evidenced> {
    cx.update(|cx| world.ws.read(cx).delegate_evidence_of(MINE, pane))
}

fn paths_of(told: &Evidenced) -> Vec<String> {
    told.result.details.files.rows.iter().map(|row| row.change.path.clone()).collect()
}

/// The names of the controls of the lines under results that the last frames drew.
fn lines(cx: &mut TestAppContext, world: &World) -> Vec<String> {
    spots(cx, world.handle, "chat-evidence-").into_keys().collect()
}

/// The places of the rows of the Thread that are the results of helpers, in the order that they stand.
fn reports(cx: &mut TestAppContext, world: &World) -> Vec<usize> {
    items_of(cx, world, MINE).iter().enumerate().filter_map(|(at, item)| matches!(item, Item::Report { .. }).then_some(at)).collect()
}

/// What the Thread in `from` asks of the window by a press on the line under a result, as the window hears it (the way from a press to this is the click of the test of the details).
fn asks(cx: &mut TestAppContext, world: &World, from: PaneId, act: EvidenceAct) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_evidence_act(from, act, window, cx));
    settle(cx, world.handle);
    settle(cx, world.handle);
}

#[gpui_kit::test]
fn the_line_under_a_result_is_made_of_the_files_and_checks_of_that_task_alone(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-own");
    let Some((base, trees)) = worktrees(&world, &["first", "second"]) else { return println!("SKIPPED: git is not here") };
    let first = begin_by_press(cx, &world, "First check");
    let second = begin_by_press(cx, &world, "Second check");
    put_in(&file, &first, "first", &trees[0], &base);
    put_in(&file, &second, "second", &trees[1], &base);
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\n").expect("a file");
    std::fs::write(trees[1].join("b.txt"), "three\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    ran(cx, &world, SECOND, "call-b", "cargo test --release", None);

    // The second ends first, and each is told for its own task.
    deliver(cx, &world, Some(&file), &second, "Second check", "report-b", "The second is done.");
    deliver(cx, &world, Some(&file), &first, "First check", "report-a", "The first is done.");

    let one = told_of(cx, &world, CHILD).expect("the first result has a line");
    let two = told_of(cx, &world, SECOND).expect("the second result has a line");
    assert_eq!((one.result.binding.task.as_str(), two.result.binding.task.as_str()), (first.as_str(), second.as_str()), "each line is of its own task");
    assert_eq!((paths_of(&one), paths_of(&two)), (vec!["a.txt".to_string()], vec!["b.txt".to_string()]), "each has the files of its own Worktree and none of the other's");
    let (a, b) = (&one.result.summary.checks, &two.result.summary.checks);
    assert_eq!((a.failed, a.unknown, b.failed, b.unknown), (1, 0, 0, 1), "a command that ended with a code is what the code says, and one that ended with none is not called a pass");
    assert_eq!(a.passed + b.passed, 0, "no Thread told a zero, so nothing passed");
    assert!(told_of(cx, &world, OTHER).is_none(), "a Thread that handed no work out is told of nothing");
    let tells = reports(cx, &world);
    let drawn = lines(cx, &world);
    for at in &tells {
        assert!(drawn.contains(&format!("chat-evidence-{at}")), "each result has its line: {drawn:?}");
    }
}

#[gpui_kit::test]
fn the_rows_of_a_thread_that_did_not_do_the_task_are_no_checks_of_it(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-foreign");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    // The pane of the helper holds another conversation now (a Thread that was opened in its place), and that one ran a failing command.
    let hello = Event::Hello { who: "Codex".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("another-conversation".into()) };
    hears(cx, &world, CHILD, &[Event::Reset, hello]);
    ran(cx, &world, CHILD, "call-x", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "report-a", "Done.");

    let told = told_of(cx, &world, CHILD).expect("the result has a line");
    let checks = &told.result.summary.checks;
    assert_eq!((checks.failed, checks.passed, checks.unknown), (0, 0, 0), "the command of another Thread is not counted");
    assert!(told.result.details.checks.rows.is_empty(), "and is not listed");
    assert!(told.result.summary.gaps.iter().any(|gap| matches!(gap, Gap::ThreadMismatch { .. })), "and the line says that the Thread was not the task's: {:?}", told.result.summary.gaps);
    assert_eq!(paths_of(&told), ["a.txt"], "the files are the Worktree's, whatever Thread stands in the pane");
}

#[gpui_kit::test]
fn a_result_that_comes_again_is_one_line_and_one_result_and_the_line_stands_under_the_newest_row_only(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-again");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    // A row that an earlier run of the window left in the Thread, of a helper that had the same pane number then, is not this result's.
    cx.update(|cx| {
        let terminal = world.ws.read(cx).panes[&MINE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Report { pane: CHILD, name: "Old helper".into(), state: crate::wire::AgentState::Done, said: "Old words.".into() }, cx));
    });

    deliver(cx, &world, Some(&file), &op, "Check the parser", "report-a", "Three inputs fail.");
    let first = told_of(cx, &world, CHILD).expect("a line");
    let rows = reports(cx, &world);
    assert_eq!(rows.len(), 2, "the old row and the result");
    let drawn = lines(cx, &world);
    assert!(drawn.contains(&format!("chat-evidence-{}", rows[1])), "the line stands under the result that was told: {drawn:?}");
    assert!(!drawn.contains(&format!("chat-evidence-{}", rows[0])), "and not under a row that only has the same helper: {drawn:?}");

    // The same notice again, late or doubled: the same row, no new look, and the result that was taken in stays as it is.
    deliver(cx, &world, None, &op, "Check the parser", "report-a", "Three inputs fail.");
    assert_eq!(reports(cx, &world).len(), 2, "no second row");
    assert!(Rc::ptr_eq(&told_of(cx, &world, CHILD).expect("a line").result, &first.result), "nothing was made again");

    // A look at the same Worktree that says the same is the same result: it is held once and the Thread is told nothing.
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    assert!(Rc::ptr_eq(&told_of(cx, &world, CHILD).expect("a line").result, &first.result), "a look that finds the same is not a new result");
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegate_evidence_held()), 1, "one result for one task");

    // The helper answers again under another notice: the line moves to that row, and the row before it says what it said and nothing of what stands now.
    deliver(cx, &world, Some(&file), &op, "Check the parser", "report-b", "Fixed.");
    let rows = reports(cx, &world);
    assert_eq!(rows.len(), 3);
    let drawn = lines(cx, &world);
    assert!(drawn.contains(&format!("chat-evidence-{}", rows[2])), "the newest result has the line: {drawn:?}");
    assert!(!drawn.contains(&format!("chat-evidence-{}", rows[1])), "the one before it has none: {drawn:?}");
    assert_eq!(told_of(cx, &world, CHILD).expect("a line").said, "Fixed.", "the line is of the row that was told last");
}

#[gpui_kit::test]
fn the_details_open_by_a_press_and_lead_to_the_file_and_to_the_card_of_the_command(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-go");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "report-a", "Three inputs fail.");
    let at = reports(cx, &world)[0];

    assert!(!lines(cx, &world).iter().any(|name| name.starts_with(&format!("chat-evidence-file-{at}-"))), "the rows are behind the button until it is pressed");
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-more-{at}"));
    settle(cx, world.handle);
    let drawn = lines(cx, &world);
    for name in [format!("chat-evidence-file-{at}-0"), format!("chat-evidence-check-{at}-0")] {
        assert!(drawn.contains(&name), "{name} is drawn in the details: {drawn:?}");
    }

    // The file: the viewer opens it, from the Worktree of the task, at the line where its change begins. The panel shows the tree of the project that the Thread in front is in, as it does when it was
    // opened for that Thread, and the Worktree is not in that tree: the file is read from the Worktree all the same.
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            ws.files.tree = Some(crate::files::Tree::new(world.root.clone()));
            ws.files.open = true;
        })
    });
    let told = told_of(cx, &world, CHILD).expect("a line");
    let line = told.result.details.files.rows.iter().find_map(|row| match &row.link {
        Spot::Diff { path, line } if path == "a.txt" => Some(*line),
        _ => None,
    });
    let begins = line.flatten().expect("the result names the line where the change of a new file begins");
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-file-{at}-0"));
    settle(cx, world.handle);
    let (path, said) = cx.update(|cx| (world.ws.read(cx).preview_path(), world.ws.read(cx).describe(cx)));
    assert_eq!(path, Some(trees[0].join("a.txt")), "the file of the task's Worktree is the one that is read");
    assert!(said.contains("preview: a.txt (") && said.contains("text, 2 lines"), "it is read as a file of that Worktree, not of the project that the panel shows: {said}");
    assert!(said.contains(&format!("preview picked: L{begins}\n")), "at the line that the result names: {said}");

    // The command: the Thread of the helper comes forward, which is where it ran.
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.active = 0));
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-check-{at}-0"));
    settle(cx, world.handle);
    let front = cx.update(|cx| {
        let ws = world.ws.read(cx);
        ws.tabs[ws.active].focused
    });
    assert_eq!(front, CHILD, "the Thread that ran the command is in front");
    let chat = chat_of(cx, &world, CHILD);
    assert!(cx.update(|cx| chat.update(cx, |chat, cx| chat.show_call("call-a", cx))), "its card is in that Thread");
    assert!(!cx.update(|cx| chat.update(cx, |chat, cx| chat.show_call("call-that-was-never-made", cx))), "a call that is not in it is not shown");
}

#[gpui_kit::test]
fn what_is_out_of_date_is_said_so_and_a_press_for_a_place_that_the_result_does_not_name_does_nothing(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-stale");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\n").expect("a file");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "report-a", "Three inputs fail.");
    let told = told_of(cx, &world, CHILD).expect("a line");
    assert!(!matches!(told.result.summary.standing, Standing::Stale { .. }), "it stands as it was seen: {:?}", told.result.summary.standing);

    // The Worktree moves on after the result: the next look says so, and says so again at the one after it.
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\nthree\nfour\n").expect("a file");
    for _ in 0..2 {
        asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
        let now = told_of(cx, &world, CHILD).expect("a line");
        assert!(matches!(now.result.summary.standing, Standing::Stale { .. }), "a result that stood and stands no more does not stand again because it was looked at once more: {:?}", now.result.summary.standing);
    }

    // A press that no line of the result makes does nothing: not for a file that the result does not name, not for a path that leaves the Worktree, not from a Thread that was told nothing, and not for
    // a helper that nothing was told of.
    let named = told_of(cx, &world, CHILD).expect("a line").result.details.files.rows[0].link.clone();
    assert!(matches!(&named, Spot::Diff { path, .. } if path == "a.txt"), "{named:?}");
    let others = [
        (MINE, CHILD, Spot::Diff { path: "src/parser.rs".into(), line: None }),
        (MINE, CHILD, Spot::Diff { path: "../outside.txt".into(), line: None }),
        (MINE, CHILD, Spot::Diff { path: trees[0].join("a.txt").to_string_lossy().into_owned(), line: None }),
        (OTHER, CHILD, named.clone()),
        (MINE, SECOND, named.clone()),
        (MINE, CHILD, Spot::Output { thread: "another-conversation".into(), call: "call-a".into() }),
    ];
    for (from, pane, spot) in others {
        asks(cx, &world, from, EvidenceAct::Go { pane, spot: spot.clone() });
        let opened = cx.update(|cx| world.ws.read(cx).previewing());
        assert!(!opened, "nothing is opened for {from} {pane} {spot:?}");
    }
    // And the place that the result does name opens.
    asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot: named });
    assert!(cx.update(|cx| world.ws.read(cx).previewing()), "the file that the result names is opened");
}

#[gpui_kit::test]
fn a_task_with_no_worktree_says_what_its_thread_ran_and_no_files(cx: &mut TestAppContext) {
    let world = world(cx, "evidence-read");
    let op = begin_by_press(cx, &world, "Check the parser");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, None, &op, "Check the parser", "report-a", "Three inputs fail.");

    let told = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(told.result.summary.files.files, 0, "a task that only reads has no files of its own");
    assert_eq!(told.result.summary.checks.failed, 1, "and the command of its Thread that ended with a code is a check");
    assert!(matches!(told.result.summary.standing, Standing::Unavailable { .. }), "{:?}", told.result.summary.standing);
    let at = reports(cx, &world)[0];
    let drawn = lines(cx, &world);
    for name in [format!("chat-evidence-{at}"), format!("chat-evidence-more-{at}")] {
        assert!(drawn.contains(&name), "{name} is drawn: {drawn:?}");
    }

    // A notice that says what stops a helper is no result: nothing is looked at for it.
    let blocked = TellJob {
        to: cx.update(|cx| world.ws.read(cx).delegate_caller(MINE, cx)).expect("Mira's Thread").1,
        task: OperationId::try_from(op.clone()).expect("an id"),
        title: "Check the parser".into(),
        key: "blocker-1".into(),
        kind: ReportKind::Blocker,
        text: "Which parser?".into(),
        cut: false,
        link: link_of(&world, &op),
    };
    let held = cx.update(|cx| world.ws.read(cx).delegate_evidence_held());
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&blocked, cx)).expect("told");
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegate_evidence_held()), held, "a question is no result");
}
