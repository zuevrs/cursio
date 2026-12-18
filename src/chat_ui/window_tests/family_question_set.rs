//! A helper that asks a SET of questions, in the bar over a Manager's field, in a real window of GPUI's test context. The offers that the
//! queue has of a set are those of its first question, and no press of one of them answers the set (`ChatView::answer_from_board`: the
//! Thread's card pages through the questions and sends them together). A button for one of them looked like the answer and only opened the
//! Thread, so the row of a set has one door instead, `Open all questions`, which opens the Thread and sends nothing; a question that is
//! asked alone keeps its buttons, and a press of one is its answer. What the window does with the door is
//! `workspace/overview/family_question_set_tests.rs`.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::click_named;
use super::*;
use crate::family::{Bar, Kin, Offers};
use crate::rail::Look;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

const CHOICES: [&str; 3] = ["Clean", "Review", "Ship it"];

/// A pane that asks `said`: a set of `questions` questions when that is given (its Thread's number for the ask is 31), else one question with `CHOICES`.
fn asking(pane: u32, said: &str, questions: Option<usize>) -> Kin {
    let offers = match questions {
        Some(questions) => Some(Offers::of_set(questions, Some(31))),
        None => Offers::new(crate::waiting::choices(&CHOICES), true).map(|offers| offers.for_ask(Some(31))),
    };
    Kin { pane, name: "Tidy the notes".into(), look: Look::Waiting, said: Some(said.into()), offers, how: None, mark: None, held: None }
}

/// The window is told this bar, as the workspace tells it at every drawing.
fn tell(view: &Entity<ChatView>, kids: Vec<Kin>, cx: &mut App) {
    let bar = Bar::new(kids, None);
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

/// What the bar of the window asked of the window: the doors and the answers that were pressed, in order.
fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<String>>> {
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FamilyOpen(pane) => log.borrow_mut().push(format!("open {pane}")),
            ChatEvent::FamilyChoose(pane, press) => log.borrow_mut().push(format!("choose {pane} {}", press.option)),
            ChatEvent::FamilyAnswer(pane, words) => log.borrow_mut().push(format!("answer {pane} {words}")),
            _ => {}
        })
        .detach()
    });
    heard
}

fn names_of(boxes: &Boxes, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// The pane is drawn 720 wide, three times so that what is laid out has settled.
fn size_up(window: &mut Window, cx: &mut App) {
    window.resize(gpui_kit::size(px(720.0), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

#[gpui_kit::test]
fn a_set_of_questions_has_one_door_and_no_button_of_an_answer_and_no_well(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_up(window, cx);
        tell(&view, vec![asking(4, "What to work on?", Some(2))], cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(boxes.contains_key("chat-family-questions-4"), "the door of the set: {:?}", names_of(&boxes, "chat-family-"));
        assert_eq!(names_of(&boxes, "chat-family-choose-4-"), Vec::<String>::new(), "no button of an answer for a set");
        assert!(!boxes.contains_key("chat-family-field-4") && !boxes.contains_key("chat-family-answer-4"), "and no well to write an answer in");
        let (row, door) = (boxes["chat-family-row-4"], boxes["chat-family-questions-4"]);
        assert!(door.0 >= row.0 && door.0 + door.2 <= row.0 + row.2 + 0.5 && door.1 + door.3 <= row.1 + row.3 + 0.5, "the door is inside the row that asks: {door:?} in {row:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_door_of_a_set_opens_the_thread_and_says_and_sends_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let heard = listen(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        size_up(window, cx);
        tell(&view, vec![asking(4, "What to work on?", Some(2))], cx);
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        click_named(window, cx, "chat-family-questions-4");
    })
    .unwrap();
    assert_eq!(&*heard.borrow(), &["open 4".to_string()], "the same door as the Open of the row, and no answer of any kind");
    assert!(said_so().is_empty(), "this Thread told its agent nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn the_door_keeps_what_is_written_in_the_field_of_this_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let heard = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        size_up(window, cx);
        view.update(cx, |view, cx| view.type_text("and then the second one", window, cx));
        tell(&view, vec![asking(4, "What to work on?", Some(2))], cx);
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        click_named(window, cx, "chat-family-questions-4");
        assert_eq!(view.read(cx).draft(cx), "and then the second one", "the person's draft is where it was after the door was pressed");
    })
    .unwrap();
    assert_eq!(&*heard.borrow(), &["open 4".to_string()]);
}

#[gpui_kit::test]
fn a_question_that_is_asked_alone_keeps_its_buttons_and_has_no_door(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let heard = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        size_up(window, cx);
        tell(&view, vec![asking(4, "What to work on?", None)], cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert_eq!(names_of(&boxes, "chat-family-choose-4-"), ["chat-family-choose-4-0", "chat-family-choose-4-1", "chat-family-choose-4-2"], "a button for each choice, as it was");
        assert!(!boxes.contains_key("chat-family-questions-4"), "a single question has no door of a set");
        click_named(window, cx, "chat-family-choose-4-1");
    })
    .unwrap();
    assert_eq!(&*heard.borrow(), &["choose 4 1".to_string()], "a press on a choice is the answer, as it was");
}

#[gpui_kit::test]
fn the_door_is_gone_when_the_set_is_answered_or_the_pane_asks_one_question(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_up(window, cx);
        tell(&view, vec![asking(4, "What to work on?", Some(2))], cx);
        assert!(frames_with_card(window, cx, &view, "chat-foot-chip-agents").contains_key("chat-family-questions-4"));
        // The next thing that the pane asks is one question: its buttons come, and the door is not where it was for a script to find.
        tell(&view, vec![asking(4, "Which one?", None)], cx);
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-family-questions-4"), "{:?}", names_of(&boxes, "chat-family-"));
        assert_eq!(names_of(&boxes, "chat-family-choose-4-").len(), 3);
        // And the set again, then the pane takes the answers and is at work: nothing of either is drawn.
        tell(&view, vec![asking(4, "What to work on?", Some(2))], cx);
        assert!(frames_of(window, cx).contains_key("chat-family-questions-4"));
        let working = Kin { look: Look::Working, said: Some("Tidying".into()), offers: None, ..asking(4, "", None) };
        tell(&view, vec![working], cx);
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-family-questions-4"), "{:?}", names_of(&boxes, "chat-family-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_dump_of_the_bar_says_that_a_set_offers_its_door_and_a_question_its_choices(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| {
        tell(&view, vec![asking(4, "What to work on?", Some(2)), asking(5, "Which one?", None)], cx);
        let dump = view.read(cx).family_describe(cx);
        let row_of = |asks: &str| dump.iter().find(|line| line.contains(&format!("asks: {asks} | offers: "))).cloned().unwrap_or_else(|| panic!("a row that asks {asks}: {dump:?}"));
        let set = row_of("What to work on?");
        assert!(set.ends_with("(2)") && CHOICES.iter().all(|choice| !set.contains(choice)), "the set says its door and how many questions it opens, and none of the first question's choices: {set}");
        assert!(row_of("Which one?").ends_with(&CHOICES.join(" / ")), "a question says its choices in the agent's order");
    })
    .unwrap();
}
