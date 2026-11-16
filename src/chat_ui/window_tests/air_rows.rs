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
