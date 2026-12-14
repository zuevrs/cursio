//! The card of an ssh question and the keyboard of a person who is writing (`controls::card_keys`): a question that comes up while a line holds words leaves the next keys, and the Return that sends
//! them, to the line; Tab brings the keyboard into the card; and a card that has the keyboard is answered by a Return only once a key was used in it, and never by one that is held down. The window
//! is GPUI's test platform with a line of the person's own under the card, and the keys are given to it as a person's are.

use super::*;
use crate::testkit::steps::settle;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::rc::Rc;

/// What the card has answered, as ssh would be given it.
type Answers = Rc<RefCell<Vec<String>>>;

/// The one view of the window: a line that the person writes in, and the card of ssh when one is up.
struct Host {
    line: Entity<Field>,
    card: Option<Entity<AskView>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.line.clone()).children(self.card.clone())
    }
}

fn opened(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Host>) {
    let guard = crate::probe::lock_window();
    let (handle, host) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let line = cx.new(|cx| Field::new("A message", Theme::new(Appearance::Dark), 13.0, window, cx));
            cx.new(|_| Host { line, card: None })
        })
        .expect("a window")
    });
    (guard, handle, host)
}

/// The person has written `words` in the line, and the line has the keyboard.
fn write_in_the_line(cx: &mut TestAppContext, handle: AnyWindowHandle, host: &Entity<Host>, words: &str) {
    handle
        .update(cx, |_, window, cx| {
            host.update(cx, |host, cx| {
                let focus = host.line.read(cx).focus.clone();
                window.focus(&focus, cx);
                host.line.update(cx, |line, cx| line.type_text(words, window, cx));
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    settle(cx, handle);
}

/// A question of ssh that asks for a secret comes up over the window. What the card answers is kept in the list that is returned.
fn put_up(cx: &mut TestAppContext, handle: AnyWindowHandle, host: &Entity<Host>) -> Answers {
    handle
        .update(cx, |_, window, cx| {
            host.update(cx, |host, cx| {
                let question = Question { id: 1, machine: "devbox".into(), text: "Enter passphrase for key '/home/me/.ssh/id_ed25519':".into(), kind: Kind::Secret };
                host.card = Some(cx.new(|cx| AskView::new(question, Theme::new(Appearance::Dark), "Menlo".into(), window, cx)));
                cx.notify();
            })
        })
        .expect("the window is open");
    let answers: Answers = Rc::new(RefCell::new(Vec::new()));
    let log = answers.clone();
    let card = host.read_with(cx, |host, _| host.card.clone()).expect("the card is up");
    cx.update(|cx| {
        cx.subscribe(&card, move |_, event: &AskEvent, _| {
            if let AskEvent::Answered { text, .. } = event {
                log.borrow_mut().push(text.clone());
            }
        })
        .detach();
    });
    settle(cx, handle);
    settle(cx, handle);
    answers
}

/// What the person's line holds.
fn line_says(cx: &mut TestAppContext, host: &Entity<Host>) -> String {
    host.read_with(cx, |host, cx| host.line.read(cx).text().to_string())
}

/// What is typed in the secret of the card.
fn secret_says(cx: &mut TestAppContext, host: &Entity<Host>) -> String {
    host.read_with(cx, |host, cx| host.card.as_ref().map(|card| card.read(cx).typed.read(cx).text().to_string()).unwrap_or_default())
}

#[gpui_kit::test]
fn a_question_of_ssh_that_comes_up_while_a_line_holds_words_leaves_the_next_keys_and_the_return_to_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, host) = opened(cx);
    write_in_the_line(cx, handle, &host, "half a message");
    let answers = put_up(cx, handle, &host);

    cx.simulate_keystrokes(handle, "x enter");
    cx.run_until_parked();
    assert_eq!(line_says(cx, &host), "half a messagex", "the letter went on where the person was writing");
    assert_eq!(secret_says(cx, &host), "", "nothing of it is in the secret");
    assert!(answers.borrow().is_empty(), "and the Return answered nothing: {:?}", answers.borrow().len());
}

#[gpui_kit::test]
fn tab_gives_the_card_the_keyboard_and_a_return_then_sends_what_was_typed_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, host) = opened(cx);
    write_in_the_line(cx, handle, &host, "half a message");
    let answers = put_up(cx, handle, &host);

    cx.simulate_keystrokes(handle, "tab");
    cx.simulate_keystrokes(handle, "p w enter");
    cx.run_until_parked();
    assert_eq!(*answers.borrow(), ["pw"], "the keys after Tab are the card's, and ssh is given what was typed");
    assert_eq!(line_says(cx, &host), "half a message", "the line keeps what it held");
}

#[gpui_kit::test]
fn a_card_that_has_the_keyboard_is_answered_by_a_return_only_after_a_key_was_used_in_it_and_not_by_a_held_one(cx: &mut TestAppContext) {
    let (_guard, handle, host) = opened(cx);
    // Nothing in the window has the keyboard, so the card takes it.
    let answers = put_up(cx, handle, &host);

    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert!(answers.borrow().is_empty(), "a Return that was there before any key was used in the card answers nothing");

    cx.simulate_keystrokes(handle, "p w");
    let held = KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("enter").expect("a key"), is_held: true, prefer_character_input: false };
    cx.update_window(handle, |_, window, cx| window.dispatch_event(gpui_kit::PlatformInput::KeyDown(held), cx)).expect("the window is open");
    cx.run_until_parked();
    assert!(answers.borrow().is_empty(), "a Return that is held down answers nothing either");

    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(*answers.borrow(), ["pw"], "a Return that is pressed sends what was typed");
}
