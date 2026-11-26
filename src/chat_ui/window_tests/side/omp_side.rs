//! The side of omp, in a window (b2428). omp answers a side question itself (`btw`), so each door of `Ask on the side` (the key, `/side`, `/btw`, `Move to side`) opens the panel of that
//! question over the Thread, and none of them starts a program or copies a session file: no pane is made for it, the Thread may be at work, and what is asked goes to omp and never into the
//! Thread. What the panel shows is in `btw_panel.rs`; here is what the doors do for omp, and that a card of a fork that is open is put out of sight by it.

use super::*;
use crate::chat::Input;

const QUESTION: &str = "which file starts it?";

/// A Thread of omp, asked something and answered, in a window that has a way to start a side, which no door may use for omp.
pub(super) fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name omp -- omp --mode rpc");
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: work_folder(), ready: true, session: Some("s1".into()) }], cx);
        });
    });
    (guard, handle, terminal, view, standing)
}

fn btw_is_open(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).btw_is_open())
}

fn side_is_open(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).side_is_open())
}

fn asks(said: &[Input]) -> Vec<&Input> {
    said.iter().filter(|input| matches!(input, Input::Btw { .. })).collect()
}

#[gpui_kit::test]
fn the_key_opens_the_panel_of_omp_and_no_program_is_started_and_no_session_is_copied_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = omp_thread(cx);
    forget_told();
    assert!(open(cx, handle, &view), "omp has a side question of its own");
    assert!(btw_is_open(cx, &view), "its card is the panel of that question");
    // MENDED to the new fact (b2428): the panel is the Thread's side, and every door that asks whether there is one means it; what is absent is the card of a fork.
    assert!(side_is_open(cx, &view), "the panel is the Thread's side");
    assert_eq!(phase(cx, &view), None, "no card of a fork");
    assert!(standing.borrow().lines.is_empty() && standing.borrow().side.is_none(), "no program was started for it: {:?}", standing.borrow().lines);
    assert!(said_so().contains(&Input::ReadBtw), "omp is asked for the topics it keeps when the panel opens: {:?}", said_so());
    assert!(asks(&said_so()).is_empty(), "and nothing was asked yet: {:?}", said_so());
}

#[gpui_kit::test]
fn a_question_asked_while_the_thread_is_at_work_goes_to_omp_and_the_thread_is_left_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = omp_thread(cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and the lexer?"), Event::Started, Event::Working { doing: None, secs: 0 }, Event::Said { text: "The lexer reads the".into(), fresh: true }], cx)
        })
    });
    assert!(cx.update(|cx| terminal.read(cx).chat().expect("a conversation").working.is_some()), "the Thread is at work");
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    assert!(open(cx, handle, &view), "a Thread at work may be asked: that is what the side is for");
    let asked = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_beside(QUESTION, window, cx))).expect("the window is open");
    assert_eq!(asked, Ok(()));
    let said = said_so();
    assert_eq!(asks(&said), [&Input::Btw { question: QUESTION.into(), topic: None }], "the question goes to omp, as one that begins a topic: {said:?}");
    assert!(said.iter().all(|input| !matches!(input, Input::Say { .. })), "nothing is said to the model: {said:?}");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "the Thread has neither the question nor an answer, and its reply goes on");
    assert!(cx.update(|cx| terminal.read(cx).chat().expect("a conversation").working.is_some()), "and the turn was not stopped");
    assert!(standing.borrow().lines.is_empty(), "no program was started: {:?}", standing.borrow().lines);
}

#[gpui_kit::test]
fn a_line_that_waits_is_moved_to_the_side_of_omp_and_asked_in_the_panel_and_leaves_the_queue(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = omp_thread(cx);
    let line = "and then check the docs";
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("run the tests"), Event::Started, Event::User { text: line.into(), queued: true, files: Vec::new() }], cx)
        })
    });
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.queue_to_side(0, line.into(), window, cx))).expect("the window is open");
    assert!(btw_is_open(cx, &view), "the panel opened");
    let said = said_so();
    assert_eq!(asks(&said), [&Input::Btw { question: line.into(), topic: None }], "the line's words are the question: {said:?}");
    assert!(said.iter().any(|input| matches!(input, Input::Unqueue { at: 0, text } if text == line)), "the program was told to let the line go: {said:?}");
    assert!(standing.borrow().lines.is_empty(), "no program was started: {:?}", standing.borrow().lines);
}

#[gpui_kit::test]
fn a_thread_of_omp_that_cannot_fork_and_has_no_session_or_folder_is_asked_all_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, false);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name omp -- omp --mode rpc");
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: "/a/folder/that/is/not/there".into(), ready: true, session: None }, Event::Forkable { can: false }], cx);
        })
    });
    assert!(cx.update(|cx| view.read(cx).side_in_reach(cx)), "the doors show: a fork needs all of these, and omp's side question needs none");
    assert_eq!(cx.update(|cx| view.read(cx).side_refusal(cx)), None);
    assert!(open(cx, handle, &view));
    assert!(btw_is_open(cx, &view));
    assert!(standing.borrow().lines.is_empty());
}

#[gpui_kit::test]
fn a_thread_of_omp_that_is_still_loading_has_no_side_yet_and_nothing_opens(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = omp_thread(cx);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Loading { total: 40 }], cx)));
    assert!(!cx.update(|cx| view.read(cx).side_in_reach(cx)), "the doors are hidden while the session is being told again");
    assert!(cx.update(|cx| view.read(cx).side_refusal(cx)).is_some(), "and the key says why");
    forget_told();
    assert!(!open(cx, handle, &view));
    assert!(!btw_is_open(cx, &view) && !side_is_open(cx, &view));
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert!(standing.borrow().lines.is_empty());
}

#[gpui_kit::test]
fn a_card_of_a_fork_that_is_open_when_the_agent_turns_out_to_be_omp_is_put_out_of_sight_by_the_panel(cx: &mut TestAppContext) {
    // A pane whose agent was another one when the card was opened and is omp now: the two cards stand in one place, so one at a time.
    let (_guard, handle, terminal, view, _standing) = thread(cx, true);
    assert!(open(cx, handle, &view), "the Thread of the first agent has a fork");
    assert!(phase(cx, &view).is_some());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name omp -- omp --mode rpc");
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: work_folder(), ready: true, session: Some("s1".into()) }], cx);
        })
    });
    let asked = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_beside(QUESTION, window, cx))).expect("the window is open");
    assert_eq!(asked, Ok(()));
    assert!(btw_is_open(cx, &view), "the panel is the one that is in the place");
    assert!(cx.update(|cx| view.read(cx).side_is_hidden()), "the card of the fork is kept, out of sight");
}
