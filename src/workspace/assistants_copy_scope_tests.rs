//! A new assistant that is made from an example, as the window carries it from the press that asks for the sheet to the file that a handle with no memory of the window reads afterwards: `Make another
//! like it…` on the menu of the row of an assistant, and `Make an assistant…` on the card of a range of picked messages (the Thread's side of that press is `chat_ui/window_tests/range_copy.rs`). The
//! tests follow one person's path: what the sheet begins with, that an edit that is cancelled leaves nothing on the disk and nothing in the next sheet, that a refusal keeps what was typed and the
//! retry makes ONE assistant, and that of the example only its role and agents reach the copy (never its Projects, its private folder, its conversations, its names or a key that this build does not
//! know) while the example is the bytes it was. What the memory, the rules, the tasks and the background work of an assistant are kept under is its id, and a copy has an id of its own.
//!
//! The example can change under an open sheet (renamed, put away, a Project taken back, the folder of a chosen Project gone): the copy is what the sheet showed and the person confirmed, the example is
//! as the change left it, and the refusals say what is the matter and keep what was typed. A copy's own Thread is told whose it is with its first message, and none of what was decided for the example,
//! also in a window that is opened again; the example's Thread is still told its own. A copy of a Project's own assistant is a Project's own where the person chooses and in no other. A decision, a task
//! and a trigger of background work that the example has, made in the very Project that the copy is made for, are not on the copy's page or in its Thread and are the bytes they were.
//!
//! A real window of GPUI's test platform with stand-in panes and files of the test's own: no agent is started, no model is asked and nothing is sent.

use super::assistant_sheet::Began;
use super::assistants::Act;
use super::assistants_tests::{changed, claude_thread, counts, found_agents, pane_says, project_folder, tie, with};
use super::delegate::Stores;
use super::delegate::wake::Engine;
use super::popover_kit::{arrived, click};
use super::profile_tab::NoProgramsOnPath;
use super::tab_list_rows_tests::{Opened, open};
use super::*;
use crate::assistant_grants::ledger::Grants;
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::record::{Access, Origin};
use crate::assistant_tasks::store::Tasks;
use crate::assistant_triggers::make::Make;
use crate::assistant_triggers::record::Quota;
use crate::assistant_triggers::store::Triggers;
use crate::assistants::agent::Part;
use crate::assistants::file;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::{Assistant, Draft, Scope, Seat};
use crate::assistants::sheet::{Fields, Reach};
use crate::assistants::store::{Store, is_home};
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal, place, store_at};
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};
use std::rc::Rc;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const BASE: PaneId = 9745;
const SOURCE: PaneId = 9746;
// The Threads that come back in a window that is opened again.
const RESTORED_COPY: PaneId = 9786;
const RESTORED_EXAMPLE: PaneId = 9787;
/// The moment that the background work of the example is made and read at, in seconds.
const MOMENT: i64 = 1_800_000_000;

fn seat_with(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.to_string(), model: Some(model.to_string()) }
}

/// A window with one tab and the assistants kept in a file of this test's own (none in it), and where the file is, so that a second handle can be put on it.
fn scene_at(cx: &mut TestAppContext, tag: &str) -> (Opened, Store, PathBuf) {
    let opened = open(cx, &[(BASE, "one")], false);
    let file = place(tag);
    let store = store_at(&file);
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
    (opened, store, file)
}

/// What the open sheet holds: its fields and where its words came from.
fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(Fields, Option<Began>)> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.clone(), sheet.began.clone())))
}

/// The sheet's refusal, in words, and what it holds.
fn refused(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Option<String>, Fields) {
    ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().expect("a refused save leaves the sheet");
        (sheet.fault.clone(), sheet.fields.clone())
    })
}

/// A Thread of Claude Code in `cwd` that has begun its session, in a tab of its own that is in front: where the person stands when they ask for the sheet.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, cwd: &Path) {
    thread_of(cx, handle, ws, pane, cwd, &format!("copy-scope-{pane}"));
}

/// The same, where the conversation that the Thread says it is has a name that the test chooses: the Thread of whoever is tied to it.
fn thread_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, cwd: &Path, session: &str) {
    let events = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) },
    ];
    with(cx, handle, ws, |ws, window, cx| {
        ws.thread_for_test(pane, &[], window, cx);
        let last = ws.tabs.len() - 1;
        ws.select_tab_at(last, window, cx);
    });
    // The folder of the pane is told before its agent speaks, as a pane that was begun in a folder has it; the window makes the Thread's view once the agent has said who it is.
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(cwd.to_path_buf());
            terminal.hears(&events, cx);
        })
    });
    cx.run_until_parked();
}

/// The person is in `folder`: the pane in front says that is where it works, as the pane of a program that was begun there does. Nothing is opened.
fn stand_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, folder: &Path) {
    let front = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    let terminal = cx.update(|cx| ws.read(cx).panes[&front].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.to_path_buf())));
}

/// A press on `Make another like it…` in the menu of the row of `id`, as a person makes it.
fn press_like(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, store: &Store, id: &AssistantId) {
    let revision = store.read().get(id).map(|one| one.revision).expect("the assistant is kept");
    with(cx, handle, ws, |ws, window, cx| ws.open_assistant_menu(id.clone(), revision, gpui_kit::point(gpui_kit::px(60.0), gpui_kit::px(160.0)), window, cx));
    arrived(cx, handle, "assistant-menu");
    click(cx, handle, "assistant-menu", "assistant-menu-like");
    arrived(cx, handle, "assistant-sheet");
}

/// The card of a range in the Thread of `pane` tells the window what a press on `Make an assistant…` tells it: the words proposed for the role and how many messages they were made from.
fn press_from_messages(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, role: &str, picked: usize) {
    cx.update(|cx| {
        let chat = ws.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::AssistantFromMessages { role: role.to_string(), picked }));
    });
    cx.run_until_parked();
    arrived(cx, handle, "assistant-sheet");
}

/// Words typed into the name of the sheet.
fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) {
    let name = name.to_string();
    with(cx, handle, ws, |ws, window, cx| {
        let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        field.update(cx, |field, cx| field.type_text(&name, window, cx));
    });
    cx.run_until_parked();
}

/// The row of `name` as the file holds it, every key of it: what a build that knows less would still find there.
fn row_of(file: &Path, name: &str) -> serde_json::Value {
    file::load(file).doc.assistants.into_iter().find(|row| row["name"] == name).unwrap_or_else(|| panic!("{name} is in the file"))
}

/// An assistant that has everything that must stay behind when another is made like it: two agents with their models, two Projects that it is allowed in, a conversation that it is tied to, a name
/// that it had before and a key of its row that this build does not know.
fn worn(store: &Store, file: &Path, first: &Path, second: &Path) -> AssistantId {
    let draft = Draft { talks: seat_with("claude", "opus"), works: Some(seat_with("codex", "small")), role: "reviews diffs".into(), ..personal("Mirra") };
    let id = store.create(draft).expect("made");
    for folder in [first, second] {
        let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
        store.allow_folder(&id, seen, folder).expect("allowed");
    }
    let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
    store.rename(&id, "Mira", seen).expect("renamed: the old name is kept for it");
    tie(store, &id, first, "claude", "conv-1");
    let mut doc = file::load(file).doc;
    doc.assistants[0]["private_notes"] = serde_json::json!({ "kept": ["belongs to Mira"] });
    file::save(file, &doc).expect("written");
    let one = store.read().get(&id).cloned().expect("kept");
    assert!(one.allowed.len() == 2 && !one.bindings.is_empty() && !one.former_names.is_empty() && !one.other.is_empty(), "the example has all that must stay behind");
    id
}

/// The Projects of a copy, as the file names them.
fn roots_of(one: &crate::assistants::record::Assistant) -> Vec<String> {
    one.allowed.iter().map(|allowed| allowed.root.clone()).collect()
}

/// The conversations that `one` is tied to, as the file keeps them.
fn ties_of(one: &Assistant) -> Vec<String> {
    one.bindings.iter().filter(|binding| binding.is_active() && binding.part == Part::Talks).filter_map(|binding| binding.conversation.clone()).collect()
}

/// The Project of `folder` as `who` was allowed in it: the place that a decision of its person is kept for.
pub(super) fn project_in(store: &Store, who: &AssistantId, folder: &Path) -> ProjectId {
    let kept = store.read();
    let one = kept.get(who).expect("the assistant is kept");
    one.allowed.iter().find(|allowed| crate::os_fs::same_place(Path::new(&allowed.root), folder)).map(|allowed| allowed.project.clone()).expect("it is allowed in that folder")
}

/// The decisions of a test, kept in a file of their own: the same file for a window that is opened again.
pub(super) fn decisions_at(dir: &Path) -> Memory {
    Memory::at(crate::assistant_memory::file::place_in(dir)).with_clock(|| 1_000)
}

/// The window is told to keep its decisions in `memory`, and not where a person's own are.
pub(super) fn keeps_decisions_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, memory: &Memory) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = memory.clone()));
}

/// A decision that the person said yes to for `who` in `project`, as its card keeps it.
pub(super) fn decide(store: &Store, memory: &Memory, who: &AssistantId, project: &ProjectId, words: &str) {
    let at = Anchor::check(&store.read(), who, project).expect("the assistant is allowed in that Project");
    memory.change(|book, now| book.save(&at, words, None, now)).expect("kept");
}

/// What the Thread of `pane` is to tell its agent with the first message of a conversation: the note of whose it is, with what its person decided for them. None for a Thread that is no assistant's.
fn first_note(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    ws.read_with(cx, |ws, cx| ws.standing_of(pane, cx)).map(|made| made.note)
}

/// What the program of an agent tells its pane: the Thread shows what it said.
fn hear(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, events: &[crate::chat::Event]) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
    cx.run_until_parked();
}

/// The agent of the Thread `pane`, which works in `cwd`, says which conversation it is: the assistant that the Thread was begun for is tied to it, as the window ties it.
fn names_the_conversation(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, cwd: &Path, session: &str) {
    let events = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) },
    ];
    hear(cx, ws, pane, &events);
}

/// Words typed where the keyboard is in the sheet (what the `type` step of a script does).
fn type_in_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    let text = text.to_string();
    let heard = with(cx, handle, ws, |ws, window, cx| ws.assistant_sheet_type(&text, window, cx));
    assert!(heard, "the keyboard is in a field of the sheet");
    cx.run_until_parked();
}

/// What the window gives the Thread of `pane` for the page of its assistant, with the page asked for.
fn page(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Rc<crate::assistant_space::Space> {
    cx.update(|cx| ws.read(cx).space_of(pane, true, cx)).and_then(|given| given.space).expect("the Thread of an assistant has a page")
}

/// The files of what an assistant has made that a copy of it must not have: a decision, a task that it handed out and a trigger of its background work.
struct Records {
    files: Vec<PathBuf>,
}

impl Records {
    /// What the files hold now, byte for byte.
    fn bytes(&self) -> Vec<Vec<u8>> {
        self.files.iter().map(|file| std::fs::read(file).unwrap_or_default()).collect()
    }
}

/// `who`, whose Thread is open in `folder`, is given a decision, a task that it handed out and a trigger of its background work, each kept in a file of the test's own that the window is told to read.
fn give_records(cx: &mut TestAppContext, ws: &Entity<Workspace>, store: &Store, who: &AssistantId, folder: &Path) -> Records {
    let top = crate::testkit::scratch::fresh("copy-records-files");
    let memory = decisions_at(&top);
    let tasks = Tasks::at(crate::assistant_tasks::file::place_in(&top));
    let triggers = Triggers::at(crate::assistant_triggers::file::place_in(&top));
    let stores = Stores { people: store.clone(), tasks: tasks.clone(), grants: Grants::at(crate::assistant_grants::file::place_in(&top)) };
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.delegate.stores = stores.clone();
            ws.assistants.notes.memory = memory.clone();
        })
    });
    decide(store, &memory, who, &project_in(store, who, folder), "Name the file in every answer");

    // The trigger is made in the Thread of the example that is open, as its card makes it, and the card of its background work reads the file of the triggers.
    let seed = ws.read_with(cx, |ws, cx| ws.seed_for_script("Mira", cx)).expect("Mira is kept with a Project, and her Thread is open and tied to her");
    let ask = Make {
        assistant: who.clone(),
        folder: folder.to_path_buf(),
        name: "Watch the build".into(),
        when: "every 1h".into(),
        tz: Some("+03:00".into()),
        brief: "Look at what changed and say whether it needs a person.".into(),
        access: Access::Read,
        source: seed.source.clone(),
        quota: Quota::default(),
    };
    triggers.make(&seed.people, &seed.tasks, ask, MOMENT).expect("the trigger is made in the Thread of the example");
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = Rc::new(Engine::at(stores.clone(), triggers.clone(), ws.assistants.notes.look.clone()))));

    // The task is handed out from the same Thread to the agent that does the example's work, which is installed and signed in.
    let found = crate::agents_health::Found { here: true, signed_in: Some(true), ..Default::default() };
    let codex = crate::agents_health::judge(crate::vendors::by_key("codex").expect("a card for it").spec(), &found, false);
    let facts = crate::assistants::agent::Facts { health: Some(&codex), ..Default::default() };
    let origin = Origin::OnDemand;
    let ask = crate::assistant_tasks::propose::Proposal {
        owner: who,
        caller: &seed.source,
        origin: &origin,
        press: Some("press-1"),
        host: "",
        account: "work",
        folder,
        access: Access::Read,
        title: "Check the parser",
        packet: "Read src and say whether the error handling is complete.",
    };
    tasks.propose(&store.read(), &facts, &Limits::default(), &ask).expect("the task is written down");
    // The window learns of a task that it did not hand out by the count that the page of an assistant is kept under, and a page that was drawn before is not the one to show.
    cx.update(|cx| ws.update(cx, |ws, _| ws.delegate.task_revision.set(ws.delegate.task_revision.get() + 1)));
    Records { files: vec![crate::assistant_memory::file::place_in(&top), crate::assistant_tasks::file::place_in(&top), crate::assistant_triggers::file::place_in(&top)] }
}

/// The app was closed and opened again: a new window over the same file of the assistants, with a tab for each Thread that comes back.
fn reopened(cx: &mut TestAppContext, file: &Path, tabs: &[(PaneId, &str)]) -> (Opened, Store) {
    let opened = open(cx, tabs, false);
    let store = store_at(file);
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
    (opened, store)
}

#[gpui_kit::test]
fn making_another_like_an_assistant_keeps_only_its_role_and_agents_through_cancel_refusal_retry_and_restart(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-like");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (first, second, elsewhere) = (project_folder("copy-first"), project_folder("copy-second"), project_folder("copy-elsewhere"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[first.clone(), second.clone(), elsewhere.clone()])));
    let source = worn(&store, &file, &first, &second);
    changed(cx, &ws);
    let kept = std::fs::read(&file).expect("the file is there");
    let mira_row = row_of(&file, "Mira");
    let revision = store.read().get(&source).map(|one| one.revision);
    let panes = counts(cx, &ws);

    // The entry: a press on the line of the menu of the row. The sheet begins with the role and the agents, and with nothing that was given to the example.
    press_like(cx, handle, &ws, &store, &source);
    let (fields, began) = held(cx, &ws).expect("the press opened the sheet");
    assert_eq!(began, Some(Began::Like { name: "Mira".into() }), "and the sheet says whose words they are");
    assert_eq!(
        (fields.role.as_str(), fields.agent.as_str(), fields.model.as_str(), fields.works_agent.as_str(), fields.works_model.as_str()),
        ("reviews diffs", "claude", "opus", "codex", "small")
    );
    assert!(fields.name.is_empty(), "a name is given by the person");
    assert!(fields.folders.is_empty(), "no Project of the example's comes along: {:?}", fields.folders);
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "opening it wrote nothing");

    // An edit that is cancelled: a name, another role, another model and a Project that the example is not allowed in. Cancel writes nothing and opens nothing.
    type_name(cx, handle, &ws, "Wren");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.role = "triages bug reports and asks before it deletes".to_string();
        sheet.fields.model = "sonnet".to_string();
        sheet.fields.folders = vec![elsewhere.clone()];
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(held(cx, &ws).is_none(), "Cancel put the sheet away");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "and wrote nothing: the file is the bytes it was");
    assert_eq!(counts(cx, &ws), panes, "no tab or pane came of it");

    // The retry begins again from the example, and none of what was cancelled is in it.
    press_like(cx, handle, &ws, &store, &source);
    let (again, _) = held(cx, &ws).expect("the sheet is open again");
    assert_eq!((again.role.as_str(), again.model.as_str()), ("reviews diffs", "opus"), "what was typed and cancelled is not what the next sheet begins with");
    assert!(again.name.is_empty() && again.folders.is_empty(), "no name and no Project: {again:?}");

    // A refusal: the name of the example is its own, and the sheet keeps everything that was typed and chosen.
    type_name(cx, handle, &ws, "Mira");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.role = "triages bug reports".to_string();
        assert!(sheet.fields.conversation_rules.is_empty());
        sheet.fields.conversation_rules = "Group by severity".into();
        sheet.fields.works_model = "large".to_string();
        sheet.fields.folders = vec![elsewhere.clone()];
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said in words");
    assert_eq!(typed.conversation_rules, "Group by severity");
    assert_eq!((typed.name.as_str(), typed.role.as_str(), typed.works_model.as_str(), typed.folders.clone()), ("Mira", "triages bug reports", "large", vec![elsewhere.clone()]), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written by the refusal");

    // The retry: another name, and Create makes ONE assistant (the refusal made none). Its agent is not found, so no Thread is begun: only what was made is looked at.
    found_agents(cx, &ws, &[]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistants.sheet.as_mut().expect("the sheet is open").fields.name = "Wren".to_string();
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    assert_eq!(counts(cx, &ws), panes, "and no Thread was begun for it");

    // After a restart: a handle that never saw the window reads the file. Only what the person chose is in the copy.
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made, not two");
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert_ne!(wren.id, source, "an identity of its own");
    assert_eq!(wren.conversation_rules, "Group by severity");
    assert_eq!(wren.role, "triages bug reports", "the role that was typed");
    assert_eq!((wren.talks.clone(), wren.works.clone()), (seat_with("claude", "opus"), Some(seat_with("codex", "large"))), "the agents of the example, and the model that was changed");
    assert_eq!(wren.scope, Scope::Personal);
    assert_eq!(roots_of(wren), [elsewhere.to_string_lossy().to_string()], "allowed in the one Project that the person chose, and in neither of the example's");
    assert!(wren.bindings.is_empty() && wren.former_names.is_empty() && wren.other.is_empty() && wren.archived.is_none(), "none of its conversations, names or unknown keys");
    let row = row_of(&file, "Wren");
    let keys: Vec<&str> = row.as_object().expect("a row").keys().map(String::as_str).collect();
    assert!(!keys.contains(&"private_notes") && !keys.contains(&"bindings") && !keys.contains(&"former_names"), "the row holds none of them either: {keys:?}");
    assert!(!file.parent().expect("a folder").join("assistant-homes").exists(), "a copy that has a Project is given no folder of its own");
    assert_eq!(row_of(&file, "Mira"), mira_row, "the example is exactly what it was, with its unknown key");
    assert_eq!(after.get(&source).map(|one| one.revision), revision, "and its revision did not move: nothing in it was changed");

    // Its first Thread begins on its own: nothing of the example's conversation is resumed or told.
    found_agents(cx, &ws, &["claude"]);
    changed(cx, &ws);
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(wren.id.as_str(), cx));
    let Act::Begin { line, talks, .. } = act else { panic!("a copy has no conversation: a press on it begins its Thread") };
    assert_eq!(talks, seat_with("claude", "opus"));
    assert!(!line.contains("conv-1") && !line.contains("reviews"), "no word of the example's conversation or of its role goes with it: {line}");
}

#[gpui_kit::test]
fn making_an_assistant_from_picked_messages_keeps_only_the_proposed_role_through_cancel_refusal_retry_and_restart(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-messages");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (here, other) = (project_folder("copy-here"), project_folder("copy-there"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[here.clone(), other.clone()])));
    // An assistant of the person's that is there already, and a Thread with words half written in it, where the messages were picked.
    let mira = worn(&store, &file, &here, &other);
    changed(cx, &ws);
    thread_in(cx, handle, &ws, SOURCE, &here);
    let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone()).expect("the pane is a Thread");
    with(cx, handle, &ws, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx)));
    let kept = std::fs::read(&file).expect("the file is there");
    let mira_row = row_of(&file, "Mira");
    let panes = counts(cx, &ws);

    // The entry: the card of the range tells the window the words. Only the proposed role and the default agent come along.
    press_from_messages(cx, handle, &ws, SOURCE, "triages bug reports every morning", 2);
    let (fields, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!(began, Some(Began::Messages { picked: 2 }));
    assert_eq!((fields.role.as_str(), fields.agent.as_str(), fields.model.as_str(), fields.works_agent.as_str()), ("triages bug reports every morning", "claude", "", ""));
    // Picking messages no longer grants the source Project by default.
    assert!(fields.name.is_empty() && fields.folders.is_empty(), "no name or Project: {fields:?}");

    // An edit that is cancelled leaves the file as it was, and the Thread as it was.
    type_name(cx, handle, &ws, "Wren");
    click(cx, handle, "assistant-sheet", "assistant-sheet-role");
    cx.simulate_keystrokes(handle, "tab");
    with(cx, handle, &ws, |ws, window, cx| ws.type_text("Ask before grouping", window, cx));
    cx.run_until_parked();
    assert_eq!(held(cx, &ws).unwrap().0.conversation_rules, "Ask before grouping");
    cx.simulate_keystrokes(handle, "shift-tab");
    with(cx, handle, &ws, |ws, window, cx| ws.type_text("kind", window, cx));
    cx.run_until_parked();
    assert!(held(cx, &ws).unwrap().0.role.contains("kind"));
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.role = "answers my email".to_string();
        sheet.fields.model = "sonnet".to_string();
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(held(cx, &ws).is_none());
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written");
    assert_eq!(counts(cx, &ws), panes, "and nothing was opened");
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought", "what was half written in the Thread is still there");

    // The same card is pressed again: the same words, and none of what was cancelled.
    press_from_messages(cx, handle, &ws, SOURCE, "triages bug reports every morning", 2);
    let (again, _) = held(cx, &ws).expect("the sheet is open again");
    assert_eq!((again.role.as_str(), again.model.as_str()), ("triages bug reports every morning", ""));
    assert!(again.name.is_empty() && again.folders.is_empty());
    assert!(again.conversation_rules.is_empty());
    with(cx, handle, &ws, |ws, _, _| {
        ws.assistants.sheet.as_mut().unwrap().fields.conversation_rules = "Use the issue number".into();
    });

    // A name that is taken refuses it and keeps what was typed; then the person chooses a Project, and another name.
    type_name(cx, handle, &ws, "Mira");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said");
    assert_eq!(typed.conversation_rules, "Use the issue number");
    assert_eq!((typed.name.as_str(), typed.role.as_str()), ("Mira", "triages bug reports every morning"), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written by the refusal");
    found_agents(cx, &ws, &[]);
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.name = "Wren".to_string();
        sheet.fields.folders = vec![other.clone()];
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made");

    // After a restart: the copy has the words and what the person chose, and nothing of the Thread or of any other assistant.
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made, not two");
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert_eq!(wren.conversation_rules, "Use the issue number");
    assert_eq!((wren.role.as_str(), wren.talks.clone(), wren.works.clone()), ("triages bug reports every morning", crate::testkit::assistants::seat("claude"), None));
    assert_eq!(wren.scope, Scope::Personal);
    assert_eq!(roots_of(wren), [other.to_string_lossy().to_string()], "allowed in the one Project that was chosen, and not in the one that the sheet began with");
    assert!(wren.bindings.is_empty() && wren.former_names.is_empty() && wren.other.is_empty(), "the conversation of the Thread that the messages were picked in is not tied to it");
    assert_eq!(row_of(&file, "Mira"), mira_row, "the assistant that was there is exactly what it was");
    assert!(after.get(&mira).is_some_and(|one| one.is_active()));
    assert_eq!(counts(cx, &ws), panes, "no Thread was begun, and the Thread of the messages is still the one in front");
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought");
}

#[gpui_kit::test]
fn a_copy_does_not_begin_with_a_project_that_the_example_is_allowed_in_where_the_person_stands_in_it(cx: &mut TestAppContext) {
    let (opened, store, _file) = scene_at(cx, "copy-stand-in");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (own, shared, strange) = (project_folder("copy-own"), project_folder("copy-shared"), project_folder("copy-strange"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[own.clone(), shared.clone(), strange.clone()])));
    // One that is a Project's own, and one that is the person's and allowed in two Projects.
    let kit = store.create(of_project("Kit", &own.to_string_lossy())).expect("made");
    let mira = store.create(personal("Mira")).expect("made");
    for folder in [&own, &shared] {
        let seen = store.read().get(&mira).map(|one| one.revision).expect("kept");
        store.allow_folder(&mira, seen, folder).expect("allowed");
    }
    changed(cx, &ws);

    // Standing in the Project that the example is allowed in: nothing of it is chosen for the copy.
    stand_in(cx, &ws, &own);
    for (example, name) in [(&kit, "Kit"), (&mira, "Mira")] {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(example.clone(), window, cx));
        let (fields, _) = held(cx, &ws).expect("the sheet is open");
        assert!(fields.folders.is_empty(), "{name}: the person stands in a Project that it is allowed in, and the copy begins with none: {:?}", fields.folders);
        with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    }
    // The other Project that Mira is allowed in is the same.
    stand_in(cx, &ws, &shared);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(mira.clone(), window, cx));
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "so is every Project that it is allowed in");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // Only a Project-scoped copy suggests an unrelated current Project.
    stand_in(cx, &ws, &strange);
    for (example, name) in [(&kit, "Kit"), (&mira, "Mira")] {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(example.clone(), window, cx));
        let fields = held(cx, &ws).unwrap().0;
        let expected = if fields.reach == Reach::Project { vec![strange.clone()] } else { Vec::new() };
        assert_eq!(fields.folders, expected, "{name}");
        with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    }
    // Current directories do not grant personal access.
    stand_in(cx, &ws, &own);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    assert!(held(cx, &ws).unwrap().0.folders.is_empty());
}

#[gpui_kit::test]
fn the_only_known_project_requires_an_explicit_personal_grant(cx: &mut TestAppContext) {
    let (opened, store, _file) = scene_at(cx, "copy-sole");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (only, apart) = (project_folder("copy-only"), project_folder("copy-apart"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&only))));
    let kit = store.create(of_project("Kit", &only.to_string_lossy())).expect("made");
    let wren = store.create(personal("Wren")).expect("made");
    let seen = store.read().get(&wren).map(|one| one.revision).expect("kept");
    store.allow_folder(&wren, seen, &apart).expect("allowed in a Project that the window does not list");
    changed(cx, &ws);

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    assert!(held(cx, &ws).unwrap().0.folders.is_empty());
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_from_messages("review".into(), 1, window, cx));
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "a message does not grant the only known Project");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // A copy of the assistant that has that Project does not begin with it: the person chooses it, and it is the same list.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(kit.clone(), window, cx));
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "the one Project is the example's own, so it is not chosen for the copy");
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.name = "Pine".to_string();
        ws.save_assistant_sheet(window, cx);
    });
    assert!(refused_with(cx, &ws), "so a Project's assistant is not made until the person says where");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // Personal copies also start without grants.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(wren.clone(), window, cx));
    assert!(held(cx, &ws).unwrap().0.folders.is_empty());
}

/// Whether the open sheet says that it was refused.
fn refused_with(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().is_some_and(|sheet| sheet.fault.is_some()))
}

#[gpui_kit::test]
fn the_private_folder_of_an_example_is_never_the_folder_of_its_copy(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-home");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    // An assistant that works in no Project of the person's: it has a folder of its own, with something in it.
    let mira = store.create(personal("Mira")).expect("made");
    assert!(crate::assistants::sheet::settle_home(&store, &mira).expect("settled"), "it was given a folder of its own");
    let home = store.home_of(&mira, "Mira");
    std::fs::write(home.join("notes.txt"), "what Mira keeps to itself").expect("written");
    let mira_row = row_of(&file, "Mira");
    changed(cx, &ws);

    // The person stands in that folder (it is where the Thread of Mira is), and asks for another like it, and for an assistant from messages picked there.
    thread_in(cx, handle, &ws, SOURCE, &home);
    press_like(cx, handle, &ws, &store, &mira);
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "the folder of its own is no Project: the copy begins with none");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    press_from_messages(cx, handle, &ws, SOURCE, "keeps my notes in order", 1);
    let (from_messages, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!(began, Some(Began::Messages { picked: 1 }));
    assert!(from_messages.folders.is_empty(), "nor does one made from the messages of that Thread: {:?}", from_messages.folders);
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // Made with no Project, the copy is given a folder of its own, and it is another one.
    press_like(cx, handle, &ws, &store, &mira);
    found_agents(cx, &ws, &[]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistants.sheet.as_mut().expect("the sheet is open").fields.name = "Wren".to_string();
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made");
    let after = store_at(&file).read();
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    let wren_home = store.home_of(&wren.id, "Wren");
    assert_ne!(wren_home, home, "a folder of its own");
    assert!(wren_home.is_dir() && std::fs::read_dir(&wren_home).expect("a folder").next().is_none(), "made for it, and empty: no file of the example's is in it");
    assert_eq!(wren.allowed.len(), 1);
    assert!(is_home(&wren.allowed[0].root), "allowed in its folder of its own and in nothing else");
    assert_eq!(PathBuf::from(&wren.allowed[0].root), crate::os_fs::canonical(&wren_home).expect("it is there"), "and that folder is its own");
    assert!(!wren.allowed[0].root.contains(mira.as_str()), "not the example's");
    assert_eq!(std::fs::read_to_string(home.join("notes.txt")).expect("still there"), "what Mira keeps to itself", "the folder of the example is as it was");
    assert_eq!(row_of(&file, "Mira"), mira_row, "and so is the example");
}

#[gpui_kit::test]
fn an_example_renamed_and_stripped_of_a_project_while_the_sheet_is_open_makes_a_copy_of_its_own_and_stays_as_the_person_left_it(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-renamed");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (first, second) = (project_folder("renamed-first"), project_folder("renamed-second"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[first.clone(), second.clone()])));
    let mira = worn(&store, &file, &first, &second);
    changed(cx, &ws);
    let panes = counts(cx, &ws);

    // The sheet is open with the example's words, and the person edits the role in its field. From another window the example is renamed and a Project is taken back from it; the sheet is not taken away.
    press_like(cx, handle, &ws, &store, &mira);
    assert_eq!(held(cx, &ws).expect("the sheet is open").1, Some(Began::Like { name: "Mira".into() }));
    click(cx, handle, "assistant-sheet", "assistant-sheet-role");
    type_in_sheet(cx, handle, &ws, "[a first try]");
    let drafted = held(cx, &ws).expect("the sheet is open").0.role;
    assert!(drafted.contains("[a first try]"), "the role can be edited: {drafted}");
    let seen = store.read().get(&mira).map(|one| one.revision).expect("kept");
    store.rename(&mira, "Mara", seen).expect("renamed");
    let seen = store.read().get(&mira).map(|one| one.revision).expect("kept");
    store.revoke_project(&mira, seen, &project_in(&store, &mira, &second)).expect("a Project taken back");
    let example = row_of(&file, "Mara");
    let left = std::fs::read(&file).expect("the file is there");
    assert!(held(cx, &ws).is_some(), "a change made elsewhere does not take the sheet away");

    // The name that the sheet began from is the example's own as a name that it had: the copy is not given it. What was typed stays and nothing is written.
    type_name(cx, handle, &ws, "Mira");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said in words");
    assert_eq!((typed.name.as_str(), typed.role.as_str()), ("Mira", drafted.as_str()), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), left, "nothing was written by the refusal");

    // Cancel, and the sheet is asked for again: it begins from the example as it is now, with none of what was typed.
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(held(cx, &ws).is_none(), "Cancel put the sheet away");
    press_like(cx, handle, &ws, &store, &mira);
    let (again, began) = held(cx, &ws).expect("the sheet is open again");
    assert_eq!(began, Some(Began::Like { name: "Mara".into() }), "it says whose words they are by the name that the example has now");
    assert!(again.name.is_empty() && again.folders.is_empty() && again.role == "reviews diffs", "no name and no Project, and the role the example has: {again:?}");

    // The person gives a name, edits the role and chooses the Project that was taken back from the example: that is theirs to give, and it is the copy's alone.
    type_name(cx, handle, &ws, "Wren");
    click(cx, handle, "assistant-sheet", "assistant-sheet-role");
    type_in_sheet(cx, handle, &ws, "[and short]");
    let chosen = held(cx, &ws).expect("the sheet is open").0.role;
    assert!(chosen.contains("[and short]") && !chosen.contains("[a first try]"), "the role that was edited in the sheet that was cancelled is not in this one: {chosen}");
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders = vec![second.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    assert_eq!(counts(cx, &ws), (panes.0 + 1, panes.1 + 1), "and its Thread opened, in a tab of its own");
    let wren = store.read().active().find(|one| one.name == "Wren").map(|one| one.id.clone()).expect("Wren is kept");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren.clone()), "the Thread that opened is Wren's, and not the example's");

    // Its agent names the conversation. After a restart, a handle that never saw the window reads the file.
    let thread = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    names_the_conversation(cx, &ws, thread, &second, "conv-wren");
    changed(cx, &ws);
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made, not two");
    let made = after.get(&wren).expect("kept");
    assert_eq!(roots_of(made), [second.to_string_lossy().to_string()], "allowed in the Project that the person chose, and in no other");
    assert_eq!((made.role.as_str(), made.talks.clone(), made.works.clone()), (chosen.as_str(), seat_with("claude", "opus"), Some(seat_with("codex", "small"))), "the role that the field held, and the agents of the example");
    assert!(made.former_names.is_empty() && made.other.is_empty(), "and none of the example's names or keys");
    assert_eq!(ties_of(made), ["conv-wren"], "tied to the conversation of its own Thread, and to nothing else");
    assert_eq!(row_of(&file, "Mara"), example, "the example is as the person left it, with its own role, its ties, its Projects and its key that this build does not know");
    let mara = after.get(&mira).expect("kept");
    assert_eq!((roots_of(mara), ties_of(mara)), ([first.to_string_lossy().to_string()].to_vec(), ["conv-1".to_string()].to_vec()), "it has not got the Project that was taken back, and is tied to its conversation alone");

    // The example goes back to ITS conversation, and not to the copy's.
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(mira.as_str(), cx));
    let Act::Resume { past, .. } = act else { panic!("the example goes back to its own conversation") };
    assert_eq!(past.id, "conv-1");
}

#[gpui_kit::test]
fn an_example_put_away_while_the_sheet_is_open_does_not_stop_its_copy_and_stays_put_away(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-away");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (first, second) = (project_folder("away-first"), project_folder("away-second"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[first.clone(), second.clone()])));
    let mira = worn(&store, &file, &first, &second);
    changed(cx, &ws);
    let panes = counts(cx, &ws);

    press_like(cx, handle, &ws, &store, &mira);
    type_name(cx, handle, &ws, "Wren");
    click(cx, handle, "assistant-sheet", "assistant-sheet-role");
    type_in_sheet(cx, handle, &ws, "[for the team]");
    let edited = held(cx, &ws).expect("the sheet is open").0.role;
    assert!(edited.contains("[for the team]"), "the role can be edited: {edited}");
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders = vec![first.clone()]);

    // The example is put away from another window: what the person saw and confirmed is what is made.
    let seen = store.read().get(&mira).map(|one| one.revision).expect("kept");
    store.archive(&mira, seen).expect("put away");
    let away = row_of(&file, "Mira");
    let left = std::fs::read(&file).expect("the file is there");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    assert_eq!(counts(cx, &ws), (panes.0 + 1, panes.1 + 1), "and its Thread opened");
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "ONE assistant was made");
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert_eq!((wren.role.as_str(), wren.talks.clone(), wren.works.clone()), (edited.as_str(), seat_with("claude", "opus"), Some(seat_with("codex", "small"))), "with the role that the field held and the agents that were shown");
    assert_eq!(roots_of(wren), [first.to_string_lossy().to_string()], "and the Project that the person chose");
    assert!(wren.bindings.is_empty() && wren.former_names.is_empty() && wren.other.is_empty(), "and none of the example's ties, names or keys");
    assert!(!after.get(&mira).expect("kept").is_active(), "the example stays put away");
    assert_eq!(row_of(&file, "Mira"), away, "exactly as it was when it was put away");

    // Asked for again, a sheet from what is put away is none, and nothing is written.
    let written = std::fs::read(&file).expect("the file is there");
    assert_ne!(written, left, "the copy was written");
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(mira.clone(), window, cx));
    assert!(held(cx, &ws).is_none(), "an assistant that is put away is not one to make another like");
    assert_eq!(std::fs::read(&file).expect("the file is there"), written, "and asking wrote nothing");
}

#[gpui_kit::test]
fn a_late_folder_choice_cannot_grant_access_to_a_different_assistant(cx: &mut TestAppContext) {
    let (opened, _store, _file) = scene_at(cx, "late-folder");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let folder = project_folder("late-choice");
    let (current, before) = with(cx, handle, &ws, |ws, window, cx| {
        ws.open_assistant_sheet(None, window, cx);
        let owner = ws.assistants.sheet.as_ref().unwrap().name.entity_id();
        ws.leave_assistant_sheet(window, cx);
        ws.open_assistant_sheet(None, window, cx);
        // The new sheet may already have the only known Project selected.
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        let current = sheet.name.entity_id();
        assert_ne!(owner, current);
        let before = sheet.fields.folders.clone();
        assert!(!before.contains(&folder));
        ws.assistant_sheet_take_folder(owner, folder.clone(), window, cx);
        (current, before)
    });
    assert_eq!(held(cx, &ws).unwrap().0.folders, before);
    with(cx, handle, &ws, |ws, window, cx| ws.assistant_sheet_take_folder(current, folder.clone(), window, cx));
    assert!(held(cx, &ws).unwrap().0.folders.contains(&folder));
}

#[gpui_kit::test]
fn picked_messages_of_an_assistants_thread_make_one_that_is_told_its_own_note_and_none_of_the_examples_decisions_after_a_restart(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (here, other) = (project_folder("told-here"), project_folder("told-there"));
    let memory_dir = crate::testkit::scratch::fresh("copy-told-memory");
    let (file, mira, wren) = {
        let (opened, store, file) = scene_at(cx, "copy-told");
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[here.clone(), other.clone()])));
        let memory = decisions_at(&memory_dir);
        keeps_decisions_in(cx, &ws, &memory);

        // Mira is the person's, allowed in two Projects and tied to the conversation of the Thread that the messages are picked in; the person decided something for her in the Project that the Thread works in.
        let mira = worn(&store, &file, &here, &other);
        decide(&store, &memory, &mira, &project_in(&store, &mira, &here), "Name the file in every answer");
        changed(cx, &ws);
        thread_of(cx, handle, &ws, SOURCE, &here, "conv-1");
        assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(mira.clone()), "the Thread that the messages are picked in is Mira's");
        let mira_note = first_note(cx, &ws, SOURCE).expect("Mira's Thread is told who she is");
        assert!(mira_note.contains("Name the file in every answer"), "with what her person decided for her: {mira_note}");
        let mira_row = row_of(&file, "Mira");
        let panes = counts(cx, &ws);

        // The card of the picked messages asks for the sheet: the words alone. The role is typed in as any words are, and what is kept is what the field held.
        press_from_messages(cx, handle, &ws, SOURCE, "triages bug reports every morning", 2);
        let (fields, _) = held(cx, &ws).expect("the sheet is open");
        // The source assistant's Project now requires an explicit choice, even from its own Thread.
        assert_eq!(fields.role, "triages bug reports every morning");
        assert!(fields.folders.is_empty());
        with(cx, handle, &ws, |ws, window, cx| ws.assistant_sheet_take_folder(ws.assistants.sheet.as_ref().unwrap().name.entity_id(), here.clone(), window, cx));
        assert_eq!(held(cx, &ws).expect("still open").0.folders, vec![here.clone()]);
        click(cx, handle, "assistant-sheet", "assistant-sheet-role");
        type_in_sheet(cx, handle, &ws, "[and tests]");
        let (edited, _) = held(cx, &ws).expect("the sheet is open");
        assert!(edited.role.contains("[and tests]"), "the role can be edited: {}", edited.role);
        type_name(cx, handle, &ws, "Wren");
        click(cx, handle, "assistant-sheet", "assistant-sheet-save");
        assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
        assert_eq!(counts(cx, &ws), (panes.0 + 1, panes.1 + 1), "and its Thread opened beside the one that the messages were picked in");
        let thread = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
        assert_ne!(thread, SOURCE, "a Thread of its own");
        let wren = store.read().active().find(|one| one.name == "Wren").map(|one| one.id.clone()).expect("Wren is kept");
        let wren_role = store.read().get(&wren).map(|one| one.role.clone()).expect("kept");
        assert_eq!(wren_role, edited.role, "what is kept is what the field held");

        // Before its agent has said which conversation it is, the Thread is told whose first message it is: Wren's, with the role as it was edited, and none of what was decided for Mira in the same Project.
        assert_eq!(first_note(cx, &ws, thread), Some(crate::acp::standing_note_with("Wren", &wren_role, "")), "Wren's note, and none of Mira's decisions");
        assert!(ws.read_with(cx, |ws, cx| ws.standing_of(thread, cx)).is_some_and(|made| made.told.is_none()), "so none is marked as told to it");

        // Its agent names the conversation: tied once, and Mira is exactly what she was.
        names_the_conversation(cx, &ws, thread, &here, "conv-wren");
        changed(cx, &ws);
        let kept = store.read();
        let made = kept.get(&wren).expect("kept");
        assert_eq!((ties_of(made), roots_of(made)), (["conv-wren".to_string()].to_vec(), [here.to_string_lossy().to_string()].to_vec()), "tied to its own conversation, and allowed in the one Project that the sheet had");
        assert_eq!(row_of(&file, "Mira"), mira_row, "Mira is as she was: her ties, her Projects and her key that this build does not know");
        assert!(first_note(cx, &ws, SOURCE).is_some_and(|note| note.contains("Mira") && note.contains("Name the file in every answer")), "her Thread is still told hers");
        assert!(first_note(cx, &ws, thread).is_some_and(|note| note.contains("Wren") && !note.contains("Name the file in every answer")), "and Wren's is told none of it");
        (file, mira, wren)
    };

    // The app is closed and opened again: a window over the same files, with a tab for each Thread that comes back.
    let (opened, restored) = reopened(cx, &file, &[(BASE, "one"), (RESTORED_COPY, "wren"), (RESTORED_EXAMPLE, "mira")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    keeps_decisions_in(cx, &ws, &decisions_at(&memory_dir));
    changed(cx, &ws);
    for (who, conversation) in [(&wren, "conv-wren"), (&mira, "conv-1")] {
        let act = ws.read_with(cx, |ws, cx| ws.assistant_act(who.as_str(), cx));
        let Act::Resume { past, .. } = act else { panic!("a press goes back to the conversation that the assistant is tied to") };
        assert_eq!(past.id, conversation, "its own conversation, and not the other's");
    }
    // A session id alone cannot establish the Project. Even an allowed second
    // folder of Mira's is the wrong Project for this particular conversation.
    pane_says(cx, &ws, RESTORED_COPY, "conv-wren", AgentState::Done);
    claude_thread(cx, &ws, RESTORED_EXAMPLE, &other, "conv-1", AgentState::Done);
    changed(cx, &ws);
    for pane in [RESTORED_COPY, RESTORED_EXAMPLE] {
        assert!(ws.read_with(cx, |ws, cx| ws.space_tie(pane, cx)).is_none());
        assert!(first_note(cx, &ws, pane).is_none());
    }
    claude_thread(cx, &ws, RESTORED_COPY, &here, "conv-wren", AgentState::Done);
    claude_thread(cx, &ws, RESTORED_EXAMPLE, &here, "conv-1", AgentState::Done);
    changed(cx, &ws);
    let snapshot = restored.read();
    for (who, session, pane) in [(&wren, "conv-wren", RESTORED_COPY), (&mira, "conv-1", RESTORED_EXAMPLE)] {
        let (owner, binding) = snapshot.sole_holder_of(session).expect("one persisted owner");
        assert_eq!(&owner.id, who);
        let tie = ws.read_with(cx, |ws, cx| ws.space_tie(pane, cx)).expect("restored Project");
        assert_eq!((&tie.assistant, &tie.project, tie.binding.as_ref()), (who, &binding.project, Some(&binding.id)));
        with(cx, handle, &ws, |ws, window, cx| ws.open_bound_thread(who, &binding.project, binding.id.as_str(), window, cx));
        assert_eq!(ws.read_with(cx, |ws, _| ws.front_pane_for_test()), Some(pane));
    }
    let (copy, example) = (ws.read_with(cx, |ws, cx| ws.addressee_of(RESTORED_COPY, cx)), ws.read_with(cx, |ws, cx| ws.addressee_of(RESTORED_EXAMPLE, cx)));
    assert_eq!((copy.map(|one| one.name), example.map(|one| one.name)), (Some("Wren".to_string()), Some("Mira".to_string())), "each Thread that comes back says whose it is");
    let (copy, example) = (first_note(cx, &ws, RESTORED_COPY), first_note(cx, &ws, RESTORED_EXAMPLE));
    assert!(copy.is_some_and(|note| note.contains("Wren") && !note.contains("Name the file in every answer")), "the first message of the copy's conversation is Wren's, with none of what was decided for Mira");
    assert!(example.is_some_and(|note| note.contains("Mira") && note.contains("Name the file in every answer")), "and the first message of the example's is hers, with what was decided for her");
}

#[gpui_kit::test]
fn a_copy_of_a_projects_own_assistant_is_a_projects_own_where_the_person_chooses_and_a_folder_that_went_is_refused_and_mended(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-project-own");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (own, vanishing, other) = (project_folder("own-kit"), project_folder("own-gone"), project_folder("own-other"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[own.clone(), vanishing.clone(), other.clone()])));
    let kit = store.create(Draft { talks: seat_with("claude", "opus"), role: "keeps the changelog".into(), ..of_project("Kit", &own.to_string_lossy()) }).expect("made");
    tie(&store, &kit, &own, "claude", "conv-kit");
    changed(cx, &ws);
    let (kit_row, kept, panes) = (row_of(&file, "Kit"), std::fs::read(&file).expect("the file is there"), counts(cx, &ws));
    stand_in(cx, &ws, &own);

    // The entry: the menu of Kit's row, asked for in Kit's own Project. The copy is a Project's own too, and none is chosen for it.
    press_like(cx, handle, &ws, &store, &kit);
    let (fields, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!(began, Some(Began::Like { name: "Kit".into() }));
    assert_eq!((fields.reach, fields.role.as_str(), fields.model.as_str()), (Reach::Project, "keeps the changelog", "opus"));
    assert!(fields.name.is_empty() && fields.folders.is_empty(), "no name, and not Kit's Project: {fields:?}");

    // An edit that is cancelled leaves nothing behind.
    type_name(cx, handle, &ws, "Pine");
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.role = "writes release notes".to_string());
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(held(cx, &ws).is_none(), "Cancel put the sheet away");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "and wrote nothing");
    press_like(cx, handle, &ws, &store, &kit);
    let (again, _) = held(cx, &ws).expect("the sheet is open again");
    assert!(again.name.is_empty() && again.role == "keeps the changelog" && again.folders.is_empty(), "begun again from Kit: {again:?}");

    // The person names the copy and edits its role in the field. A Project's own assistant is not made until the person says where.
    type_name(cx, handle, &ws, "Pine");
    click(cx, handle, "assistant-sheet", "assistant-sheet-role");
    type_in_sheet(cx, handle, &ws, "[for releases]");
    let edited = held(cx, &ws).expect("the sheet is open").0.role;
    assert!(edited.contains("[for releases]"), "the role can be edited: {edited}");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said in words");
    assert_eq!((typed.name.as_str(), typed.role.as_str(), typed.reach), ("Pine", edited.as_str(), Reach::Project), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written by the refusal");

    // The person chooses a Project, and its folder goes before Create is pressed: the refusal says so, and what was typed stays.
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders = vec![vanishing.clone()]);
    std::fs::remove_dir_all(&vanishing).expect("the folder is taken away");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said in words");
    assert_eq!((typed.name.as_str(), typed.role.as_str(), typed.folders.clone()), ("Pine", edited.as_str(), vec![vanishing.clone()]), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written by that refusal either");
    assert_eq!(counts(cx, &ws), panes, "and nothing was opened");

    // Another Project is chosen, and Create makes ONE assistant and opens its Thread. Its agent names the conversation.
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders = vec![other.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    assert_eq!(counts(cx, &ws), (panes.0 + 1, panes.1 + 1), "and its Thread opened");
    let pine = store.read().active().find(|one| one.name == "Pine").map(|one| one.id.clone()).expect("Pine is kept");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(pine.clone()), "the Thread that opened is Pine's");
    let thread = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    names_the_conversation(cx, &ws, thread, &other, "conv-pine");
    changed(cx, &ws);

    // After a restart: a Project's own assistant of the Project that was chosen, usable there and nowhere else; Kit is the bytes it was, and usable in its own Project and nowhere else.
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made, not two");
    let (kit_now, pine_now) = (after.get(&kit).expect("kept"), after.get(&pine).expect("kept"));
    assert_eq!(pine_now.scope, Scope::Project { project: project_in(&store, &pine, &other) }, "of the Project that was chosen");
    assert_eq!((roots_of(pine_now), ties_of(pine_now)), ([other.to_string_lossy().to_string()].to_vec(), ["conv-pine".to_string()].to_vec()), "allowed there alone, and tied to its own conversation");
    assert_eq!((pine_now.role.as_str(), pine_now.talks.clone()), (edited.as_str(), seat_with("claude", "opus")), "the role that the field held, and the agent of the example");
    assert!(pine_now.former_names.is_empty() && pine_now.other.is_empty() && kit_now.role == "keeps the changelog", "none of Kit's names or keys, and Kit keeps its own role");
    assert!(pine_now.check_use("", &other).is_ok() && pine_now.check_use("", &own).is_err(), "it can be used in its Project and not in Kit's");
    assert_eq!(row_of(&file, "Kit"), kit_row, "Kit is exactly what it was");
    assert!(kit_now.check_use("", &own).is_ok() && kit_now.check_use("", &other).is_err(), "and can be used in its own Project and in no other");
    assert!(first_note(cx, &ws, thread).is_some_and(|note| note.contains("Pine") && !note.contains("Kit")), "the first message of the new conversation is Pine's");
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(kit.as_str(), cx));
    let Act::Resume { past, .. } = act else { panic!("Kit goes back to its own conversation") };
    assert_eq!(past.id, "conv-kit");
}

#[gpui_kit::test]
fn a_copy_in_the_same_project_has_none_of_the_examples_decisions_tasks_or_background_work_and_leaves_them_as_they_were(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-records");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (here, there) = (project_folder("records-here"), project_folder("records-there"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[here.clone(), there.clone()])));
    let mira = worn(&store, &file, &here, &there);
    changed(cx, &ws);
    thread_of(cx, handle, &ws, SOURCE, &here, "conv-1");

    // Mira has a decision, a task that she handed out and background work of her own, all in the Project that her Thread works in, each in a file of this test's own that the window reads.
    let records = give_records(cx, &ws, &store, &mira, &here);
    let example = page(cx, &ws, SOURCE);
    assert_eq!((example.name.as_str(), example.notes.len(), example.task_count()), ("Mira", 1, 1), "her page shows the decision and the task: {example:?}");
    assert_eq!(ws.read_with(cx, |ws, _| ws.assistants.notes.wake.shown(&mira, MOMENT).len()), 1, "and her background work has its trigger");
    assert!(first_note(cx, &ws, SOURCE).is_some_and(|note| note.contains("Name the file in every answer")), "and her Thread is told the decision");
    let kept = records.bytes();
    assert!(kept.iter().all(|bytes| !bytes.is_empty()), "each of the three is written down");
    let panes = counts(cx, &ws);

    // The copy is made where the person chooses: the very Project that the records are in, so that only the id of the copy keeps them apart.
    press_like(cx, handle, &ws, &store, &mira);
    type_name(cx, handle, &ws, "Wren");
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders = vec![here.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    assert_eq!(counts(cx, &ws), (panes.0 + 1, panes.1 + 1), "and its Thread opened, in a tab of its own");
    let wren = store.read().active().find(|one| one.name == "Wren").map(|one| one.id.clone()).expect("Wren is kept");
    let thread = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    names_the_conversation(cx, &ws, thread, &here, "conv-wren");
    changed(cx, &ws);
    assert_eq!(records.bytes(), kept, "making the copy and going into its conversation wrote nothing of the example's decisions, tasks or background work");

    // The copy: no decision, no task and no background work, and its Thread is told whose it is and none of what was decided for Mira.
    let (copy, example) = (page(cx, &ws, thread), page(cx, &ws, SOURCE));
    assert_eq!((copy.name.as_str(), copy.notes.len(), copy.task_count()), ("Wren", 0, 0), "its page has none of Mira's decisions or tasks: {copy:?}");
    let keys: Vec<&str> = copy.events.iter().map(|event| event.key.as_str()).collect();
    assert!(keys.iter().all(|key| *key == "made" || key.starts_with("began-")), "what it did is that it was made and that its Thread began, and no rule, task or run of Mira's: {keys:?}");
    assert!(copy.chats.len() == 1 && copy.chats[0].here, "and it has the one conversation, its own: {:?}", copy.chats);
    let (mira_wakes, wren_wakes) = ws.read_with(cx, |ws, _| (ws.assistants.notes.wake.shown(&mira, MOMENT).len(), ws.assistants.notes.wake.shown(&wren, MOMENT).len()));
    assert_eq!((mira_wakes, wren_wakes), (1, 0), "the background work is Mira's still, and the copy has none");
    assert!(first_note(cx, &ws, thread).is_some_and(|note| note.contains("Wren") && !note.contains("Name the file in every answer")), "the first message of the copy is its own, without her decision");

    // The example has all that it had.
    assert_eq!((example.notes.len(), example.task_count()), (1, 1), "Mira still has her decision and her task");
    assert!(first_note(cx, &ws, SOURCE).is_some_and(|note| note.contains("Name the file in every answer")), "and is still told the decision");
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made");
    assert_eq!(ties_of(after.get(&mira).expect("kept")), ["conv-1"], "Mira is tied to her own conversation alone");
    assert_eq!(ties_of(after.get(&wren).expect("kept")), ["conv-wren"], "and Wren to its own");
}
