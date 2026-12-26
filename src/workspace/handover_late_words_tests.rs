//! Words handed to an assistant's Thread (`handover_card.rs`): they wait for the Thread to be up, and the person may have gone on to write in another pane or tab by then. The words are in the field of
//! the assistant's Thread all the same, and the keyboard stays where the person put it; where the person stayed, the Thread that has the words has the keyboard too. A real window of GPUI's test
//! platform with stand-in panes; the assistant's Thread is one that is open, so no agent is started.

use super::assistants_tests::{changed, found_agents, pane_says, project_folder, scene, tie, with};
use super::profile_tab::NoProgramsOnPath;
use super::sidebar_hide_tests::settle;
use super::tab_list_rows_tests::Opened;
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::record::Draft;
use crate::chat::Event;
use crate::chat_ui::Handing;
use crate::testkit::assistants::{of_project, seat};
use crate::testkit::steps;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const SOURCE: PaneId = 9766;
const HELD: PaneId = 9767;

fn handing(id: &AssistantId, words: &str) -> Handing {
    Handing {
        assistant: id.as_str().to_string(),
        words: words.to_string(),
        selection: String::new(),
        files: Vec::new(),
        repeats: Vec::new(),
        typed: "@Mira".to_string(),
        at: 0,
        draft: format!("@Mira {words}"),
    }
}

/// A window with a Thread (`SOURCE`) that Mira is named in, and Mira's own Thread (`HELD`) in the tab beside, open and up: what a session of Mira's conversation tells it makes it one.
fn world(cx: &mut TestAppContext, tag: &str) -> (Opened, AssistantId) {
    let (opened, store) = scene(cx, tag, &[(SOURCE, "one"), (HELD, "two")]);
    let ws = opened.2.clone();
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder(&format!("late-words-{tag}"));
    for pane in [SOURCE, HELD] {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        let folder = root.clone();
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(folder)));
    }
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("made");
    tie(&store, &id, &root, "claude", "conv-1");
    let hello = Event::Hello { who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("conv-1".into()) };
    let terminal = cx.update(|cx| ws.read(cx).panes[&HELD].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello], cx)));
    pane_says(cx, &ws, HELD, "conv-1", AgentState::Done);
    changed(cx, &ws);
    steps::settle(cx, opened.1);
    assert!(cx.update(|cx| ws.read(cx).panes[&HELD].shows_chat()), "Mira's Thread is up");
    (opened, id)
}

/// What is written in the field of the Thread of `pane`.
fn draft_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    let chat = ws.read_with(cx, |ws, _| ws.panes[&pane].chat.clone()).expect("the pane has a Thread");
    cx.update(|cx| chat.read(cx).draft(cx))
}

/// Whether the keyboard is in the pane.
fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) -> bool {
    with(cx, handle, ws, |ws, window, cx| ws.panes[&pane].holds_keyboard(window, cx))
}

#[gpui_kit::test]
fn words_that_come_when_the_person_stayed_are_in_the_field_of_the_thread_that_has_the_keyboard(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, id) = world(cx, "stayed");
    let (_guard, handle, ws, _clock) = opened;
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, handing(&id, "check this"), window, cx));
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();

    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "the Thread of the assistant is in front");
    assert!(draft_of(cx, &ws, HELD).contains("check this"), "the words are in its field: {:?}", draft_of(cx, &ws, HELD));
    assert!(has_the_keyboard(cx, handle, &ws, HELD), "and the person who stayed writes there");
}

#[gpui_kit::test]
fn words_that_come_after_the_person_went_back_are_in_the_field_and_the_keyboard_stays_where_the_person_went(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, id) = world(cx, "late");
    let (_guard, handle, ws, _clock) = opened;
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, handing(&id, "check this"), window, cx));
    // The press, and the person goes back to the first tab before the words are put in the field of the Thread that they were handed to.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.confirm_handover(window, cx);
        ws.select_tab_at(0, window, cx);
    });
    settle(cx);
    cx.run_until_parked();

    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 0, "the person is where they went");
    assert!(draft_of(cx, &ws, HELD).contains("check this"), "the words are in the field of the assistant's Thread all the same: {:?}", draft_of(cx, &ws, HELD));
    assert!(has_the_keyboard(cx, handle, &ws, SOURCE), "and the keyboard is in the pane that the person went to");
    assert!(!has_the_keyboard(cx, handle, &ws, HELD), "it was not taken into the Thread that the words came to");
}
