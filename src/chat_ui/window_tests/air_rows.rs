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

// ---- what the person writes next

fn plan_mode() -> Event {
    let choice = |value: &str| Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() };
    Event::Settings {
        items: vec![Setting {
            id: "mode".into(),
            name: "Mode".into(),
            category: "mode".into(),
            current: "plan".into(),
            choices: vec![choice("default"), choice("plan")],
            note: String::new(),
        }],
    }
}

fn says(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).says.clone())
}

fn focus_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_prediction_stands_grey_in_the_empty_field_with_a_quiet_tab_and_tab_takes_it_and_sends_nothing(cx: &mut TestAppContext) {
    let told = at_rest("Codex", vec![Event::Suggestion { text: Some("run the tests again".into()) }]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    let boxes = drawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-suggestion-tab"), "the quiet key: {:?}", names_with(&boxes, "chat-"));
    assert_eq!(says(cx, &view), "run the tests again", "the field says it in grey, where it says what it always said");
    let rows = cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.len());
    focus_field(cx, handle, &view);
    cx.simulate_keystrokes(handle, "tab");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "run the tests again", "Tab puts it in the field");
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.len()), rows, "and sends nothing: no message was added");
    let boxes = drawn(cx, handle, &view);
    assert!(!boxes.contains_key("chat-suggestion-tab"), "the field is not empty now: the key is gone");
}

#[gpui_kit::test]
fn escape_puts_the_prediction_away_and_the_field_says_its_ordinary_words(cx: &mut TestAppContext) {
    let told = at_rest("Claude Code", vec![Event::Suggestion { text: Some("commit it".into()) }]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view);
    assert_eq!(says(cx, &view), "commit it");
    focus_field(cx, handle, &view);
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    let boxes = drawn(cx, handle, &view);
    assert!(!boxes.contains_key("chat-suggestion-tab"), "the key is gone");
    assert_ne!(says(cx, &view), "commit it", "the field has its own words again: {}", says(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "", "and nothing was put in it");
    // What the agent says next is a new prediction, which the person has not put away.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Suggestion { text: Some("push it".into()) }], cx)));
    let boxes = drawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-suggestion-tab") && says(cx, &view) == "push it", "{:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn a_prediction_is_not_shown_while_the_agent_works_or_in_plan_mode_or_after_a_failed_turn_or_when_it_is_taken_back(cx: &mut TestAppContext) {
    let suggestion = || Event::Suggestion { text: Some("commit it".into()) };
    let shown = |cx: &mut TestAppContext, told: Vec<Event>| {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
        drawn(cx, handle, &view).contains_key("chat-suggestion-tab")
    };
    assert!(shown(cx, at_rest("Codex", vec![suggestion()])), "at rest, in an empty field: it is shown");
    assert!(!shown(cx, at_rest("Codex", vec![suggestion(), Event::Working { doing: Some("Editing".into()), secs: 1 }])), "not while the agent works");
    assert!(!shown(cx, at_rest("Claude Code", vec![plan_mode(), suggestion()])), "not in plan mode");
    let failed = vec![
        Event::Hello { who: "Codex".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: "it failed".into(), secs: 1 },
        suggestion(),
    ];
    assert!(!shown(cx, failed), "not after a turn that failed: the field says what it always said");
    assert!(!shown(cx, at_rest("Codex", vec![suggestion(), Event::Suggestion { text: None }])), "not when the agent takes it back");
    assert!(!shown(cx, at_rest("Codex", vec![Event::Suggestion { text: Some("   ".into()) }])), "and a prediction of blanks is none");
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

// ---- a question that the agent does not wait for

/// A Thread of Codex in the middle of a turn that has asked a question and goes on, and what it was told after.
fn at_work_with_a_capsule(more: Vec<Event>) -> Vec<Event> {
    let mut told = vec![
        Event::Hello { who: "Codex".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::Later { id: 7, count: 2, title: "Which environment?".into() },
    ];
    told.extend(more);
    told
}

fn the_question(shape: crate::chat::Shape) -> Event {
    Event::Ask {
        id: 7,
        what: crate::chat::AskKind::Question,
        title: "Which environment?".into(),
        details: Vec::new(),
        offers: vec!["Staging".into(), "Production".into()],
        shape,
    }
}

/// What the Thread is told, taken up as the window takes it up (`sync`, and the card that asks docked by `ask_sync`), and the window drawn after it.
fn told_and_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: &[Event]) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(told, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.ask_sync(window, cx);
        });
        drawn_at(window, cx, 760.0)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_question_that_is_not_waited_for_is_a_capsule_in_the_working_line_with_no_card_and_a_press_opens_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with_a_capsule(Vec::new()));
    let boxes = drawn(cx, handle, &view);
    let (edge, capsule) = (boxes.get("chat-edge").copied(), boxes.get("chat-later").copied());
    let (Some(edge), Some(capsule)) = (edge, capsule) else {
        panic!("the working line has the capsule in it: {:?}", names_with(&boxes, "chat-"));
    };
    assert!(
        capsule.0 >= edge.0 - 1.0 && capsule.1 >= edge.1 - 1.0 && capsule.0 + capsule.2 <= edge.0 + edge.2 + 1.0 && capsule.1 + capsule.3 <= edge.1 + edge.3 + 1.0,
        "the capsule is inside the working line: {capsule:?} in {edge:?}"
    );
    assert!(!boxes.keys().any(|name| name.starts_with("chat-ask-")), "no card stands over the field: {:?}", names_with(&boxes, "chat-ask"));
    let waits = cx.update_window(handle, |_, _, cx| terminal.read(cx).chat().is_some_and(|log| log.asked().is_some())).expect("the window is open");
    assert!(!waits, "nothing that waits for the person is in the conversation");
    let said = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_named(window, cx, "chat-later");
            said_so()
        })
        .expect("the window is open");
    assert_eq!(said, vec![crate::chat::Input::OpenLater { ask: 7 }], "one press says one thing");
}

#[gpui_kit::test]
fn the_capsule_goes_when_the_question_is_opened_taken_back_or_the_turn_ends(cx: &mut TestAppContext) {
    for (what, more) in [
        ("opened", vec![Event::LaterGone { id: 7 }, the_question(crate::chat::Shape { later: true, step: Some((0, 2)), ..crate::chat::Shape::default() })]),
        ("taken back", vec![Event::LaterGone { id: 7 }]),
        ("the turn ended", vec![Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 4 }]),
    ] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_with_a_capsule(more));
        let boxes = drawn(cx, handle, &view);
        assert!(!boxes.contains_key("chat-later"), "{what}: the capsule is gone: {:?}", names_with(&boxes, "chat-"));
    }
}

#[gpui_kit::test]
fn the_card_of_a_question_that_was_not_waited_for_says_that_the_agent_can_keep_working_and_any_other_card_does_not(cx: &mut TestAppContext) {
    for (later, says) in [(true, true), (false, false)] {
        let shape = crate::chat::Shape { later, step: Some((0, 2)), ..crate::chat::Shape::default() };
        let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_with_a_capsule(vec![Event::LaterGone { id: 7 }, the_question(shape)]));
        let boxes = drawn(cx, handle, &view);
        assert!(boxes.contains_key("chat-ask-7"), "the card stands: {:?}", names_with(&boxes, "chat-"));
        assert_eq!(boxes.contains_key("chat-ask-7-later"), says, "later {later}: {:?}", names_with(&boxes, "chat-ask-7"));
    }
}

#[gpui_kit::test]
fn a_press_that_comes_after_the_capsule_has_gone_makes_no_card_and_brings_no_capsule_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with_a_capsule(Vec::new()));
    let boxes = drawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-later"), "the capsule stands first: {:?}", names_with(&boxes, "chat-"));
    // The agent takes the question back, and the press that was made on the drawing before the window heard it is handled after it (the capsule is told the number that it was drawn under).
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::LaterGone { id: 7 }], cx)));
    forget_told();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.open_later(7, cx))).expect("the window is open");
    let said = said_so();
    let boxes = drawn(cx, handle, &view);
    let names = names_with(&boxes, "chat-");
    assert!(!boxes.contains_key("chat-later"), "no capsule comes back: {names:?}");
    assert!(!boxes.keys().any(|name| name.starts_with("chat-ask-")), "the window makes no card of its own: {names:?}");
    let (waits, held) = cx
        .update_window(handle, |_, _, cx| terminal.read(cx).chat().map(|log| (log.asked().is_some(), log.later.len())).expect("a conversation"))
        .expect("the window is open");
    assert!(!waits && held == 0, "nothing waits and no capsule is held: waits {waits}, held {held}");
    // The agent is the one that knows what it still holds: the window says no more than the one word about it, and nothing else.
    assert!(said.len() <= 1 && said.iter().all(|input| *input == crate::chat::Input::OpenLater { ask: 7 }), "{said:?}");
}

#[gpui_kit::test]
fn a_press_on_the_capsule_opens_the_first_question_of_its_thread_and_the_next_one_is_there_when_that_card_is_answered(cx: &mut TestAppContext) {
    let second = Event::Later { id: 8, count: 1, title: "Keep it reversible?".into() };
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with_a_capsule(vec![second]));
    let boxes = drawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-later"), "one capsule for both questions: {:?}", names_with(&boxes, "chat-"));
    // The press opens the first, by the number that it was drawn under, and says it for the Thread whose window it is.
    let said = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_named(window, cx, "chat-later");
            said_by_threads()
        })
        .expect("the window is open");
    assert_eq!(said, vec![(Some("s1".to_string()), crate::chat::Input::OpenLater { ask: 7 })]);
    // The agent opens it: the capsule goes with the card's coming, and no capsule is drawn over a card that waits.
    let opened = [Event::LaterGone { id: 7 }, the_question(crate::chat::Shape { later: true, step: Some((0, 2)), ..crate::chat::Shape::default() })];
    let boxes = told_and_drawn(cx, handle, &terminal, &view, &opened);
    assert!(boxes.contains_key("chat-ask-7") && !boxes.contains_key("chat-later"), "{:?}", names_with(&boxes, "chat-"));
    // The card is answered: the second question is still held, and the capsule is there for it.
    let answered = [Event::Answered { id: 7, label: Some("Staging".into()), ok: true }];
    let boxes = told_and_drawn(cx, handle, &terminal, &view, &answered);
    assert!(boxes.contains_key("chat-later") && !boxes.contains_key("chat-ask-7"), "{:?}", names_with(&boxes, "chat-"));
    let said = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_named(window, cx, "chat-later");
            said_so()
        })
        .expect("the window is open");
    assert_eq!(said, vec![crate::chat::Input::OpenLater { ask: 8 }], "the one that is left is the one that is opened");
}
