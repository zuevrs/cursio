//! Escape where the find is open over the plan (b3570). It shuts the bar from wherever the keyboard is in the Thread (the field of the message, the card that asks to approve a plan), and it is then
//! not the stop of the agent, nor the way out of the question that waits: Cursor's find of the plan has the same key (`hidePlanFind`: Escape shuts the bar of the plan's find while the plan is in
//! front). The bar's own Escape, with the keyboard in its field, shut it already. No agent runs: the Thread is told by hand.

use super::*;
use std::time::Duration;

/// A plan of `n` steps, the second at work: `Step number 1` to `Step number n`.
pub(super) fn plan_of(n: usize) -> Event {
    Event::Plan {
        steps: (0..n)
            .map(|at| Step { what: format!("Step number {}", at + 1), status: if at == 1 { StepStatus::Doing } else if at < 1 { StepStatus::Done } else { StepStatus::Pending } })
            .collect(),
    }
}

/// A long answer, which says nothing that the tests look for.
const FILLER: &str = "A line of the answer, which goes on a little.\n\n";

/// An agent at work on a plan of four steps, in a Thread of three rows that say `number` (the person's words, the plan's own row, and the end of the last answer) and one that does not (a long
/// answer between the first and the plan): with the list at the first row or at the last, the plan's own row is out of sight, so the plan is a chip over the field and its card is the card of the chip.
pub(super) fn at_work() -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "find the number".into(), queued: false, files: Vec::new() },
        Event::Said { text: FILLER.repeat(40), fresh: true },
        plan_of(4),
        Event::Said { text: format!("{}The number is seven.\n\n", FILLER.repeat(40)), fresh: true },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ]
}

/// The steps of a plan of `of` that are lit, by their number from 0.
pub(super) fn lit(boxes: &Boxes, of: usize) -> Vec<usize> {
    (0..of).filter(|at| boxes.contains_key(format!("plan-step-lit-{at}").as_str())).collect()
}

/// The window with the card of the plan open and the bar asking for `number`, drawn: the walk is at the first row, and the four steps of the card are lit.
pub(super) fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    forget_told();
    let (guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        click_named(window, cx, "chat-foot-chip-plan");
        // The rows of the card come in from one row lower as it is first drawn (about 200 ms of the clock): they are read once they have settled.
        crate::widgets::advance_clock(Duration::from_millis(300));
        drawn_at(window, cx, 860.0);
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_type("number", window, cx);
            // The bar is told as the field tells it after the update that typed in it is over.
            view.find_changed(cx);
        });
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(lit(&boxes, 4), [0, 1, 2, 3], "the four steps of the open card say it: {:?}", names_with(&boxes, "plan-"));
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn escape_shuts_the_find_with_the_keyboard_in_the_field_and_is_not_the_stop_of_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        // The keyboard is in the field of the message, as a press on it puts it there, and the agent is at work: Escape was its stop.
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        window.press("escape", cx);
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!view.read(cx).find.is_open(), "Escape shut the bar of the find");
        assert_eq!(lit(&boxes, 4), Vec::<usize>::new(), "and the steps of the card are as they were: {:?}", names_with(&boxes, "plan-"));
        assert!(!said_so().iter().any(|said| matches!(said, chat::Input::Cancel)), "the agent was not told to stop: {:?}", said_so());
        // The next Escape shuts the card of the plan over the field, as it did, and the one after it is the stop.
        window.press("escape", cx);
        assert!(!said_so().iter().any(|said| matches!(said, chat::Input::Cancel)), "the card goes before the stop: {:?}", said_so());
        window.press("escape", cx);
    })
    .unwrap();
    assert!(said_so().iter().any(|said| matches!(said, chat::Input::Cancel)), "with the bar and the card shut Escape stops the agent, as it did: {:?}", said_so());
}

#[gpui_kit::test]
fn escape_in_the_bar_shuts_it_before_the_card_of_the_plan_and_the_stop_of_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).find_has_keyboard(window, cx), "the keyboard is in the bar, where the words that it looks for were typed");
        window.press("escape", cx);
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!view.read(cx).find.is_open(), "Escape shut the bar");
        assert!(view.read(cx).focus.contains_focused(window, cx), "and the keyboard is back in the field of the message");
        assert!(boxes.contains_key("plan-strip"), "the card of the plan is still open: {:?}", names_with(&boxes, "plan-"));
        assert!(said_so().is_empty(), "and the agent was not told to stop: {:?}", said_so());
    })
    .unwrap();
}

/// The permission of Claude Code's `ExitPlanMode`, with the plan as the engine tells it.
fn approve(plan: &str) -> Event {
    Event::Ask {
        id: 9,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details: plan.lines().filter(|line| !line.trim().is_empty()).map(|line| chat::Detail::Output(line.to_string())).collect(),
        offers: vec!["Yes, and auto-accept edits".into(), "Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { ways: vec!["allow_always".into(), "allow_once".into(), "reject_once".into()], plan: Some(plan.into()), ..Default::default() },
    }
}

#[gpui_kit::test]
fn escape_shuts_the_find_before_it_lets_go_of_the_card_that_asks_to_approve_a_plan(cx: &mut TestAppContext) {
    forget_told();
    let said = vec![Event::User { text: "plan it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, approve("1. Read it\n2. Change it")];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask_sync(window, cx);
            view.open_find(window, cx);
            view.find_type("plan", window, cx);
            view.find_changed(cx);
        });
        drawn_at(window, cx, 860.0);
        assert!(view.read(cx).find.is_open());
        // The keyboard is in the card: its own Escape lets go of the question, and with the bar open it shuts the bar first.
        view.update(cx, |view, cx| window.focus(&view.ask.focus, cx));
        window.press("escape", cx);
        drawn_at(window, cx, 860.0);
        assert!(!view.read(cx).find.is_open(), "Escape shut the bar");
        assert!(said_so().is_empty(), "and the question is not let go of: {:?}", said_so());
        view.update(cx, |view, cx| window.focus(&view.ask.focus, cx));
        window.press("escape", cx);
    })
    .unwrap();
    assert!(said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 9, .. })), "the second Escape lets go of it, as it did: {:?}", said_so());
}
