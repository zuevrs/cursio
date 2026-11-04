//! A question typed at once into `Ask on the side` (b773, fix189 t5). The card draws its field while it still says `Opening the side...`, and a question that
//! was typed and sent in that phase was dropped with no word: the text stayed in the field, nothing was sent, and the side (up and holding to its mode a
//! moment later) was never asked (the first run of `side_thread_folder_gui.sh` on r170: the stand-in's log had no prompt after 16 s). It is held now: the field
//! keeps it, the card says in one line that it goes when the side is open, and it is sent by itself, once, when the side is up. A side that failed sends
//! nothing and keeps the text, and a Thread that ends while the question waits sends nothing either. One test for each way the phase goes.

use super::*;

const QUESTION: &str = "which file starts it?";

fn typed(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).side_field(cx).expect("the card has a field").read(cx).value().to_string())
}

/// A card that is still opening, with a question typed into its field and Return pressed, as a person does who types fast after the key.
fn asked_at_once(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, QUESTION);
    press(cx, handle, "enter");
    (guard, handle, terminal, view, standing)
}

fn the_card_says_it_waits(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    let boxes = drawn(cx, handle, view, 860.0, 700.0);
    boxes.contains_key("chat-side-note") && boxes.contains_key("chat-side-starting")
}

#[gpui_kit::test]
fn a_question_sent_while_the_side_opens_is_held_and_goes_by_itself_when_the_side_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = asked_at_once(cx);
    let had = what_the_thread_has(cx, &terminal);
    assert_eq!(phase(cx, &view), Some(("starting", None)));
    assert!(said_so().is_empty(), "nothing goes to a side that is not up: {:?}", said_so());
    assert_eq!(typed(cx, &view), QUESTION, "the field keeps what was typed");
    assert!(the_card_says_it_waits(cx, handle, &view), "the card says in a line that the question goes when the side is open");
    // The side comes up: the question goes by itself, the field is empty and the line is gone.
    side_hears(cx, &standing, hello("s2"));
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }], "one thing was said, and it is the question");
    assert_eq!(typed(cx, &view), "", "the field is empty again");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-note") && !boxes.contains_key("chat-side-starting"), "nothing says that it waits any more");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "and the Thread has neither the question nor the answer");
}

#[gpui_kit::test]
fn a_question_sent_when_the_side_is_up_goes_at_once_and_the_card_says_nothing_of_waiting(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, QUESTION);
    press(cx, handle, "enter");
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }]);
    assert_eq!(typed(cx, &view), "");
    assert!(!drawn(cx, handle, &view, 860.0, 700.0).contains_key("chat-side-note"));
}

#[gpui_kit::test]
fn a_question_that_waited_for_a_side_that_failed_is_not_sent_and_stays_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = asked_at_once(cx);
    let had = what_the_thread_has(cx, &terminal);
    assert!(the_card_says_it_waits(cx, handle, &view), "it waited before the side failed");
    let why = "Claude Code did not take `plan` for its `mode`: it cannot be asked on the side, which only reads";
    side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view), Some(("failed", Some(why.to_string()))));
    assert!(said_so().is_empty(), "a side that failed is sent nothing: {:?}", said_so());
    assert_eq!(typed(cx, &view), QUESTION, "the text stays, so that it is not lost");
    assert!(boxes.contains_key("chat-side-failed"), "the card says why, in its own line");
    assert!(!boxes.contains_key("chat-side-note"), "and no longer says that the question will go");
    assert_eq!(what_the_thread_has(cx, &terminal), had);
}

#[gpui_kit::test]
fn a_return_pressed_again_while_the_question_waits_does_not_send_it_twice(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, standing) = asked_at_once(cx);
    press(cx, handle, "enter");
    press(cx, handle, "enter");
    assert!(said_so().is_empty());
    side_hears(cx, &standing, hello("s2"));
    // The side tells again (an answer on its way, then ready again): the question was sent once and is not sent again.
    side_hears(cx, &standing, vec![message(QUESTION), Event::Started, Event::Said { text: "src/main.rs".into(), fresh: true }]);
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }], "one question, said once: {:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_that_ends_while_the_question_waits_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view, standing) = asked_at_once(cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Over], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "the Thread ended, and the side with it");
    side_hears(cx, &standing, hello("s2"));
    cx.run_until_parked();
    assert!(said_so().is_empty(), "the side was ended, so it is asked nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn a_card_that_is_closed_while_the_question_waits_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = asked_at_once(cx);
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "Escape ends the side");
    side_hears(cx, &standing, hello("s2"));
    cx.run_until_parked();
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_question_that_is_taken_out_of_the_field_while_it_waits_is_not_sent_and_the_line_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = asked_at_once(cx);
    assert!(the_card_says_it_waits(cx, handle, &view));
    type_in_the_side(cx, handle, &view, "");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-note"), "an empty field has nothing that goes");
    side_hears(cx, &standing, hello("s2"));
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_word_that_begins_with_a_slash_is_told_so_while_the_side_opens_as_it_is_when_the_side_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    type_in_the_side(cx, handle, &view, "/init");
    press(cx, handle, "enter");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-side-note"), "the card says that no command is run on the side");
    assert_eq!(typed(cx, &view), "/init", "and what was written stays");
    side_hears(cx, &standing, hello("s2"));
    assert!(said_so().is_empty(), "a command is never sent, held or not: {:?}", said_so());
}
