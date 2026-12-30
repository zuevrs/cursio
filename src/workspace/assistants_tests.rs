//! The window's side of the assistants (`assistants.rs`, `assistant_sheet.rs`, `assistant_strip.rs`): what a window shows and decides for a person who has none, one, or several, and that merely
//! looking at them starts nothing. A real window of GPUI's test platform with stand-in panes; the assistants are kept in a file of the test's own and the agents are the ones the test says are
//! on the path (`found_agents`). No agent is started: where a press would begin or resume a Thread, the decision that it comes to is read (`assistant_act`), which is what the press does, and the
//! doing is what `start_thread_tab` and `resume_found_pane` already are.

use super::assistants::Act;
use super::popover_kit::{arrived, click, spots};
use super::profile_tab::NoProgramsOnPath;
use super::sidebar_hide_tests::settle;
use super::tab_list_rows_tests::{agent, open, set, Opened};
use super::*;
use crate::assistants::binding::Identity;
use crate::assistants::lines::Pulse;
use crate::assistants::opening;
use crate::assistants::record::{Draft, Scope};
use crate::assistants::store::Store;
use crate::catalogue;
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal, place, seat, store_at};
use crate::testkit::scratch::fresh_project;
use crate::vendors;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9761;
const HELD: PaneId = 9762;
const OTHER: PaneId = 9763;

/// A window of 1000 x 700 with the vertical list, a tab for each of `tabs`, and the assistants kept in a file that is this test's own (none in it).
pub(super) fn scene(cx: &mut TestAppContext, tag: &str, tabs: &[(PaneId, &str)]) -> (Opened, Store) {
    let opened = open(cx, tabs, false);
    let store = store_at(&place(tag));
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
    (opened, store)
}

/// `f` on the window's model inside its window, as a press of the pointer or a key would run it.
pub(super) fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    ws: &Entity<Workspace>,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| f(ws, window, cx))).expect("the window is open")
}

/// The window is told that the file of the assistants was changed under it: the next look reads it again (a change that another window makes is seen by its stamp, within a second).
pub(super) fn changed(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.assistants.forget();
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The window is drawn again and every control that it drew is read: its left and top edge, its width and its height.
pub(super) fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> BTreeMap<String, [f32; 4]> {
    cx.update(|cx| ws.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    spots(cx, handle, "")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// The names of the rows of the assistants that a frame drew, the last line that opens the list and the strip itself not among them.
fn rows_of(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).filter(|name| name.starts_with("side-assistant-")).collect()
}

/// The keys of the cards of the first three agents that a Thread can be started with: the three stand-in providers of a test.
pub(super) fn three_agents(ws: &Workspace) -> Vec<&'static str> {
    let merged = catalogue::merged(&ws.config);
    let mut keys: Vec<&'static str> = Vec::new();
    for entry in merged.entries.iter().filter(|entry| entry.kind == catalogue::Kind::Acp) {
        if let Some(vendor) = vendors::by_name(&entry.name) {
            let key = vendor.spec().key;
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        if keys.len() == 3 {
            break;
        }
    }
    keys
}

/// A Project folder of a test's own, as the disk names it. The temporary folder may stand behind a link (`/tmp` and `/var` are links on a Mac), and what an assistant keeps of a
/// Project is the place that the disk names (`boundary::grant`), so a test that writes an allowance by hand writes that one.
pub(super) fn project_folder(tag: &str) -> std::path::PathBuf {
    // A grant without a folder ID must match the exact spelling used by real_folder, including on Windows.
    let root = crate::os_fs::canonical(fresh_project(tag)).expect("the folder is there");
    assert!(root.is_absolute() && root.is_dir());
    root
}

/// The agents with these keys are found on the person's path (as the shell of the window told), and no other is: nothing is run to find out, and nothing is started.
pub(super) fn found_agents(cx: &mut TestAppContext, ws: &Entity<Workspace>, keys: &[&str]) {
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            let merged = catalogue::merged(&ws.config);
            ws.found = merged
                .entries
                .iter()
                .filter(|entry| entry.kind == catalogue::Kind::Acp)
                .filter(|entry| vendors::by_name(&entry.name).is_some_and(|vendor| keys.contains(&vendor.spec().key)))
                .map(|entry| entry.needs.clone())
                .collect();
        })
    });
}

/// What a pane's agent says it is in: the conversation it named and how it stands.
pub(super) fn pane_says(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, session: &str, state: AgentState) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.agent_says_session(session)));
    set(cx, ws, pane, PaneStatus { session: Some(session.to_string()), ..agent(state, None) });
}

/// A local Claude Thread reports its working folder and conversation together.
pub(super) fn claude_thread(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, root: &std::path::Path, session: &str, state: AgentState) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| {
        terminal.cwd = Some(root.to_owned());
        terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello {
            who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.into()),
        }], cx);
    }));
    pane_says(cx, ws, pane, session, state);
}

/// What a press on an assistant comes to, as a word.
fn decided(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: &str) -> &'static str {
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id, cx));
    kind(&act)
}

fn kind(act: &Act) -> &'static str {
    match act {
        Act::Back => "back",
        Act::Front(_) => "front",
        Act::Resume { .. } => "resume",
        Act::Begin { .. } => "begin",
        Act::Restore { .. } => "restore",
        Act::Allow(_) => "allow",
        Act::Repair { .. } => "repair",
        Act::Refuse(_) => "refuse",
    }
}

/// How many tabs and panes the window has: what a look at the assistants must leave as it found it.
pub(super) fn counts(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (usize, usize) {
    ws.read_with(cx, |ws, _| (ws.tabs.len(), ws.panes.len()))
}

/// The Thread of an assistant is tied to a conversation, as the window ties it once its agent has said the name.
pub(super) fn tie(store: &Store, id: &crate::assistants::id::AssistantId, root: &std::path::Path, agent: &str, conversation: &str) {
    let one = store.read().get(id).cloned().expect("the assistant is kept");
    let cleared = one.check_use("", root).expect("the Project is allowed");
    let who = Identity { host: String::new(), agent: agent.to_string(), account: String::new() };
    opening::remember(store, id, &cleared, &who, conversation).expect("the tie is kept");
}

// MENDED TO THE NEW FACT: a person with no assistant used to have no section at all. The window of this Mac keeps the heading with its plus now, the way to make the first, and no room for rows that are
// not there; still no row, no list in the palette and no agent started.
#[gpui_kit::test]
fn a_person_with_no_assistant_has_only_the_heading_to_make_one_and_no_agent_started(cx: &mut TestAppContext) {
    let (opened, _store) = scene(cx, "none", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let before = counts(cx, &ws);
    let seen = boxes(cx, handle, &ws);
    assert!(rows_of(&seen).is_empty(), "no row for what nobody made: {:?}", rows_of(&seen));
    assert!(seen.contains_key("side-assistants") && seen.contains_key("side-assistants-new"), "the heading and the plus that makes the first are there: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(near(seen["side-assistants"][3], super::assistant_strip::height(0, true)), "and the section is the heading and no more: {:?}", seen["side-assistants"]);
    let (in_use, lines) = ws.read_with(cx, |ws, cx| (ws.assistants_are_in_use(), ws.assistant_lines(cx).len()));
    assert!(!in_use && lines == 0, "no assistant is in use: the list of the palette is not offered");
    assert_eq!(counts(cx, &ws), before, "looking opened no tab and started no agent");
}

// MENDED TO THE NEW FACT: the sheet used to open nothing when it made an assistant. `Create & open` is what the person presses now, and it opens the new assistant's Thread (one more tab and pane, no
// message sent); the agent that is ready and the one Project that the window knows are chosen before the person has touched the sheet.
#[gpui_kit::test]
fn the_sheet_makes_a_personal_assistant_and_one_of_a_project_and_opens_its_thread_with_nothing_sent(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "sheet", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("assistants-sheet");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    let before = counts(cx, &ws);

    // The command that the palette lists opens the sheet, in this window, and nothing is made until it is saved.
    with(cx, handle, &ws, |ws, window, cx| ws.run_command(crate::palette::Command::NewAssistant, window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some()), "the sheet is open");
    assert_eq!(store.read().active().count(), 0, "nothing is made by opening it");
    arrived(cx, handle, "assistant-sheet");
    let chosen = ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.agent.clone(), sheet.fields.folders.clone())));
    assert_eq!(chosen, Some(("claude".to_string(), Vec::new())));
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    with(cx, handle, &ws, |ws, window, cx| {
        let name = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        name.update(cx, |field, cx| field.type_text("Mira", window, cx));
    });
    cx.run_until_parked();
    let typed = ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.name.clone(), sheet.fields.agent.clone())));
    assert_eq!(typed, Some(("Mira".to_string(), "claude".to_string())), "what was typed and chosen is what the sheet holds");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let kept = store.read();
    let mira = kept.active().find(|one| one.name == "Mira").expect("Mira is kept");
    assert!(matches!(mira.scope, Scope::Personal) && mira.talks.agent == "claude", "a personal assistant that talks with the agent that was chosen");
    assert_eq!(mira.allowed.iter().map(|allowed| allowed.root.clone()).collect::<Vec<_>>(), [root.to_string_lossy().to_string()], "allowed in the one Project that was shown, and in no other");
    assert!(mira.bindings.is_empty(), "no conversation is tied before the agent has named its own");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the sheet is gone");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "Create & open opens its Thread: one tab, one pane");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(mira.id.clone()), "and the Thread in front is the assistant's own");

    // One Project's own: the details say so, and the Project is the one that was chosen.
    with(cx, handle, &ws, |ws, window, cx| ws.run_command(crate::palette::Command::NewAssistant, window, cx));
    arrived(cx, handle, "assistant-sheet");
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    with(cx, handle, &ws, |ws, window, cx| {
        let name = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        name.update(cx, |field, cx| field.type_text("Kit", window, cx));
    });
    cx.run_until_parked();
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let kept = store.read();
    let kit = kept.active().find(|one| one.name == "Kit").expect("Kit is kept");
    assert!(matches!(kit.scope, Scope::Project { .. }) && kit.allowed.len() == 1, "an assistant of one Project, allowed in that one");
    assert_eq!(counts(cx, &ws), (before.0 + 2, before.1 + 2), "and its Thread is opened as well");
}

#[gpui_kit::test]
fn a_sheet_that_is_left_gives_the_keyboard_and_the_window_back_as_they_were(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "leave", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(1, window, cx));
    let front = ws.read_with(cx, |ws, _| ws.active);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some()));
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "Esc closes it");
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), front, "the tab in front is the one that was in front");
    assert_eq!(store.read().all().len(), 0, "and nothing was made by looking at the sheet and leaving it");
}

#[gpui_kit::test]
fn the_rows_say_how_each_thread_stands(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "rows", &[(TAB, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let before = boxes(cx, handle, &ws);
    assert!(rows_of(&before).is_empty(), "none made: no row, the heading alone");

    let root = project_folder("assistants-rows");
    let root_text = root.to_string_lossy().to_string();
    let mira = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root_text) }).expect("made");
    store.create(Draft { talks: seat("codex"), ..of_project("Kit", &root_text) }).expect("made");
    tie(&store, &mira, &root, "claude", "conv-1");
    claude_thread(cx, &ws, HELD, &root, "conv-1", AgentState::Working);
    changed(cx, &ws);
    let panes = counts(cx, &ws);

    let after = boxes(cx, handle, &ws);
    let names = rows_of(&after);
    assert!(after.contains_key("side-assistants") && names.contains(&"side-assistant-mira") && names.contains(&"side-assistant-kit"), "a row for each: {names:?}");
    // The rows give the strip their room: the list is as much shorter as the strip is taller than the heading that stood alone, and the foot stays where it was (mended: the strip used to be none before).
    let (strip, list_before, list, foot_before, foot) = (after["side-assistants"], before["side-list"], after["side-list"], before["side-eye"], after["side-eye"]);
    let (alone, with_two) = (super::assistant_strip::height(0, true), super::assistant_strip::height(2, true));
    assert!(near(list_before[3] - list[3], with_two - alone), "the list gave back what the strip grew by: {list_before:?} {list:?}");
    assert!(near(strip[3], with_two), "the strip is as tall as the rule says: {strip:?}");
    assert!(near(foot_before[1], foot[1]) && near(foot_before[0], foot[0]), "the foot stays where it was: {foot_before:?} {foot:?}");
    let (mira_row, kit_row) = (after["side-assistant-mira"], after["side-assistant-kit"]);
    assert!(near(mira_row[3], kit_row[3]) && near(mira_row[2], kit_row[2]), "the rows are alike: {mira_row:?} {kit_row:?}");
    assert_eq!(counts(cx, &ws), panes, "drawing them opened nothing and started no agent");

    // How the Thread stands is read from the pane that holds the conversation, and the order of the rows does not follow it.
    let stands = |cx: &mut TestAppContext, ws: &Entity<Workspace>| -> Vec<(String, Pulse)> {
        ws.read_with(cx, |ws, cx| ws.assistant_lines(cx).into_iter().map(|line| (line.name, line.pulse)).collect())
    };
    assert_eq!(stands(cx, &ws), [("Kit".to_string(), Pulse::Quiet), ("Mira".to_string(), Pulse::Working)], "Mira's agent is at work, Kit has no Thread");
    claude_thread(cx, &ws, HELD, &root, "conv-1", AgentState::Waiting);
    assert_eq!(stands(cx, &ws), [("Kit".to_string(), Pulse::Quiet), ("Mira".to_string(), Pulse::Waiting)], "and a question for the person is said as one");
    let again = boxes(cx, handle, &ws);
    assert_eq!(rows_of(&again), names, "the rows are the same rows, in the same order");
}

#[gpui_kit::test]
fn two_assistants_of_one_name_are_told_apart_by_whose_they_are(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "twins", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("assistants-twins");
    let root_text = root.to_string_lossy().to_string();
    store.create(personal("Mira")).expect("made");
    store.create(of_project("Mira", &root_text)).expect("made");
    changed(cx, &ws);
    let seen = boxes(cx, handle, &ws);
    let names = rows_of(&seen);
    assert_eq!(names.len(), 2, "two rows: {names:?}");
    assert!(names.iter().all(|name| name.starts_with("side-assistant-mira-")), "each named with whose it is, so that a script presses the one it means: {names:?}");
}

#[gpui_kit::test]
fn an_agent_that_is_missing_or_was_renamed_says_the_one_thing_to_do_and_a_press_starts_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "repair", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    // No agent is found: not in the folders (`NoProgramsOnPath`) and not by the shell either, which a window asks about the PATH of the Mac that runs the test. An agent that is installed on that Mac
    // is no part of what this test says, and it said "present" for a `claude` in `/opt/homebrew/bin`.
    found_agents(cx, &ws, &[]);
    let root = project_folder("assistants-repair");
    let root_text = root.to_string_lossy().to_string();
    let missing = store.create(Draft { talks: seat("claude"), ..of_project("Kit", &root_text) }).expect("made");
    let renamed = store.create(Draft { talks: seat("an-agent-that-no-card-has"), ..of_project("Mira", &root_text) }).expect("made");
    changed(cx, &ws);
    let panes = counts(cx, &ws);

    let lines = ws.read_with(cx, |ws, cx| ws.assistant_lines(cx));
    let repair = |name: &str| lines.iter().find(|line| line.name == name).and_then(|line| line.repair.as_ref()).map(|blocked| blocked.next);
    assert_eq!(repair("Kit"), Some(crate::assistants::agent::Next::Install), "an agent that is not here: install it");
    assert_eq!(repair("Mira"), Some(crate::assistants::agent::Next::PickAgent), "an agent that this build has no card for: choose another");

    for id in [&missing, &renamed] {
        let said = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
        match said {
            Act::Repair { words, .. } => assert!(words.starts_with("Kit") || words.starts_with("Mira"), "what is the matter is said with whose it is: {words}"),
            other => panic!("a press on an assistant whose agent cannot be used mends it and opens nothing, not {}", kind(&other)),
        }
    }
    // The press on a row that has the choice of another agent to make opens the sheet for it, and starts nothing.
    let seen = boxes(cx, handle, &ws);
    assert!(seen.contains_key("side-assistant-mira") && seen.contains_key("side-assistant-kit"), "both rows are there: {:?}", rows_of(&seen));
    click(cx, handle, "side-assistant-", "side-assistant-mira");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some()), "the sheet that chooses another agent opened");
    assert_eq!(counts(cx, &ws), panes, "and no Thread opened, no agent started");
}

#[gpui_kit::test]
fn a_put_away_assistant_leaves_the_rows_is_kept_whole_and_comes_back_with_its_name(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "away", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("assistants-away");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(of_project("Mira", &root_text)).expect("made");
    changed(cx, &ws);
    assert_eq!(rows_of(&boxes(cx, handle, &ws)), ["side-assistant-mira"]);

    let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
    with(cx, handle, &ws, |ws, _, cx| ws.archive_assistant(&id, seen, cx));
    assert!(rows_of(&boxes(cx, handle, &ws)).is_empty(), "put away: out of the rows");
    assert!(ws.read_with(cx, |ws, _| ws.assistants_are_in_use()), "but the list still has it, to bring it back");
    assert_eq!(decided(cx, &ws, id.as_str()), "restore", "a pick of it brings it back and opens nothing");
    let away = store.read();
    assert_eq!(away.get(&id).map(|one| one.name.as_str()), Some("Mira"), "kept whole, with its name");

    let revision = away.get(&id).map(|one| one.revision).expect("kept");
    with(cx, handle, &ws, |ws, _, cx| ws.restore_assistant(&id, revision, cx));
    assert_eq!(rows_of(&boxes(cx, handle, &ws)), ["side-assistant-mira"], "back in the rows");
    assert_eq!(counts(cx, &ws), (1, 1), "and none of it opened a Thread");
}

#[gpui_kit::test]
fn restoring_a_taken_name_retries_on_the_original_owner_without_opening_a_thread(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "restore-name", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let before = counts(cx, &ws);
    let owner = store.create(personal("Iris")).unwrap();
    store.archive(&owner, 1).unwrap();
    let other = store.create(personal("Iris")).unwrap();
    store.rename(&other, "Ochre", 1).unwrap();
    changed(cx, &ws);

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_list(window, cx));
    cx.run_until_parked();
    cx.simulate_input(handle, "Iris");
    cx.run_until_parked();
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.palette.is_some()));
    cx.simulate_input(handle, "Ochre");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert!(!store.read().get(&owner).unwrap().is_active());
    cx.simulate_keystrokes(handle, "cmd-a");
    cx.simulate_input(handle, "Indigo");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();

    let after = store.read();
    assert_eq!(after.get(&owner).unwrap().name, "Indigo");
    assert!(after.get(&owner).unwrap().is_active());
    assert_eq!(after.get(&other).unwrap().name, "Ochre");
    assert_eq!(counts(cx, &ws), before);
}

#[gpui_kit::test]
fn an_assistant_that_is_allowed_in_no_project_asks_for_one_and_a_stale_sheet_is_refused(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "allow", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = store.create(personal("Wren")).expect("made");
    changed(cx, &ws);
    // MENDED: the press used to open the sheet, where one was allowed among everything else. It opens the card that asks which Project, and nothing is allowed until the person says so.
    assert_eq!(decided(cx, &ws, id.as_str()), "allow", "a personal assistant works in the Projects that are allowed to it: with none, the card asks which one");

    // A sheet that was opened, and an assistant that was changed from somewhere else meanwhile: the save is refused and nothing of the other change is lost.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
    store.archive(&id, seen).expect("put away from another window");
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    let fault = ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().and_then(|sheet| sheet.fault.clone()));
    assert!(fault.is_some(), "the save said no, in words, and the sheet stays");
    assert!(store.read().get(&id).is_some_and(|one| !one.is_active()), "what the other window did is still done");
}

#[gpui_kit::test]
fn three_providers_begin_once_and_after_a_restart_go_back_to_their_conversation_or_say_they_cannot(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let root = project_folder("assistants-three");
    let root_text = root.to_string_lossy().to_string();
    let file = place("three");
    let (keys, ids) = {
        let (opened, store) = {
            let opened = open(cx, &[(TAB, "one")], false);
            let store = store_at(&file);
            cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
            (opened, store)
        };
        let (_guard, _handle, ws, _clock) = opened;
        let keys = ws.read_with(cx, |ws, _| three_agents(ws));
        assert_eq!(keys.len(), 3, "the catalogue has three agents that a Thread can be started with: {keys:?}");
        found_agents(cx, &ws, &keys);
        let mut ids = Vec::new();
        for key in &keys {
            let name = format!("Helper {key}");
            ids.push(store.create(Draft { talks: seat(key), ..of_project(&name, &root_text) }).expect("made"));
        }
        changed(cx, &ws);
        let panes = counts(cx, &ws);
        for (key, id) in keys.iter().zip(&ids) {
            let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
            let said = kind(&act);
            let Act::Begin { entry, talks, cleared, .. } = act else { panic!("the first press begins a Thread of {key}, not {said}") };
            assert_eq!(talks.agent, *key, "with the agent it talks with and no other");
            assert_eq!(vendors::by_name(&entry.name).map(|vendor| vendor.spec().key), Some(*key), "and that agent's own way of starting a Thread");
            let same = |a: &std::path::Path, b: &std::path::Path| a.canonicalize().unwrap_or(a.to_path_buf()) == b.canonicalize().unwrap_or(b.to_path_buf());
            assert!(same(&cleared.folder, &root), "in the Project it is allowed in: {:?}", cleared.folder);
            // The agent said its conversation: the assistant is tied to it, once.
            tie(&store, id, &root, key, &format!("conv-{key}"));
        }
        assert_eq!(counts(cx, &ws), panes, "deciding began no Thread: nothing was started to find out");
        (keys, ids)
    };

    // The app was closed and opened again: a new window, the same file.
    let (opened, _store) = {
        let opened = open(cx, &[(TAB, "one")], false);
        let store = store_at(&file);
        cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
        (opened, store)
    };
    let (_guard, _handle, ws, _clock) = opened;
    found_agents(cx, &ws, &keys);
    changed(cx, &ws);
    let panes = counts(cx, &ws);
    let mut resumed = 0;
    for (key, id) in keys.iter().zip(&ids) {
        let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
        match act {
            Act::Resume { past, name, .. } => {
                resumed += 1;
                assert_eq!(past.id, format!("conv-{key}"), "it goes back to the conversation its tie names, not to another and not to a new one");
                assert!(name.contains(key), "{name}");
            }
            // An agent that cannot go back says so, and the person chooses to start over (the tie ends and nothing is carried over): it never begins anew by itself.
            Act::Refuse(words) => assert!(words.contains(&format!("Helper {key}")), "what cannot be done is said with whose it is: {words}"),
            Act::Repair { words, .. } => assert!(words.contains(&format!("Helper {key}")), "{words}"),
            other => panic!("after a restart {key} goes back to its conversation or says it cannot, not {}", kind(&other)),
        }
    }
    assert!(resumed >= 1, "at least one of the three agents goes back to its conversation");
    assert_eq!(counts(cx, &ws), panes, "and still nothing was started");
}

// An agent that the person wrote as an entry of their own (an `[[acp_agent]]` with the name of a card) is the agent: an assistant that talks with it goes back to its conversation by that entry, and the
// adapter of the card (a package that `npx` fetches from a registry) is not run in its place. The program is a stand-in of the test's own at an explicit path and nothing is started: what is read is the
// decision, and the line that the tab it opens is typed. The stand-in is staged by `stage_windows::program`: the shell script `my-claude` on a Unix, and on a Windows, which has no `stage::executable` and
// takes a file for a program by its ending, the batch file `my-claude.cmd`.
#[gpui_kit::test]
fn an_assistant_that_talks_with_an_agent_the_person_wrote_goes_back_by_that_entry_and_not_by_the_adapter_of_the_card(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "own-back", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let program = crate::testkit::stage_windows::program(&crate::testkit::scratch::fresh("own-agent"), "my-claude", "#!/bin/sh\nexit 0\n", "exit /b 0");
    let other = project_folder("other-project-default");
    let entry = crate::config::AcpAgentConfig {
        name: "Claude Code".into(), command: program.to_string_lossy().into_owned(),
        cwd: Some(other.to_string_lossy().into_owned()), ..Default::default()
    };
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.own_acp = vec![entry]));
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("assistants-own-back");
    let root_text = root.to_string_lossy().to_string();
    let mine = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root_text) }).expect("made");
    let card = store.create(Draft { talks: seat("codex"), ..of_project("Noor", &root_text) }).expect("made");
    tie(&store, &mine, &root, "claude", "conv-mine");
    tie(&store, &card, &root, "codex", "conv-card");
    changed(cx, &ws);
    let want = ws.read_with(cx, |ws, _| ws.assistant_entry("claude").expect("the entry can start a Thread here").start_line().replacen(" -- ", " --resume conv-mine -- ", 1));

    // The entry is the way back, and the only one: its program and the session, and no adapter in the line.
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(mine.as_str(), cx));
    let said = kind(&act);
    let Act::Resume { past, line, .. } = act else { panic!("it goes back to its conversation, not {said}") };
    assert_eq!(past.id, "conv-mine");
    let line = line.expect("an agent that the person wrote goes back by the line that the entry makes");
    // A configured default used to override the selected Project when resuming.
    assert_eq!(past.cwd, root);
    assert!(!line.contains(" --cwd "), "the adapter follows the opened pane");
    assert_eq!(ws.read_with(cx, |ws, _| ws.config.own_acp[0].cwd.clone()), Some(other.to_string_lossy().into_owned()));
    assert_eq!(line, want, "the entry's own start, with the session to load");
    assert!(line.contains(" --resume conv-mine -- ") && !line.contains("npx"), "the entry's program and no package that is fetched: {line}");

    // The doing is the same: the tab that the press opens is typed that line and no other.
    let tabs = counts(cx, &ws).0;
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(mine.as_str(), window, cx);
    });
    assert_eq!(counts(cx, &ws).0, tabs + 1, "its Thread is open in a tab of its own");
    let typed = ws.read_with(cx, |ws, cx| ws.panes[&ws.tabs[ws.active].focused].terminal.read(cx).initial_command().unwrap_or_default().to_string());
    // The window adds the assistant owner (`--assistant ID`) and the tools that it gives a Thread (`--tools LEVEL`, from its config) to a line that starts one: what is read is which program is run, for which assistant and conversation.
    let mut words = typed.trim_end().split(' ');
    let mut kept = Vec::new();
    let mut owner = None;
    while let Some(word) = words.next() {
        if word == "--tools" {
            words.next();
        } else if word == "--assistant" {
            owner = words.next();
        } else {
            kept.push(word);
        }
    }
    assert_eq!(owner, Some(mine.as_str()), "the pane carries the assistant identity for per-bot tool servers");
    assert_eq!(kept.join(" "), want, "what the pane was given to run: the entry's line and no other");

    // An agent that the person did not write goes back as it always did: its card's own way.
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(card.as_str(), cx));
    let said = kind(&act);
    let Act::Resume { past, line, .. } = act else { panic!("it goes back to its conversation, not {said}") };
    assert_eq!((past.id.as_str(), line), ("conv-card", None), "no line of an entry is given for an agent of the card");
}

#[gpui_kit::test]
fn the_press_goes_to_the_thread_that_holds_the_conversation_and_the_same_press_goes_back(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "front", &[(TAB, "one"), (HELD, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("assistants-front");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root_text) }).expect("made");
    tie(&store, &id, &root, "claude", "conv-1");
    claude_thread(cx, &ws, HELD, &root, "conv-1", AgentState::Done);
    changed(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 0);

    // The Thread is open in the other tab: the press brings it to the front, and does not make another.
    let before = counts(cx, &ws);
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    assert!(matches!(act, Act::Front(pane) if pane == HELD), "the open Thread comes to the front, not a second one: {}", kind(&act));
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(id.as_str(), window, cx);
    });
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "its tab is in front");
    assert_eq!(counts(cx, &ws), before, "no second Thread, no agent started");

    // With its Thread in front the same press is the way back to the place before it.
    assert_eq!(decided(cx, &ws, id.as_str()), "back");
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(id.as_str(), window, cx);
    });
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 0, "back where it came from");
}

#[gpui_kit::test]
fn the_window_of_another_computer_has_no_assistants_to_make_or_to_talk_to(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("assistants-remote");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(of_project("Mira", &root_text)).expect("made");
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    changed(cx, &ws);
    let seen = boxes(cx, handle, &ws);
    assert!(rows_of(&seen).is_empty(), "the assistants are this Mac's: no row in another Computer's window");
    assert!(!seen.contains_key("side-assistants"), "and no heading that would make one there: {:?}", seen.keys().collect::<Vec<_>>());
    assert_eq!(decided(cx, &ws, id.as_str()), "refuse", "and a press that reaches one is refused in words");
    assert!(!ws.read_with(cx, |ws, _| ws.assistants_are_in_use()), "the list is not offered there");
}
