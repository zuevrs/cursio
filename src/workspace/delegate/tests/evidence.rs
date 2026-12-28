//! What stands under the result of a task that a helper did (`workspace/delegate/evidence.rs`, `chat_ui/evidence.rs`), as a real window carries it: the files and the checks are the ones of that task and of no
//! other, a result that is told again is one line and one result, the details open and lead to the file and the card of the command, and what is out of date or is not that row's is never put in its place.
//! The engine's own rules (what a check is, how a result goes stale, the ledger) are tested where they are made. A real git repository in a folder of the test's own is read; the helpers are stand-ins that
//! write down what they were asked, so that no agent is started, no check is run and nothing is sent anywhere.

use super::*;
use crate::assistant_tasks::evidence::{Currency, Gap, Link as Spot, Outcome as CheckOutcome, Standing, Why, WorktreeId};
use crate::chat::Detail;
use crate::chat_ui::{EvidenceAct, Evidenced};
use std::process::Command;
use std::rc::Rc;

mod other_window;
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

/// The project of the world as a repository with one commit, as a person's project is, and the commit. Its `src/lib.rs` has twelve lines, so that a change has a line to begin at that is not the first.
/// None where git is not here, and the test says it was skipped.
fn repo(world: &World) -> Option<String> {
    let twelve: String = (1..=12).map(|number| format!("line {number}\n")).collect();
    std::fs::write(world.root.join("src/lib.rs"), twelve).ok()?;
    git(&world.root, &["init", "-q", "-b", "main"])?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "first"])?;
    git(&world.root, &["rev-parse", "HEAD"])
}

/// The project of the world as a repository with one commit, and a Worktree of it for each name, where a helper that changes files works: the commit they were made from, and their folders. None
/// where git is not here, and the test says it was skipped.
fn worktrees(world: &World, names: &[&str]) -> Option<(String, Vec<PathBuf>)> {
    let base = repo(world)?;
    let folder = crate::testkit::scratch::fresh(&format!("evidence-trees-{}", world.tag));
    let mut made = Vec::new();
    for name in names {
        let path = folder.join(name);
        git(&world.root, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &path.to_string_lossy(), "HEAD"])?;
        made.push(crate::os_fs::canonical(&path).ok()?);
    }
    Some((base, made))
}

/// The person goes on into the conversation with Mira from the page that stands in front of it, as a hand does: the line of the Overview that names this Thread is pressed (`chat_ui/assistant_space.rs`). The
/// page of an assistant stands where the list of its Thread is until then, and while it stands no row of the Thread is drawn: not a result, and not the line under it. These windows left that out from the
/// day the page began to stand there.
fn go_on_into_the_conversation(cx: &mut TestAppContext, world: &World) {
    // The page is looked at until the line that names this Thread stands on it: the page is given from the records of the hand-over, which the first frames read.
    for _ in 0..8 {
        settle(cx, world.handle);
        if spots(cx, world.handle, "assistant-space-chat-").contains_key("assistant-space-chat-0") {
            break;
        }
    }
    click(cx, world.handle, "assistant-space-chat-", "assistant-space-chat-0");
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    let chat = chat_of(cx, world, MINE);
    let view = cx.update(|cx| chat.read(cx).space_view());
    assert!(view.away, "the line of the Overview that names this Thread was pressed, and the page still stands in front of it: {view:?}");
}

/// A world whose tasks are kept in a file that the test knows, so that the Worktree of a task can be written into its record as the dispatcher writes it for a task that changes files. The person is
/// in the conversation with Mira, where the results of the helpers are told.
fn lab(cx: &mut TestAppContext, tag: &str) -> (World, PathBuf) {
    cx.executor().allow_parking();
    let mut world = world(cx, tag);
    go_on_into_the_conversation(cx, &world);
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
        task["phase"] = serde_json::json!("ended");
        task["outcome"] = serde_json::json!("done");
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

/// Persist a new answer before delivery. A replay uses the same saved notice,
/// including its original truncation flag and round.
fn deliver(cx: &mut TestAppContext, world: &World, file: Option<&Path>, op: &str, title: &str, text: &str) {
    if let Some(file) = file {
        let previous = task_of(world, op);
        if previous.report.is_some() {
            write_task(file, op, |task| task["round"] = serde_json::json!(previous.round + 1));
        }
        report_in(file, world, op, text);
    }
    let task = task_of(world, op);
    assert_eq!(task.title, title);
    assert_eq!(task.report.as_ref().map(|one| one.text.as_str()), Some(text));
    let told = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_row_for_test(op, cx));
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

// Wires records the approved launch but leaves its stand-in pane in the
// parent Project. Report the actual launch folder before emitting any calls.
fn edit_session(cx: &mut TestAppContext, world: &World, pane: PaneId, op: &str) {
    let place = task_of(world, op).place.expect("Edit launch");
    let hello = Event::Hello { who: "Codex".into(), cwd: place.cwd, ready: true, session: Some(link_of(world, op).thread) };
    hears(cx, world, pane, &[Event::Reset, hello]);
}

/// A task that changes files, asked for and said yes to as a person does it: the card is pressed, and the work is given the Worktree of its own that the dispatcher makes from the commit of the project.
fn begin_edit(cx: &mut TestAppContext, world: &World, title: &str) -> String {
    let asked = Proposal { access: Access::Edit, ..proposal(title, &[]) };
    propose(cx, world, asked).expect("the proposal is taken");
    settle(cx, world.handle);
    let offer = yes(cx, world);
    assert!(offer.edits, "the card says that files change: that is what the yes is for");
    let grants = world.stores.grants.read();
    let given = grants.grants().iter().find(|grant| grant.operation.to_string() == offer.op).expect("the yes is kept");
    assert_eq!(given.by, Some(By::Person), "the yes is a person's: no rule gave it");
    drop(grants);
    let task = task_of(world, &offer.op);
    assert_eq!(task.phase, Phase::Running, "the work was begun: {:?}", task.phase);
    offer.op
}

/// The folder of the Worktree that the dispatcher made for the task `op`, with every link in its path followed.
fn tree_of(world: &World, op: &str) -> PathBuf {
    let place = task_of(world, op).place.expect("a Worktree was made for the task");
    crate::os_fs::canonical(Path::new(&place.path)).expect("the Worktree is there")
}

/// What a helper does to a file of its Worktree: the line `at` of it (from 1) is another line.
fn change_line(tree: &Path, rel: &str, at: usize, text: &str) {
    let path = tree.join(rel);
    let old = std::fs::read_to_string(&path).expect("a file of the Worktree");
    let new: String = old.lines().enumerate().map(|(ix, line)| format!("{}\n", if ix + 1 == at { text } else { line })).collect();
    std::fs::write(path, new).expect("the file is changed");
}

/// The place that the result of the helper in `pane` names for the file `name`: the link of its row, and where the row stands among the files.
fn file_of(cx: &mut TestAppContext, world: &World, pane: PaneId, name: &str) -> (usize, Spot) {
    let told = told_of(cx, world, pane).expect("the result has a line");
    let at = told.result.details.files.rows.iter().position(|row| row.change.path == name).unwrap_or_else(|| panic!("{name} is not a file of the result: {:?}", paths_of(&told)));
    (at, told.result.details.files.rows[at].link.clone())
}

/// The place that the result of the helper in `pane` names for the first command that it saw end.
fn command_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> (usize, Spot) {
    let told = told_of(cx, world, pane).expect("the result has a line");
    let row = told.result.details.checks.rows.first().expect("a command ended in the Thread of the helper");
    (0, row.output.clone().expect("the row of a command leads to its card"))
}

/// The details of the line under the result in row `at` are opened by a press, and the look that opening them asks for is waited for.
fn open_details(cx: &mut TestAppContext, world: &World, at: usize) {
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-more-{at}"));
    for _ in 0..3 {
        settle(cx, world.handle);
    }
}

/// The Files panel shows the tree of the project that the Thread in front is in, as it does when it was opened for that Thread: the Worktree of a task is not in that tree.
fn show_the_project_tree(cx: &mut TestAppContext, world: &World) {
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            ws.files.tree = Some(crate::files::Tree::new(world.root.clone()));
            ws.files.open = true;
        })
    });
}

/// What is typed into the field of Mira's Thread, which has the keyboard: a press that leaves it alone is seen to.
fn write_to_mira(cx: &mut TestAppContext, world: &World, text: &str) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.focus_pane(MINE, window, cx));
    let chat = chat_of(cx, world, MINE);
    with(cx, world.handle, &world.ws, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(text, window, cx)));
    settle(cx, world.handle);
    assert_eq!(draft_in(cx, world, MINE), text, "what was typed is in the field");
    assert!(keyboard_in(cx, world, MINE), "and the keyboard is there");
}

fn draft_in(cx: &mut TestAppContext, world: &World, pane: PaneId) -> String {
    let chat = chat_of(cx, world, pane);
    cx.update(|cx| chat.read(cx).draft(cx))
}

fn keyboard_in(cx: &mut TestAppContext, world: &World, pane: PaneId) -> bool {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.panes[&pane].holds_keyboard(window, cx))
}

/// The tab in front and the pane that has the keyboard in it.
fn front(cx: &mut TestAppContext, world: &World) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = world.ws.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

/// The file that the viewer shows, if one.
fn opened(cx: &mut TestAppContext, world: &World) -> Option<PathBuf> {
    cx.update(|cx| world.ws.read(cx).preview_path())
}

/// What the viewer says of the picked line, as the window describes itself.
fn picked(cx: &mut TestAppContext, world: &World) -> String {
    let said = cx.update(|cx| world.ws.read(cx).describe(cx));
    said.lines().find(|line| line.starts_with("preview picked:")).unwrap_or("nothing is picked").to_string()
}

/// Whether the pane `pane` says something quietly in its corner, and whether it is a fault that it says: none where it says nothing.
fn said_in(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Option<bool> {
    cx.update(|cx| world.ws.read(cx).panes[&pane].note.as_ref().map(|note| note.bad))
}

/// Mira as the list of the assistants keeps her now, put away or not, and the revision that a change of her is asked with.
fn mira_now(world: &World) -> (crate::assistants::id::AssistantId, u64) {
    let people = world.stores.people.read();
    let one = people.all().iter().find(|one| one.name == "Mira").expect("Mira is kept");
    (one.id.clone(), one.revision)
}

/// Keep the last snapshot despite an external write, as on a disk that cannot tell the writes apart. The case where the stamp changes is in `other_window`.
fn hold_the_look(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, _, _| {
        let _ = ws.assistants_seen();
        let (mira, seen) = mira_now(world);
        world.stores.people.archive(&mira, seen).expect("Mira is put away");
        ws.assistants.same_stamp();
    });
}

/// `Go to recent pane`: the keyboard goes to the pane that had it before the one that has it now.
fn back_to_the_pane_before(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.go_to_recent_pane(false, window, cx));
    settle(cx, world.handle);
}

/// Esc in the viewer: the file is put away and the keyboard goes back to the pane.
fn put_the_file_away(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.preview_close(window, cx));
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
    deliver(cx, &world, Some(&file), &second, "Second check", "The second is done.");
    deliver(cx, &world, Some(&file), &first, "First check", "The first is done.");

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
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Done.");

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
        terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Report { task_key: None, pane: CHILD, name: "Old helper".into(), state: crate::wire::AgentState::Done, said: "Old words.".into() }, cx));
    });

    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
    let first = told_of(cx, &world, CHILD).expect("a line");
    let rows = reports(cx, &world);
    assert_eq!(rows.len(), 2, "the old row and the result");
    let drawn = lines(cx, &world);
    assert!(drawn.contains(&format!("chat-evidence-{}", rows[1])), "the line stands under the result that was told: {drawn:?}");
    assert!(!drawn.contains(&format!("chat-evidence-{}", rows[0])), "and not under a row that only has the same helper: {drawn:?}");

    // The same notice again, late or doubled: the same row, no new look, and the result that was taken in stays as it is.
    deliver(cx, &world, None, &op, "Check the parser", "Three inputs fail.");
    assert_eq!(reports(cx, &world).len(), 2, "no second row");
    assert!(Rc::ptr_eq(&told_of(cx, &world, CHILD).expect("a line").result, &first.result), "nothing was made again");

    // A look at the same Worktree that says the same is the same result: it is held once and the Thread is told nothing.
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    assert!(Rc::ptr_eq(&told_of(cx, &world, CHILD).expect("a line").result, &first.result), "a look that finds the same is not a new result");
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegate_evidence_held()), 1, "one result for one task");

    // The helper answers again under another notice: the line moves to that row, and the row before it says what it said and nothing of what stands now.
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Fixed.");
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
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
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
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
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
    let (world, file) = lab(cx, "evidence-read");
    let op = begin_by_press(cx, &world, "Check the parser");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");

    let told = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(told.result.summary.files.files, 0, "a task that only reads has no files of its own");
    // MENDED TO THE FACT: this said `failed == 1`, which the engine never gave a task with no Worktree (its rule is a day older than the pin). A task that only reads has no Worktree, so the
    // command of its Thread is tied to no files (`Currency::Unplaced`), and what is tied to none is counted with the checks that no longer count (`stale`), never as a failure, a pass or an unknown
    // (`evidence::tally`, pinned there; the line under the result tells it from a check that is older than files, `chat_ui/evidence.rs`). The fault the pin stands for, a command of the Thread that is lost,
    // stays pinned: it is the one check, it is listed, and its row says it failed.
    let checks = &told.result.summary.checks;
    assert_eq!((checks.failed, checks.stale, checks.counted()), (0, 1, 0), "the command of its Thread that ended with a code is a check that was seen and is tied to no files: {checks:?}");
    let rows = &told.result.details.checks.rows;
    assert_eq!(rows.len(), 1, "it is listed once, and no other command is: {rows:?}");
    assert_eq!((rows[0].check.outcome, &rows[0].check.currency), (CheckOutcome::Failed, &Currency::Unplaced), "with how it ended, which was badly: {:?}", rows[0].check);
    assert!(matches!(told.result.summary.standing, Standing::Unavailable { .. }), "{:?}", told.result.summary.standing);
    let at = reports(cx, &world)[0];
    let drawn = lines(cx, &world);
    for name in [format!("chat-evidence-{at}"), format!("chat-evidence-more-{at}")] {
        assert!(drawn.contains(&name), "{name} is drawn: {drawn:?}");
    }
    // The details of the line hold the command of its Thread that ended badly, as a row that a person can press: what the line says of a check that is tied to no files does not take it away.
    open_details(cx, &world, at);
    let drawn = lines(cx, &world);
    assert!(drawn.contains(&format!("chat-evidence-check-{at}-0")), "the command that failed is a row of the details: {drawn:?}");

    // A notice that says what stops a helper is no result: nothing is looked at for it.
    let held = cx.update(|cx| world.ws.read(cx).delegate_evidence_held());
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.tell_round_for_test(&op, 1, "Which parser?", ReportKind::Blocker, cx)).expect("told");
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegate_evidence_held()), held, "a question is no result");
}

#[gpui_kit::test]
fn the_file_of_a_task_that_changes_files_opens_at_its_first_changed_line_in_its_own_worktree_and_the_assistant_comes_back_with_its_draft(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-go-file");
    let (world, file) = lab(cx, "evidence-go-file");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    // The way a person does it: the card of an Edit task is pressed, and the dispatcher makes the Worktree from the commit of the project. What the helper did is a change in that Worktree.
    let op = begin_edit(cx, &world, "Fix the parser");
    let tree = tree_of(&world, &op);
    assert_ne!(tree, world.root, "the work is not given the working folder of the person");
    let begun = world.wires.begun();
    assert_eq!((begun[0].access, begun[0].folder.as_path()), (Access::Edit, Path::new(&task_of(&world, &op).place.expect("a Worktree").cwd)), "the helper began in its Worktree");
    change_line(&tree, "src/lib.rs", 9, "changed");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Fix the parser", "Three inputs fail.");
    let at = reports(cx, &world)[0];

    let (row, named) = file_of(cx, &world, CHILD, "src/lib.rs");
    assert_eq!(named, Spot::Diff { path: "src/lib.rs".into(), line: Some(9) }, "the result names the line where the change begins, and it is not the first");
    write_to_mira(cx, &world, "and then the second parser");
    show_the_project_tree(cx, &world);
    open_details(cx, &world, at);
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-file-{at}-{row}"));
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert_eq!(opened(cx, &world), Some(tree.join("src/lib.rs")), "the file of the Worktree of the task is the one that is read, and not the project's");
    assert_eq!(picked(cx, &world), "preview picked: L9", "at the first changed line");
    assert_eq!(front(cx, &world), (0, MINE), "the assistant is still the pane that has the keyboard in its tab");

    // Esc puts the file away, and the field of the assistant that was asked has the keyboard again, with what was in it.
    put_the_file_away(cx, &world);
    assert_eq!(opened(cx, &world), None, "the file is put away");
    assert!(keyboard_in(cx, &world, MINE), "the keyboard is back in the field of the assistant");
    assert_eq!(draft_in(cx, &world, MINE), "and then the second parser", "and what was typed is where it was left");
}

#[gpui_kit::test]
fn a_file_with_the_same_name_in_two_worktrees_is_read_from_the_worktree_of_the_row_that_was_pressed(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-same-name");
    let (world, file) = lab(cx, "evidence-same-name");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let first = begin_edit(cx, &world, "Fix the first thing");
    let second = begin_edit(cx, &world, "Fix the second thing");
    let (one, two) = (tree_of(&world, &first), tree_of(&world, &second));
    assert_ne!(one, two, "each task has a Worktree of its own");
    change_line(&one, "src/lib.rs", 3, "changed by the first");
    change_line(&two, "src/lib.rs", 9, "changed by the second");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    ran(cx, &world, SECOND, "call-a", "cargo build --release", Some(1));
    deliver(cx, &world, Some(&file), &first, "Fix the first thing", "The first is done.");
    deliver(cx, &world, Some(&file), &second, "Fix the second thing", "The second is done.");
    write_to_mira(cx, &world, "which of the two is right");
    show_the_project_tree(cx, &world);

    // The same name, the same place in the project: each row leads to the file of its own Worktree and to its own line, whichever was read before it.
    for (child, tree, line) in [(CHILD, &one, "L3"), (SECOND, &two, "L9"), (CHILD, &one, "L3")] {
        let (_, spot) = file_of(cx, &world, child, "src/lib.rs");
        asks(cx, &world, MINE, EvidenceAct::Go { pane: child, spot });
        assert_eq!(opened(cx, &world), Some(tree.join("src/lib.rs")), "the file of the Worktree of {child}");
        assert_eq!(picked(cx, &world), format!("preview picked: {line}"), "at the line of its own result");
        assert_ne!(opened(cx, &world), Some(world.root.join("src/lib.rs")), "never the file of the project that has the same name");
    }
    put_the_file_away(cx, &world);
    assert_eq!((front(cx, &world), draft_in(cx, &world, MINE).as_str()), ((0, MINE), "which of the two is right"), "the assistant that was asked has what it had");
    assert!(keyboard_in(cx, &world, MINE));
}

#[gpui_kit::test]
fn a_worktree_that_is_closed_between_the_details_and_the_press_opens_nothing_and_leaves_the_assistant_as_it_was(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-closed");
    let (world, file) = lab(cx, "evidence-closed");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Fix the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 9, "changed");
    edit_session(cx, &world, CHILD, &op);
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Fix the parser", "Three inputs fail.");
    let at = reports(cx, &world)[0];
    let (row, _) = file_of(cx, &world, CHILD, "src/lib.rs");
    write_to_mira(cx, &world, "a question that is half written");
    open_details(cx, &world, at);

    // The Worktree is closed while the details stand open: the folder and what it held are gone.
    assert!(git(&world.root, &["worktree", "remove", "--force", &tree.to_string_lossy()]).is_some(), "git closed the Worktree");
    assert!(!tree.exists(), "the folder is gone");
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-file-{at}-{row}"));
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert_eq!(opened(cx, &world), None, "no file is opened for a Worktree that is not there");
    assert_eq!(said_in(cx, &world, MINE), Some(true), "the assistant's pane says so, quietly");
    assert_eq!((front(cx, &world), draft_in(cx, &world, MINE).as_str()), ((0, MINE), "a question that is half written"), "nothing moved, and nothing that was typed was lost");
    assert!(keyboard_in(cx, &world, MINE), "the keyboard stayed in the field");

    // The command that ran in the Thread of the helper is not in the Worktree: its card is still where it was, and the way back is the assistant.
    click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-check-{at}-0"));
    settle(cx, world.handle);
    assert_eq!(front(cx, &world), (1, CHILD), "the Thread that ran the command is in front");
    back_to_the_pane_before(cx, &world);
    assert_eq!(front(cx, &world), (0, MINE), "the way back leads to the assistant that was asked");
    assert!(keyboard_in(cx, &world, MINE), "with the keyboard in its field");
    assert_eq!(draft_in(cx, &world, MINE), "a question that is half written", "and what was typed in it");
}

#[gpui_kit::test]
fn an_assistant_that_is_put_away_between_the_details_and_the_press_reads_no_file_and_the_same_press_reads_it_when_the_assistant_is_brought_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-away");
    let (world, file) = lab(cx, "evidence-away");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Fix the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 9, "changed");
    deliver(cx, &world, Some(&file), &op, "Fix the parser", "One file changed.");
    let at = reports(cx, &world)[0];
    let (row, _) = file_of(cx, &world, CHILD, "src/lib.rs");
    write_to_mira(cx, &world, "a question that is half written");
    show_the_project_tree(cx, &world);
    open_details(cx, &world, at);
    let press = |cx: &mut TestAppContext| {
        click(cx, world.handle, "chat-evidence-", &format!("chat-evidence-file-{at}-{row}"));
        for _ in 0..3 {
            settle(cx, world.handle);
        }
    };

    // Mira is put away while the details stand open, by a window that this one has not heard of yet (MENDED TO THE NEW FACT: a window that finds the file written holds the line back before any press, and
    // this one is held at the look that it has, `hold_the_look`; the other case is the test of `other_window`): the look was made under the answer of its own moment, and the press asks again before it reads the disk.
    hold_the_look(cx, &world);
    press(cx);
    assert_eq!(opened(cx, &world), None, "no file is read while the assistant may not be used in the folder of its task");
    assert_eq!(said_in(cx, &world, MINE), Some(true), "the pane says so, as a trouble");
    assert_eq!((front(cx, &world), draft_in(cx, &world, MINE).as_str()), ((0, MINE), "a question that is half written"), "nothing moved, and nothing that was typed was lost");
    assert!(keyboard_in(cx, &world, MINE), "the keyboard stayed in the field");

    // Brought back, the same press reads the file: the refusal was about the assistant and not about the row.
    let (mira, seen) = mira_now(&world);
    world.stores.people.restore(&mira, seen, None).expect("Mira is brought back");
    press(cx);
    assert_eq!(opened(cx, &world), Some(tree.join("src/lib.rs")), "the file of the Worktree of the task is read again");
    assert_eq!(picked(cx, &world), "preview picked: L9", "at the line where its change begins");
}

#[gpui_kit::test]
fn an_assistant_that_is_put_away_between_the_details_and_the_press_brings_no_thread_forward_for_a_command_and_the_same_press_does_when_it_is_brought_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-away-command");
    let (world, file) = lab(cx, "evidence-away-command");
    let op = begin_by_press(cx, &world, "Check the parser");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
    let (_, spot) = command_of(cx, &world, CHILD);
    write_to_mira(cx, &world, "a question that is half written");
    let press = |cx: &mut TestAppContext| asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot: spot.clone() });

    // Mira is put away while the line stands, by a window that this one has not heard of yet (MENDED TO THE NEW FACT, as the test of the file above: the look is held, `hold_the_look`): the press asks again
    // before it brings the Thread that ran the command forward, as it asks before it reads a file.
    hold_the_look(cx, &world);
    press(cx);
    assert_eq!(front(cx, &world), (0, MINE), "no Thread is brought forward for a command of a task that the assistant may not be used for");
    assert_eq!(said_in(cx, &world, MINE), Some(true), "the pane says so, as a trouble");
    assert_eq!((draft_in(cx, &world, MINE).as_str(), keyboard_in(cx, &world, MINE)), ("a question that is half written", true), "nothing that was typed was lost, and the keyboard stayed in the field");

    // Brought back, the same press leads to the Thread that ran the command: the refusal was about the assistant and not about the row.
    let (mira, seen) = mira_now(&world);
    world.stores.people.restore(&mira, seen, None).expect("Mira is brought back");
    press(cx);
    assert_eq!(front(cx, &world), (1, CHILD), "the Thread of the helper that ran the command is in front");
}

#[gpui_kit::test]
fn a_task_that_only_reads_shows_nothing_of_its_thread_while_the_assistant_may_not_be_used_and_what_it_showed_when_it_may(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-away-reads");
    let op = begin_by_press(cx, &world, "Check the parser");
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    deliver(cx, &world, Some(&file), &op, "Check the parser", "Three inputs fail.");
    assert_eq!(told_of(cx, &world, CHILD).expect("a line").result.details.checks.rows.len(), 1, "the command of its Thread is listed while the assistant may be used");

    // The assistant is put away and the details are looked at again: a task with no Worktree is held to the allowance as a task that changes files is, and what its Thread ran is not shown.
    let (mira, seen) = mira_now(&world);
    world.stores.people.archive(&mira, seen).expect("Mira is put away");
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let away = told_of(cx, &world, CHILD).expect("a line");
    assert!(matches!(away.result.summary.standing, Standing::Unavailable { why: Why::Revoked { .. } }), "{:?}", away.result.summary.standing);
    assert_eq!(away.result.summary.gaps, [Gap::Withheld], "and it says that it is held back");
    assert!(away.result.details.checks.rows.is_empty() && away.result.details.claims.is_empty(), "no command and no claim is shown while the assistant may not be used");

    // Brought back, the next look shows again what the Thread ran.
    let (mira, seen) = mira_now(&world);
    world.stores.people.restore(&mira, seen, None).expect("Mira is brought back");
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    assert_eq!(told_of(cx, &world, CHILD).expect("a line").result.details.checks.rows.len(), 1, "the command of its Thread is listed again");
}

#[gpui_kit::test]
fn a_worktree_that_was_made_again_under_the_name_of_the_one_that_was_taken_away_is_not_read_for_the_old_result(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-made-again");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    if std::fs::metadata(&trees[0]).and_then(|meta| meta.created()).is_err() {
        return println!("SKIPPED: this disk does not say when a folder was made");
    }
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\n").expect("a file");
    deliver(cx, &world, Some(&file), &op, "Check the parser", "One file changed.");
    assert_eq!(paths_of(&told_of(cx, &world, CHILD).expect("a line")), ["a.txt"], "the files of the Worktree that the task worked in");

    // The result is a good while old. Its Worktree is taken away, and a task that came later is given a Worktree of the same name in the same place, with a file of its own.
    write_task(&file, &op, |task| task["report"]["at"] = serde_json::json!(world.stores.tasks.now() - 100));
    assert!(git(&world.root, &["worktree", "remove", "--force", &trees[0].to_string_lossy()]).is_some(), "git took the Worktree away");
    assert!(git(&world.root, &["worktree", "add", "-q", "-b", "cursio/only-again", &trees[0].to_string_lossy(), "HEAD"]).is_some(), "and made another in its place");
    std::fs::write(trees[0].join("b.txt"), "of the task that came later\n").expect("a file");

    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let now = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(now.result.summary.standing, Standing::Unavailable { why: Why::Gone }, "the folder that stands there was made after the result was reported, so it is not the Worktree that the task worked in");
    assert!(paths_of(&now).is_empty(), "nothing of the other task's work is shown under the result of this one: {:?}", paths_of(&now));
}

#[gpui_kit::test]
fn a_worktree_made_again_at_the_same_path_is_gone_for_a_result_that_was_looked_at_in_the_one_before_it_whatever_time_the_report_says(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "evidence-remade-look");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\n").expect("a file");
    deliver(cx, &world, Some(&file), &op, "Check the parser", "One file changed.");
    assert_eq!(paths_of(&told_of(cx, &world, CHILD).expect("a line")), ["a.txt"], "the files of the Worktree that the task worked in");
    let was = WorktreeId::of(&trees[0]);

    // The report names a moment that no folder is younger than, so that the age of the folder cannot say that it is another one: which folder it is, as the disk tells it, is what is looked at. The
    // Worktree is taken away and another is made at its place, with a file of its own.
    write_task(&file, &op, |task| task["report"]["at"] = serde_json::json!(world.stores.tasks.now() + 3_600));
    assert!(git(&world.root, &["worktree", "remove", "--force", &trees[0].to_string_lossy()]).is_some(), "git took the Worktree away");
    assert!(git(&world.root, &["worktree", "add", "-q", "-b", "cursio/only-again", &trees[0].to_string_lossy(), "HEAD"]).is_some(), "and made another in its place");
    std::fs::write(trees[0].join("b.txt"), "of the task that came later\n").expect("a file");
    if was.is_none() || was == WorktreeId::of(&trees[0]) {
        return println!("SKIPPED: this disk does not tell a folder that was made again from the one before it");
    }

    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    let now = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(now.result.summary.standing, Standing::Unavailable { why: Why::Gone }, "the folder that stands there is not the one that the result was looked at in");
    assert!(paths_of(&now).is_empty(), "nothing of the other task's work is shown under the result of this one: {:?}", paths_of(&now));
}

#[gpui_kit::test]
fn a_worktree_made_again_at_the_same_path_between_the_details_and_the_press_opens_nothing_for_the_old_result(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-remade-press");
    let (world, file) = lab(cx, "evidence-remade-press");
    let Some((base, trees)) = worktrees(&world, &["only"]) else { return println!("SKIPPED: git is not here") };
    let op = begin_by_press(cx, &world, "Check the parser");
    put_in(&file, &op, "only", &trees[0], &base);
    std::fs::write(trees[0].join("a.txt"), "one\ntwo\n").expect("a file");
    deliver(cx, &world, Some(&file), &op, "Check the parser", "One file changed.");
    assert_eq!(paths_of(&told_of(cx, &world, CHILD).expect("a line")), ["a.txt"], "the files of the Worktree that the task worked in");
    let (_, spot) = file_of(cx, &world, CHILD, "a.txt");
    let was = WorktreeId::of(&trees[0]);

    // The Worktree is taken away and another is made at the same path for another task, with a file of the same name: nothing is looked at again between the details and the press, so the line still
    // names the file of the first, and the path leads to the file of the second.
    assert!(git(&world.root, &["worktree", "remove", "--force", &trees[0].to_string_lossy()]).is_some(), "git took the Worktree away");
    assert!(git(&world.root, &["worktree", "add", "-q", "-b", "cursio/only-again", &trees[0].to_string_lossy(), "HEAD"]).is_some(), "and made another in its place");
    std::fs::write(trees[0].join("a.txt"), "of the task that came later\n").expect("a file");
    if was.is_none() || was == WorktreeId::of(&trees[0]) {
        return println!("SKIPPED: this disk does not tell a folder that was made again from the one before it");
    }
    write_to_mira(cx, &world, "a question that is half written");
    asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot });
    assert_eq!(opened(cx, &world), None, "the file of the other task is not opened for the row of this one, whatever its path says");
    assert_eq!(said_in(cx, &world, MINE), Some(true), "and the pane says that it is not in its Worktree any more");
    assert_eq!((front(cx, &world), draft_in(cx, &world, MINE).as_str()), ((0, MINE), "a question that is half written"), "nothing moved, and nothing that was typed was lost");
    assert!(keyboard_in(cx, &world, MINE), "the keyboard stayed in the field");
}

#[gpui_kit::test]
fn an_assistant_put_away_has_the_line_under_its_result_taken_back_at_once_and_brought_back_it_is_looked_at_anew_from_what_the_first_look_kept(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-withdrawn");
    let (world, file) = lab(cx, "evidence-withdrawn");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Fix the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 9, "changed");
    deliver(cx, &world, Some(&file), &op, "Fix the parser", "One file changed.");
    let drawn = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(paths_of(&drawn), ["src/lib.rs"], "the file that the task changed is told");
    assert!(!matches!(drawn.result.summary.standing, Standing::Unavailable { .. }), "{:?}", drawn.result.summary.standing);

    // The assistant is put away through the door that a person's press uses. Nothing is looked at again and no disk is read: what was told under its result is taken back there and then.
    let (mira, seen) = mira_now(&world);
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.archive_assistant(&mira, seen, cx));
    let away = told_of(cx, &world, CHILD).expect("the line stands, and says that it is held back");
    assert!(matches!(away.result.summary.standing, Standing::Unavailable { why: Why::Revoked { .. } }), "{:?}", away.result.summary.standing);
    assert_eq!(away.result.summary.gaps, [Gap::Withheld]);
    assert!(paths_of(&away).is_empty() && away.result.details.checks.rows.is_empty(), "no file and no check of the task is told while the assistant may not be used for it");
    assert_eq!(away.said, drawn.said, "it is the line under the same row");

    // While it is put away the file is changed again. Brought back through its door the line is looked at anew, and what the first look kept of the result is still there to tell that it moved: the
    // result is not made current by having been held back, and it is not made out to be something that was not looked at.
    change_line(&tree, "src/lib.rs", 9, "changed again, and longer");
    let (mira, revision) = mira_now(&world);
    with(cx, world.handle, &world.ws, |ws, _, cx| ws.restore_assistant(&mira, revision, cx));
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    let back = told_of(cx, &world, CHILD).expect("a line");
    assert_eq!(paths_of(&back), ["src/lib.rs"], "the file of the task is told again");
    assert!(matches!(back.result.summary.standing, Standing::Stale { .. }), "{:?}", back.result.summary.standing);
}

#[gpui_kit::test]
fn a_press_on_a_row_of_the_history_asks_again_whether_the_assistant_answers_for_the_task_and_opens_the_helper_only_then(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "history-return");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let op = yes(cx, &world).op;
    let link = link_of(&world, &op);
    let press = |cx: &mut TestAppContext| {
        with(cx, world.handle, &world.ws, |ws, window, cx| ws.notes_open_place(Some(op.clone()), link.agent.clone(), link.thread.clone(), None, window, cx));
        for _ in 0..3 {
            settle(cx, world.handle);
        }
    };
    assert_eq!(front(cx, &world), (0, MINE), "Mira's Thread has the keyboard");

    // While Mira answers for the task the press goes to the Thread of the helper, and the way back leads to her.
    press(cx);
    assert_eq!(front(cx, &world), (1, CHILD), "the Thread of the helper is in front");
    back_to_the_pane_before(cx, &world);
    assert_eq!(front(cx, &world), (0, MINE));

    // Put away, she answers for nothing: the card was drawn before, and the press asks again. Nothing opens, and no other Thread opens in its place.
    let (mira, seen) = mira_now(&world);
    world.stores.people.archive(&mira, seen).expect("Mira is put away");
    press(cx);
    assert_eq!(front(cx, &world), (0, MINE), "a row of an assistant that is put away opens nothing");
    let (mira, seen) = mira_now(&world);
    world.stores.people.restore(&mira, seen, None).expect("Mira is brought back");

    // Her Project is allowed again after the task was made: the new allowance does not give back the Thread of what the first one covered, and does for a task that was made under it.
    write_task(&file, &op, |task| task["made"] = serde_json::json!(5));
    let (mira, seen) = mira_now(&world);
    world.stores.people.allow_folder(&mira, seen, &world.root).expect("the Project is allowed again");
    press(cx);
    assert_eq!(front(cx, &world), (0, MINE), "a task made before the Project was allowed again is not opened from the history");
    write_task(&file, &op, |task| task["made"] = serde_json::json!(1_000));
    press(cx);
    assert_eq!(front(cx, &world), (1, CHILD), "a task made under the allowance that stands is opened as before");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_or_a_file_that_leads_somewhere_else_between_the_details_and_the_press_is_not_read_in_the_place_of_the_one_that_was_looked_at(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-moved");
    let (world, file) = lab(cx, "evidence-moved");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let first = begin_edit(cx, &world, "Fix the first thing");
    let second = begin_edit(cx, &world, "Fix the second thing");
    let (one, two) = (tree_of(&world, &first), tree_of(&world, &second));
    change_line(&one, "src/lib.rs", 3, "changed by the first");
    change_line(&two, "src/lib.rs", 9, "changed by the second");
    deliver(cx, &world, Some(&file), &first, "Fix the first thing", "The first is done.");
    deliver(cx, &world, Some(&file), &second, "Fix the second thing", "The second is done.");
    asks(cx, &world, MINE, EvidenceAct::Look(CHILD));
    asks(cx, &world, MINE, EvidenceAct::Look(SECOND));
    let ((_, of_first), (_, of_second)) = (file_of(cx, &world, CHILD, "src/lib.rs"), file_of(cx, &world, SECOND, "src/lib.rs"));
    write_to_mira(cx, &world, "a question that is half written");

    // The folder of the first task is taken away and put back as a link to the folder of the second, which holds a file of the same name: the place that was looked at is not where the press would read.
    let aside = one.with_file_name("taken-away");
    std::fs::rename(&one, &aside).expect("the folder is taken away");
    std::os::unix::fs::symlink(&two, &one).expect("a link is put in its place");
    asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot: of_first.clone() });
    assert_eq!(opened(cx, &world), None, "the file of the other Worktree is not opened for the row of the first");
    assert_eq!(said_in(cx, &world, MINE), Some(true), "and the pane says that it is not there");

    // A file of the second that is a link out of its Worktree now (to a file of the project that is no file of the Worktree) is not followed either.
    std::fs::write(world.root.join(".env"), "a file of the project, which a Worktree has no part in\n").expect("a file of the project");
    std::fs::remove_file(two.join("src/lib.rs")).expect("the file is taken away");
    std::os::unix::fs::symlink(world.root.join(".env"), two.join("src/lib.rs")).expect("a link is put in its place");
    asks(cx, &world, MINE, EvidenceAct::Go { pane: SECOND, spot: of_second });
    assert_eq!(opened(cx, &world), None, "a link that leaves the Worktree is not followed");

    // Where the folder is put back, the same press reads it again: the refusal was about the folder and not about the row.
    std::fs::remove_file(&one).expect("the link is taken away");
    std::fs::rename(&aside, &one).expect("the folder is put back");
    asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot: of_first });
    assert_eq!(opened(cx, &world), Some(one.join("src/lib.rs")), "the folder that was looked at is read again");
    assert_eq!(picked(cx, &world), "preview picked: L3");
    put_the_file_away(cx, &world);
    assert_eq!((front(cx, &world), draft_in(cx, &world, MINE).as_str()), ((0, MINE), "a question that is half written"));
}

#[gpui_kit::test]
fn a_command_leads_to_the_thread_that_ran_it_and_never_to_the_one_that_has_the_same_call_and_the_way_back_is_the_assistant(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("evidence-command");
    let (world, file) = lab(cx, "evidence-command");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let first = begin_edit(cx, &world, "Fix the first thing");
    let second = begin_edit(cx, &world, "Fix the second thing");
    change_line(&tree_of(&world, &first), "src/lib.rs", 3, "changed by the first");
    change_line(&tree_of(&world, &second), "src/lib.rs", 9, "changed by the second");
    // Both Threads ran a command with the same call id, which is all that a call is told by: the card is the one of the Thread that the row is of.
    edit_session(cx, &world, CHILD, &first);
    edit_session(cx, &world, SECOND, &second);
    ran(cx, &world, CHILD, "call-a", "cargo test --release", Some(101));
    ran(cx, &world, SECOND, "call-a", "cargo build --release", Some(1));
    deliver(cx, &world, Some(&file), &first, "Fix the first thing", "The first is done.");
    deliver(cx, &world, Some(&file), &second, "Fix the second thing", "The second is done.");
    write_to_mira(cx, &world, "which of the two is right");

    for (child, tab) in [(CHILD, 1), (SECOND, 2), (CHILD, 1)] {
        let (_, spot) = command_of(cx, &world, child);
        asks(cx, &world, MINE, EvidenceAct::Go { pane: child, spot });
        assert_eq!(front(cx, &world), (tab, child), "the Thread of the helper that ran the command is in front");
        assert_eq!(said_in(cx, &world, child), None, "and its card was found: nothing is said of a command that is not there");
        back_to_the_pane_before(cx, &world);
        assert_eq!(front(cx, &world), (0, MINE), "the way back leads to the assistant that was asked");
        assert!(keyboard_in(cx, &world, MINE), "with the keyboard in its field");
        assert_eq!(draft_in(cx, &world, MINE), "which of the two is right", "and what was typed in it");
    }

    // A new provider can repeat both the conversation and call ids. A saved command must not open there.
    let (_, spot) = command_of(cx, &world, CHILD);
    let hello = Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("child-1".into()) };
    hears(cx, &world, CHILD, &[Event::Reset, hello]);
    ran(cx, &world, CHILD, "call-a", "cargo fmt", Some(0));
    asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot: spot.clone() });
    assert_eq!(front(cx, &world), (0, MINE));

    // The pane of the first helper holds another conversation now, which ran a command with the same call id: it is not where the command of the result ran, and nothing comes forward for it.
    let hello = Event::Hello { who: "Codex".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("another-conversation".into()) };
    hears(cx, &world, CHILD, &[Event::Reset, hello]);
    ran(cx, &world, CHILD, "call-a", "cargo fmt", Some(0));
    asks(cx, &world, MINE, EvidenceAct::Go { pane: CHILD, spot });
    assert_eq!(front(cx, &world), (0, MINE), "the pane that has another conversation is not brought forward");
    assert_eq!(said_in(cx, &world, MINE), Some(true), "and the assistant's pane says that the Thread that ran it is not open");
    assert_eq!((keyboard_in(cx, &world, MINE), draft_in(cx, &world, MINE).as_str()), (true, "which of the two is right"));
}

#[gpui_kit::test]
fn a_success_footer_cannot_finish_an_edit_on_another_branch(cx: &mut TestAppContext) {
    let (world, file) = lab(cx, "handoff-branch");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Check the parser");
    let original = task_of(&world, &op).place.unwrap();
    let link = link_of(&world, &op);
    let wrong = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_capture(&link, cx));
    let mismatch = super::super::evidence::handoff(&world.stores, &link, Ending::Done, String::new(), wrong.as_ref());
    assert!(matches!(mismatch, (Ending::Blocked, _, None)));
    hears(cx, &world, CHILD, &[Event::Hello {
        who: "Codex".into(), cwd: original.cwd.clone(), ready: true, session: Some(link.thread.clone()),
    }]);
    let captured = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_capture(&link, cx));
    let finish = || super::super::evidence::handoff(&world.stores, &link, Ending::Done, String::new(), captured.as_ref());
    assert!(finish().2.is_some());
    let mut other = link.clone();
    other.agent = "another-agent".into();
    let foreign = super::super::evidence::handoff(&world.stores, &other, Ending::Done, String::new(), captured.as_ref());
    assert!(matches!(foreign, (Ending::Blocked, _, None)));
    for ending in [Ending::Blocked, Ending::Failed] {
        assert_eq!(super::super::evidence::handoff(&world.stores, &link, ending, String::new(), captured.as_ref()).0, ending);
    }
    write_task(&file, &op, |task| task["place"]["branch"] = serde_json::json!("unrelated"));
    assert!(matches!(finish(), (Ending::Blocked, _, None)));
    write_task(&file, &op, |task| task["place"]["branch"] = serde_json::json!(original.branch));
    let (how, _, snapshot) = finish();
    assert_eq!(how, Ending::Done);
    assert!(snapshot.is_some());
    assert_eq!(task_of(&world, &op).phase, Phase::Running);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Reviewed", window, cx));
    for _ in 0..8 {
        settle(cx, world.handle);
    }
    let ended = task_of(&world, &op);
    assert_eq!(ended.outcome, Some(Outcome::Done));
    assert!(crate::assistant_tasks::evidence::saved::Proof::read(&ended).is_some());
}

#[gpui_kit::test]
fn a_missing_checkout_blocks_the_real_delivery_even_on_a_clean_exit(cx: &mut TestAppContext) {
    let (world, _) = lab(cx, "handoff-gone");
    if repo(&world).is_none() {
        return println!("SKIPPED: git is not here");
    }
    let op = begin_edit(cx, &world, "Check the parser");
    let tree = tree_of(&world, &op);
    hears(cx, &world, CHILD, &[Event::Hello {
        who: "Codex".into(), cwd: tree.to_string_lossy().into_owned(), ready: true, session: Some(link_of(&world, &op).thread),
    }]);
    std::fs::rename(&tree, tree.with_extension("parked")).unwrap();
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Finished", window, cx));
    for _ in 0..8 {
        settle(cx, world.handle);
    }
    let ended = task_of(&world, &op);
    assert_eq!(ended.outcome, Some(Outcome::Blocked));
    assert_eq!(ended.report.unwrap().kind, ReportKind::Blocker);
    assert_eq!(world.wires.told().len(), 1);
}

mod discard;
