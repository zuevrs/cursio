//! What Archive does to the background commands of a Thread (`session_stop.rs`, `ChatView::stop_background_commands`), in a window of GPUI's test platform: the pane in front is a
//! Thread that told what an agent tells (nothing real runs, and what the Thread would say to its program is recorded where it would be sent), it has left commands going, and the
//! session is put away by the way the test names. What the Thread was asked to stop and what the line says are read. Where nothing is going, or the agent gave no way to stop it,
//! nothing is asked and nothing is claimed; a session that is not the Thread's is not touched.

use super::session_archive_tests::{key, panel, past, settle};
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::{Event, Input};
use crate::chat_ui::ChatView;
use crate::running::{Left, StopState};
use gpui_kit::{Entity, TestAppContext};

const FOLDER: &str = "/w/archive-stops";
const AGENT: &str = "Claude Code";

fn program(pid: i32, stop: StopState) -> Left {
    Left { pid, name: format!("npm run dev {pid}"), folder: Some(FOLDER.into()), since: 1_700_000_000 + pid as u64, tail: Vec::new(), stop }
}

fn task(id: &str, can_stop: bool) -> Subagent {
    Subagent {
        id: id.into(),
        description: format!("Serve the docs {id}"),
        detached: true,
        task_type: Some("shell".into()),
        can_stop,
        status: AgentStatus::Running,
        ..Default::default()
    }
}

/// The pane in front tells what an agent's program tells when it is up in the session `id` and has left `programs` and `tasks` going, and the window is left to take it in.
fn the_thread_has_left(cx: &mut TestAppContext, view: &Entity<Workspace>, id: &str, programs: Vec<Left>, tasks: Vec<Subagent>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[ws.active].focused;
            let terminal = ws.panes[&pane].terminal.clone();
            let hello = Event::Hello { who: AGENT.into(), cwd: FOLDER.into(), ready: true, session: Some(id.into()) };
            let heard = [Event::Reset, hello, Event::Running { items: programs }, Event::Subagents { items: tasks }];
            terminal.update(cx, |terminal, cx| terminal.hears(&heard, cx));
        })
    });
    cx.run_until_parked();
}

/// What the window tells the person in a line at the foot (`WorkspaceEvent::Tell`), from now on.
fn told_from_now_on(cx: &mut TestAppContext, view: &Entity<Workspace>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

type Opened = (crate::probe::WindowGuard, Entity<Workspace>, Vec<sessions::Past>, std::rc::Rc<std::cell::RefCell<Vec<String>>>);

/// A window whose pane in front is the Thread of the session `stop-1` (the first of two in the list), and the line that tells go to the sink that is given back.
fn a_thread_in_the_list(cx: &mut TestAppContext, programs: Vec<Left>, tasks: Vec<Subagent>) -> Opened {
    let list = vec![past("stop-1", "Serve the docs", 30), past("stop-2", "Write the changelog", 90)];
    let (guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    the_thread_has_left(cx, &view, "stop-1", programs, tasks);
    let told = told_from_now_on(cx, &view);
    ChatView::forget_told();
    (guard, view, list, told)
}

/// What the Threads were asked to stop since `forget_told`, and none of what else they may say to their agents meanwhile.
fn stops() -> Vec<Input> {
    ChatView::said_so().into_iter().filter(|input| matches!(input, Input::StopRun { .. } | Input::StopTask { .. })).collect()
}

#[gpui_kit::test]
fn archiving_a_thread_asks_each_background_command_to_stop_and_the_line_says_how_many(cx: &mut TestAppContext) {
    // A window test has no session server: the link counts as up, so that what a Thread says to its program is sent, and counted where it is.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, view, _list, told) = a_thread_in_the_list(cx, vec![program(4101, StopState::Running)], vec![task("bx1", true)]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.archive_open_session(true, cx)));
    cx.run_until_parked();
    match stops().as_slice() {
        [Input::StopRun { pid: 4101 }, Input::StopTask { id }] if id == "bx1" => {}
        other => panic!("the program and the task were asked to stop, each as its own Stop asks, and nothing more: {other:?}"),
    }
    let said = told.borrow().clone();
    assert_eq!(said, [super::super::session_stop::with_stopped(tr!(ARCHIVED), 2)], "one line says it was put away and how many commands were stopped");
    assert!(said[0].contains('2'), "{said:?}");
}

#[gpui_kit::test]
fn a_thread_with_nothing_going_asks_nothing_and_claims_nothing(cx: &mut TestAppContext) {
    // A window test has no session server: the link counts as up, so that what a Thread says to its program is sent, and counted where it is.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, view, _list, told) = a_thread_in_the_list(cx, Vec::new(), Vec::new());
    cx.update(|cx| view.update(cx, |ws, cx| ws.archive_open_session(true, cx)));
    cx.run_until_parked();
    assert!(stops().is_empty(), "nothing to stop, nothing asked: {:?}", stops());
    assert_eq!(told.borrow().as_slice(), [tr!(ARCHIVED).to_string()], "the line is the one an Archive always had");
}

#[gpui_kit::test]
fn what_the_agent_gave_no_way_to_stop_and_what_was_asked_already_is_left_alone_and_not_counted(cx: &mut TestAppContext) {
    // A window test has no session server: the link counts as up, so that what a Thread says to its program is sent, and counted where it is.
    let _link = crate::terminal::pretend_link_up();
    let programs = vec![program(4102, StopState::Asked), program(4103, StopState::Stuck)];
    let (_guard, view, _list, told) = a_thread_in_the_list(cx, programs, vec![task("wf9", false)]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.archive_open_session(true, cx)));
    cx.run_until_parked();
    assert!(stops().is_empty(), "a task with no Stop of its own, a program that was asked, and one that did not end when it was asked, are not asked again: {:?}", stops());
    assert_eq!(told.borrow().as_slice(), [tr!(ARCHIVED).to_string()], "and the line claims nothing of them");
}

#[gpui_kit::test]
fn putting_away_another_session_leaves_the_commands_of_the_thread_going(cx: &mut TestAppContext) {
    // A window test has no session server: the link counts as up, so that what a Thread says to its program is sent, and counted where it is.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, view, list, told) = a_thread_in_the_list(cx, vec![program(4101, StopState::Running)], vec![task("bx1", true)]);
    cx.update(|cx| view.update(cx, |ws, cx| ws.set_session_archived(&key(&list[1]), true, cx)));
    cx.run_until_parked();
    assert!(stops().is_empty(), "the Thread is in the other session: {:?}", stops());
    assert_eq!(told.borrow().as_slice(), [tr!(ARCHIVED).to_string()]);
}

#[gpui_kit::test]
fn a_press_that_puts_several_sessions_away_stops_the_commands_of_the_threads_among_them_and_says_the_count_once(cx: &mut TestAppContext) {
    // A window test has no session server: the link counts as up, so that what a Thread says to its program is sent, and counted where it is.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, view, list, told) = a_thread_in_the_list(cx, vec![program(4101, StopState::Running), program(4104, StopState::Running)], Vec::new());
    let keys = vec![key(&list[0]), key(&list[1])];
    cx.update(|cx| view.update(cx, |ws, cx| ws.archive_sessions(keys, cx)));
    cx.run_until_parked();
    assert!(matches!(stops().as_slice(), [Input::StopRun { pid: 4101 }, Input::StopRun { pid: 4104 }]), "both programs of the Thread: {:?}", stops());
    assert_eq!(told.borrow().as_slice(), [super::super::session_stop::with_stopped(&super::super::session_bulk::archived_words(2), 2)], "one line for the press");
}
