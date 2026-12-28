//! The card of what an assistant keeps in mind and what it did (`assistant_notes.rs`, `assistant_notes_background.rs`): what a window shows and decides when it is opened, and that looking at it
//! changes, asks and starts nothing. A real window of GPUI's test platform with stand-in panes; the decisions are kept in a file of the test's own, the assistants in another, and what wakes an
//! assistant is a stand-in that says what a state offers (`Fake`). No agent is started: where a press would go to a Thread, the Thread is a stand-in pane that holds the conversation.
//!
//! What is pinned is what happens and what is told: which decision is kept, for whom and for which Project, what a press changes and what it leaves alone, which buttons a state offers, and
//! that a run that was left, a limit and a cost nobody reported are not worded as one thing. The wording itself is not pinned.

use super::assistant_notes::{View, dollars, outcome_words, spend_words};
use super::assistant_notes_background::{Do, Say, Wake, Wakes, acts_of, lines_of, said_words};
use super::assistants_tests::{boxes, changed, counts, found_agents, pane_says, project_folder, scene, tie, with};
use super::glass_edges_window_tests::resize;
use super::popover_kit::click;
use super::profile_tab::NoProgramsOnPath;
use super::sidebar_hide_tests::settle;
use super::*;
use crate::assistant_memory::context::Use;
use crate::assistant_memory::history::{Outcome, Row, Spend, Why};
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::record::{Decision, Reach, Source, State};
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::assistant_tasks::record::{Access, Caller};
use crate::assistant_triggers::Fault as WakeFault;
use crate::assistant_triggers::door::Barred;
use crate::assistant_triggers::limits::{Held, Usage, Used};
use crate::assistant_triggers::preview::{ByItself, Charge, Check, First, Preview, Stop, Waits, Who};
use crate::assistant_triggers::record::{Missed, Pause, Quota, Skip, Stand, TriggerId};
use crate::assistant_triggers::status::{Cost, Counts, Looked, Next, Said, Status};
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::handoff::recall::{Ask, Kind as Told};
use crate::testkit::assistants::{of_project, personal, seat};
use crate::theme::{Appearance, Theme};
use crate::wire::AgentState;
use crate::zone::Zone;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::{Cell, RefCell};

mod drafts;
mod personal_words;
mod unsent;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const MAIN: PaneId = 9781;
const HELD: PaneId = 9782;

/// An assistant of one Project, and the file that its decisions are kept in.
struct Made {
    id: AssistantId,
    memory: Memory,
    root: std::path::PathBuf,
    project: ProjectId,
    file: std::path::PathBuf,
}

/// The assistant `Mira` of a Project of this test's own (`works` is the second agent that it works with, where it has one), and a file for its decisions that the window is told to use.
fn made(cx: &mut TestAppContext, ws: &Entity<Workspace>, store: &Store, tag: &str, works: Option<&str>) -> Made {
    let root = project_folder(&format!("notes-{tag}"));
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(Draft { works: works.map(seat), ..of_project("Mira", &root_text) }).expect("made");
    kept_in(cx, ws, tag, id, root)
}

/// The personal assistant `Mira`, who may be allowed in several Projects (a Project's own assistant is allowed in its one alone), allowed in the Project of this test's own folder to begin with.
fn made_personal(cx: &mut TestAppContext, ws: &Entity<Workspace>, store: &Store, tag: &str) -> Made {
    let root = project_folder(&format!("notes-{tag}"));
    let id = store.create(personal("Mira")).expect("made");
    let revision = store.read().get(&id).map(|one| one.revision).expect("kept");
    store.allow_folder(&id, revision, &root).expect("allowed in its first Project");
    kept_in(cx, ws, tag, id, root)
}

/// The file that the decisions of the assistant `id` are kept in, this test's own; the window is told to use it.
fn kept_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, tag: &str, id: AssistantId, root: std::path::PathBuf) -> Made {
    let dir = crate::testkit::scratch::fresh(&format!("notes-memory-{tag}"));
    let file = crate::assistant_memory::file::place_in(&dir);
    // Proposal expiry on the card uses wall time. A new proposal must have the same clock.
    let memory = Memory::at(file.clone());
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = memory.clone()));
    Made { project: ProjectId::of("", &root), id, memory, root, file }
}

/// The window is made tall enough that no list of the card has to be scrolled to reach what a test presses: what a hand does with a wheel is not what these tests are about, and a click is
/// made where the control is drawn, which is not where a hand could reach it while it is under the edge of the list.
fn tall(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    resize(cx, handle, (1000.0, 1700.0));
}

fn anchor(store: &Store, who: &Made) -> Anchor {
    Anchor::check(&store.read(), &who.id, &who.project).expect("the assistant is allowed in its Project")
}

/// A decision that the person said yes to, as another window or an earlier run of the card kept it.
fn keep(store: &Store, who: &Made, words: &str, from: Option<Source>) -> DecisionId {
    let at = anchor(store, who);
    who.memory.change(|book, moment| book.save(&at, words, from, moment)).expect("kept")
}

/// A decision that was put forward and not said yes to.
fn propose(store: &Store, who: &Made, words: &str) -> DecisionId {
    let at = anchor(store, who);
    who.memory.change(|book, moment| book.put_forward(&at, words, None, moment)).expect("put forward")
}

/// How many decisions would be told to new work of this assistant, as `agent`, in this Project: what a conversation that begins now is given.
fn told(store: &Store, who: &Made, agent: &str, key: &str) -> usize {
    let using = Use { assistant: &who.id, project: &who.project, host: "", agent, account: "", key, binding: None };
    who.memory.read().context(&store.read(), &using).items.len()
}

fn open_card(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: &AssistantId, view: View) {
    let id = id.clone();
    with(cx, handle, ws, move |ws, window, cx| ws.open_assistant_notes(id, view, window, cx));
    cx.run_until_parked();
}

fn card_is_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.notes.card.is_some())
}

/// The decisions that the card shows, in the order it shows them.
fn shown(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Decision> {
    ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().expect("the card is open").shown().into_iter().cloned().collect())
}

fn draft_text(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    ws.read_with(cx, |ws, cx| ws.assistants.notes.card.as_ref().expect("the card is open").draft.read(cx).text().to_string())
}

fn fault_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().and_then(|card| card.fault.clone()))
}

/// What the pane in front says in its corner.
fn corner(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, _| ws.panes.get(&MAIN).and_then(|pane| pane.note.as_ref()).map(|note| note.text.to_string()))
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, words: &str) {
    with(cx, handle, ws, |ws, window, cx| {
        let draft = ws.assistants.notes.card.as_ref().expect("the card is open").draft.clone();
        draft.update(cx, |field, cx| field.type_text(words, window, cx));
    });
    cx.run_until_parked();
}

/// The words of the line that corrects a decision are replaced.
fn retype(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, words: &str) {
    with(cx, handle, ws, |ws, window, cx| {
        let field = ws.assistants.notes.card.as_ref().and_then(|card| card.edit.as_ref()).expect("a correction is open").field.clone();
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(words, window, cx);
        });
    });
    cx.run_until_parked();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    click(cx, handle, "assistant-notes", name);
    cx.run_until_parked();
}

/// The names of the controls of the card that begin with `prefix`, as the last frame drew them.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, prefix: &str) -> Vec<String> {
    boxes(cx, handle, ws).keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// Where the card, its list and one control stand, for the words of a failure that says why a press did not do what it should: a control that stands under the edge of the list is not where a
/// hand could press it.
fn where_is(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) -> String {
    let seen = boxes(cx, handle, ws);
    format!("card {:?}, list {:?}, {name} {:?}", seen.get("assistant-notes"), seen.get("assistant-notes-body"), seen.get(name))
}

/// The keyboard is put on the stop of the Tab key that is drawn under `name`, and the frame is drawn, as a press of Tab leaves it.
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) {
    with(cx, handle, ws, |ws, window, cx| {
        let stop = ws.assistants.stop_of(name, cx);
        window.focus(&stop, cx);
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Whether the keyboard is on the stop of the Tab key that is drawn under `name`.
fn keyboard_on(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) -> bool {
    with(cx, handle, ws, |ws, window, cx| ws.assistants.stop_of(name, cx).is_focused(window))
}

/// A key that goes down and comes up, as a hand makes it: what has the keyboard and is pressed by a key is pressed as the key comes up.
fn keystroke(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| window.press(name, cx)).expect("the window is open");
    cx.run_until_parked();
}

fn view_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> View {
    ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().expect("the card is open").view)
}

// ---- the decisions ----------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn looking_at_the_card_writes_nothing_starts_nothing_and_closing_it_gives_the_window_back(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-look", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "look", None);
    let before = counts(cx, &ws);

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    let seen = boxes(cx, handle, &ws);
    for name in [
        "assistant-notes",
        "assistant-notes-decisions",
        "assistant-notes-background",
        "assistant-notes-history-view",
        "assistant-notes-draft",
        "assistant-notes-save",
        "assistant-notes-close",
    ] {
        assert!(seen.contains_key(name), "{name} is drawn; what is: {:?}", seen.keys().filter(|key| key.starts_with("assistant-notes")).collect::<Vec<_>>());
    }
    assert!(!seen.contains_key("assistant-notes-row-0") && !seen.contains_key("assistant-notes-clear"), "nothing is kept: no row, and nothing to clear");
    assert!(shown(cx, &ws).is_empty());
    assert!(!who.file.exists(), "looking wrote no file");
    assert_eq!(counts(cx, &ws), before, "and opened no Thread and started no agent");

    // The other two views read what the window gives them, and with nothing that wakes an assistant they are empty, not broken.
    press(cx, handle, "assistant-notes-background");
    // MENDED TO THE NEW FACT: nothing at all was drawn under `assistant-notes-wake-`. The view now also says why nothing can be added before the assistant has had its own Thread in the Project
    // (`assistant-notes-wake-first`); there is still no rule, and no line or `Add` to make one from.
    assert_eq!(drawn(cx, handle, &ws, "assistant-notes-wake-"), ["assistant-notes-wake-first"], "nothing wakes it yet, and there is no way to add before its first Thread");
    press(cx, handle, "assistant-notes-history-view");
    assert!(!boxes(cx, handle, &ws).contains_key("assistant-notes-history-0"), "and it did nothing");

    press(cx, handle, "assistant-notes-close");
    assert!(!card_is_open(cx, &ws), "closed");
    assert!(boxes(cx, handle, &ws).keys().all(|name| !name.starts_with("assistant-notes")), "and nothing of it is drawn");
}

#[gpui_kit::test]
fn typing_keeps_nothing_and_a_press_on_save_keeps_one_decision_for_this_assistant_in_this_project(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-save", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "save", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);

    type_in(cx, handle, &ws, "Keep the ZIP");
    assert!(who.memory.read().all().is_empty(), "words that are typed are not yet a decision");
    press(cx, handle, "assistant-notes-save");

    let book = who.memory.read();
    assert_eq!(book.all().len(), 1, "one decision is kept");
    let one = &book.all()[0];
    assert_eq!(one.text, "Keep the ZIP");
    assert_eq!((one.state, &one.owner, &one.project, &one.reach), (State::Accepted, &who.id, &who.project, &Reach::Project), "said yes to, for this assistant, in this Project, for all its new work");
    assert!(one.source.is_none(), "typed here: it came from no Thread");
    assert_eq!(draft_text(cx, &ws), "", "the line is empty for the next one");
    let seen = boxes(cx, handle, &ws);
    assert!(seen.contains_key("assistant-notes-row-0") && seen.contains_key("assistant-notes-clear"), "the decision is a row and can be cleared");
    assert!(seen.keys().all(|name| !name.starts_with("assistant-notes-narrow")), "an assistant that works with one agent has nothing to narrow a decision to");
    assert_eq!(told(&store, &who, "claude", "conversation-1"), 1, "and a conversation that begins now is told it");
}

#[gpui_kit::test]
fn a_decision_can_be_required_and_released_without_accepting_a_proposal(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-require", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let who = made(cx, &ws, &store, "require", None);
    let id = propose(&store, &who, "Keep private files local");
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    assert!(drawn(cx, handle, &ws, "assistant-notes-require-").is_empty());
    press(cx, handle, "assistant-notes-keep-0");
    with(cx, handle, &ws, |ws, _, _| ws.keep_decisions_for_hand_offs());
    let ask = Ask { project: Some(who.project.clone()), ..Ask::default() };
    let kind = |cx: &mut TestAppContext| {
        let rows = ws.read_with(cx, |ws, _| ws.assistants.keeper.read_of(&who.id, &ask)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id.as_str());
        rows[0].kind
    };
    assert_eq!(kind(cx), Told::Memory);
    press(cx, handle, "assistant-notes-require-0");
    assert_eq!(kind(cx), Told::Constraint);
    press(cx, handle, "assistant-notes-close");
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    assert!(shown(cx, &ws)[0].required);
    press(cx, handle, "assistant-notes-require-0");
    assert_eq!(kind(cx), Told::Memory);
}

#[gpui_kit::test]
fn returning_from_personality_keeps_each_projects_draft_until_its_own_save(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-profile-switch", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made_personal(cx, &ws, &store, "profile-switch");
    let second = project_folder("notes-profile-switch-second");
    let revision = store.read().get(&who.id).unwrap().revision;
    let other = store.allow_folder(&who.id, revision, &second).unwrap();
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    type_in(cx, handle, &ws, "FirstDraft");
    press(cx, handle, "assistant-notes-place-1");
    assert!(draft_text(cx, &ws).is_empty());
    type_in(cx, handle, &ws, "SecondDraft");
    for finish in ["persona-cancel", "persona-save"] {
        press(cx, handle, "assistant-notes-personality");
        click(cx, handle, "persona-", "persona-rules");
        with(cx, handle, &ws, |ws, window, cx| ws.persona_type("ProfileOnly", window, cx));
        cx.run_until_parked();
        click(cx, handle, "persona-", "persona-review");
        cx.run_until_parked();
        click(cx, handle, "persona-", finish);
        cx.run_until_parked();
        assert_eq!(draft_text(cx, &ws), "SecondDraft");
        assert!(who.memory.read().all().is_empty());
    }
    press(cx, handle, "assistant-notes-save");
    assert_eq!(who.memory.read().of(&who.id, &other.project).next().unwrap().text, "SecondDraft");
    press(cx, handle, "assistant-notes-place-0");
    assert_eq!(draft_text(cx, &ws), "FirstDraft");
    press(cx, handle, "assistant-notes-save");
    let book = who.memory.read();
    assert_eq!(book.all().len(), 2);
    assert_eq!(book.of(&who.id, &who.project).next().unwrap().text, "FirstDraft");
}

#[gpui_kit::test]
fn the_decisions_card_refuses_a_ninth_rule_and_allows_it_after_one_is_released(cx: &mut TestAppContext) {
    use crate::handoff::recall::MOST_RECORDS;
    let (opened, store) = scene(cx, "notes-rule-limit", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "rule-limit", None);
    tall(cx, handle);
    for n in 0..=MOST_RECORDS {
        keep(&store, &who, &format!("Keep rule {n}"), None);
    }
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    // A changed row leaves this filter, keeping the next action inside the scroll viewport.
    press(cx, handle, "assistant-notes-filter-optional");
    let press_rule = |cx: &mut TestAppContext, required: bool| {
        let rows = shown(cx, &ws);
        let at = rows.iter().position(|row| row.required == required).unwrap();
        press(cx, handle, &format!("assistant-notes-require-{at}"));
        rows[at].id.clone()
    };
    for _ in 0..MOST_RECORDS {
        press_rule(cx, false);
        assert!(keyboard_on(cx, handle, &ws, "assistant-notes-filter-optional"));
        assert!(fault_of(cx, &ws).is_none());
    }
    let old = who.memory.read();
    let refused = press_rule(cx, false);
    assert!(fault_of(cx, &ws).is_some());
    assert_eq!(who.memory.read().revision(), old.revision());
    assert!(!who.memory.read().get(&refused).unwrap().required);
    press(cx, handle, "assistant-notes-filter-required");
    let released = press_rule(cx, true);
    assert!(keyboard_on(cx, handle, &ws, "assistant-notes-filter-required"));
    assert!(!who.memory.read().get(&released).unwrap().required);
    press(cx, handle, "assistant-notes-filter-optional");
    let at = shown(cx, &ws).iter().position(|row| row.id == refused).unwrap();
    press(cx, handle, &format!("assistant-notes-require-{at}"));
    assert!(fault_of(cx, &ws).is_none());
    let book = who.memory.read();
    assert!(!book.get(&released).unwrap().required && book.get(&refused).unwrap().required);
    assert_eq!(book.all().iter().filter(|row| row.required).count(), MOST_RECORDS);
}

#[gpui_kit::test]
fn a_proposal_is_told_to_nobody_until_it_is_kept_and_a_dismissed_one_is_gone(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-propose", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let who = made(cx, &ws, &store, "propose", None);
    let first = propose(&store, &who, "Prefer small commits");
    assert_eq!(told(&store, &who, "claude", "conversation-1"), 0, "a proposal is told to no conversation");

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    let seen = boxes(cx, handle, &ws);
    assert!(seen.contains_key("assistant-notes-keep-0") && seen.contains_key("assistant-notes-remove-0"), "it can be kept or dismissed: {:?}", drawn(cx, handle, &ws, "assistant-notes-"));
    press(cx, handle, "assistant-notes-keep-0");
    assert_eq!(who.memory.read().get(&first).map(|one| one.state), Some(State::Accepted), "kept by this press");
    assert_eq!(told(&store, &who, "claude", "conversation-1"), 1, "and from now on it is told");
    assert!(drawn(cx, handle, &ws, "assistant-notes-keep-").is_empty(), "a kept decision has nothing to keep");

    // Another proposal comes while the card is open: it is read, shown first, and dismissed by a press, and nobody is ever told it.
    let second = propose(&store, &who, "Run the linter first");
    with(cx, handle, &ws, |ws, _, _| ws.notes_reload());
    assert_eq!(shown(cx, &ws).first().map(|one| one.id.clone()), Some(second.clone()), "what waits for a yes comes first");
    press(cx, handle, "assistant-notes-remove-0");
    assert!(who.memory.read().get(&second).is_none(), "dismissed");
    assert!(who.memory.read().get(&first).is_some(), "and the kept one is still kept");
    assert_eq!(told(&store, &who, "claude", "conversation-2"), 1, "only the kept one is told");
}

#[gpui_kit::test]
fn a_correction_can_be_undone_and_one_made_from_an_old_view_is_refused_and_the_list_read_again(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-edit", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "edit", None);
    let one = keep(&store, &who, "Use tabs", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);

    press(cx, handle, "assistant-notes-edit-0");
    assert!(boxes(cx, handle, &ws).contains_key("assistant-notes-edit-line"), "the words are in a line that can be changed");
    assert_eq!(who.memory.read().get(&one).map(|one| one.text.clone()), Some("Use tabs".to_string()), "and nothing is changed until it is saved");
    retype(cx, handle, &ws, "Use two spaces");
    press(cx, handle, "assistant-notes-edit-save-0");
    let now = who.memory.read().get(&one).cloned().expect("still kept");
    assert_eq!((now.text.as_str(), now.before.len()), ("Use two spaces", 1), "the words are the new ones and the old ones can be had back");
    assert!(!boxes(cx, handle, &ws).contains_key("assistant-notes-edit-line"), "the correction is over");
    press(cx, handle, "assistant-notes-undo-0");
    assert_eq!(who.memory.read().get(&one).map(|one| one.text.clone()), Some("Use tabs".to_string()), "undone");

    // A correction that was begun, while another window changed the same decision: it is refused, what the other window did stands, and the list is read again.
    press(cx, handle, "assistant-notes-edit-0");
    retype(cx, handle, &ws, "Mine");
    let at = anchor(&store, &who);
    who.memory
        .change(|book, moment| {
            let revision = book.get(&one).map(|one| one.revision).expect("kept");
            book.edit(&at, &one, revision, "Use four spaces", moment)
        })
        .expect("the other window's change");
    press(cx, handle, "assistant-notes-edit-save-0");
    assert_eq!(who.memory.read().get(&one).map(|one| one.text.clone()), Some("Use four spaces".to_string()), "what the other window did is what stands");
    assert!(fault_of(cx, &ws).is_some(), "the refusal is said");
    assert!(!boxes(cx, handle, &ws).contains_key("assistant-notes-edit-line"), "the correction ended");
    assert_eq!(shown(cx, &ws).first().map(|one| one.text.clone()), Some("Use four spaces".to_string()), "the list shows what is kept now");
}

#[gpui_kit::test]
fn clear_can_be_cancelled_and_refuses_a_changed_revision_even_at_the_same_count(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-clear-race", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "clear-race", None);
    let id = keep(&store, &who, "Use tabs", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-clear");
    press(cx, handle, "assistant-notes-clear-cancel");
    press(cx, handle, "assistant-notes-clear");
    assert!(who.memory.read().get(&id).is_some());

    let at = anchor(&store, &who);
    who.memory.change(|book, moment| {
        let seen = book.get(&id).expect("kept").revision;
        book.edit(&at, &id, seen, "Use spaces", moment)
    }).expect("another window edited the decision");
    press(cx, handle, "assistant-notes-clear");
    assert!(fault_of(cx, &ws).is_some());
    assert_eq!(shown(cx, &ws)[0].text, "Use spaces");
    press(cx, handle, "assistant-notes-clear");
    assert!(who.memory.read().get(&id).is_some(), "the refreshed list needs fresh confirmation");
}

#[gpui_kit::test]
fn a_removal_says_how_many_earlier_threads_were_told_and_clear_all_asks_before_it_removes(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-remove", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "remove", None);
    let told_twice = keep(&store, &who, "Keep the ZIP", None);
    for key in ["conversation-a", "conversation-b"] {
        let using = Use { assistant: &who.id, project: &who.project, host: "", agent: "claude", account: "", key, binding: None };
        let context = who.memory.read().context(&store.read(), &using);
        assert_eq!(context.items.len(), 1, "told to {key}");
        who.memory.given(&using, &context).expect("marked");
    }
    assert_eq!(who.memory.read().given_count(&told_twice), 2);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    press(cx, handle, "assistant-notes-remove-0");
    assert!(who.memory.read().get(&told_twice).is_none(), "removed: it is told to no new work");
    let said = corner(cx, &ws).expect("what became of it is said");
    assert!(said.contains('2'), "how many earlier Threads were told it is said: {said}");

    // Clear all: the first press asks, the second removes the decisions of this assistant in this Project, the proposals too.
    keep(&store, &who, "Use tabs", None);
    keep(&store, &who, "Run the linter first", None);
    propose(&store, &who, "Prefer small commits");
    with(cx, handle, &ws, |ws, _, _| ws.notes_reload());
    press(cx, handle, "assistant-notes-clear");
    assert_eq!(who.memory.read().all().len(), 3, "the first press only asks");
    press(cx, handle, "assistant-notes-clear");
    assert!(who.memory.read().all().is_empty(), "the second removes them all");
    assert!(shown(cx, &ws).is_empty());
}

#[gpui_kit::test]
fn a_decision_can_be_narrowed_to_one_agent_and_is_then_told_to_that_agents_work_alone(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-narrow", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "narrow", Some("codex"));
    let one = keep(&store, &who, "Keep the ZIP", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    // The agents are offered only after opening Scope. Neither opening it nor backing out changes the decision.
    let before = who.memory.read();
    assert!(drawn(cx, handle, &ws, "assistant-notes-narrow-").is_empty());
    press(cx, handle, "assistant-notes-scope-0");
    keystroke(cx, handle, "escape");
    assert!(card_is_open(cx, &ws));
    assert!(drawn(cx, handle, &ws, "assistant-notes-narrow-").is_empty());
    press(cx, handle, "assistant-notes-scope-0");
    press(cx, handle, "assistant-notes-scope-cancel-0");
    assert_eq!(who.memory.read().all(), before.all());
    press(cx, handle, "assistant-notes-scope-0");
    let offered = drawn(cx, handle, &ws, "assistant-notes-narrow-");
    assert_eq!(offered, ["assistant-notes-narrow-0-claude", "assistant-notes-narrow-0-codex"], "one choice for each agent that it works with");
    assert_eq!((told(&store, &who, "claude", "k1"), told(&store, &who, "codex", "k2")), (1, 1), "before: told to the work of both");

    press(cx, handle, "assistant-notes-narrow-0-codex");
    assert_eq!(who.memory.read().get(&one).map(|one| one.reach.clone()), Some(Reach::Agent { agent: "codex".into() }));
    assert_eq!((told(&store, &who, "claude", "k3"), told(&store, &who, "codex", "k4")), (0, 1), "after: told to that agent's work alone");
    assert!(drawn(cx, handle, &ws, "assistant-notes-narrow-").is_empty(), "and never offered for more again");
    assert!(drawn(cx, handle, &ws, "assistant-notes-scope-").is_empty());
}

#[gpui_kit::test]
fn a_failed_write_says_so_keeps_what_was_typed_and_writes_nothing(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-fail", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "fail", None);
    // The decisions are to be kept under a file, where no folder can be made.
    let dir = crate::testkit::scratch::fresh("notes-blocked");
    std::fs::create_dir_all(&dir).expect("a folder");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, "a file").expect("a file");
    let broken = Memory::at(blocker.join("decisions.json")).with_clock(|| 1_000);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = broken.clone()));

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    type_in(cx, handle, &ws, "Keep the ZIP");
    press(cx, handle, "assistant-notes-save");
    assert!(fault_of(cx, &ws).is_some(), "the refusal is said in words");
    assert_eq!(draft_text(cx, &ws), "Keep the ZIP", "what was typed is still in the line, for another try");
    assert!(broken.read().all().is_empty(), "nothing was kept");
    assert!(!who.file.exists(), "and the file that this assistant had was not touched");
}

#[gpui_kit::test]
fn the_place_a_decision_came_from_opens_only_for_a_thread_this_assistant_has_and_the_typed_words_wait(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-source", &[(MAIN, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    found_agents(cx, &ws, &["claude"]);
    let who = made(cx, &ws, &store, "source", None);
    tie(&store, &who.id, &who.root, "claude", "conversation-1");
    pane_says(cx, &ws, HELD, "conversation-1", AgentState::Done);
    changed(cx, &ws);
    let from = |thread: &str, host: &str| Source { host: host.into(), agent: "claude".into(), thread: thread.into(), message: Some(2), task: None, title: "Plan the release and walk through every garden path before the spring preview".into(), at: 900 };
    keep(&store, &who, "Keep the ZIP", Some(from("conversation-1", "")));
    keep(&store, &who, "From somebody else's Thread", Some(from("conversation-9", "")));
    keep(&store, &who, "From a far Computer", Some(from("conversation-1", "far")));
    keep(&store, &who, "Typed here", None);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    let rows = shown(cx, &ws);
    let own = rows.iter().position(|one| one.text == "Keep the ZIP").expect("the row is there");
    let names = drawn(cx, handle, &ws, "assistant-notes-source-");
    assert_eq!(names, [format!("assistant-notes-source-{own}")], "only the Thread that is this assistant's own can be gone to");

    let before = counts(cx, &ws);
    type_in(cx, handle, &ws, "half typed");
    let at = where_is(cx, handle, &ws, &format!("assistant-notes-source-{own}"));
    press(cx, handle, &format!("assistant-notes-source-{own}"));
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "the Thread that holds the conversation is in front; before the press: {at}");
    assert!(!card_is_open(cx, &ws), "the card gave way to it");
    assert_eq!(counts(cx, &ws), before, "no second Thread was made and no agent was started");

    // Back in the card, what was typed for a new decision is in the line again.
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    assert_eq!(draft_text(cx, &ws), "half typed", "kept for this assistant while the Thread was looked at");
}

#[gpui_kit::test]
fn a_decision_of_a_project_that_was_taken_back_is_shown_apart_and_can_only_be_removed(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-reach", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made_personal(cx, &ws, &store, "reach");
    let second = project_folder("notes-reach-second");
    let revision = store.read().get(&who.id).map(|one| one.revision).expect("kept");
    let other = store.allow_folder(&who.id, revision, &second).expect("allowed in a second Project");
    let in_first = keep(&store, &who, "Keep the ZIP", None);
    let at = Anchor::check(&store.read(), &who.id, &other.project).expect("allowed there");
    let in_second = who.memory.change(|book, moment| book.save(&at, "Use the staging bucket", None, moment)).expect("kept");
    let revision = store.read().get(&who.id).map(|one| one.revision).expect("kept");
    store.revoke_project(&who.id, revision, &other.project).expect("taken back");

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    let chips = drawn(cx, handle, &ws, "assistant-notes-place-");
    assert_eq!(chips, ["assistant-notes-place-0", "assistant-notes-place-1"], "the Project that it is allowed in, and a place for what is out of reach");
    assert_eq!(shown(cx, &ws).iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Keep the ZIP"]);
    press(cx, handle, "assistant-notes-place-1");
    assert_eq!(shown(cx, &ws).iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Use the staging bucket"], "what is out of reach is shown apart");
    let seen = boxes(cx, handle, &ws);
    assert!(seen.contains_key("assistant-notes-remove-0"), "it can be removed");
    for name in ["assistant-notes-keep-0", "assistant-notes-edit-0", "assistant-notes-undo-0", "assistant-notes-draft", "assistant-notes-save", "assistant-notes-clear"] {
        assert!(!seen.contains_key(name), "{name} is not offered for what the assistant may not work in any more");
    }
    press(cx, handle, "assistant-notes-remove-0");
    assert!(who.memory.read().get(&in_second).is_none() && who.memory.read().get(&in_first).is_some(), "only that one is removed");
}

#[gpui_kit::test]
fn what_one_assistant_keeps_is_never_shown_to_or_told_to_another_in_the_same_project(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-apart", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "apart", None);
    let kit = store.create(of_project("Kit", &who.root.to_string_lossy())).expect("made");
    keep(&store, &who, "Keep the ZIP", None);

    open_card(cx, handle, &ws, &kit, View::Decisions);
    assert!(shown(cx, &ws).is_empty(), "the other assistant of the Project has none of them");
    type_in(cx, handle, &ws, "Kit's own");
    press(cx, handle, "assistant-notes-save");
    assert_eq!(shown(cx, &ws).iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Kit's own"]);

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    assert_eq!(shown(cx, &ws).iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Keep the ZIP"], "and this one has only its own");
    let using = Use { assistant: &kit, project: &who.project, host: "", agent: "claude", account: "", key: "k", binding: None };
    let context = who.memory.read().context(&store.read(), &using);
    assert!(context.items.len() == 1 && !context.text.contains("Keep the ZIP"), "what is told to Kit's work is Kit's only");
}

#[gpui_kit::test]
fn escape_ends_a_correction_then_a_question_then_leaves_and_return_keeps_what_was_typed(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-keys", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "keys", None);
    keep(&store, &who, "Use tabs", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);

    press(cx, handle, "assistant-notes-edit-0");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(card_is_open(cx, &ws), "the first Escape ends the correction and no more");
    assert!(!boxes(cx, handle, &ws).contains_key("assistant-notes-edit-line"));
    press(cx, handle, "assistant-notes-clear");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(card_is_open(cx, &ws), "the next one takes back the question about clearing");
    assert_eq!(who.memory.read().all().len(), 1, "nothing was removed");

    // Return keeps what is typed, and a Return on an empty line keeps nothing.
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(who.memory.read().all().len(), 1, "an empty line keeps nothing");
    type_in(cx, handle, &ws, "Run the linter first");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(who.memory.read().all().len(), 2, "Return keeps it");

    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws), "and Escape leaves");
    assert_eq!(who.memory.read().all().len(), 2, "nothing more was written by leaving");
}

#[gpui_kit::test]
fn escape_leaves_from_every_list_even_after_a_correction_was_left_open_on_another_one(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-leave", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "leave", None);
    keep(&store, &who, "Use tabs", None);
    for segment in ["assistant-notes-background", "assistant-notes-history-view", "assistant-notes-decisions"] {
        open_card(cx, handle, &ws, &who.id, View::Decisions);
        // A correction is begun and another list is looked at: the keyboard is not in a line that is not there.
        press(cx, handle, "assistant-notes-edit-0");
        press(cx, handle, segment);
        if segment == "assistant-notes-decisions" {
            cx.simulate_keystrokes(handle, "escape");
            cx.run_until_parked();
            assert!(card_is_open(cx, &ws), "in the list of decisions the first Escape ends the correction");
        }
        cx.simulate_keystrokes(handle, "escape");
        cx.run_until_parked();
        assert!(!card_is_open(cx, &ws), "Escape leaves, from {segment}");
    }
    assert_eq!(who.memory.read().all().len(), 1, "and nothing was changed");
}

#[gpui_kit::test]
fn a_view_that_has_the_keyboard_is_pressed_by_return_and_space_and_what_is_typed_is_neither_kept_nor_lost(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-views-by-key", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "views-by-key", None);
    open_card(cx, handle, &ws, &who.id, View::Decisions);
    type_in(cx, handle, &ws, "Keep the ZIP");

    tab_to(cx, handle, &ws, "assistant-notes-background");
    keystroke(cx, handle, "enter");
    assert_eq!(view_of(cx, &ws), View::Background, "Return presses the view that has the keyboard");
    assert!(who.memory.read().all().is_empty(), "and keeps nothing of what is typed in the line");
    assert!(keyboard_on(cx, handle, &ws, "assistant-notes-background"), "the keyboard stays on it, so that the next Tab goes on from there");

    tab_to(cx, handle, &ws, "assistant-notes-history-view");
    keystroke(cx, handle, "space");
    assert_eq!(view_of(cx, &ws), View::History, "and so does Space");
    assert_eq!(draft_text(cx, &ws), "Keep the ZIP", "what was typed waits where it was");

    tab_to(cx, handle, &ws, "assistant-notes-decisions");
    keystroke(cx, handle, "enter");
    assert_eq!(view_of(cx, &ws), View::Decisions);
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws), "Escape leaves from a view that has the keyboard");
    assert!(who.memory.read().all().is_empty(), "and nothing was kept on the way");
}

#[gpui_kit::test]
fn a_project_that_has_the_keyboard_is_chosen_by_return_and_the_keyboard_stays_on_it(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-place-by-key", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made_personal(cx, &ws, &store, "place-by-key");
    let second = project_folder("notes-place-by-key-second");
    let revision = store.read().get(&who.id).map(|one| one.revision).expect("kept");
    let other = store.allow_folder(&who.id, revision, &second).expect("allowed in a second Project");
    keep(&store, &who, "Keep the ZIP", None);
    let at = Anchor::check(&store.read(), &who.id, &other.project).expect("allowed there");
    who.memory.change(|book, moment| book.save(&at, "Use the staging bucket", None, moment)).expect("kept");

    open_card(cx, handle, &ws, &who.id, View::Decisions);
    let texts = |cx: &mut TestAppContext| shown(cx, &ws).iter().map(|one| one.text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(cx), ["Keep the ZIP"]);
    tab_to(cx, handle, &ws, "assistant-notes-place-1");
    keystroke(cx, handle, "enter");
    assert_eq!(texts(cx), ["Use the staging bucket"], "Return chooses the Project that has the keyboard");
    assert!(keyboard_on(cx, handle, &ws, "assistant-notes-place-1"), "and the keyboard stays on it");
    tab_to(cx, handle, &ws, "assistant-notes-place-0");
    keystroke(cx, handle, "space");
    assert_eq!(texts(cx), ["Keep the ZIP"], "Space chooses the other");
}

#[gpui_kit::test]
fn the_card_stays_inside_a_narrow_window_in_both_themes_and_its_foot_is_still_there(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-narrow-window", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "narrow-window", Some("codex"));
    for words in ["Keep the ZIP", "Use tabs", "Run the linter first", "Prefer small commits"] {
        keep(&store, &who, words, None);
    }
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = Rc::new(Fake::new(First::Trial, Vec::new()))));
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::from_scheme(crate::theme::schemes::default_for(appearance));
        cx.update(|cx| ws.update(cx, |ws, _| ws.theme = theme));
        // The list of decisions has the line of a new one under it, and the list of what wakes it has a trigger that says a dozen lines: both are the card's to hold inside the window.
        let views = [(View::Decisions, vec!["assistant-notes-close", "assistant-notes-save", "assistant-notes-draft"]), (View::Background, vec!["assistant-notes-close"])];
        for (view, names) in views {
            open_card(cx, handle, &ws, &who.id, view);
            for (width, height) in [(1000.0_f32, 700.0_f32), (360.0, 460.0)] {
                resize(cx, handle, (width, height));
                let seen = boxes(cx, handle, &ws);
                let frame = seen["assistant-notes"];
                assert!(frame[0] >= -0.5 && frame[0] + frame[2] <= width + 0.5, "{view:?} {appearance:?}: inside the window sideways at {width}: {frame:?}");
                assert!(frame[1] >= -0.5 && frame[1] + frame[3] <= height + 0.5, "{view:?} {appearance:?}: inside the window downwards at {height}: {frame:?}");
                for name in &names {
                    let one = seen[*name];
                    assert!(one[0] >= frame[0] - 0.5 && one[0] + one[2] <= frame[0] + frame[2] + 0.5, "{view:?} {appearance:?}: {name} is inside the card sideways at {width}: {one:?} {frame:?}");
                    assert!(one[1] >= frame[1] - 0.5 && one[1] + one[3] <= frame[1] + frame[3] + 0.5, "{view:?} {appearance:?}: {name} is inside the card downwards at {height}: {one:?} {frame:?}");
                }
            }
        }
    }
}

// ---- what a hand-off is told ------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_hand_off_is_told_what_the_card_keeps_once_the_window_asks_for_it_and_sees_a_change_at_its_next_look(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-hand-off", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "hand-off", None);
    let here = Ask { project: Some(who.project.clone()), account: String::new(), ..Ask::default() };
    let elsewhere = Ask { project: Some(ProjectId::of("", std::path::Path::new("/a/project/that/is/not/this/one"))), account: String::new(), ..Ask::default() };
    // What the window's own keeper says to a hand-off that asks, as the kind of each and its words.
    let heard = |cx: &mut TestAppContext, ask: &Ask| -> Vec<(Told, String)> {
        let said = ws.read_with(cx, |ws, _| ws.assistants.keeper.read(ask)).expect("the decisions can be read");
        said.into_iter().map(|one| (one.kind, one.text)).collect()
    };

    keep(&store, &who, "Keep the ZIP", None);
    assert!(heard(cx, &here).is_empty(), "a window that was not made to ask for the decisions tells a hand-off nothing");

    with(cx, handle, &ws, |ws, _, _| ws.keep_decisions_for_hand_offs());
    assert_eq!(heard(cx, &here), [(Told::Memory, "Keep the ZIP".to_string())], "what the card keeps is what a hand-off in this Project is told");
    assert!(heard(cx, &elsewhere).is_empty(), "and a hand-off in another Project is told none of it");

    // A proposal is inert, a rule is told first, and the window is not told of a change: the next look reads the file again.
    propose(&store, &who, "Use tabs");
    let rule = keep(&store, &who, "Never force-push", None);
    let (at, seen) = (anchor(&store, &who), who.memory.read().get(&rule).expect("kept").revision);
    who.memory.change(|book, moment| book.require(&at, &rule, seen, true, moment)).expect("marked as a rule");
    assert_eq!(heard(cx, &here), [(Told::Constraint, "Never force-push".to_string()), (Told::Memory, "Keep the ZIP".to_string())], "a rule first, no proposal, and the change seen at once");
}

// ---- what wakes it, with a stand-in for the engine ---------------------------------------------------------------------------------------------------

fn stand() -> Stand {
    Stand {
        host: String::new(),
        account: "work".into(),
        agent: "claude".into(),
        model: Some("sonnet".into()),
        project: ProjectId::of("", std::path::Path::new("/tmp/notes-project")),
        folder: "/tmp/notes-project".into(),
    }
}

fn preview(first: First) -> Preview {
    let used = |today, per_day, at_once| Used { today, per_day, going: 0, at_once };
    Preview {
        name: "Watch the build".into(),
        folder: "/tmp/notes-project".into(),
        access: Access::Read,
        who: Who::Ready(stand()),
        differs: None,
        waits: Waits::Times { zone: Zone::utc(), own: true, next: vec![1_800_003_600, 1_800_007_200] },
        first,
        checks: vec![Check::Clock, Check::Same, Check::LastRun, Check::Limits],
        charge: Charge { by_hand: Ok(()), by_itself: if first == First::Running { ByItself::AfterChecks } else { ByItself::Never("switched off") } },
        usage: Usage { trigger: used(0, 4, 1), assistant: used(0, 48, 3), person: used(0, 96, 6) },
        made_in: Caller { host: String::new(), agent: "claude".into(), thread: "conversation-1".into(), binding: None },
    }
}

fn status(first: First, assistant: &AssistantId, id: &TriggerId) -> Status {
    let (state, said, paused) = match first {
        First::Trial | First::SwitchOn => ("switched off", Said::Off, None),
        First::Running => ("on", Said::Quiet, None),
        First::Paused(why) => ("paused", if why == Pause::Manual { Said::PausedByYou } else { Said::Paused(why) }, Some((why, String::new()))),
        First::Over => ("done", Said::Done, None),
    };
    Status {
        id: id.clone(),
        assistant: assistant.clone(),
        name: "Watch the build".into(),
        when: "every day at 09:00".into(),
        state,
        paused,
        said,
        next: Next::Off,
        last: None,
        last_run: None,
        counts: Counts::default(),
        cost: Cost::default(),
        failures: 0,
        guard_after: 3,
        missed: None,
        tried: first != First::Trial,
        quota: Quota::default(),
        revision: 1,
        looked: Looked::default(),
    }
}

fn wake(first: First) -> Wakes {
    let (assistant, id) = (AssistantId::fresh(|_| false).expect("an id"), TriggerId::fresh(|_| false).expect("an id"));
    Wakes { status: status(first, &assistant, &id), preview: Ok(preview(first)) }
}

/// The preview of a wake that has one.
fn inside(wake: &mut Wakes) -> &mut Preview {
    wake.preview.as_mut().ok().expect("the wake has a preview")
}

/// What the lines of a wake say, one after another.
fn said(wake: &Wakes) -> Vec<String> {
    lines_of(wake, 1_800_000_000).into_iter().map(|(words, _)| words).collect()
}

/// Whether a line says these two whole numbers one after the other: a count against its limit is read from the figures, not from the words around them.
fn says(line: &str, pair: [u32; 2]) -> bool {
    let numbers: Vec<u32> = line.split(|letter: char| !letter.is_ascii_digit()).filter_map(|piece| piece.parse().ok()).collect();
    numbers.windows(2).any(|two| two == &pair[..])
}

/// What stands in for the engine: one trigger that goes from state to state as a person presses, and the rows of a history. It starts nothing and asks no model.
struct Fake {
    id: TriggerId,
    first: Cell<First>,
    pressed: RefCell<Vec<Do>>,
    refuse: Cell<bool>,
    rows: Vec<Row>,
}

impl Fake {
    fn new(first: First, rows: Vec<Row>) -> Fake {
        Fake { id: TriggerId::fresh(|_| false).expect("an id"), first: Cell::new(first), pressed: RefCell::new(Vec::new()), refuse: Cell::new(false), rows }
    }
}

impl Wake for Fake {
    fn inspect(&self, who: &AssistantId, _: i64) -> Vec<Wakes> {
        vec![Wakes { status: status(self.first.get(), who, &self.id), preview: Ok(preview(self.first.get())) }]
    }

    fn project_runs(&self, _: &AssistantId, _: &ProjectId, _: &[crate::assistant_tasks::record::Operation]) -> Vec<Row> {
        self.rows.iter().filter(|row| row.trigger.is_some()).cloned().collect()
    }

    fn journal(&self, who: &AssistantId, project: &ProjectId) -> crate::workspace::assistant_space::run_history::Journal {
        use super::assistant_space::run_history::{Journal, Route};
        // A source alone cannot authorize navigation. Supply the recorded route for both candidate Threads.
        let rows = self.rows(who);
        let routes = rows.iter().filter_map(|row| {
            let source = row.source.as_ref()?;
            let caller = Caller { host: source.host.clone(), agent: source.agent.clone(), thread: source.thread.clone(), binding: None };
            Some((row.id.clone(), Route { project: project.clone(), caller, task: None }))
        }).collect();
        Journal { rows, routes }
    }

    fn rows(&self, _: &AssistantId) -> Vec<Row> {
        self.rows.clone()
    }

    fn act(&self, _: &TriggerId, what: Do, _: i64) -> Result<(), WakeFault> {
        self.pressed.borrow_mut().push(what);
        if self.refuse.get() {
            return Err(WakeFault::Busy);
        }
        self.first.set(match what {
            Do::Try => First::SwitchOn,
            Do::TurnOn | Do::Resume | Do::Check => First::Running,
            Do::Pause => First::Paused(Pause::Manual),
        });
        Ok(())
    }
}

#[gpui_kit::test]
fn the_background_view_offers_what_the_state_allows_and_every_press_goes_through_the_one_seam(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-wake", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    tall(cx, handle);
    let who = made(cx, &ws, &store, "wake", None);
    let fake = Rc::new(Fake::new(First::Trial, Vec::new()));
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = fake.clone()));
    open_card(cx, handle, &ws, &who.id, View::Background);
    let buttons = |cx: &mut TestAppContext| drawn(cx, handle, &ws, "assistant-notes-wake-0-");

    assert!(boxes(cx, handle, &ws).contains_key("assistant-notes-wake-0"), "what wakes it is a block of its own");
    assert_eq!(buttons(cx), ["assistant-notes-wake-0-try"], "not tried yet: a run by hand, and nothing to turn on");
    assert!(fake.pressed.borrow().is_empty(), "looking pressed nothing");
    let before = where_is(cx, handle, &ws, "assistant-notes-wake-0-try");
    press(cx, handle, "assistant-notes-wake-0-try");
    assert_eq!(buttons(cx), ["assistant-notes-wake-0-on"], "tried: it can be turned on and not tried again; before the press: {before}");
    press(cx, handle, "assistant-notes-wake-0-on");
    assert_eq!(buttons(cx), ["assistant-notes-wake-0-pause"], "on: it can be paused");
    press(cx, handle, "assistant-notes-wake-0-pause");
    assert_eq!(buttons(cx), ["assistant-notes-wake-0-resume"], "paused: it can be put back");
    press(cx, handle, "assistant-notes-wake-0-resume");
    assert_eq!(buttons(cx), ["assistant-notes-wake-0-pause"]);
    assert_eq!(*fake.pressed.borrow(), [Do::Try, Do::TurnOn, Do::Pause, Do::Resume], "each press reached the engine once, in the order it was made");

    // A refusal is said in words and the state is what it was.
    fake.refuse.set(true);
    press(cx, handle, "assistant-notes-wake-0-pause");
    assert!(fault_of(cx, &ws).is_some(), "what was refused is said");
    assert_eq!(buttons(cx), ["assistant-notes-wake-0-pause"], "and nothing changed");
    assert_eq!(fake.pressed.borrow().len(), 5);

    // Closing the card turns nothing on and starts nothing: only what was pressed reached the engine.
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws), "closed");
    assert_eq!(fake.pressed.borrow().len(), 5, "leaving pressed nothing");
}

fn history_row(at: i64, outcome: Outcome, spend: Spend, repeats: u32, thread: Option<&str>) -> Row {
    Row {
        id: format!("run-{at}"),
        at,
        what: "Watch the build".into(),
        outcome,
        because: String::new(),
        repeats,
        spend,
        source: thread.map(|thread| Source { host: String::new(), agent: "claude".into(), thread: thread.into(), message: None, task: None, title: "A run".into(), at: at as u64 }),
        trigger: None,
        wake: None,
    }
}

#[gpui_kit::test]
fn a_history_press_expands_only_the_recorded_watch_without_an_action(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "notes-run", &[(MAIN, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let who = made(cx, &ws, &store, "run", None);
    let mut fake = Fake::new(First::Trial, Vec::new());
    let mut run = history_row(1_800_000_300, Outcome::Asleep, Spend::NoRequest, 0, None);
    run.trigger = Some(fake.id.to_string());
    fake.rows.push(run);
    let fake = Rc::new(fake);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = fake.clone()));
    let open = |cx: &mut TestAppContext, target| {
        with(cx, handle, &ws, |ws, window, cx| ws.open_background_run(who.id.clone(), &who.project, target, window, cx));
        cx.run_until_parked();
    };
    open(cx, TriggerId::fresh(|id| id == &fake.id).unwrap());
    assert!(!card_is_open(cx, &ws));
    open(cx, fake.id.clone());
    assert_eq!(view_of(cx, &ws), View::Background);
    ws.read_with(cx, |ws, _| {
        let card = ws.assistants.notes.card.as_ref().unwrap();
        assert_eq!(card.expanded_wake.as_ref(), Some(&fake.id));
    });
    assert!(fake.pressed.borrow().is_empty());
    assert_eq!(fake.first.get(), First::Trial);
}

#[gpui_kit::test]
fn the_history_has_a_row_for_each_run_and_each_event_left_and_a_way_back_only_to_this_assistants_threads(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "notes-history", &[(MAIN, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let who = made(cx, &ws, &store, "history", None);
    tie(&store, &who.id, &who.root, "claude", "conversation-1");
    pane_says(cx, &ws, HELD, "conversation-1", AgentState::Done);
    changed(cx, &ws);
    let rows = vec![
        history_row(1_800_000_500, Outcome::Finished, Spend::Reported { tokens: Some(1_200), micro_usd: Some(250_000) }, 0, Some("conversation-1")),
        history_row(1_800_000_400, Outcome::Left(Why::Limit), Spend::NoRequest, 2, None),
        history_row(1_800_000_300, Outcome::Asleep, Spend::NoRequest, 0, None),
        history_row(1_800_000_200, Outcome::Unchanged, Spend::NoRequest, 0, None),
        history_row(1_800_000_100, Outcome::Failed, Spend::Unknown, 0, Some("conversation-9")),
    ];
    let fake = Rc::new(Fake::new(First::Running, rows));
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = fake.clone()));
    open_card(cx, handle, &ws, &who.id, View::History);
    let seen = boxes(cx, handle, &ws);
    for at in 0..5 {
        assert!(seen.contains_key(&format!("assistant-notes-history-{at}")), "a row for event {at}");
    }
    assert!(!seen.contains_key("assistant-notes-history-5"), "and no more than there were");
    assert_eq!(drawn(cx, handle, &ws, "assistant-notes-history-thread-"), ["assistant-notes-history-thread-0"], "the way back is only for the Thread that is this assistant's own");

    // A long history is cut where nobody reads: the newest rows stay.
    let many: Vec<Row> = (0..230).map(|n| history_row(1_800_000_000 - n, Outcome::Unchanged, Spend::NoRequest, 0, None)).collect();
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.wake = Rc::new(Fake::new(First::Running, many))));
    with(cx, handle, &ws, |ws, _, _| ws.notes_reload());
    let seen = boxes(cx, handle, &ws);
    assert!(seen.contains_key("assistant-notes-history-199") && !seen.contains_key("assistant-notes-history-200"), "two hundred rows are drawn");
}

// ---- what is said, with no window ------------------------------------------------------------------------------------------------------------------

/// The engine of a new window is the one over the files of this computer (`delegate/wake.rs`), no longer one that has nothing: with no trigger made it lists nothing, and a press on a trigger that no
/// file keeps is refused as an unknown one (this pin said that every press was refused, while nothing was wired).
#[test]
fn the_engine_of_a_new_window_reads_the_files_and_with_no_trigger_made_offers_nothing_and_refuses_a_press() {
    let id = TriggerId::fresh(|_| false).expect("an id");
    let nobody = AssistantId::fresh(|_| false).expect("an id");
    let wake = super::assistant_notes::Notes::new().wake;
    assert!(wake.shown(&nobody, 1).is_empty() && wake.rows(&nobody).is_empty());
    for what in [Do::Try, Do::TurnOn, Do::Pause, Do::Resume, Do::Check] {
        assert_eq!(wake.act(&id, what, 1), Err(WakeFault::Unknown(id.clone())), "{what:?} reaches the files, which keep no such trigger");
    }
}

#[test]
fn only_what_the_state_allows_is_offered_and_a_run_by_hand_comes_before_turning_on() {
    assert_eq!(acts_of(&wake(First::Trial)), [Do::Try]);
    assert_eq!(acts_of(&wake(First::SwitchOn)), [Do::TurnOn]);
    assert_eq!(acts_of(&wake(First::Running)), [Do::Pause]);
    assert_eq!(acts_of(&wake(First::Paused(Pause::Failures))), [Do::Resume]);
    assert!(acts_of(&wake(First::Over)).is_empty(), "what is over offers nothing");
}

#[test]
fn a_run_by_hand_is_not_offered_where_it_is_held_and_nothing_resumes_where_nobody_can_do_the_work() {
    let mut held = wake(First::Trial);
    inside(&mut held).charge.by_hand = Err(Stop::Held(Held::AssistantDay { most: 48 }));
    assert!(acts_of(&held).is_empty(), "a limit that is used holds the run by hand, and the line above says so");
    assert!(lines_of(&held, 1).iter().any(|(_, say)| *say == Say::Warn), "in a warning's ink");

    // Pausing starts nothing, so it is never held back by a limit.
    let mut running = wake(First::Running);
    inside(&mut running).charge.by_hand = Err(Stop::Held(Held::WaitsForYes));
    assert_eq!(acts_of(&running), [Do::Pause]);

    let mut barred = wake(First::Paused(Pause::Changed));
    inside(&mut barred).who = Who::Cannot(Barred::Agent("signed out".into()));
    assert!(acts_of(&barred).is_empty(), "it is not put back on for an agent that cannot be used");
    let mut on = wake(First::Running);
    inside(&mut on).who = Who::Cannot(Barred::Agent("signed out".into()));
    assert_eq!(acts_of(&on), [Do::Pause], "but it can still be paused");
    assert!(said(&on).iter().any(|line| line.contains("signed out")), "and the reason is said");

    let broken = Wakes { status: wake(First::Running).status, preview: Err(WakeFault::Busy) };
    assert!(
        acts_of(&broken).is_empty() && lines_of(&broken, 1).first().is_some_and(|(_, say)| *say == Say::Bad),
        "what cannot be read offers nothing and says so first, as a fault"
    );
}

#[test]
fn a_check_now_is_offered_only_for_moments_that_were_missed_and_only_where_it_may_start() {
    let mut woke = wake(First::Running);
    assert_eq!(acts_of(&woke), [Do::Pause]);
    woke.status.missed = Some(Missed { from: 1_799_990_000, to: 1_799_999_000, count: 3 });
    assert_eq!(acts_of(&woke), [Do::Pause, Do::Check], "after a sleep: one check now, and no catch-up of the three");
    assert!(said(&woke).iter().any(|line| line.contains('3')), "how many moments passed is said");
    assert!(lines_of(&woke, 1_800_000_000).iter().all(|(_, say)| *say != Say::Bad), "a sleep is no failure");
    inside(&mut woke).charge.by_hand = Err(Stop::Held(Held::PersonDay { most: 96 }));
    assert_eq!(acts_of(&woke), [Do::Pause], "and not while a limit holds a run");
}

#[test]
fn a_run_that_was_left_is_never_inked_as_a_failure_and_a_failure_is() {
    for left in [Said::NoChange, Said::Skipped(Skip::Limit), Said::Skipped(Skip::Missed), Said::Skipped(Skip::Coalesced), Said::Asleep, Said::Offline, Said::Off, Said::Quiet] {
        assert_ne!(said_words(left).1, Say::Bad, "{left:?} is no failure");
    }
    for failed in [Said::Failed, Said::TimedOut] {
        assert_eq!(said_words(failed).1, Say::Bad, "{failed:?}");
    }
    assert_eq!(said_words(Said::WaitingForYou).1, Say::Warn);
    // The history is told the same way.
    for left in [Outcome::Unchanged, Outcome::Asleep, Outcome::Offline, Outcome::Left(Why::Limit), Outcome::Left(Why::Busy), Outcome::Left(Why::Coalesced)] {
        assert_ne!(outcome_words(left), outcome_words(Outcome::Failed), "{left:?} is worded apart from a failure");
    }
}

#[test]
fn limits_count_runs_and_a_cost_that_nobody_reported_is_not_a_cost_of_nothing() {
    let costed = |invoked: u32, cost: Cost| {
        let mut one = wake(First::Running);
        one.status.counts.invoked = invoked;
        one.status.cost = cost;
        one
    };
    let none = costed(0, Cost::default());
    let unknown = costed(2, Cost { reported: 0, unreported: 2, tokens: None, micro_usd: None });
    let known = costed(2, Cost { reported: 2, unreported: 0, tokens: Some(1_200), micro_usd: Some(250_000) });
    let partly = costed(2, Cost { reported: 1, unreported: 1, tokens: Some(1_200), micro_usd: Some(250_000) });
    let (a, b, c, d) = (said(&none), said(&unknown), said(&known), said(&partly));

    // The lines before the cost are the same whatever it was: a limit is a count of runs and no sum of money.
    assert_eq!(a[..a.len() - 1], b[..b.len() - 1]);
    assert_eq!(a[..a.len() - 1], c[..c.len() - 1]);
    assert_ne!(a.last(), b.last(), "no request at all and a request whose cost is not known are not said alike");
    assert!(![&a, &b].iter().any(|lines| lines.iter().any(|line| line.contains('$'))), "no sum is made up where none was reported");
    let last = c.last().expect("a line for the cost");
    assert!(last.contains("0.25") && last.contains("1,200"), "what was reported is said as it was: {last}");
    assert_eq!(d.len(), c.len() + 1, "a run that did not say what it cost is told on a line of its own beside the ones that did");
    assert_eq!(dollars(250_000), "$0.25");
    assert!(!dollars(5_000).contains("0.00"), "a cost under a cent is said so and is not rounded to nothing: {}", dollars(5_000));
    assert_ne!(spend_words(Spend::NoRequest), spend_words(Spend::Unknown));
    assert_eq!(spend_words(Spend::Unknown), spend_words(Spend::Reported { tokens: None, micro_usd: None }), "a report with no figure is no report");
}

#[test]
fn what_it_runs_as_what_it_may_change_and_how_much_of_each_limit_is_used_are_said_before_anything_runs() {
    let mut one = wake(First::Trial);
    {
        let preview = inside(&mut one);
        preview.usage.trigger.today = 2;
        preview.usage.assistant.today = 7;
        preview.usage.person.going = 4;
        preview.access = Access::Edit;
        preview.differs = Some(Stand::AGENT);
    }
    let lines = said(&one);
    assert!(lines.iter().any(|line| line.contains("sonnet") && line.contains("/tmp/notes-project")), "who does the work and where: {lines:?}");
    assert!(lines.iter().any(|line| says(line, [2, 4]) && says(line, [7, 48])), "the day's runs against the limits");
    assert!(lines.iter().any(|line| says(line, [4, 6])), "the runs going now");
    assert!(lines_of(&one, 1).iter().any(|(_, say)| *say == Say::Warn), "a change of what it runs as is said in a warning's ink");
    assert!(lines.len() >= 8, "all of it is there before the first run: {lines:?}");
}

#[test]
fn a_pause_says_why_and_three_failures_in_a_row_are_counted_before_it_comes_to_that() {
    let mut paused = wake(First::Paused(Pause::Failures));
    paused.status.paused = Some((Pause::Failures, "the last three runs failed".into()));
    let lines = lines_of(&paused, 1);
    assert!(lines.iter().any(|(words, say)| *say == Say::Warn && !words.is_empty()), "the reason is a warning");
    assert!(lines.iter().any(|(words, _)| words.contains("last three runs")), "and the note that was kept with it is shown");

    let mut failing = wake(First::Running);
    failing.status.failures = 2;
    assert!(said(&failing).iter().any(|line| says(line, [2, 3])), "two failures of the three that pause it");
}
