//! The door under a plan that was decided (`chat_ui::plan_door`): two quiet buttons in one row under the line of a plan that a person answered and under the card of a
//! plan that its turn left with steps to take; what each does (Copy puts the plan on the clipboard as the agent wrote it, Implement asks the window for a new Thread with
//! the plan as a draft and says nothing to the agent); and when they are not there (the question waits, the turn goes on, a later plan took the place). The window that
//! opens the new Thread is `workspace::plan_door_tests`.

use super::*;

mod edge;
mod steady;

const PLAN: &str = "# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n";
const APPROVE: &str = "Yes, and manually approve edits";
const KEEP: &str = "No, keep planning";

/// The turn that asks to approve a plan, as Claude Code's adapter tells it: the question with the plan in it, answered (`answer`) or not, and over (`over`) or not.
fn asked(answer: Option<(&str, bool)>, over: bool) -> Vec<Event> {
    let mut events = vec![
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "plan-1".into(), title: "Approve Plan".into(), kind: "switch_mode".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Approve Plan".into(),
            details: vec![Detail::Output(PLAN.into())],
            offers: vec![APPROVE.into(), KEEP.into()],
            shape: chat::Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: Some(PLAN.into()), ..Default::default() },
        },
    ];
    if let Some((label, ok)) = answer {
        events.push(Event::Answered { id: 1, label: Some(label.into()), ok });
        events.push(Event::ToolEnded { id: "plan-1".into(), title: "Approve Plan".into(), ok, details: vec![Detail::Output(PLAN.into())], stopped: false });
    }
    if over {
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    }
    events
}

/// A plan that is a list of steps and no question, told in a turn that is over or goes on.
fn listed(steps: &[(&str, StepStatus)], over: bool) -> Vec<Event> {
    let steps = steps.iter().map(|(what, status)| Step { what: (*what).into(), status: *status }).collect();
    let mut events = vec![Event::User { text: "what will you do".into(), queued: false, files: Vec::new() }, Event::Started, Event::Plan { steps }];
    if over {
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    }
    events
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap()
}

/// What the Thread asked the window for, as a list of the drafts it offered for a new Thread.
fn implementing(cx: &mut TestAppContext, view: &Entity<ChatView>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ImplementPlan(draft) = event {
                listening.borrow_mut().push(draft.clone());
            }
        })
        .detach()
    });
    asked
}

/// The buttons of the door stand in one row under the thing they are about, inside the pane, and each is a button's height: `Copy plan`, `Save to file…` where the Thread has a
/// folder to write in, and `Implement` with the arrow beside it. MENDED to the new fact (b2078): that is more than a pane of 420 points holds in one line, so the row WRAPS in its
/// reading order where it must (`Copy plan` and `Save to file…` in the first line, `Implement` at the left edge of the second); it was `Copy plan` and `Implement` side by
/// side while they were the only two. Wide, it is one line in that order, as it was.
fn stands_under(boxes: &Boxes, above: &str, key: &str, width: f32, when: &str) {
    let (copy, implement) = (format!("chat-plan-copy-{key}"), format!("chat-plan-implement-{key}"));
    let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", names_with(boxes, "chat-")));
    let (above, door, copy, implement) = (at(above), at(&format!("chat-plan-door-{key}")), at(&copy), at(&implement));
    let save = boxes.get(format!("chat-plan-save-{key}").as_str()).copied();
    assert!(door.1 >= above.1 + above.3 - 0.5, "{when}: the buttons stand under it: {above:?} then {door:?}");
    match save {
        Some(save) if width < 600.0 => {
            assert!(copy.0 + copy.2 <= save.0 + 0.5 && (copy.1 - save.1).abs() < 1.0, "{when}: Save to file… stands after Copy plan, in the first line: {copy:?} {save:?}");
            assert!(implement.1 >= copy.1 + copy.3 - 0.5 && (implement.0 - copy.0).abs() < 0.5, "{when}: Implement starts the next line, at the left edge: {copy:?} {implement:?}");
            assert!(door.3 <= 2.0 * PILL + 12.0, "{when}: two lines of buttons and no more: {} high", door.3);
        }
        Some(save) => {
            assert!(copy.0 + copy.2 <= save.0 + 0.5 && save.0 + save.2 <= implement.0 + 0.5, "{when}: Copy plan, Save to file…, Implement, in that order: {copy:?} {save:?} {implement:?}");
            assert!((copy.1 - save.1).abs() < 1.0 && (copy.1 - implement.1).abs() < 1.0, "{when}: one row: {copy:?} {save:?} {implement:?}");
            assert!(door.3 <= PILL + 8.0, "{when}: the row is no taller than its buttons: {} high", door.3);
        }
        None => {
            assert!(copy.0 + copy.2 <= implement.0 + 0.5, "{when}: Copy plan stands before Implement, side by side: {copy:?} {implement:?}");
            assert!((copy.1 - implement.1).abs() < 1.0, "{when}: one row: {copy:?} {implement:?}");
            assert!(door.3 <= PILL + 8.0, "{when}: the row is no taller than its buttons: {} high", door.3);
        }
    }
    assert!((copy.3 - implement.3).abs() < 0.5, "{when}: one height: {copy:?} {implement:?}");
    assert!(copy.3 <= PILL + 0.5 && copy.3 >= PILL - 4.0, "{when}: a quiet button's height: {} high", copy.3);
    assert!(copy.0 >= 0.0 && implement.0 + implement.2 <= width + 0.5, "{when}: inside the pane of {width}: {copy:?} {implement:?}");
}

#[gpui_kit::test]
fn a_plan_that_waits_for_its_answer_has_no_buttons_the_card_over_the_field_is_the_place_of_the_question(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, asked(None, false));
    for width in [860.0, 420.0] {
        let boxes = drawn(cx, handle, width);
        assert!(names_with(&boxes, "chat-plan-copy-").is_empty() && names_with(&boxes, "chat-plan-implement-").is_empty(), "at {width}: {:?}", names_with(&boxes, "chat-plan-"));
    }
}

#[gpui_kit::test]
fn a_plan_that_was_approved_has_both_buttons_under_its_line_once_the_turn_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, asked(Some((APPROVE, true)), true));
    for width in [860.0, 420.0] {
        let boxes = drawn(cx, handle, width);
        stands_under(&boxes, "chat-answered-1", "ask-1", width, &format!("at {width}"));
    }
}

#[gpui_kit::test]
fn a_plan_that_was_left_as_it_is_has_both_buttons_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, asked(Some((KEEP, false)), true));
    for width in [860.0, 420.0] {
        let boxes = drawn(cx, handle, width);
        stands_under(&boxes, "chat-answered-1", "ask-1", width, &format!("at {width}"));
    }
}

#[gpui_kit::test]
fn copy_plan_puts_the_plan_on_the_clipboard_as_the_agent_wrote_it_and_says_nothing_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, asked(Some((APPROVE, true)), true));
    let rows = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    drawn(cx, handle, 860.0);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-copy-ask-1")).unwrap();
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(PLAN.trim_end()), "the plan as it was worded, with no lead and no mark of its own");
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())), rows, "and nothing is added to the Thread");
    assert!(cx.update(|cx| view.read(cx).draft(cx)).is_empty(), "the field is as it was");
    // The button says so for a moment: its word is `Copied` in the frame after the press.
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-copy-ask-1"), "{:?}", names_with(&boxes, "chat-plan-"));
}

#[gpui_kit::test]
fn implement_in_a_new_thread_asks_the_window_for_a_thread_with_the_plan_as_its_draft_and_the_old_thread_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, asked(Some((APPROVE, true)), true));
    let asked_for = implementing(cx, &view);
    let rows = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    drawn(cx, handle, 860.0);
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-implement-ask-1")).unwrap();
    let asked_for = asked_for.borrow();
    assert_eq!(asked_for.len(), 1, "the window is asked once: {asked_for:?}");
    assert_eq!(asked_for[0], format!("Implement this plan:\n\n{}", PLAN.trim_end()), "a lead that says what the plan is for, and the plan whole");
    assert!(said_so().is_empty(), "nothing is said to the agent, in this Thread or in any: {:?}", said_so());
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())), rows, "this Thread says nothing and gets no row");
    assert!(cx.update(|cx| view.read(cx).draft(cx)).is_empty(), "its field is as it was: the draft goes to the new Thread");
}

#[gpui_kit::test]
fn while_a_turn_goes_on_implement_is_dim_and_asks_for_nothing_and_copy_still_works(cx: &mut TestAppContext) {
    let mut events = asked(Some((APPROVE, true)), true);
    events.push(Event::User { text: "and the tests?".into(), queued: false, files: Vec::new() });
    events.push(Event::Started);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let asked_for = implementing(cx, &view);
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-copy-ask-1") && boxes.contains_key("chat-plan-implement-ask-1"), "both stand while the turn goes on: {:?}", names_with(&boxes, "chat-plan-"));
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-implement-ask-1")).unwrap();
    assert!(asked_for.borrow().is_empty(), "a second agent on the folder that the first is working in is not asked for: {:?}", asked_for.borrow());
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("before"), "a press on the dim button copies nothing either");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-copy-ask-1")).unwrap();
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some(PLAN.trim_end()), "Copy plan works at any time");
}

#[gpui_kit::test]
fn a_plan_card_of_steps_has_the_buttons_at_the_end_of_its_turn_and_not_while_it_works(cx: &mut TestAppContext) {
    let steps = [("Read the parser", StepStatus::Done), ("Split it in two", StepStatus::Doing), ("Run the tests", StepStatus::Pending)];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, listed(&steps, false));
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-1"), "the card is drawn: {:?}", names_with(&boxes, "chat-"));
    assert!(names_with(&boxes, "chat-plan-copy-").is_empty(), "no buttons while the plan changes under the eyes: {:?}", names_with(&boxes, "chat-plan-"));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx)));
    for width in [860.0, 420.0] {
        let boxes = drawn(cx, handle, width);
        stands_under(&boxes, "chat-plan-1", "1", width, &format!("at {width}"));
    }
}

#[gpui_kit::test]
fn a_plan_card_with_every_step_done_has_no_buttons(cx: &mut TestAppContext) {
    let steps = [("Read the parser", StepStatus::Done), ("Split it in two", StepStatus::Done)];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, listed(&steps, true));
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-1"), "the card is drawn: {:?}", names_with(&boxes, "chat-"));
    assert!(names_with(&boxes, "chat-plan-door-").is_empty(), "there is nothing left to build: {:?}", names_with(&boxes, "chat-plan-"));
}

#[gpui_kit::test]
fn implement_under_a_plan_card_offers_the_steps_numbered_as_the_agent_worded_them(cx: &mut TestAppContext) {
    let steps = [("Read the parser", StepStatus::Done), ("Split it in two", StepStatus::Pending)];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, listed(&steps, true));
    let asked_for = implementing(cx, &view);
    drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-implement-1")).unwrap();
    assert_eq!(asked_for.borrow().as_slice(), ["Implement this plan:\n\n1. Read the parser\n2. Split it in two".to_string()], "every step, the ones done too");
}

#[gpui_kit::test]
fn a_later_plan_card_takes_the_buttons_of_the_older_one(cx: &mut TestAppContext) {
    let first = [("old one", StepStatus::Pending), ("old two", StepStatus::Pending)];
    let mut events = listed(&first, true);
    let (_guard, handle, terminal, view) = chat_window(cx, true, std::mem::take(&mut events));
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-door-1"), "the only plan has them: {:?}", names_with(&boxes, "chat-plan-"));
    // The next turn comes while the window is open: the Thread is told to lay its rows out again, as it is by the terminal's own word in a window.
    let second = [("new one", StepStatus::Pending)];
    let more = listed(&second, true);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&more, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    drawn(cx, handle, 860.0);
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-4"), "the later card is drawn: {:?}", names_with(&boxes, "chat-"));
    assert_eq!(names_with(&boxes, "chat-plan-door-"), ["chat-plan-door-4"], "one pair of buttons, under the later plan, and none under the older card of the same Thread");
}
