//! Escape on a side whose answer is on its way (his A994, b2433). Closing the card ended the side and its pane, so an answer that was half written was lost
//! with no question asked. The card is only put out of sight now: the side runs on, the answer finishes in it, and `Ask on the side` brings the same card back
//! with the answer in it. A card that is not at work ends as it always did. The close button is the card's Escape (its tip says so), so it does the same.
//! No agent runs: the Thread and the side are told by hand.

use super::asking_states::{QUESTION, ask, names, press_named, up, works};
use super::*;

const ANSWER: &str = "src/main.rs starts it.";

fn thread_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).expect("the window is open")
}

fn hidden(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).side_is_hidden())
}

/// A side that is up, was asked `QUESTION`, and whose program works on the answer and has said its first words of it.
fn answering(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Said { text: ANSWER.into(), fresh: true }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("asking"), "the answer is on its way: {:?}", names(&boxes));
    (guard, handle, view, standing)
}

#[gpui_kit::test]
fn escape_while_an_answer_is_on_its_way_puts_the_card_out_of_sight_and_the_answer_is_there_when_the_card_is_asked_for_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing) = answering(cx);
    forget_told();
    press(cx, handle, "escape");
    // Out of sight and not ended: the side is still the Thread's, its pane is open, and nobody told its agent to stop (a stop would lose the answer too).
    assert!(cx.update(|cx| view.read(cx).side_is_open()) && hidden(cx, &view), "the side is there and its card is out of sight");
    assert_eq!(cx.update(|cx| view.read(cx).side_pane_ended(cx)), Some(false), "its pane was not closed");
    assert!(said_so().is_empty(), "the answer was not stopped: {:?}", said_so());
    let gone = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!gone.keys().any(|name| name.starts_with("chat-side") || name.starts_with("side-")), "no name of the card is drawn: {:?}", names(&gone));
    assert!(thread_has_the_keyboard(cx, handle, &view), "the Thread's field has the keyboard, as it has when the card ends");
    // The answer finishes while the card is away, and that does not bring the card back by itself.
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 4 }]);
    assert_eq!(phase(cx, &view), Some(("ready", None)), "the side finished its answer");
    assert!(hidden(cx, &view), "and the card stays away until it is asked for");
    assert!(!drawn(cx, handle, &view, 860.0, 700.0).keys().any(|name| name.starts_with("chat-side")));
    // Asked for again, as the key does it: the same card is back with the answer in it and the keyboard in its field, and no second side was started.
    assert!(open(cx, handle, &view), "the door is there for a side that is out of sight");
    let back = drawn(cx, handle, &view, 860.0, 700.0);
    for name in ["chat-side-card", "chat-side-answer", "chat-side-field", "chat-side-close", "side-send"] {
        assert!(back.contains_key(name), "{name} is drawn again: {:?}", names(&back));
    }
    assert!(back.keys().any(|name| name.starts_with("chat-said-")), "the answer's row is in the card: {:?}", names(&back));
    assert!(!hidden(cx, &view), "it is in sight");
    assert_eq!(standing.borrow().lines.len(), 1, "the card that came back is the one that was asked: no second side was started");
    assert!(!thread_has_the_keyboard(cx, handle, &view), "the keyboard is in the card's field again");
}

#[gpui_kit::test]
fn the_close_button_with_an_answer_on_its_way_does_what_escape_does(cx: &mut TestAppContext) {
    let (_guard, handle, view, _standing) = answering(cx);
    forget_told();
    press_named(cx, handle, "chat-side-close");
    assert!(hidden(cx, &view), "the button put the card out of sight");
    assert_eq!(cx.update(|cx| view.read(cx).side_pane_ended(cx)), Some(false), "and left the side running");
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn escape_on_a_card_whose_answer_is_over_ends_the_side_as_it_did(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing) = answering(cx);
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 4 }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "nothing is on its way, so Escape ends the side");
    assert!(!drawn(cx, handle, &view, 860.0, 700.0).keys().any(|name| name.starts_with("chat-side")));
}

#[gpui_kit::test]
fn a_side_that_is_out_of_sight_goes_with_the_thread_it_is_beside(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    drawn(cx, handle, &view, 860.0, 700.0);
    press(cx, handle, "escape");
    assert!(hidden(cx, &view));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Over], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "the Thread's program ended, and the side that was out of sight with it");
}
