//! The right button on a Thread where nothing inside takes it (`fix476_thread_right_click_menu`, the owner's A998f: «показывать меню при клике правой кнопкой мыши в треде? как в
//! терминале?», answered yes, the same menu): the Thread asks its window for the menu of the pane (`ChatEvent::PaneMenu`), once, where the button is let go. A message, a block of
//! code, a link and the field keep what they had, and the pane asks for nothing there. The Thread is alone in its window here, so what is read is what the window would hear; the lines
//! of the menu that it opens (`Paste`, the pane's group, `Close`, nothing for a screen) are pinned by `workspace::menus`.

use super::message_time::{Boxes, at, boxes, live_thread_saying, middle, settle};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;
use std::cell::RefCell;
use std::rc::Rc;

/// The places at which the Thread asked its window for the menu of the pane, in the order it asked.
type Asked = Rc<RefCell<Vec<(f32, f32)>>>;

/// What the Thread asks of its window while a test runs: the place of each `PaneMenu`, which is held while the second thing that comes back lives.
fn watch(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Asked, impl Sized + use<>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PaneMenu(place) = event {
                kept.borrow_mut().push((f32::from(place.x), f32::from(place.y)));
            }
        })
    });
    (seen, listening)
}

/// The names of what is drawn that begin with `start`.
fn named(found: &Boxes, start: &str) -> Vec<String> {
    found.keys().filter(|name| name.starts_with(start)).cloned().collect()
}

/// Whether the point `(x, y)` is inside the box.
fn holds(one: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= one.0 && x <= one.0 + one.2 && y >= one.1 && y <= one.1 + one.3
}

/// The room of the list under its last row, near the bottom of the list: nothing is drawn there, and the test says so before it presses.
fn empty_room(found: &Boxes) -> (f32, f32) {
    let list = at(found, "chat-transcript");
    let lowest = found
        .iter()
        .filter(|(name, _)| ["chat-said-", "msg-box-", "chat-live-", "chat-footer-"].iter().any(|start| name.starts_with(*start)))
        .map(|(_, one)| one.1 + one.3)
        .fold(0.0_f32, f32::max);
    let place = (list.0 + list.2 / 2.0, list.1 + list.3 - 30.0);
    assert!(place.1 > lowest + 40.0, "the list has room under its last row: the row ends at {lowest}, the list at {:?}", (list.1, list.3));
    place
}

/// The strip between the message of the user and the answer under it, in the middle of it.
fn between_rows(found: &Boxes) -> (f32, f32) {
    let (user, answer) = (at(found, "msg-box-0"), at(found, "chat-said-1"));
    let (from, to) = (user.1 + user.3, answer.1);
    assert!(to - from >= 4.0, "the rows are apart: the message ends at {from}, the answer begins at {to}");
    (user.0 + user.2 / 2.0, (from + to) / 2.0)
}

/// A place on the row under the card that nothing of it holds: the first, from its left, that no chip and no ring of the row covers.
fn on_the_foot(found: &Boxes) -> (f32, f32) {
    let foot = at(found, "chat-foot-line");
    let y = foot.1 + foot.3 / 2.0;
    // What is bigger than the row is a frame of it, not something on it.
    let on_it = |one: &(f32, f32, f32, f32)| one.2 < foot.2 - 1.0 && one.3 < foot.3 + 40.0;
    let free = (0..)
        .map(|step| foot.0 + 8.0 + 6.0 * step as f32)
        .take_while(|x| *x < foot.0 + foot.2 - 8.0)
        .find(|x| !found.values().any(|one| on_it(one) && holds(*one, *x, y)))
        .unwrap_or_else(|| panic!("the foot has a free place: {:?}", named(found, "chat-foot")));
    (free, y)
}

/// The answer as its first line is: a place on its words.
fn on_first_line(found: &Boxes) -> (f32, f32) {
    let answer = at(found, "chat-said-1");
    (answer.0 + 40.0, answer.1 + 12.0)
}

/// The right button goes down on `from` and comes up on `to`, the pointer moving between, as a hand that slides does it.
fn slide(cx: &mut TestAppContext, handle: AnyWindowHandle, from: (f32, f32), to: (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let place = |(x, y): (f32, f32)| gpui_kit::point(px(x), px(y));
        let moved = |spot: (f32, f32), held: Option<MouseButton>| {
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: place(spot), pressed_button: held, modifiers: gpui_kit::Modifiers::none() })
        };
        window.dispatch_event(moved(from, None), cx);
        let down = gpui_kit::MouseDownEvent { button: MouseButton::Right, position: place(from), modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        window.dispatch_event(moved(to, Some(MouseButton::Right)), cx);
        let up = gpui_kit::MouseUpEvent { button: MouseButton::Right, position: place(to), modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// The right button goes down on `place` and is not let go (the pointer left the window, or another program took the release).
fn hold_down(cx: &mut TestAppContext, handle: AnyWindowHandle, place: (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(place.0), px(place.1));
        let moved = gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        let down = gpui_kit::MouseDownEvent { button: MouseButton::Right, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// What the Thread asked of its window, and the menus of its own that are drawn: a press that a row took says by its menu which row did.
fn account(cx: &mut TestAppContext, handle: AnyWindowHandle, asked: &Asked) -> String {
    let found = boxes(cx, handle);
    let menus: Vec<&String> = found.keys().filter(|name| ["msg-menu-", "chat-link-menu", "chat-picture-menu"].iter().any(|start| name.starts_with(*start))).collect();
    format!("asked {:?}, menus drawn {menus:?}", asked.borrow())
}

const ANSWER: &str = "It is fixed, and the tests pass. Nothing here is a link at all, not even one.";

// ---- the room that no row fills ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_right_button_on_the_room_under_the_last_row_asks_for_the_menu_of_the_pane_once_where_it_is_let_go(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = empty_room(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    assert_eq!(*asked.borrow(), [(x, y)], "one ask, at the place the button was let go: {}", account(cx, handle, &asked));
    // A second press asks again, and once more: nothing was kept from the first.
    press(cx, handle, x + 20.0, y - 10.0, MouseButton::Right, 1);
    assert_eq!(*asked.borrow(), [(x, y), (x + 20.0, y - 10.0)], "{}", account(cx, handle, &asked));
}

#[gpui_kit::test]
fn the_right_button_on_the_strip_between_two_rows_asks_for_it_too(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = between_rows(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    assert_eq!(*asked.borrow(), [(x, y)], "{}", account(cx, handle, &asked));
}

#[gpui_kit::test]
fn the_right_button_on_the_foot_under_the_card_asks_for_it_too(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = on_the_foot(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    assert_eq!(*asked.borrow(), [(x, y)], "{}", account(cx, handle, &asked));
}

// ---- what keeps its own menu ------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_right_button_on_his_message_opens_its_menu_and_the_release_that_rises_to_the_root_asks_for_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    // His message opens its menu where the button goes down and leaves the release to rise to the root of the Thread: the root must not take it for its own.
    let (x, y) = middle(at(&boxes(cx, handle), "msg-box-0"));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(!named(&found, "msg-menu-").is_empty(), "his message has its menu: {:?}", found.keys().collect::<Vec<_>>());
    assert!(asked.borrow().is_empty(), "the pane asks for no menu over his message: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_right_button_on_an_answer_opens_its_menu_and_the_pane_asks_for_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(!named(&found, "msg-menu-").is_empty(), "the answer has its menu: {:?}", found.keys().collect::<Vec<_>>());
    assert!(asked.borrow().is_empty(), "the pane asks for no menu over the answer: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_right_button_on_a_block_of_code_opens_the_answers_menu_and_the_pane_asks_for_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, "Run it so:\n\n```sh\ncargo test lexer\n```\n\nThat is the whole change.");
    let (asked, _listening) = watch(&view, cx);
    let found = boxes(cx, handle);
    let block = found
        .iter()
        .find(|(name, _)| name.strip_prefix("chat-code-").is_some_and(|rest| rest.parse::<usize>().is_ok()))
        .map(|(_, one)| *one)
        .unwrap_or_else(|| panic!("the block of code is drawn: {:?}", named(&found, "chat-")));
    let (x, y) = middle(block);
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(!named(&found, "msg-menu-").is_empty(), "the menu of the answer opens over the block: {:?}", found.keys().collect::<Vec<_>>());
    assert!(asked.borrow().is_empty(), "the pane asks for no menu over a block of code: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_right_button_on_a_link_opens_the_links_menu_and_the_pane_asks_for_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, "[Read the whole documentation of the project here](https://example.com/docs)");
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-link-menu-copy"), "the link has its menu: {:?}", named(&found, "chat-link-menu"));
    assert!(asked.borrow().is_empty(), "the pane asks for no menu over a link: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_right_button_in_the_field_is_the_systems_and_the_pane_asks_for_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = middle(at(&boxes(cx, handle), "chat-input"));
    press(cx, handle, x, y, MouseButton::Right, 1);
    assert!(asked.borrow().is_empty(), "the field keeps the system's menu: {:?}", asked.borrow());
}

// ---- what is no click -------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_that_slides_far_and_the_other_buttons_ask_for_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let (x, y) = empty_room(&boxes(cx, handle));
    // A hand that slides from one place to another with the button down is no click.
    slide(cx, handle, (x, y), (x + 80.0, y));
    assert!(asked.borrow().is_empty(), "a slide opens nothing: {:?}", asked.borrow());
    // The left button on the same room keeps its meaning (the keyboard goes to the field) and asks for no menu, and so does the middle one.
    press(cx, handle, x, y, MouseButton::Left, 1);
    press(cx, handle, x, y, MouseButton::Middle, 1);
    assert!(asked.borrow().is_empty(), "the other buttons open nothing: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn a_press_that_was_never_let_go_does_not_turn_the_next_release_of_a_row_into_the_menu(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, ANSWER);
    let (asked, _listening) = watch(&view, cx);
    let found = boxes(cx, handle);
    // The button went down on the room, and the release never came.
    hold_down(cx, handle, empty_room(&found));
    // His message opens its menu on the press and lets the release rise: the press that was held is forgotten, so the release is no one's.
    let (x, y) = middle(at(&found, "msg-box-0"));
    press(cx, handle, x, y, MouseButton::Right, 1);
    assert!(asked.borrow().is_empty(), "the held press was forgotten: {:?}", asked.borrow());
    assert!(!named(&boxes(cx, handle), "msg-menu-").is_empty(), "his message has its menu");
}
