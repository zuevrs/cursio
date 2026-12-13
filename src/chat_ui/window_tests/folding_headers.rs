//! The header of a helper's card and the head of the to-do tray say to a screen reader whether they are open, as the line of a run does (`screen_reader_rows`): the header is a button that
//! has a name, its state follows whether the card is open, and a press turns it. The test platform has no reader, so the window is told that one is reading (`screen_reader::hear`), and
//! what the window offers it is read from the nodes that the test seam keeps. No agent runs: the Thread is told by hand.

use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};
use crate::chat_ui::screen_reader;
use gpui_kit::{ElementId, Role};

/// What a reader is given of a node: its role, its name and whether it says that it is open.
type Found = (Option<Role>, Option<String>, Option<bool>);

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap()
}

/// The nodes of the window whose element is the one that `of` picks, in the order the window keeps them.
fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, of: impl Fn(&ElementId) -> bool) -> Vec<Found> {
    cx.update_window(handle, |_, window, _| {
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .filter(|node| node.path().last().is_some_and(&of))
            .map(|node| (node.role(), node.label().map(str::to_string), node.expanded()))
            .collect::<Vec<_>>()
    })
    .expect("the window is open")
}

/// The name that the header of the one helper card was drawn under (`chat-tool-N`), so that no test hangs on the number of its row.
fn header_probe(boxes: &Boxes) -> String {
    let heads: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-tool-") && !name.starts_with("chat-tool-body-")).collect();
    assert_eq!(heads.len(), 1, "one header for the one helper: {heads:?}");
    heads[0].clone()
}

fn helper_headers(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Found> {
    found(cx, handle, |id| matches!(id, ElementId::NamedInteger(name, _) if name.as_ref() == "subagent"))
}

fn tray_heads(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Found> {
    found(cx, handle, |id| matches!(id, ElementId::Name(name) if name.as_ref() == "chat-todos-toggle"))
}

/// A turn in which the agent started a helper that is still at work, so that its card has a body to open.
fn helper_at_work() -> Vec<Event> {
    vec![
        Event::User { text: "map the repo".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "t1".into(), title: "Map the chat".into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
    ]
}

#[gpui_kit::test]
fn the_header_of_a_helper_is_a_button_with_a_name_whose_state_follows_whether_the_card_is_open(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = screen_reader::hear();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, helper_at_work());
    let header = header_probe(&drawn(cx, handle));
    let shut = helper_headers(cx, handle);
    assert_eq!(shut.len(), 1, "one header for the one helper: {shut:?}");
    let (role, name, open) = shut[0].clone();
    assert_eq!(role, Some(Role::Button), "a reader finds the header as the thing that is pressed");
    assert!(name.as_deref().is_some_and(|name| name.contains("Map the chat")), "it says what the card is: {name:?}");
    assert_eq!(open, Some(false), "a card that is shut says so");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &header)).unwrap();
    drawn(cx, handle);
    assert_eq!(helper_headers(cx, handle).first().map(|node| node.2), Some(Some(true)), "and once it is pressed, that it is open");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &header)).unwrap();
    drawn(cx, handle);
    assert_eq!(helper_headers(cx, handle).first().map(|node| node.2), Some(Some(false)), "and once it is pressed again, that it is shut");
}

#[gpui_kit::test]
fn a_helper_that_has_nothing_to_open_has_no_button_to_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = screen_reader::hear();
    // The call began and ended with nothing under it: no step, no fact, no words, so the card is a line and there is nothing to open.
    let mut told = helper_at_work();
    told.push(Event::ToolEnded { id: "t1".into(), title: "Map the chat".into(), ok: true, details: Vec::new(), stopped: false });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    // The card is drawn (it has its name for the scripts), and a reader is offered no button in it.
    header_probe(&drawn(cx, handle));
    let headers = helper_headers(cx, handle);
    assert!(headers.iter().all(|(role, _, open)| *role != Some(Role::Button) && open.is_none()), "no button and no state where nothing opens: {headers:?}");
}

/// A list of to-dos in which `done` tasks are over, one is at work and one is blocked; the agent is one that keeps such a list, so that the tray is drawn.
fn todos(done: usize) -> Vec<Event> {
    let task = |content: &str, status: TodoStatus, blocker: Option<&str>| Todo { content: content.into(), status, blocker: blocker.map(str::to_string), notes: Vec::new(), details: None };
    let mut tasks: Vec<Todo> = (0..done).map(|at| task(&format!("Step {at}"), TodoStatus::Completed, None)).collect();
    tasks.push(task("Change it", TodoStatus::InProgress, None));
    tasks.push(task("Wait for the build", TodoStatus::Blocked, Some("the build is locked")));
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "port it".into(), queued: false, files: Vec::new() },
        Event::Todos { phases: vec![Phase { name: "Phase 1".into(), tasks }] },
    ]
}

#[gpui_kit::test]
fn the_head_of_the_tray_says_whether_it_is_open_and_its_name_goes_with_the_list(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = screen_reader::hear();
    let (_guard, handle, terminal, view) = chat_window(cx, true, todos(1));
    drawn(cx, handle);
    let shut = tray_heads(cx, handle);
    assert_eq!(shut.len(), 1, "one head for the one tray: {shut:?}");
    let (role, name, open) = shut[0].clone();
    assert_eq!(role, Some(Role::Button));
    assert!(name.as_deref().is_some_and(|name| name.starts_with("Change it")), "the head's own words come first: {name:?}");
    assert_eq!(open, Some(false), "a tray that is shut says so");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-todos-toggle")).unwrap();
    drawn(cx, handle);
    let now = tray_heads(cx, handle);
    assert_eq!(now.first().map(|head| head.2), Some(Some(true)), "and once it is pressed, that it is open");
    // The list goes on while the tray is open: its name says how far it has come, and the tray stays open.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&todos(2)[2..], cx));
        view.update(cx, |view, cx| view.sync(cx));
        drawn_at(window, cx, 860.0);
    })
    .unwrap();
    let later = tray_heads(cx, handle);
    assert_eq!(later.first().map(|head| head.2), Some(Some(true)), "a list that goes on does not shut the tray");
    assert_ne!(later.first().map(|head| head.1.clone()), now.first().map(|head| head.1.clone()), "the name says that one more is done: {now:?} then {later:?}");
}
