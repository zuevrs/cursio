//! The tip of the chain in the foot (`folder > branch`) has one quiet part more where the folder stands on a branch that the agent of the Thread has not worked on (b3382: Cursor's status
//! bar says `The agent hasn't worked on this branch yet` in its branch segment). A Thread whose agent has worked nowhere yet has none (a new Thread is on a branch it has not touched, and
//! that says nothing), nor has one whose agent worked on this very branch, and a branch that the agent worked on earlier is no unworked branch when the folder comes back to it. What the
//! words are is the window's and nothing here pins them: the tip of the unworked branch is the tip that the same branch has once the agent has worked there, and one part more. The memory
//! and the rule are plain data, pinned with no window in `tests/branch_unworked.rs`. No agent runs: the Thread is told by hand.

use super::*;
use crate::chat_ui::branch_chip::WhereNow;
use std::cell::RefCell;
use std::rc::Rc;

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The folder is on `branch`, for the window to say when it is asked.
fn on(now: &Rc<RefCell<WhereNow>>, branch: &str) {
    *now.borrow_mut() = WhereNow { branch: Some(branch.to_string()), worktree: false };
}

/// What the agent says while it works on a message of the person, and what it says when it is done.
fn works(text: &str) -> Vec<Event> {
    vec![Event::User { text: text.into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("Inspecting".into()), secs: 3 }]
}

fn is_done() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]
}

/// The Thread is told `said`, and the window draws a few frames, as it does while the agent works: the Thread looks at its branch in each of them.
fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, said: Vec<Event>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
        drawn_again(window, cx);
    })
    .unwrap();
}

/// The tip of the chain as the Thread has it after a frame drawn with the folder as it is now.
fn tip(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    view.read_with(cx, |view, cx| view.where_tip(cx)).expect("a Thread whose window says where its folder stands has a chain")
}

#[gpui_kit::test]
fn the_tip_of_the_chain_has_one_part_more_on_a_branch_that_the_agent_never_worked_on_and_not_on_one_where_it_worked_or_where_it_has_done_nothing_yet(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello()]);
    let now = Rc::new(RefCell::new(WhereNow::default()));
    on(&now, "main");
    let asked = now.clone();
    view.update(cx, |view, _| view.set_where_source(Rc::new(move |_: &gpui_kit::App| Some(asked.borrow().clone()))));
    // The agent has done nothing: no branch is one that it has not worked on yet, as none is one that it has.
    let new_thread = tip(cx, handle, &view);
    // It works on main: the tip of main is the tip it had.
    tell(cx, handle, &terminal, &view, works("go"));
    assert_eq!(tip(cx, handle, &view), new_thread, "the branch that the agent works on says nothing more");
    tell(cx, handle, &terminal, &view, is_done());
    // Somebody switches the folder to another branch while the Thread stands still: the agent has not worked there.
    on(&now, "feature/x");
    let unworked = tip(cx, handle, &view);
    // It works there now, on a message of the person.
    tell(cx, handle, &terminal, &view, works("and now here"));
    let worked = tip(cx, handle, &view);
    assert_ne!(unworked, worked, "the tip of a branch that the agent has not worked on says more than the tip of it once it has");
    assert!(unworked.starts_with(&worked), "and what it says more is after the rest, one quiet part: {unworked:?} against {worked:?}");
    tell(cx, handle, &terminal, &view, is_done());
    // The folder comes back to main, where the agent worked at first: it is no unworked branch.
    on(&now, "main");
    assert_eq!(tip(cx, handle, &view), new_thread, "a branch that the agent worked on is not one that it has not, when the folder comes back to it");
}

#[gpui_kit::test]
fn a_worktree_has_no_part_more_in_its_tip_whether_the_agent_worked_in_it_or_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello()]);
    // A linked worktree has its own branch that nobody switches under the Thread: its tip says so and has nothing of the work.
    let now = Rc::new(RefCell::new(WhereNow { branch: Some("feature/y".into()), worktree: true }));
    let asked = now.clone();
    view.update(cx, |view, _| view.set_where_source(Rc::new(move |_: &gpui_kit::App| Some(asked.borrow().clone()))));
    let before = tip(cx, handle, &view);
    tell(cx, handle, &terminal, &view, works("in the worktree"));
    assert_eq!(tip(cx, handle, &view), before, "the same words once the agent has worked there");
}