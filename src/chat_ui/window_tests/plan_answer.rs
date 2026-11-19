//! The approval of a plan, answered in the field (b2058, `N02`): the card over the field says `Plan ready · 2 steps · 1 risk` and has `Keep planning` and `Implement` with an arrow;
//! the arrow lists `Implement here`, `Implement in a new Thread` and `Copy plan`; Return on an empty field implements, words in the field tell the agent what to change (the question
//! is let go and the words go on as a steer); a permission that is no plan is the card it was. The pure part (the counts and the words) is `ask_card::plan_ready_tests`.

use super::*;
use crate::chat_ui::ask_card::Act;
use std::time::Duration;

const PLAN: &str = "# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n\n## Risks\n\n- A public name moves\n";
const APPROVE: &str = "Yes, and manually approve edits";
const KEEP: &str = "No, keep planning";
/// What the empty field says while a plan waits.
const FIELD_WORDS: &str = "Tell it what to change, or press Enter to implement";

/// A Thread whose turn asks to approve `PLAN`, as Claude Code's adapter tells it; `said_above` is a turn that said the plan in the Thread before it asked (Codex).
pub(super) fn plan_turn(said_above: bool) -> Vec<Event> {
    let mut events = vec![Event::User { text: "plan it".into(), queued: false, files: Vec::new() }, Event::Started];
    if said_above {
        events.push(Event::Said { text: PLAN.into(), fresh: true });
    }
    events.push(Event::ToolBegan { id: "plan-1".into(), title: "Approve Plan".into(), kind: "switch_mode".into(), parent: None, agent: None, args: None });
    events.push(Event::Ask {
        id: 1,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details: vec![Detail::Output(PLAN.into())],
        offers: vec![APPROVE.into(), KEEP.into()],
        shape: chat::Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: Some(PLAN.into()), ..Default::default() },
    });
    events
}

pub(super) fn asked(cx: &mut TestAppContext, events: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    (guard, handle, terminal, view)
}

/// The window drawn at this width once the card has come up (a card eases in for about 200 ms when it is first shown).
pub(super) fn settled(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    drawn_at(window, cx, width);
    crate::widgets::advance_clock(Duration::from_millis(400));
    drawn_at(window, cx, width)
}

/// What the card says its question is, as the keys and the drawing read it.
fn question_of(view: &Entity<ChatView>, cx: &App) -> String {
    let (ask, ix) = view.read(cx).ask_now(cx).expect("a question waits");
    view.read(cx).ask_spec(&ask, ix, cx).question
}

#[gpui_kit::test]
fn the_card_of_a_plan_says_the_plan_in_its_head_and_has_keep_planning_and_implement_with_its_arrow_in_one_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(false));
    for width in [900.0, 560.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = settled(window, cx, width);
            assert_eq!(question_of(&view, cx), "Plan ready \u{b7} 2 steps \u{b7} 1 risk", "the head says what the plan is at {width}");
            assert!(!boxes.contains_key("chat-ask-plan-count-1"), "the count is in the words of the head, not in a chip of its own: {:?}", names_with(&boxes, "chat-ask"));
            let (card, keep, implement, arrow) = (boxes["chat-ask-1"], boxes["chat-ask-1-1"], boxes["chat-ask-1-0"], boxes["chat-ask-1-implement-more"]);
            for (name, part) in [("keep", keep), ("implement", implement), ("arrow", arrow)] {
                assert!(part.0 >= card.0 && part.0 + part.2 <= card.0 + card.2 + 0.5, "{name} is inside the card at {width}: {part:?} in {card:?}");
                assert!(part.1 >= card.1 && part.1 + part.3 <= card.1 + card.3 + 0.5, "{name} is inside the card, up and down, at {width}: {part:?} in {card:?}");
            }
            assert!(keep.0 + keep.2 <= implement.0 + 0.5, "Keep planning stands before Implement at {width}: {keep:?} {implement:?}");
            assert!(implement.0 + implement.2 <= arrow.0 + 0.5 && arrow.0 - (implement.0 + implement.2) < 24.0, "the arrow stands right after Implement at {width}: {implement:?} {arrow:?}");
            assert!((implement.1 + implement.3 / 2.0 - (arrow.1 + arrow.3 / 2.0)).abs() < 4.0, "and in its row at {width}: {implement:?} {arrow:?}");
            assert!(boxes.contains_key("chat-ask-1-plan"), "the plan the agent did not say above is the card's own body at {width}: {:?}", names_with(&boxes, "chat-ask-1"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_plan_that_the_agent_said_above_leaves_the_card_with_its_head_and_its_buttons_and_no_body(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    cx.update_window(handle, |_, window, cx| {
        let boxes = settled(window, cx, 900.0);
        assert_eq!(question_of(&view, cx), "Plan ready \u{b7} 2 steps \u{b7} 1 risk");
        assert!(!boxes.contains_key("chat-ask-1-plan"), "the plan is in the Thread already: {:?}", names_with(&boxes, "chat-ask-1"));
        let card = boxes["chat-ask-1"];
        assert!(card.3 <= 130.0, "a head and one row of buttons: {} high", card.3);
        assert!(boxes.contains_key("chat-ask-1-0") && boxes.contains_key("chat-ask-1-1") && boxes.contains_key("chat-ask-1-implement-more"), "{:?}", names_with(&boxes, "chat-ask-1"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own(cx: &mut TestAppContext) {
    // Two windows, one after the other: each is its own block, so that the lock of the first is let go before the second asks for it.
    {
        let (_guard, handle, _terminal, _view) = asked(cx, plan_turn(false));
        cx.update_window(handle, |_, window, cx| {
            settled(window, cx, 900.0);
            forget_told();
            click_on(window, cx, "chat-ask-1-1");
            assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(1) }], "Keep planning is the offer that says no");
        })
        .unwrap();
    }
    {
        let (_guard, handle, _terminal, _view) = asked(cx, plan_turn(false));
        cx.update_window(handle, |_, window, cx| {
            settled(window, cx, 900.0);
            forget_told();
            click_on(window, cx, "chat-ask-1-0");
            assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(0) }], "Implement is the offer that says yes");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn return_on_an_empty_field_implements_the_plan_and_the_field_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        assert_eq!(view.read(cx).says, FIELD_WORDS, "the empty field says what Return does");
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(0) }], "Return on the empty field is Implement");
    })
    .unwrap();
}

#[gpui_kit::test]
fn words_in_the_field_let_the_plan_go_and_go_on_as_a_steer_and_never_implement_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("make step two smaller", window, cx)));
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        let said = said_so();
        assert_eq!(said.first(), Some(&chat::Input::Answer { ask: 1, choice: None }), "the question is let go first: {said:?}");
        assert!(!said.iter().any(|input| matches!(input, chat::Input::Answer { choice: Some(_), .. })), "and no offer of it is taken: {said:?}");
        assert!(format!("{said:?}").contains("make step two smaller"), "the words go on to the agent: {said:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_is_shut_takes_no_return_and_the_field_has_its_usual_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Shut(true), window, cx));
        drawn_at(window, cx, 900.0);
        assert_ne!(view.read(cx).says, FIELD_WORDS, "a plan that is hidden is not implemented by a key that says nothing of it");
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert!(said_so().is_empty(), "nothing was said: {:?}", said_so());
    })
    .unwrap();
}

/// What the Thread asked the window for, as the drafts it offered for a new Thread.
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

/// The arrow pressed and its list drawn.
fn arrow_open(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        click_on(window, cx, "chat-ask-1-implement-more");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

#[gpui_kit::test]
fn the_arrow_lists_here_a_new_thread_and_copy_and_the_row_for_a_new_thread_opens_one_with_the_plan_and_leaves_the_question_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(false));
    let drafts = implementing(cx, &view);
    let menu = arrow_open(cx, handle);
    for row in ["here", "new", "copy"] {
        assert!(menu.contains_key(&format!("chat-ask-1-implement-{row}")), "the list has its row `{row}`: {:?}", names_with(&menu, "chat-ask-1"));
    }
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-1-implement-new")).unwrap();
    assert_eq!(*drafts.borrow(), [crate::chat_ui::plan_door::draft(PLAN.trim_end())], "a new Thread is asked for with the lead and the plan whole");
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    assert!(cx.update(|cx| view.read(cx).ask_now(cx).is_some()), "the question still waits in this Thread");
}

#[gpui_kit::test]
fn the_row_for_here_is_the_button_and_the_row_for_copy_puts_the_plan_on_the_clipboard_and_answers_nothing(cx: &mut TestAppContext) {
    // Two windows, one after the other, each in its own block (a window lock is taken once by a thread).
    {
        let (_guard, handle, _terminal, _view) = asked(cx, plan_turn(false));
        arrow_open(cx, handle);
        forget_told();
        cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-1-implement-here")).unwrap();
        assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(0) }], "Implement here is what the button does");
    }
    {
        let (_guard, handle, _terminal, _view) = asked(cx, plan_turn(false));
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
        arrow_open(cx, handle);
        forget_told();
        cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-ask-1-implement-copy")).unwrap();
        let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
        assert_eq!(copied.as_deref(), Some(PLAN.trim_end()), "the plan as the agent wrote it");
        assert!(said_so().is_empty(), "and nothing is answered: {:?}", said_so());
    }
}

#[gpui_kit::test]
fn a_permission_that_is_no_plan_is_the_card_it_was(cx: &mut TestAppContext) {
    let events = vec![
        Event::User { text: "run it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "t-1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "cargo test".into(),
            details: vec![Detail::Output("cargo test".into())],
            offers: vec!["Allow".into(), "Reject".into()],
            shape: chat::Shape { call: Some("t-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], ..Default::default() },
        },
    ];
    let (_guard, handle, _terminal, view) = asked(cx, events);
    cx.update_window(handle, |_, window, cx| {
        let boxes = settled(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-1-implement-more"), "no arrow on a command: {:?}", names_with(&boxes, "chat-ask-1"));
        assert!(!question_of(&view, cx).starts_with("Plan ready"), "no head of a plan: {:?}", question_of(&view, cx));
        assert_ne!(view.read(cx).says, FIELD_WORDS);
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert!(said_so().is_empty(), "Return on an empty field answers no command: {:?}", said_so());
    })
    .unwrap();
}
