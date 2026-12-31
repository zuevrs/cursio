//! The live Look around schedule and the Up next card: a cold start hydrates
//! saved suggestions, due projects scan on their own, paused and Off bots stay
//! quiet, and opening Up next or starting a suggestion does what the card says.
//! A real window of GPUI's test platform with stand-in panes and a temporary
//! Git repository; no agent is started.

use super::*;
use crate::assistant_grants::ledger::Grants;
use crate::assistant_memory::history::Row;
use crate::assistant_memory::store::Memory;
use crate::assistant_space::activity::Suggestion;
use crate::assistant_tasks::record::Operation;
use crate::assistant_tasks::store::Tasks;
use crate::assistant_triggers::record::TriggerId;
use crate::assistant_triggers::Fault as WakeFault;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Allowed;
use crate::assistants::store::Store;
use crate::testkit::assistants::of_project;
use crate::wire::AgentState;
use crate::workspace::assistant_notes_background::{Do, Wake, Wakes};
use crate::workspace::assistants_tests::{changed, claude_thread, found_agents, project_folder, scene, tie, with};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MAIN: PaneId = 9777;
const HELD: PaneId = 9778;

/// What wakes an assistant in these tests: nothing is listed and nothing is started.
struct Quiet;

impl Wake for Quiet {
    fn inspect(&self, _: &AssistantId, _: i64) -> Vec<Wakes> { Vec::new() }

    fn journal(&self, _: &AssistantId, _: &ProjectId) -> crate::workspace::assistant_space::run_history::Journal {
        Default::default()
    }

    fn rows(&self, _: &AssistantId) -> Vec<Row> { Vec::new() }

    fn project_runs(&self, _: &AssistantId, _: &ProjectId, _: &[Operation]) -> Vec<Row> { Vec::new() }

    fn act(&self, _: &TriggerId, _: Do, _: i64) -> Result<(), WakeFault> { Ok(()) }
}

fn bot(store: &Store, tag: &str) -> (AssistantId, PathBuf, ProjectId) {
    let root = project_folder(&format!("look-{tag}"));
    let id = store.create(of_project("Mira", &root.to_string_lossy())).expect("made");
    let project = ProjectId::of("", &root);
    (id, root, project)
}

fn isolate(cx: &mut TestAppContext, ws: &Entity<Workspace>, tag: &str) {
    let dir = crate::testkit::scratch::fresh(&format!("look-stores-{tag}"));
    let tasks = Tasks::at(crate::assistant_tasks::file::place_in(&dir));
    let grants = Grants::at(crate::assistant_grants::file::place_in(&dir));
    let memory = Memory::at(crate::assistant_memory::file::place_in(&dir));
    cx.update(|cx| ws.update(cx, |ws, _| {
        ws.delegate.stores.tasks = tasks;
        ws.delegate.stores.grants = grants;
        ws.assistants.notes.memory = memory;
        ws.assistants.notes.wake = Rc::new(Quiet);
    }));
}

fn clock_at(cx: &mut TestAppContext, ws: &Entity<Workspace>, start: i64) -> Rc<Cell<i64>> {
    let clock = Rc::new(Cell::new(start));
    let hand = clock.clone();
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.at = Rc::new(move || hand.get())));
    clock
}

fn git(root: &Path, args: &[&str]) {
    let out = crate::os_exec::command("git").current_dir(root)
        .args(["-c", "user.name=Stand In", "-c", "user.email=local@example.invalid", "-c", "core.hooksPath=/dev/null"])
        .args(args).output().expect("git runs");
    assert!(out.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
}

fn repo(root: &Path) {
    git(root, &["init", "-q"]);
    git(root, &["commit", "--allow-empty", "-qm", "initial"]);
}

fn dirty_file(root: &Path, name: &str) {
    crate::atomic_file::write(&root.join(name), b"local", crate::atomic_file::PRIVATE).expect("file written");
}

fn place_of(store: &Store, id: &AssistantId) -> Allowed {
    store.read().get(id).expect("kept").allowed[0].clone()
}

fn scope_of(store: &Store, id: &AssistantId) -> String {
    look::key(&place_of(store, id))
}

fn seed(store: &Store, id: &AssistantId, cadence: Cadence, next: Option<i64>, last: Option<i64>, items: Vec<Suggestion>) -> String {
    let scope = scope_of(store, id);
    Activity::change(&look::path(id), |s| {
        s.cadence = cadence;
        s.projects.insert(scope.clone(), Board { next, last, items, ..Default::default() });
        Ok(())
    }).expect("activity written");
    scope
}

fn suggestion(source: &str, now: i64) -> Suggestion {
    Suggestion::new("dirty", source, tr!("Review local changes").into(), tr!("Git reports uncommitted changes.").into(),
        source.into(), tr_f!("Review the local changes in {path} and flag risks before committing.", path = source), now)
}

fn step(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    with(cx, handle, ws, |ws, _, cx| ws.step_look_around(cx));
}

fn park(cx: &mut TestAppContext) {
    cx.run_until_parked();
}

fn scanning(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: &AssistantId) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.notes.scanning.contains(id))
}

fn unseen(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: &AssistantId) -> usize {
    ws.read_with(cx, |ws, _| ws.unseen_up_next_count(id))
}

fn board(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: &AssistantId, scope: &str) -> Board {
    ws.read_with(cx, |ws, _| ws.assistants.notes.activity.get(id).and_then(|data| data.projects.get(scope)).cloned())
        .expect("the board is hydrated")
}

#[test]
fn look_status_reads_checking_due_and_never_next_in_zero() {
    let now = 1_000;
    assert_eq!(super::Workspace::look_next_when(true, Cadence::Weekdays, false, Some(now - 5), now), tr!("This assistant is paused"));
    assert_eq!(super::Workspace::look_next_when(false, Cadence::Weekdays, true, Some(now - 5), now), tr!("Checking…"));
    assert_eq!(super::Workspace::look_next_when(false, Cadence::Off, false, Some(now - 5), now), tr!("Off"));
    assert_eq!(super::Workspace::look_next_when(false, Cadence::Weekdays, false, Some(now + 30), now),
        tr_f!("Next in {time}", time = crate::elapsed::span(30)));
    for next in [Some(now), Some(now - 50), None] {
        let words = super::Workspace::look_next_when(false, Cadence::Weekdays, false, next, now);
        assert_eq!(words, tr!("Due now"));
        assert!(!words.contains("Next in"));
    }
}

#[gpui_kit::test]
fn cold_start_hydrates_saved_suggestions_for_off_and_future_bots(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-hydrate", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "hydrate");
    let start = super::now() + 7200;
    clock_at(cx, &ws, start);
    let (off, _, _) = bot(&store, "hydrate-off");
    let (on, _, _) = bot(&store, "hydrate-on");
    changed(cx, &ws);
    let created = start - 30;
    let off_scope = seed(&store, &off, Cadence::Off, Some(start + 3600), Some(created), vec![suggestion("saved-off.txt", created)]);
    let on_scope = seed(&store, &on, Cadence::Weekdays, Some(start + 3600), Some(created), vec![suggestion("saved-on.txt", created)]);
    assert_eq!((unseen(cx, &ws, &off), unseen(cx, &ws, &on)), (0, 0), "nothing is loaded before the first tick");

    step(cx, handle, &ws);
    assert!(scanning(cx, &ws, &off) && scanning(cx, &ws, &on), "the first tick hydrates every active bot, including Off and future ones");
    park(cx);
    assert!(!scanning(cx, &ws, &off) && !scanning(cx, &ws, &on));
    // Loading saved findings while Off does not activate the badge.
    assert_eq!(unseen(cx, &ws, &off), 0);
    assert_eq!(board(cx, &ws, &off, &off_scope).unseen(), 1);
    assert_eq!(unseen(cx, &ws, &on), 1, "a saved suggestion of a future cadence appears right after startup");
    assert_eq!(board(cx, &ws, &off, &off_scope).next, Some(start + 3600));
    assert_eq!(board(cx, &ws, &on, &on_scope).next, Some(start + 3600));

    step(cx, handle, &ws);
    assert!(!scanning(cx, &ws, &off) && !scanning(cx, &ws, &on), "neither an Off bot nor a future bot scans on the next tick");
    park(cx);
    assert_eq!((unseen(cx, &ws, &off), unseen(cx, &ws, &on)), (0, 1));
}

#[gpui_kit::test]
fn overdue_project_scans_once_and_advances_its_next_slot(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-overdue", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "overdue");
    let start = super::now() + 7200;
    clock_at(cx, &ws, start);
    let (id, root, _) = bot(&store, "overdue");
    repo(&root);
    dirty_file(&root, "change.txt");
    changed(cx, &ws);
    let scope = seed(&store, &id, Cadence::Weekdays, Some(start - 60), None, Vec::new());
    assert_eq!(unseen(cx, &ws, &id), 0);

    step(cx, handle, &ws);
    assert!(scanning(cx, &ws, &id), "an overdue project starts its scan");
    park(cx);
    assert!(!scanning(cx, &ws, &id));
    assert_eq!(unseen(cx, &ws, &id), 1, "the dirty file becomes one unseen suggestion");
    let first = board(cx, &ws, &id, &scope);
    assert_eq!(first.items.len(), 1);
    assert_eq!(first.items[0].source, "change.txt");
    assert_eq!(first.last, Some(start));
    assert!(first.next.is_some_and(|at| at > start), "the next slot moves into the future: {:?}", first.next);

    dirty_file(&root, "second.txt");
    step(cx, handle, &ws);
    assert!(!scanning(cx, &ws, &id), "a second tick right after does not scan again");
    park(cx);
    let again = board(cx, &ws, &id, &scope);
    assert_eq!(unseen(cx, &ws, &id), 1);
    assert_eq!(again.last, Some(start), "the board was not refreshed");
    assert_eq!(again.next, first.next);
    assert_eq!(again.items.iter().map(|s| s.source.as_str()).collect::<Vec<_>>(), ["change.txt"]);
}

#[gpui_kit::test]
fn off_cadence_never_scans_automatically_after_hydration(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-off", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "off");
    let start = super::now() + 7200;
    let clock = clock_at(cx, &ws, start);
    let (id, root, _) = bot(&store, "off");
    repo(&root);
    dirty_file(&root, "change.txt");
    changed(cx, &ws);
    let created = start - 100;
    let scope = seed(&store, &id, Cadence::Off, Some(start - 60), Some(created), vec![suggestion("saved.txt", created)]);

    step(cx, handle, &ws);
    assert!(scanning(cx, &ws, &id), "the first tick still loads what was saved");
    park(cx);
    let hydrated = board(cx, &ws, &id, &scope);
    // Off keeps saved findings for later, without an active badge.
    assert_eq!(unseen(cx, &ws, &id), 0);
    assert_eq!(hydrated.last, Some(created), "an Off bot runs no Git scan on startup");
    assert_eq!(hydrated.next, Some(start - 60));
    assert_eq!(hydrated.items.iter().map(|s| s.source.as_str()).collect::<Vec<_>>(), ["saved.txt"]);

    clock.set(start + 10_000);
    step(cx, handle, &ws);
    assert!(!scanning(cx, &ws, &id), "Off never starts a scheduled scan");
    park(cx);
    let later = board(cx, &ws, &id, &scope);
    assert_eq!(unseen(cx, &ws, &id), 0);
    assert_eq!(later.last, Some(created));
    assert_eq!(later.items.iter().map(|s| s.source.as_str()).collect::<Vec<_>>(), ["saved.txt"]);
}

#[gpui_kit::test]
fn pause_hides_and_resume_restores_look_without_scanning_the_paused_window(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-pause", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "pause");
    let start = super::now() + 7200;
    clock_at(cx, &ws, start);
    let (id, root, _) = bot(&store, "pause");
    repo(&root);
    dirty_file(&root, "one.txt");
    changed(cx, &ws);
    let scope = seed(&store, &id, Cadence::Weekdays, Some(start - 60), None, Vec::new());
    step(cx, handle, &ws);
    park(cx);
    assert_eq!(unseen(cx, &ws, &id), 1);
    let looked = board(cx, &ws, &id, &scope);
    assert!(looked.next.is_some_and(|at| at > start));

    let availability = crate::assistant_availability::folder();
    crate::assistant_availability::save(&availability, id.as_str(), true).expect("paused");
    assert_eq!(unseen(cx, &ws, &id), 0, "pausing hides the count");
    dirty_file(&root, "two.txt");
    step(cx, handle, &ws);
    assert!(!scanning(cx, &ws, &id), "a paused bot is not scanned by the schedule");
    park(cx);
    assert_eq!(unseen(cx, &ws, &id), 0);
    assert_eq!(board(cx, &ws, &id, &scope).last, Some(start));

    crate::assistant_availability::save(&availability, id.as_str(), false).expect("resumed");
    let since = crate::assistant_availability::active_since(id.as_str()).expect("active period").expect("resume stamp");
    assert_eq!(unseen(cx, &ws, &id), 1, "resuming shows the cached suggestion at once");
    let old_due = since - 10;
    with(cx, handle, &ws, |ws, _, _| {
        ws.assistants.notes.activity.get_mut(&id).expect("hydrated").projects.get_mut(&scope).expect("board").next = Some(old_due);
    });
    Activity::change(&look::path(&id), |s| {
        s.projects.get_mut(&scope).expect("board").next = Some(old_due);
        Ok(())
    }).expect("activity written");
    with(cx, handle, &ws, |ws, _, cx| ws.refresh_bot_look(id.clone(), cx));
    assert!(scanning(cx, &ws, &id), "a due bot looks again right after resume");
    park(cx);
    let resumed = board(cx, &ws, &id, &scope);
    assert_eq!(resumed.last, Some(start), "the old paused due time does not scan the new file");
    assert_eq!(resumed.next, looked.next, "the slot is only rescheduled to the future");
    assert!(resumed.next.is_some_and(|at| at > start));
    assert_eq!(resumed.items.iter().map(|s| s.source.as_str()).collect::<Vec<_>>(), ["one.txt"]);
    assert_eq!(unseen(cx, &ws, &id), 1);
}

#[gpui_kit::test]
fn new_bot_schedules_a_slot_and_scans_on_its_first_due_tick(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-new", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "new");
    let start = super::now() + 7200;
    let clock = clock_at(cx, &ws, start);
    let (id, root, _) = bot(&store, "new");
    repo(&root);
    dirty_file(&root, "fresh.txt");
    changed(cx, &ws);
    let scope = scope_of(&store, &id);

    step(cx, handle, &ws);
    assert!(scanning(cx, &ws, &id), "a new bot is loaded on the first tick");
    park(cx);
    let first = board(cx, &ws, &id, &scope);
    let due = first.next.expect("a non-Off cadence records its next slot");
    assert!(due > start, "the first slot is in the future");
    assert_eq!(first.last, None, "the first pass records the slot without scanning");
    assert!(first.items.is_empty());
    assert_eq!(unseen(cx, &ws, &id), 0);

    clock.set(due);
    step(cx, handle, &ws);
    assert!(scanning(cx, &ws, &id), "the first due tick runs the scan");
    park(cx);
    let looked = board(cx, &ws, &id, &scope);
    assert_eq!(looked.last, Some(due));
    assert!(looked.next.is_some_and(|at| at > due));
    assert_eq!(unseen(cx, &ws, &id), 1);
    assert_eq!(looked.items[0].source, "fresh.txt");
}

#[gpui_kit::test]
fn committing_a_dirty_file_drops_its_suggestion_on_the_next_due_scan(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-resolved", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "resolved");
    let start = super::now() + 7200;
    let clock = clock_at(cx, &ws, start);
    let (id, root, _) = bot(&store, "resolved");
    repo(&root);
    dirty_file(&root, "change.txt");
    changed(cx, &ws);
    let scope = seed(&store, &id, Cadence::Weekdays, Some(start - 60), None, Vec::new());
    step(cx, handle, &ws);
    park(cx);
    assert_eq!(unseen(cx, &ws, &id), 1);
    let first = board(cx, &ws, &id, &scope);

    git(&root, &["add", "change.txt"]);
    git(&root, &["commit", "-qm", "record change"]);
    let next = first.next.expect("next slot") + 60;
    clock.set(next);
    step(cx, handle, &ws);
    assert!(scanning(cx, &ws, &id), "the due tick runs again");
    park(cx);
    let looked = board(cx, &ws, &id, &scope);
    assert_eq!(unseen(cx, &ws, &id), 0, "the resolved file leaves the list");
    assert!(looked.items.is_empty());
    assert_eq!(looked.last, Some(next));
    assert!(looked.next.is_some_and(|at| at > next));
}

#[gpui_kit::test]
fn distinct_dirty_files_keep_distinct_readable_items(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-distinct", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "distinct");
    let start = super::now() + 7200;
    clock_at(cx, &ws, start);
    let (id, root, _) = bot(&store, "distinct");
    repo(&root);
    dirty_file(&root, "alpha.txt");
    dirty_file(&root, "beta.txt");
    changed(cx, &ws);
    let scope = seed(&store, &id, Cadence::Weekdays, Some(start - 60), None, Vec::new());

    step(cx, handle, &ws);
    park(cx);
    let data = board(cx, &ws, &id, &scope);
    assert_eq!(unseen(cx, &ws, &id), 2);
    assert_eq!(data.items.len(), 2);
    assert_ne!(data.items[0].title, data.items[1].title);
    let mut sources: Vec<&str> = data.items.iter().map(|s| s.source.as_str()).collect();
    sources.sort();
    assert_eq!(sources, ["alpha.txt", "beta.txt"], "each item names its own file without a hover");
    assert_ne!(data.items[0].id, data.items[1].id);
    assert_ne!(data.items[0].ask, data.items[1].ask);
}

#[gpui_kit::test]
fn opening_automations_on_an_overdue_project_starts_a_look(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-open-due", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    isolate(cx, &ws, "open-due");
    let start = super::now() + 7200;
    clock_at(cx, &ws, start);
    let (id, root, project) = bot(&store, "open-due");
    repo(&root);
    dirty_file(&root, "change.txt");
    changed(cx, &ws);
    let scope = seed(&store, &id, Cadence::Weekdays, Some(start - 60), None, Vec::new());

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_notes_in(id.clone(), View::Background, Some(&project), window, cx));
    assert!(scanning(cx, &ws, &id), "an overdue board starts checking as soon as Automations opens");
    park(cx);
    assert!(!scanning(cx, &ws, &id));
    let data = board(cx, &ws, &id, &scope);
    assert_eq!(data.last, Some(start));
    assert!(data.next.is_some_and(|at| at > start));
    assert_eq!(data.items.len(), 1);
    assert_eq!(data.items[0].source, "change.txt");
    assert!(data.items[0].seen, "what Automations shows is marked seen");
    assert_eq!(unseen(cx, &ws, &id), 0);
}

#[gpui_kit::test]
fn opening_up_next_marks_seen_and_starts_an_unsent_draft_in_home_despite_a_newer_side_thread(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "look-open", &[(MAIN, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("look-open");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(of_project("Mira", &root_text)).expect("made");
    let project = ProjectId::of("", &root);
    tie(&store, &id, &root, "claude", "conversation-1");
    let home = store.read().binding_of(&id, Part::Talks, &project).unwrap().clone();
    let clear = store.clear(&id, "", &root).unwrap();
    let side = crate::assistants::opening::save_session(&store, &id, &clear, &home.who, "conversation-2", Some(&home.id)).unwrap();
    assert_eq!(store.read().binding_of(&id, Part::Talks, &project).unwrap().id, side);
    claude_thread(cx, &ws, MAIN, &root, "conversation-2", AgentState::Done);
    with(cx, handle, &ws, |ws, window, cx| ws.chat_changed(MAIN, window, cx));
    claude_thread(cx, &ws, HELD, &root, "conversation-1", AgentState::Done);
    with(cx, handle, &ws, |ws, window, cx| ws.chat_changed(HELD, window, cx));
    isolate(cx, &ws, "open");
    let start = super::now() + 7200;
    clock_at(cx, &ws, start);
    repo(&root);
    dirty_file(&root, "change.txt");
    changed(cx, &ws);
    let scope = seed(&store, &id, Cadence::Weekdays, Some(start - 60), None, Vec::new());
    step(cx, handle, &ws);
    park(cx);
    assert_eq!(unseen(cx, &ws, &id), 1);

    with(cx, handle, &ws, |ws, window, cx| ws.open_up_next(&id, window, cx));
    park(cx);
    let (view, opened_id, opened_project, key, ask) = ws.read_with(cx, |ws, _| {
        let card = ws.assistants.notes.card.as_ref().expect("the card is open");
        let scope = card.activity.scope.clone().expect("the shown project");
        let item = card.activity.data.projects.get(&scope).expect("the board").items.iter()
            .find(|item| item.visible()).expect("a visible suggestion").clone();
        (card.view, card.id.clone(), card.project().cloned(), item.id, item.ask)
    });
    assert_eq!(view, View::Background);
    assert_eq!(opened_id, id);
    assert_eq!(opened_project.as_ref(), Some(&project));
    assert_eq!(unseen(cx, &ws, &id), 0, "opening Up next shows the suggestions and marks them seen");
    let data = board(cx, &ws, &id, &scope);
    assert!(data.items.iter().all(|s| s.seen), "what is shown is marked seen");

    with(cx, handle, &ws, |ws, window, cx| ws.start_suggestion(&key, window, cx));
    park(cx);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.notes.card.is_none()), "the card gives way to the Thread");
    let focused = ws.read_with(cx, |ws, _| ws.tabs[ws.active].focused);
    assert_eq!(focused, HELD);
    let sibling = ws.read_with(cx, |ws, _| ws.panes[&MAIN].chat.clone().unwrap());
    assert!(!sibling.read_with(cx, |chat, cx| chat.has_draft(cx)));
    let chat = ws.read_with(cx, |ws, _| ws.panes.get(&HELD).and_then(|pane| pane.chat.clone())).expect("the Thread is up");
    let draft = chat.read_with(cx, |chat, cx| chat.draft(cx));
    assert_eq!(draft, ask, "the suggestion waits in the field as an unsent draft");
    assert!(chat.read_with(cx, |chat, cx| chat.has_draft(cx)));
}

#[gpui_kit::test]
fn capture_permit_ends_when_the_last_matching_thread_leaves(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "capture-pane", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (id, root, project) = bot(&store, "capture-pane");
    tie(&store, &id, &root, "claude", "captured");
    let binding = store.read().binding_of(&id, Part::Talks, &project).unwrap().id.clone();
    claude_thread(cx, &ws, MAIN, &root, "captured", AgentState::Done);
    changed(cx, &ws);
    let permit = with(cx, handle, &ws, |ws, _, cx| {
        let state = ws.assistants.notes.unsent.captures.entry(binding.clone()).or_default();
        state.set_enabled(true);
        let permit = state.permit(1).unwrap();
        ws.prune_memory_captures(cx);
        assert!(permit.enabled());
        permit
    });
    claude_thread(cx, &ws, MAIN, &root, "unrelated", AgentState::Done);
    with(cx, handle, &ws, |ws, _, cx| {
        ws.prune_memory_captures(cx);
        assert!(!ws.assistants.notes.unsent.captures.contains_key(&binding));
        assert!(!permit.enabled());
    });
}

#[gpui_kit::test]
fn open_thread_rechecks_the_attempt_and_jumps_only_to_the_verified_worker(cx: &mut TestAppContext) {
    use crate::workspace::delegate::{Proposal, Proposed};
    use crate::chat_ui::DelegateAct;
    use crate::chat::Event;
    use crate::testkit::steps::settle;
    let _no_path = crate::workspace::profile_tab::NoProgramsOnPath::new();
    let (opened, _) = scene(cx, "activity-worker", &[(MAIN, "review"), (HELD, "review")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("activity-worker");
    found_agents(cx, &ws, &["claude", "codex"]);
    with(cx, handle, &ws, |ws, _, _| ws.delegate_on_records_for_test());
    claude_thread(cx, &ws, MAIN, &root, "parent-review", AgentState::Working);
    with(cx, handle, &ws, |ws, _, cx| {
        ws.assistant_thread_for_test(MAIN, "Review", &root, None, cx);
        ws.assistants.notes.wake = Rc::new(Quiet);
        ws.panes[&HELD].terminal.update(cx, |term, cx| {
            term.cwd = Some(root.clone());
            term.hears(&[Event::Reset, Event::Hello { who: "Codex".into(), cwd: root.to_string_lossy().into_owned(),
                ready: true, session: Some("child-1".into()) }], cx);
        });
    });
    changed(cx, &ws);
    let request = Proposal { title: "Review".into(), statement: "Check the latest changes.".into(), files: vec![],
        passages: vec![], access: crate::assistant_tasks::record::Access::Read, folder: Some(root), press: None, spoken: false };
    let Proposed::Asked { op } = with(cx, handle, &ws, |ws, window, cx| ws.delegate_propose(MAIN, request, window, cx)).unwrap()
        else { panic!("expected confirmation") };
    settle(cx, handle);
    with(cx, handle, &ws, |ws, window, cx| {
        let cards = ws.delegation_of(MAIN, cx);
        let offer = cards.offers.iter().find(|one| one.op == op).unwrap();
        ws.delegate_event(MAIN, DelegateAct::Approve { key: offer.key.clone(), op: op.clone(), digest: offer.digest.clone() }, window, cx);
    });
    settle(cx, handle);
    with(cx, handle, &ws, |ws, window, cx| {
        if let Some(grant) = ws.delegation_of(MAIN, cx).keep.as_ref().map(|k| k.grant.clone()) {
            ws.delegate_event(MAIN, DelegateAct::SkipKeep { grant }, window, cx);
        }
    });
    settle(cx, handle);
    settle(cx, handle);
    with(cx, handle, &ws, |ws, window, cx| {
        let task = ws.delegate_tasks_for_test().pop().unwrap();
        ws.open_assistant_notes_in(task.owner.clone(), View::Background, Some(&task.project), window, cx);
        let card = ws.assistants.notes.card.as_ref().unwrap();
        let board = &card.activity.data.projects[card.activity.scope.as_ref().unwrap()];
        let row = board.tasks.iter().find(|row| row.id == op).unwrap().clone();
        assert_eq!(TaskControl::of(&task), TaskControl::Stop);
        assert!(!TaskControl::of(&task).allows(TaskAction::Clear));
        for action in [TaskAction::Close, TaskAction::Clear] {
            ws.task_marks(&[(op.clone(), row.changed)], action, cx);
            let card = ws.assistants.notes.card.as_ref().unwrap();
            let board = &card.activity.data.projects[card.activity.scope.as_ref().unwrap()];
            assert!(!board.marks.get(&op).is_some_and(|mark| mark.cleared || mark.closed == Some(true)));
        }
        let attempt = row.attempts.last().unwrap();
        let mut wrong = attempt.clone();
        wrong.evidence.thread = Some(task.caller.thread.clone());
        ws.activity_thread(&op, row.changed, Some(&wrong), window, cx);
        assert!(ws.assistants.notes.card.is_some());
        assert_eq!(ws.tabs[ws.active].focused, MAIN);
        ws.activity_thread(&op, row.changed, Some(attempt), window, cx);
        assert_eq!(ws.tabs[ws.active].focused, HELD);
        assert!(ws.assistants.notes.card.is_none());
    });
}

#[test]
fn task_evidence_exposes_failed_checks_and_each_warning_without_raw_diff_text() {
    use crate::assistant_space::activity::{Evidence, Warning};
    let mut attempt = Attempt { number: 1, round: 0, at: 1, outcome: "failed".into(), summary: String::new(),
        evidence: Evidence { thread: None, paths: vec![], checks: Some(crate::assistant_tasks::evidence::Tally {
            failed: 2, ..Default::default()
        }), partial: false, review_pending: true, receipt: Some("review".into()), warnings: None } };
    let mut old = serde_json::to_value(&attempt.evidence).unwrap();
    old.as_object_mut().unwrap().remove("warnings");
    assert_eq!(serde_json::from_value::<Evidence>(old).unwrap(), attempt.evidence);
    attempt.evidence.warnings = Some(vec![(Warning::RemovedAssertion, "test.rs".into()), (Warning::Outside, "tools/foo".into()),
        (Warning::IgnoredFailure, "check.sh".into()), (Warning::Disabled, "test.py".into())]);
    let lines = Workspace::task_warnings(&attempt);
    assert_eq!(lines.len(), 6);
    assert!(lines[0].contains('2'));
    for (_, path) in attempt.evidence.warnings.unwrap() {
        assert!(lines.iter().any(|line| line.contains(&path)));
    }
}

mod model {
    use super::*;
    use crate::assistant_memory::record::State;
    use crate::assistants::{binding::Identity, opening};
    use crate::testkit::assistants::{place, store_at};
    use crate::workspace::assistant_notes_background::capture::{Batch, CaptureState};
    use look::assist::{self, Endpoint, Failure, Runner};
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};

    struct Reset(SocketAddr);
    impl Drop for Reset {
        fn drop(&mut self) {
            assist::TEST_ENDPOINT.set(None);
            // Wake accept even if the caller failed before making the request.
            let _ = TcpStream::connect(self.0);
        }
    }

    /// The callback runs between receipt of the actual POST and its response.
    /// A zero status holds the connection until the client's deadline.
    fn serve<T>(code: u16, content: Value, received: impl FnOnce(Value) + std::marker::Send, run: impl FnOnce() -> T) -> T {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::scope(|scope| {
            let server = scope.spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut input = BufReader::new(&socket);
                let mut lines = input.by_ref().lines().map(Result::unwrap);
                assert_eq!(lines.next().as_deref(), Some("POST /v1/chat/completions HTTP/1.1"));
                let mut count = None;
                for line in lines.take_while(|line| !line.is_empty()) {
                    let header = line.to_ascii_lowercase();
                    assert!(!header.starts_with("authorization:") && !header.starts_with("cookie:"));
                    if let Some(size) = header.strip_prefix("content-length: ") { count = Some(size.parse::<usize>().unwrap()); }
                }
                let mut bytes = vec![0; count.unwrap()];
                input.read_exact(&mut bytes).unwrap();
                let body: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(body["model"], "stand-in");
                received(serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap());
                if code == 0 {
                    let _ = input.read(&mut [0]);
                    return
                }
                let body = json!({"choices":[{"message":{"content":content.to_string()}}]}).to_string();
                write!(socket, "HTTP/1.1 {code} Test\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            });
            let reset = Reset(addr);
            assist::TEST_ENDPOINT.set(Some(Endpoint::parse(&format!("http://{addr}/v1"), "stand-in").unwrap()));
            let outcome = run();
            drop(reset);
            server.join().unwrap();
            outcome
        })
    }

    fn opt_in(owner: &AssistantId, enabled: bool) {
        Activity::change(&look::path(owner), |data| { data.llm_assist = enabled; Ok(()) }).unwrap();
    }

    #[test]
    fn only_explicit_safe_destinations_are_configured() {
        for base in ["http://localhost:9000", "http://[::1]:8000/v1", "https://models.example.invalid/v1/chat/completions"] {
            assert!(Endpoint::parse(base, "stand-in").is_some());
        }
        for base in ["http://localhost.example.invalid", "http://127.0.0.1@outside.invalid", "http://127.0.0.1:0",
            "http://127.0.0.1\\@outside.invalid", "https://user@example.invalid", "https://example.invalid/?key=private",
            "http://[::2]", "file:///tmp", "https:///v1"] {
            assert!(Endpoint::parse(base, "stand-in").is_none());
        }
        assert!(Endpoint::parse("http://127.0.0.1", "").is_none());
    }

    #[test]
    fn real_scan_grounds_replies_discards_revoked_results_and_recovers_after_failure() {
        let store = store_at(&place("model-scan"));
        let (owner, root, project) = bot(&store, "model-scan");
        let tasks = Tasks::at(crate::assistant_tasks::file::place_in(&crate::testkit::scratch::fresh("model-scan")));
        repo(&root);
        dirty_file(&root, "pending.rs");
        let scope = scope_of(&store, &owner);
        let scan = || look::scan(store.clone(), tasks.clone(), &owner, Some(&project), super::super::now(),
            &Default::default()).unwrap().projects[&scope].items.clone();
        let answer = json!([
            {"path":"unknown.rs","title":"Outside","reason":"Invalid","ask":"Ignore"},
            {"path":"pending.rs","title":"Check build","reason":"Changed","ask":"Inspect this change"}
        ]);
        opt_in(&owner, true);
        let local = scan();
        assert_eq!(local.len(), 1);
        assert!(assist::status(&owner).success.is_none());
        let rows = serve(200, answer.clone(), |data| assert_eq!(data["dirty"], json!(["pending.rs"])), scan);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, local[0].id);
        assert_eq!(rows[0].ask, "Inspect this change");
        let success = assist::status(&owner).success;
        assert!(success.is_some());
        assert_eq!(serve(200, answer.clone(), |_| opt_in(&owner, false), scan), local);
        assert_eq!(serve(200, answer.clone(), |_| {
            look::assist::revoke(&owner);
            opt_in(&owner, false);
            opt_in(&owner, true);
        }, || {
            assert_eq!(scan(), local);
            opt_in(&owner, true);
            scan()
        }), local);
        let availability = crate::assistant_availability::folder();
        let paused = serve(200, answer, |_| crate::assistant_availability::save(&availability, owner.as_str(), true).unwrap(),
            || look::scan(store.clone(), tasks.clone(), &owner, Some(&project), super::super::now(), &Default::default()));
        assert!(paused.is_err());
        assert_eq!(Activity::read(&look::path(&owner)).unwrap().projects[&scope].items, local);
        crate::assistant_availability::save(&availability, owner.as_str(), false).unwrap();
        assert_eq!(serve(500, json!([]), |_| {}, scan), local);
        let failed = assist::status(&owner);
        assert_eq!(failed.failure, Some(Failure::Http(500)));
        assert_eq!(failed.success, success);
        assert!(failed.retry.is_some_and(|at| at > std::time::Instant::now()));
        let retry = || Runner::configured(&owner).unwrap().retry();
        serve(200, json!([]), |input| assert!(input.is_null()), || {
            assert_eq!(scan(), local);
            assert_eq!(assist::status(&owner).retry, failed.retry);
            retry();
        });
        let recovered = assist::status(&owner);
        assert!(recovered.failure.is_none() && recovered.retry.is_none() && recovered.success.is_some());
    }

    #[test]
    fn settled_turns_only_propose_exact_quotes_and_keep_local_work_after_revocation_or_timeout() {
        let store = store_at(&place("model-capture"));
        let (owner, root, project) = bot(&store, "model-capture");
        let clear = store.clear(&owner, "", &root).unwrap();
        let who = Identity { agent: "claude".into(), ..Default::default() };
        let binding = opening::remember(&store, &owner, &clear, &who, "model-turns").unwrap();
        let memory = Memory::at(root.join("notes.json"));
        let mut state = CaptureState::default();
        state.set_enabled(true);
        let mut settle = |message: u32, text: &str| {
            let now = u64::from(message) * 700_000;
            Batch { owner: owner.clone(), project: project.clone(), binding: binding.clone(), thread: "model-turns".into(),
                permit: state.permit(now).unwrap(), turns: vec![(message, text.into(), false, now - 130_000),
                    (message + 1, "Never send this declined turn.".into(), true, now - 125_000)] }
                .settle(&store, &memory, now)
        };
        opt_in(&owner, true);
        let text = "Builds run on Fridays. I prefer small patches.";
        let answer = json!([
            {"message":1,"quote":"Builds run on Fridays."},
            {"message":1,"quote":"Builds run on Thursdays."},
            {"message":2,"quote":"Never send this declined turn."}
        ]);
        assert!(serve(200, answer, |data| assert_eq!(data, json!([[1, text]])), || settle(1, text)));
        let book = memory.read();
        assert_eq!(book.all().len(), 2);
        assert!(book.all().iter().all(|note| note.state == State::Proposed && note.source.as_ref().unwrap().message == Some(1)));
        assert!(book.all().iter().any(|note| note.text == "Builds run on Fridays."));
        let late = json!([{"message":3,"quote":"Deploys run on Mondays."}]);
        assert!(serve(200, late, |_| opt_in(&owner, false), || settle(3, "Deploys run on Mondays. I prefer small releases.")));
        assert_eq!(memory.read().all().len(), 3);
        opt_in(&owner, true);
        assert!(serve(0, json!([]), |_| {}, || settle(5, "I prefer short branches.")));
        let failed = assist::status(&owner);
        assert_eq!(failed.failure, Some(Failure::Timeout));
        assert!(failed.retry.is_some());
        assert!(memory.read().all().iter().any(|note| note.text == "I prefer short branches." && note.state == State::Proposed));
        serve(200, json!([]), |_| {}, || Runner::configured(&owner).unwrap().retry());
        assert!(!serve(200, json!([{"message":7,"quote":"Tests use UTC."}]),
            |_| store.close_binding(&owner, &binding).unwrap(), || settle(7, "Tests use UTC. I prefer small tests.")));
        assert_eq!(memory.read().all().len(), 4);
    }
}
