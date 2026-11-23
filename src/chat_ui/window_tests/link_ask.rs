//! A press on a link in the words of the Thread asks first (b3266): `Open external link?` over the Thread with the address whole, and `Open Link` opens it where the setting says, while `Cancel`, Escape and a
//! press beside the card let it go and open nothing. No agent runs: the Thread is told by hand.

use super::message_time::{at, boxes, live_thread_saying, middle};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

const DOCS: &str = "https://example.com/docs";

fn asking(found: &super::message_time::Boxes) -> bool {
    found.contains_key("chat-link-ask")
}

#[gpui_kit::test]
fn a_press_on_a_link_of_another_computer_asks_first_and_only_open_link_opens_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &format!("[Read the whole documentation of the project here]({DOCS})"));
    let answer = at(&boxes(cx, handle), "chat-said-1");
    let (x, y) = (answer.0 + 40.0, answer.1 + 12.0);

    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(cx.opened_url(), None, "a press does not open the address at once");
    let found = boxes(cx, handle);
    assert!(asking(&found), "the card is over the Thread: {:?}", found.keys().filter(|name| name.starts_with("chat-link")).collect::<Vec<_>>());
    for part in ["chat-link-ask-address", "chat-link-ask-open", "chat-link-ask-cancel"] {
        assert!(found.contains_key(part), "{part} is in the card");
    }

    // Cancel lets it go and opens nothing.
    let (cancel_x, cancel_y) = middle(at(&found, "chat-link-ask-cancel"));
    press(cx, handle, cancel_x, cancel_y, MouseButton::Left, 1);
    assert!(!asking(&boxes(cx, handle)), "Cancel puts the card away");
    assert_eq!(cx.opened_url(), None, "and opens nothing");

    // Escape does the same.
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert!(asking(&boxes(cx, handle)), "a press asks again");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(!asking(&boxes(cx, handle)), "Escape puts the card away");
    assert_eq!(cx.opened_url(), None, "and opens nothing");

    // Open Link opens the address.
    press(cx, handle, x, y, MouseButton::Left, 1);
    let (open_x, open_y) = middle(at(&boxes(cx, handle), "chat-link-ask-open"));
    press(cx, handle, open_x, open_y, MouseButton::Left, 1);
    assert_eq!(cx.opened_url().as_deref(), Some(DOCS), "Open Link opens the address");
    assert!(!asking(&boxes(cx, handle)), "and the card goes");
}

fn field_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read_with(cx, |view, _| view.focus.is_focused(window))).unwrap()
}

#[gpui_kit::test]
fn the_card_holds_the_keyboard_return_opens_the_address_and_the_field_has_it_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, &format!("[Read the whole documentation of the project here]({DOCS})"));
    let answer = at(&boxes(cx, handle), "chat-said-1");
    let (x, y) = (answer.0 + 40.0, answer.1 + 12.0);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).unwrap();

    press(cx, handle, x, y, MouseButton::Left, 1);
    assert!(asking(&boxes(cx, handle)), "a press asks");
    assert!(!field_has_the_keyboard(cx, handle, &view), "the card has the keyboard while it is up");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some(DOCS), "Return is Open Link while the card is up");
    assert!(!asking(&boxes(cx, handle)), "and the card goes");
    assert!(field_has_the_keyboard(cx, handle, &view), "the field has the keyboard again");
}

#[gpui_kit::test]
fn a_link_to_a_page_of_this_computer_opens_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "[Open the dev page of the project here](http://localhost:3000/app)");
    let answer = at(&boxes(cx, handle), "chat-said-1");
    press(cx, handle, answer.0 + 40.0, answer.1 + 12.0, MouseButton::Left, 1);
    assert_eq!(cx.opened_url().as_deref(), Some("http://localhost:3000/app"), "a page that is being made is no other place");
    assert!(!asking(&boxes(cx, handle)), "and nothing asks");
}
