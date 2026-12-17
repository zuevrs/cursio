//! Help with a connection that does not work, in the window (`workspace/connection_help.rs`): what a Thread shows of its connection, who could be asked about it, and the one private Thread
//! that is made for the asking. Window tests: the Thread is made by the real code of a new Thread and is read from the pane that was made. The program in it is a stand-in (`sh -c true`) and
//! no agent is started, nor is any asked: what these tests look at is the line, the folder, the field and the tabs. No program is looked for on any path (`NoProgramsOnPath`).

use super::profile_tab::NoProgramsOnPath;
use super::thread_scratch_tests::{folder_of, thread_in, window_with};
use super::*;
use crate::chat::Event;
use crate::connection_help::case::{Account, Machine};
use crate::connection_help::offer::{Recipient, Unavailable};
use crate::connection_help::sheet::Prepared;
use crate::connection_help::steps::Standing;
use crate::connection_help::trouble::{Decision, Seen};
use crate::thread_scratch as scratch;
use crate::vendors::VendorId;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

const REPORT: &str = "Cursio: 9.9.9\nSystem: testos x86_64\nProblem: the agent's program is not on this computer";

/// The line of a help Thread as the sheet read it, with a stand-in where the agent would be.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" --tools none --approve ask -- sh -c true";

fn prepared(line: Result<String, Unavailable>) -> Prepared {
    Prepared { recipient: Recipient { key: "codex".to_string(), name: "Codex".to_string(), account: Account::InUse, line }, text: REPORT.to_string(), about: Machine::ThisComputer }
}

/// A press on `Prepare a draft`, as the window carries it out: the tab that was made, or why none was.
fn start(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, prepared: &Prepared, origin: Option<PaneId>) -> Result<PaneId, Unavailable> {
    let made = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.help_start(prepared, origin, window, cx))).expect("the window is open");
    cx.run_until_parked();
    made
}

/// What the program of a pane tells next, as the window hears it.
fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: Vec<Event>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

/// The words in the field of the Thread of a pane, as the person would see them: None where the pane has no Thread view.
fn draft_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes.get(&pane).and_then(|held| held.chat.clone()).map(|chat| chat.read(cx).draft(cx)))
}

fn tabs_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.len())
}

/// How many folders the scratch root holds: the folders that Threads without a project were given.
fn scratch_folders() -> usize {
    std::fs::read_dir(scratch::root()).map(|dir| dir.count()).unwrap_or(0)
}

fn failed_start() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Codex".to_string(), cwd: "/w".to_string(), ready: false, session: Some("s-1".to_string()) },
        Event::Note { text: "no session: it stopped before it was up".to_string(), bad: true },
        Event::Over,
    ]
}

fn up(who: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.to_string(), cwd: "/w".to_string(), ready: true, session: Some("s-1".to_string()) }]
}

#[gpui_kit::test]
fn the_help_thread_is_a_tab_of_its_own_in_an_empty_folder_with_the_report_in_its_field_and_nothing_sent(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let theirs = vec![(VendorId::Codex, PathBuf::from("/their/own/folder"))];
    workspace.update(cx, |ws, _| ws.added_folders = theirs.clone());
    let tabs = tabs_of(cx, &workspace);
    let pane = start(cx, handle, &workspace, &prepared(Ok(STAND_IN.to_string())), None).expect("a Thread was made");
    assert_eq!(tabs_of(cx, &workspace), tabs + 1, "a tab of its own");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs[ws.active].focused), pane, "and the one in front");
    let folder = folder_of(cx, &workspace, pane).expect("it works in a folder");
    assert!(folder.starts_with(scratch::root()), "a folder that was made for it, not a project of the person's: {folder:?}");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "and it is empty: nothing of the person's is in it");
    // The report is in the field, as written, and nothing was said to the agent.
    let draft = draft_of(cx, &workspace, pane).expect("the Thread has its field");
    assert_eq!(draft.trim(), REPORT, "what the person saw is what is in the field");
    let said = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.items.iter().filter(|item| matches!(item, crate::chat::Item::User { .. })).count()));
    assert_eq!(said, Some(0), "no message was sent: the agent is asked only when the person presses Send");
    // The line keeps it to answering: none of Cursio's tools, every request for leave put to the person, and none of the folders that the person added for their own Threads.
    let line = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat_command().map(str::to_string)).expect("the Thread was started with a line");
    assert!(line.contains(" --tools none ") && line.contains(" --approve ask "), "{line}");
    assert!(!line.contains("--add-dir") && !line.contains("--tools panes"), "{line}");
    // The line is run and not left at the prompt of the tab's shell: the Return at its end is what starts the Thread.
    let typed = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).initial_command().map(str::to_string)).expect("the tab began with a line");
    assert!(typed.ends_with('\r') && typed.contains(" --tools none "), "{typed:?}");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.added_folders.clone()), theirs, "the folders are the person's and wait for their next Thread");
}

#[gpui_kit::test]
fn a_second_press_for_the_same_trouble_goes_to_the_thread_that_is_there_and_another_trouble_has_its_own(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let again = prepared(Ok(STAND_IN.to_string()));
    let first = start(cx, handle, &workspace, &again, None).expect("a Thread was made");
    let (tabs, folders) = (tabs_of(cx, &workspace), scratch_folders());
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_thread_of("codex", None)), Some(first), "the Thread is kept for this agent and this trouble");
    for press in 0..3 {
        assert_eq!(start(cx, handle, &workspace, &again, None), Ok(first), "press {press} goes to the Thread that is there");
    }
    assert_eq!((tabs_of(cx, &workspace), scratch_folders()), (tabs, folders), "no tab and no folder was made by the repeated presses");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_thread_count()), 1);
    // The trouble of another Thread is another help Thread.
    let origin = workspace.read_with(cx, |ws, _| ws.tabs[0].focused);
    let other = start(cx, handle, &workspace, &again, Some(origin)).expect("a Thread was made");
    assert_ne!(other, first);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_thread_of("codex", Some(origin))), Some(other));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_thread_count()), 2);
    // A help Thread that was closed is not the one that is gone to: the press makes a new one.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(first, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let new = start(cx, handle, &workspace, &again, None).expect("a Thread was made");
    assert_ne!(new, first);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_thread_count()), 2);
}

#[gpui_kit::test]
fn nothing_is_made_where_the_thread_would_not_be_on_this_computer_or_cannot_be_kept_private(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let (tabs, folders) = (tabs_of(cx, &workspace), scratch_folders());
    for why in [Unavailable::Terminal, Unavailable::Unreadable] {
        assert_eq!(start(cx, handle, &workspace, &prepared(Err(why)), None), Err(why), "a line that cannot be made private makes no Thread");
    }
    workspace.update(cx, |ws, _| ws.machine = Some("studio".to_string()));
    assert_eq!(start(cx, handle, &workspace, &prepared(Ok(STAND_IN.to_string())), None), Err(Unavailable::NotHere), "a Thread that would not be on this computer is not made");
    assert_eq!((tabs_of(cx, &workspace), scratch_folders()), (tabs, folders), "neither a tab nor a folder was made");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_thread_count()), 0);
}

#[gpui_kit::test]
fn the_thread_that_has_the_trouble_keeps_its_draft_and_its_tab_when_a_help_thread_is_made(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let original = thread_in(cx, handle, &workspace, None);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let chat = ws.panes[&original].chat.clone().expect("the Thread has its view");
            chat.update(cx, |chat, cx| chat.add_text("my own words, not sent", window, cx));
        })
    })
    .expect("the window is open");
    let before = draft_of(cx, &workspace, original).expect("a field");
    let help = start(cx, handle, &workspace, &prepared(Ok(STAND_IN.to_string())), Some(original)).expect("a Thread was made");
    assert_ne!(help, original);
    assert_eq!(draft_of(cx, &workspace, original), Some(before.clone()), "the words that were being written are where they were");
    assert!(workspace.read_with(cx, |ws, _| ws.panes.contains_key(&original)), "and so is the Thread");
    // The help Thread is closed again: the draft is still there, to go on writing in.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(help, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(draft_of(cx, &workspace, original), Some(before));
}

#[gpui_kit::test]
fn a_window_with_no_agent_that_works_has_the_first_runs_trouble_and_a_thread_that_answers_has_none(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let programs = workspace.read_with(cx, |ws, _| ws.found.clone());
    workspace.update(cx, |ws, _| ws.found.clear());
    let (case, decision) = cx.update(|cx| workspace.read(cx).help_for(None, cx));
    assert_eq!(case.seen, Seen::NoAgent);
    assert_eq!(decision, Decision::Trouble(crate::connection_help::trouble::Trouble::NoAgent));
    // A Thread that is up and answering is nothing to be helped with: a person who asked is told so, and is not told that the agent is disconnected.
    workspace.update(cx, |ws, _| ws.found = programs);
    let pane = thread_in(cx, handle, &workspace, None);
    cx.run_until_parked();
    hear(cx, &workspace, pane, up("Codex"));
    let (case, decision) = cx.update(|cx| workspace.read(cx).help_for(Some(pane), cx));
    assert_eq!(case.seen, Seen::Nothing);
    assert_eq!(decision, Decision::Fine);
    assert!(!cx.update(|cx| workspace.read(cx).help_is_offered(pane, cx)), "nothing on its card or band offers help");
}

#[gpui_kit::test]
fn a_thread_that_did_not_open_is_a_trouble_that_help_is_offered_for_and_it_is_not_asked_again_when_its_own_help_failed(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let pane = thread_in(cx, handle, &workspace, None);
    cx.run_until_parked();
    hear(cx, &workspace, pane, failed_start());
    let (case, decision) = cx.update(|cx| workspace.read(cx).help_for(Some(pane), cx));
    assert!(matches!(case.seen, Seen::SessionFailed(_)), "{:?}", case.seen);
    assert!(matches!(decision, Decision::Trouble(_)), "{decision:?}");
    assert!(cx.update(|cx| workspace.read(cx).help_is_offered(pane, cx)));
    // The help Thread of Codex that was made for it comes up, and nothing is known against Codex yet.
    let help = start(cx, handle, &workspace, &prepared(Ok(STAND_IN.to_string())), Some(pane)).expect("a Thread was made");
    assert!(cx.update(|cx| workspace.read(cx).help_loops(cx)).failed_helpers.is_empty(), "a Thread that is starting did not fail");
    // It does not open either: the next time Codex is not the one to ask.
    hear(cx, &workspace, help, failed_start());
    let loops = cx.update(|cx| workspace.read(cx).help_loops(cx));
    assert_eq!(loops.failed_helpers, vec!["codex".to_string()]);
    // And a Thread that asks is never the Thread that is asked about: its own trouble is not one to ask about again.
    let (asking, _) = cx.update(|cx| workspace.read(cx).help_for(Some(help), cx));
    assert!(asking.help_thread, "the window knows that this Thread is a help Thread");
}

#[gpui_kit::test]
fn an_agent_that_is_up_in_a_thread_of_the_window_is_one_to_ask_and_its_line_is_the_private_one(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(true));
    let none = cx.update(|cx| workspace.read(cx).help_recipients(cx));
    assert!(none.is_empty(), "no agent has said that it is up: {none:?}");
    let pane = thread_in(cx, handle, &workspace, None);
    cx.run_until_parked();
    hear(cx, &workspace, pane, up("Codex"));
    let recipients = cx.update(|cx| workspace.read(cx).help_recipients(cx));
    assert_eq!(recipients.iter().map(|who| who.key.as_str()).collect::<Vec<_>>(), vec!["codex"], "{recipients:?}");
    let line = recipients[0].line.clone().expect("Codex can be asked in a private Thread");
    assert!(line.contains(" --tools none ") && line.contains(" --approve ask "), "{line}");
    // It is the agent's own Thread that ended that is no longer one to ask.
    hear(cx, &workspace, pane, failed_start());
    assert!(cx.update(|cx| workspace.read(cx).help_recipients(cx)).is_empty());
}

#[gpui_kit::test]
fn a_look_again_says_nothing_for_an_agent_that_is_not_listed_and_reads_no_disk_of_this_computer_for_another_one(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, _handle, workspace) = window_with(cx, Some(true));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_look("an-agent-nobody-listed")), Standing::default(), "an agent that is not in the catalogue says nothing");
    // What is on this computer says nothing of another one, which the person may have reached: no disk of this one is read for it.
    workspace.update(cx, |ws, _| ws.machine = Some("studio".to_string()));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.help_look("codex")), Standing::default());
}
