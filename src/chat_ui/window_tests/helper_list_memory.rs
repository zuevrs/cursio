//! What the list of the helpers remembers from one frame to the next (`subagent_list::Hold`). `Clear` takes the ended ones out of the list and keeps their keys, and a helper that works again must not
//! stay out when it ends again; `Stop all` asks once and waits for `Confirm`, and the question belongs to the helpers it was asked about, so that helpers that begin after they ended are not stopped by
//! the press that was meant for them. The Thread is told by hand and no agent runs.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};

const AGENTS: &str = "chat-foot-chip-agents";

/// A helper that the agent can stop by its own session (the unified Cursor Agent), as the roster tells it.
fn helper(id: &str, status: AgentStatus) -> Subagent {
    Subagent {
        id: id.into(),
        agent: "general-purpose".into(),
        source: "cursor".into(),
        description: format!("Look at {id}"),
        task: format!("Look at {id}"),
        status,
        can_stop: true,
        ..Subagent::default()
    }
}

/// A turn at work, and the helpers that the roster says it has.
fn at_work_with(helpers: Vec<Subagent>) -> Vec<Event> {
    vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-list-memory".into()) },
        Event::User { text: "look around".into(), queued: false, files: Vec::new() },
        Event::Subagents { items: helpers },
        Event::Working { doing: Some("Reading".into()), secs: 1 },
    ]
}

/// The roster says `helpers` now, and the view is told, as the window is when the program's news comes.
fn roster_says(cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, helpers: Vec<Subagent>) {
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Subagents { items: helpers }], cx));
    view.update(cx, |view, cx| view.sync(cx));
}

/// One frame, so that what the row over the field does once a frame is done.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
}

/// The ids of the helpers that the list shows among the ended ones, and of those at work.
fn listed(cx: &App, view: &Entity<ChatView>) -> (Vec<String>, Vec<String>) {
    let listing = view.read(cx).sub_listing(cx);
    (listing.recent.iter().map(|entry| entry.sub.clone()).collect(), listing.active.iter().map(|entry| entry.sub.clone()).collect())
}

#[gpui_kit::test]
fn a_helper_that_works_again_after_clear_is_listed_when_it_ends_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with(vec![helper("h-1", AgentStatus::Completed), helper("h-2", AgentStatus::Running)]));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        assert_eq!(listed(cx, &view).0, ["h-1"], "the helper that ended is among the ended");
        view.update(cx, |view, cx| view.clear_recent(cx));
        assert!(listed(cx, &view).0.is_empty(), "Clear took it out of the list");

        // It wakes: it is at work, listed with the others at work.
        roster_says(cx, &terminal, &view, vec![helper("h-1", AgentStatus::Running), helper("h-2", AgentStatus::Running)]);
        one_frame(window, cx, &view);
        assert_eq!(listed(cx, &view).1, ["h-1", "h-2"], "the helper that woke is at work again");

        // And it ends again: it is a helper that ended, and the list says so; what Clear took out once is not kept out for good.
        roster_says(cx, &terminal, &view, vec![helper("h-1", AgentStatus::Completed), helper("h-2", AgentStatus::Running)]);
        one_frame(window, cx, &view);
        assert_eq!(listed(cx, &view).0, ["h-1"], "it ended again, and the list shows it among the ended");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_of_stop_all_that_waits_for_its_confirmation_is_not_the_confirmation_of_helpers_that_began_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with(vec![helper("h-1", AgentStatus::Running)]));
    cx.update_window(handle, |_, window, cx| {
        foot_height::drawn_with_card(window, cx, &view, AGENTS, 860.0);
        forget_told();
        // The first press asks, and stops nothing.
        view.update(cx, |view, cx| view.stop_all_listed(cx));
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "the first press only asks");
        assert!(view.read(cx).subs.confirming.is_some(), "and the question waits for its answer");

        // The helper the question was about ends, and the card stays open with it among the ended.
        roster_says(cx, &terminal, &view, vec![helper("h-1", AgentStatus::Completed)]);
        one_frame(window, cx, &view);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "the card is still open");
        assert!(view.read(cx).subs.confirming.is_none(), "the helper it was asked about is over: nothing waits for an answer");

        // Another begins, in the card that is open: the press that comes is the first of a new question and stops nothing.
        roster_says(cx, &terminal, &view, vec![helper("h-1", AgentStatus::Completed), helper("h-2", AgentStatus::Running)]);
        one_frame(window, cx, &view);
        view.update(cx, |view, cx| view.stop_all_listed(cx));
        assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "one press does not stop a helper that the person was not asked about");

        // The second press is the answer to that question, and stops the helper it was asked about.
        view.update(cx, |view, cx| view.stop_all_listed(cx));
        assert_eq!(said_so(), vec![crate::chat::Input::StopTask { id: "h-2".into() }], "the answer stops it");
    })
    .unwrap();
}
