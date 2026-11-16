//! What the AIR extensions put in the window (`build317_air_extensions_first`): the buttons of the goal's line for an agent that lists what it takes, the prediction of what
//! the person writes next in the empty field (and `Tab`, Escape), and the row of the agent's own record of a failure. Each is read in what the window draws and does, from what a
//! Thread of the agent is told (`Event::Goal`, `Event::Suggestion`, `Event::Failure`); a stand-in session, never a real agent.

use super::*;
use crate::chat::{Choose, Failure, FailureAction, FailureKind, Goal, How, Setting};

/// A Thread of `who` that has done a turn and is at rest, and what it was told after.
fn at_rest(who: &str, more: Vec<Event>) -> Vec<Event> {
    let mut told = vec![
        Event::Hello { who: who.into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 3 },
    ];
    told.extend(more);
    told
}

fn record(id: &str, revision: u64, kind: FailureKind, error: bool, title: &str, details: &str, actions: &[FailureAction]) -> Failure {
    Failure { id: id.into(), revision, kind, error, title: title.into(), details: details.into(), actions: actions.to_vec() }
}

fn goal(status: &str, actions: Option<&[&str]>) -> Event {
    Event::Goal {
        goal: Some(Goal {
            id: "goal".into(),
            objective: "Make the build green".into(),
            status: status.into(),
            actions: actions.map(|listed| listed.iter().map(|action| action.to_string()).collect()),
            ..Goal::default()
        }),
    }
}

/// The window at 760 points, drawn until it settles.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, _view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 760.0)).expect("the window is open")
}

/// The same, with the card of the plan, where the goal's line is, open.
fn drawn_with_goal_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            if !view.strip_open() {
                view.toggle_strip(cx);
            }
        });
        drawn_at(window, cx, 760.0)
    })
    .expect("the window is open")
}

// ---- the buttons of the goal's line

/// One row of the table below: who, what its answer listed (none: omp, which lists nothing), the goal's status, the buttons the line draws.
type Case<'a> = (&'a str, Option<&'a [&'a str]>, &'a str, &'a [&'a str]);

#[gpui_kit::test]
fn the_goals_line_draws_a_button_only_for_an_action_that_the_agent_listed(cx: &mut TestAppContext) {
    let all = ["set", "pause", "resume", "clear"];
    let cases: [Case<'_>; 5] = [
        ("Codex", Some(&all), "active", &["chat-goal-pause", "chat-goal-clear"]),
        ("Codex", Some(&all), "paused", &["chat-goal-resume", "chat-goal-clear"]),
        ("Claude Code", Some(&["set", "clear"]), "active", &["chat-goal-clear"]),
        ("Claude Code", Some(&["set", "clear"]), "paused", &["chat-goal-clear"]),
        ("omp", None, "active", &["chat-goal-pause", "chat-goal-clear"]),
    ];
    for (who, actions, status, want) in cases {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, at_rest(who, vec![goal(status, actions)]));
        let boxes = drawn_with_goal_card(cx, handle, &view);
        assert!(boxes.contains_key("chat-goal-line"), "{who} {status}: the goal's line is the first of the card: {:?}", names_with(&boxes, "chat-"));
        for name in ["chat-goal-pause", "chat-goal-resume", "chat-goal-clear"] {
            assert_eq!(boxes.contains_key(name), want.contains(&name), "{who} {status}: {name} among {:?}", names_with(&boxes, "chat-goal"));
        }
    }
}

// ---- the agent's own record of a failure

fn buttons(boxes: &Boxes) -> Vec<&'static str> {
    ["chat-failure-retry", "chat-failure-sign-in", "chat-failure-new-thread"].into_iter().filter(|name| boxes.contains_key(*name)).collect()
}

/// A Thread of `who` at rest with this record of a failure in it, drawn, and its window let go of: a window holds the lock that every other window waits for until it is dropped
/// (a `let` that names a new guard does not drop the old one), so a test that looks at several opens each in its own call and never holds two.
fn failure_drawn(cx: &mut TestAppContext, who: &str, failure: Failure) -> Boxes {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_rest(who, vec![Event::Failure { failure }]));
    drawn(cx, handle, &view)
}

#[gpui_kit::test]
fn a_record_of_a_failure_is_one_line_with_a_button_for_each_way_out_that_it_lists_and_the_window_can_run(cx: &mut TestAppContext) {
    let all = [FailureAction::Retry, FailureAction::Login, FailureAction::NewSession];
    let limit = record("inc-1", 1, FailureKind::Limit, false, "Usage limit reached", "Resets at 5pm.", &all);
    let boxes = failure_drawn(cx, "Claude Code", limit);
    assert_eq!(buttons(&boxes), ["chat-failure-retry", "chat-failure-sign-in", "chat-failure-new-thread"], "{:?}", names_with(&boxes, "chat-failure"));
    assert_eq!(names_with(&boxes, "chat-failure-more-").len(), 1, "the details are behind one `more`");
    // A way out that the record does not list is not made up from the category.
    let only_retry = record("inc-2", 1, FailureKind::Connection, true, "The connection dropped", "", &[FailureAction::Retry]);
    let boxes = failure_drawn(cx, "Claude Code", only_retry);
    assert_eq!(buttons(&boxes), ["chat-failure-retry"], "{:?}", names_with(&boxes, "chat-failure"));
    assert!(names_with(&boxes, "chat-failure-more-").is_empty(), "no details, no `more`");
    let none = record("inc-3", 1, FailureKind::Service, true, "The service is down", "", &[]);
    let boxes = failure_drawn(cx, "Codex", none);
    assert!(buttons(&boxes).is_empty() && boxes.keys().any(|name| name.starts_with("chat-failure-")), "the words stay, and no button: {:?}", names_with(&boxes, "chat-failure"));
}

#[gpui_kit::test]
fn a_sign_in_is_drawn_only_where_the_agent_has_a_screen_to_sign_in_at(cx: &mut TestAppContext) {
    let login = record("inc-1", 1, FailureKind::Request, true, "Sign in again", "", &[FailureAction::Login, FailureAction::Retry]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_rest("Nobody Knows", vec![Event::Failure { failure: login }]));
    let boxes = drawn(cx, handle, &view);
    assert_eq!(buttons(&boxes), ["chat-failure-retry"], "an agent that Cursio does not know has no screen of its own to go to: {:?}", names_with(&boxes, "chat-failure"));
}

#[gpui_kit::test]
fn an_older_record_keeps_its_words_and_has_no_button_and_a_revision_changes_the_row_in_place(cx: &mut TestAppContext) {
    let first = record("inc-1", 1, FailureKind::Limit, false, "Usage limit reached", "", &[FailureAction::Retry]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_rest("Codex", vec![Event::Failure { failure: first }]));
    assert_eq!(buttons(&drawn(cx, handle, &view)), ["chat-failure-retry"]);
    // The agent revises the incident: one row, with the new words.
    let revised = record("inc-1", 2, FailureKind::Limit, true, "Back in 3 hours", "", &[FailureAction::Retry]);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Failure { failure: revised }], cx)));
    let rows = cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.iter().filter(|item| matches!(item, crate::chat::Item::Failure(_))).count());
    assert_eq!(rows, 1, "one row for the incident");
    assert_eq!(buttons(&drawn(cx, handle, &view)), ["chat-failure-retry"]);
    // The person says something else: the record is the past of the Thread, and its button is gone.
    let told = [Event::User { text: "never mind".into(), queued: false, files: Vec::new() }, Event::Said { text: "Fine.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    let boxes = drawn(cx, handle, &view);
    assert!(buttons(&boxes).is_empty(), "{:?}", names_with(&boxes, "chat-failure"));
}
