//! The card of a picture that an answer names (`peek`): it comes where the pointer has rested on the chip of the picture (or on a link that names it) or the keyboard has come to the chip, it says
//! where the picture is and what it weighs, and it goes where the pointer leaves, where Escape is pressed, where the keyboard leaves, where the Thread is another one and where a hand moves the list.
//! A press on the chip still shows the picture. Nothing is read until a card is asked for, and a file that is not below the Thread's folder shows no card. No agent runs: the Thread is told by hand
//! and the pictures are of this run's own.

use super::media_row::TINY_PNG;
use super::mentions_and_drafts::a_project;
use super::message_time::{at, boxes, middle, move_to, pass, said, settle, size_to, tell, user};
use super::small_hands::press;
use super::*;
use crate::chat_ui::peek::{REST, vetted};
use gpui_kit::MouseButton;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

// A hand that changes from the pointer to the keyboard, and a picture that is not there.
mod hands;

/// A Thread whose folder has `shots/login.png` (and `a.png`, `b.png`, `c.png`, as small), and in which the agent said `answer`.
fn thread_saying(cx: &mut TestAppContext, name: &str, answer: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, PathBuf) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // A window that is not the one in front hears no change of the keyboard's place (GPUI tells the listeners of focus only for the window in front), so the window is brought to the front.
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    let dir = a_project(name);
    std::fs::create_dir_all(dir.join("shots")).unwrap();
    for each in ["login", "a", "b", "c"] {
        std::fs::write(dir.join(format!("shots/{each}.png")), TINY_PNG).unwrap();
    }
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("show me"), said(answer)]);
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view, dir)
}

/// Time goes by on the clock that the wait for the pointer runs on, and what is waiting runs.
fn wait(cx: &mut TestAppContext, handle: AnyWindowHandle, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
    settle(cx, handle);
}

/// The pointer has been still for the time that asks for the card, and what the disk was asked has answered.
fn rest(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    wait(cx, handle, REST + Duration::from_millis(20));
}

fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
    settle(cx, handle);
}

/// A step of the wheel over the Thread.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(x), px(y)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-60.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        };
        window.dispatch_event(gpui_kit::PlatformInput::Scroll(event), cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, handle);
}

fn asked(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).peek.is_asked())
}

fn waiting(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).peek.is_waiting())
}

fn up(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).peek.is_up())
}

/// What the Thread asked the window to show.
fn opening(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<PathBuf>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let listening = seen.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::OpenFile(path) = event {
                listening.borrow_mut().push(path.clone());
            }
        })
        .detach()
    });
    seen
}

/// The names of the stops of the chips of pictures that the keyboard may come to.
fn stops_of_chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    let mut names: Vec<String> = cx.update(|cx| view.read(cx).stops.borrow().keys().filter(|name| name.starts_with("peek-")).cloned().collect());
    names.sort();
    names
}

/// The keyboard comes to the stop called `name`.
fn focus_stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle(name, cx);
        window.focus(&stop, cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, handle);
}

/// The keyboard comes to the first chip of a picture that the Thread has.
fn focus_first_stop(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    let stops = stops_of_chips(cx, view);
    focus_stop(cx, handle, view, &stops[0]);
}

fn here(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap()
}

#[gpui_kit::test]
fn the_card_of_a_picture_comes_where_the_pointer_has_rested_on_its_chip_and_not_before(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-rest", "The screen is in `shots/login.png`.");
    let picture = dir.join("shots/login.png");
    let found = boxes(cx, handle);
    let chip = at(&found, "chat-file-chip-login.png");
    assert!(!found.contains_key("chat-peek"), "no card is drawn until a hand has asked for one");
    assert_eq!(vetted(&picture), 0, "the chip is drawn and the disk is not asked about its picture");
    let (x, y) = middle(chip);
    move_to(cx, handle, x, y);
    assert!(waiting(cx, &view) && !asked(cx, &view), "the pointer is on the chip and the wait has begun");
    wait(cx, handle, REST / 2);
    assert!(!boxes(cx, handle).contains_key("chat-peek"), "half of the wait brings no card");
    assert_eq!(vetted(&picture), 0, "and no read");
    wait(cx, handle, REST);
    let found = boxes(cx, handle);
    let card = at(&found, "chat-peek");
    assert_eq!(vetted(&picture), 1, "the picture was looked at once, when the card was asked for");
    assert!(card.1 + card.3 <= chip.1 + 1.0 || card.1 >= chip.1 + chip.3 - 1.0, "the card hangs over the chip or under it and does not cover it: {card:?} {chip:?}");
    let (caption, facts, gone) = cx.update(|cx| view.read(cx).peek.card_words(cx)).expect("the card of a picture");
    assert_eq!(caption.as_deref(), Some("shots/login.png"), "it says where the picture is");
    assert!(facts.as_deref().is_some_and(|facts| facts.starts_with("1 \u{d7} 1 \u{b7} ")), "and how big it is and what it weighs: {facts:?}");
    assert!(!gone);
}

#[gpui_kit::test]
fn a_pointer_that_passes_over_a_chip_brings_no_card_and_asks_the_disk_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-pass", "See `shots/a.png`, `shots/b.png` and `shots/c.png`.");
    let found = boxes(cx, handle);
    for each in ["a", "b", "c"] {
        let (x, y) = middle(at(&found, &format!("chat-file-chip-{each}.png")));
        move_to(cx, handle, x, y);
        wait(cx, handle, Duration::from_millis(120));
    }
    move_to(cx, handle, 4.0, 4.0);
    wait(cx, handle, REST * 3);
    assert!(!asked(cx, &view) && !waiting(cx, &view), "a pointer that went on brings nothing");
    for each in ["a", "b", "c"] {
        assert_eq!(vetted(&dir.join(format!("shots/{each}.png"))), 0, "{each} was not looked at");
    }
    assert!(!boxes(cx, handle).contains_key("chat-peek"));
}

#[gpui_kit::test]
fn a_move_on_the_chip_begins_the_wait_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-move", "The screen is in `shots/login.png`.");
    let found = boxes(cx, handle);
    let (x, y) = middle(at(&found, "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    wait(cx, handle, Duration::from_millis(300));
    move_to(cx, handle, x + 3.0, y);
    wait(cx, handle, Duration::from_millis(300));
    assert!(!asked(cx, &view), "600 ms have gone by since the pointer came, and 300 since it moved: not still for long enough");
    wait(cx, handle, Duration::from_millis(100));
    assert!(up(cx, &view), "400 ms of stillness bring the card");
}

#[gpui_kit::test]
fn the_card_goes_where_the_pointer_leaves_the_chip(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-leave", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    move_to(cx, handle, 4.0, 4.0);
    assert!(!asked(cx, &view), "the pointer is not on the chip any more");
    assert!(!boxes(cx, handle).contains_key("chat-peek"));
}

#[gpui_kit::test]
fn escape_puts_the_card_away_and_is_no_more_than_that(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-escape", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    // The keyboard is in the Thread, as it is where a person types (Escape goes where the keyboard is: the Thread's own handler of it is on the path from the field).
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).unwrap();
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    press_key(cx, handle, "escape");
    assert!(!asked(cx, &view) && !boxes(cx, handle).contains_key("chat-peek"), "Escape puts the card away");
    assert!(boxes(cx, handle).contains_key("chat-file-chip-login.png"), "the chip is as it was");
    // The pointer is still on the chip, and the card does not come back by itself, nor where the pointer moves a little on the chip.
    wait(cx, handle, REST * 3);
    move_to(cx, handle, x + 2.0, y);
    wait(cx, handle, REST * 3);
    assert!(!asked(cx, &view), "the card that was put away stays away until the pointer has left the chip and come to it again");
    move_to(cx, handle, 4.0, 4.0);
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view), "the pointer came to the chip again");
}

#[gpui_kit::test]
fn a_press_on_the_chip_shows_the_picture_as_it_did_and_puts_the_card_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-press", "The screen is in `shots/login.png`.");
    let opened = opening(cx, &view);
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(*opened.borrow(), [dir.join("shots/login.png")], "a press shows the picture, as it did");
    assert!(!asked(cx, &view), "and the card that hung from the chip does not stand over it");
}

#[gpui_kit::test]
fn the_keyboard_on_a_chip_brings_the_card_and_leaving_the_chip_puts_it_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-keys", "The screen is in `shots/login.png`.");
    let stops = stops_of_chips(cx, &view);
    assert_eq!(stops.len(), 1, "the chip of a picture is a stop of the Tab key: {stops:?}");
    focus_stop(cx, handle, &view, &stops[0]);
    assert_eq!(here(cx, handle).as_deref(), Some(stops[0].as_str()));
    assert!(up(cx, &view) && boxes(cx, handle).contains_key("chat-peek"), "the keyboard on the chip brings the card with no wait");
    // Escape is two steps: the card first, and the keyboard stays on the chip; then, as for every stop of the Thread, the keyboard goes back to the field.
    press_key(cx, handle, "escape");
    assert!(!asked(cx, &view));
    assert_eq!(here(cx, handle).as_deref(), Some(stops[0].as_str()), "the keyboard is where it was");
    press_key(cx, handle, "escape");
    assert_ne!(here(cx, handle).as_deref(), Some(stops[0].as_str()), "the next Escape is the keyboard's way back to the field");
    // The keyboard comes to the chip again: the card comes again, and a key that moves the keyboard on puts it away.
    focus_stop(cx, handle, &view, &stops[0]);
    assert!(up(cx, &view));
    press_key(cx, handle, "tab");
    assert!(!asked(cx, &view), "the keyboard left the chip");
}

#[gpui_kit::test]
fn the_card_follows_the_keyboard_from_one_chip_to_the_next(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-walk", "See `shots/a.png` and `shots/b.png`.");
    let stops = stops_of_chips(cx, &view);
    assert_eq!(stops.len(), 2, "{stops:?}");
    focus_stop(cx, handle, &view, &stops[0]);
    let first = cx.update(|cx| view.read(cx).peek.card_words(cx)).expect("a card").0;
    focus_stop(cx, handle, &view, &stops[1]);
    let second = cx.update(|cx| view.read(cx).peek.card_words(cx)).expect("a card").0;
    assert_ne!(first, second, "each chip has the card of its own picture: {first:?} {second:?}");
    // The stops are named by where the words stand, so which of them is first by name is not which is first in the words.
    let mut places: Vec<String> = [first, second].into_iter().map(|place| place.unwrap_or_default()).collect();
    places.sort();
    assert!(places[0].ends_with("a.png") && places[1].ends_with("b.png"), "{places:?}");
}

#[gpui_kit::test]
fn the_same_picture_named_twice_is_two_stops(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-twice", "First `shots/login.png`, and again `shots/login.png`.");
    assert!(boxes(cx, handle).contains_key("chat-file-chip-login.png"));
    let stops = stops_of_chips(cx, &view);
    assert_eq!(stops.len(), 2, "two places in the words, two stops: {stops:?}");
}

#[gpui_kit::test]
fn a_link_that_names_a_picture_is_a_chip_that_brings_the_card_and_other_links_are_as_they_were(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-link", "Look at [the login screen](shots/login.png), and at [the readme](README.md) and [a page](https://example.com/shots/a.png).");
    let found = boxes(cx, handle);
    let chips: Vec<&String> = found.keys().filter(|name| name.starts_with("chat-file-chip-")).collect();
    assert_eq!(chips, ["chat-file-chip-login.png"], "only the link to a picture of the folder is a chip: {chips:?}");
    let (x, y) = middle(at(&found, "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view), "the card of the picture that the link names");
    let opened = opening(cx, &view);
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(*opened.borrow(), [dir.join("shots/login.png")], "a press on the link shows the picture, as it did");
}

#[gpui_kit::test]
fn a_picture_that_is_gone_says_so_in_its_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-gone", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    std::fs::remove_file(dir.join("shots/login.png")).unwrap();
    move_to(cx, handle, x, y);
    rest(cx, handle);
    let (caption, facts, gone) = cx.update(|cx| view.read(cx).peek.card_words(cx)).expect("a card that says the picture is gone");
    assert!(gone && facts.is_none());
    assert_eq!(caption.as_deref(), Some("shots/login.png"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_picture_that_leads_out_of_the_folder_shows_no_card_and_is_not_read(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let outside = crate::testkit::scratch::fresh("peek-outside");
    std::fs::write(outside.join("secret.png"), TINY_PNG).unwrap();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("peek-leak");
    std::fs::create_dir_all(dir.join("shots")).unwrap();
    std::os::unix::fs::symlink(outside.join("secret.png"), dir.join("shots/leak.png")).unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("show me"), said("It is in `shots/leak.png`.")]);
    pass(cx, handle, &view, 1_000);
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-leak.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(asked(cx, &view) && !up(cx, &view), "the card was asked for, and the file is not below the folder: nothing is shown");
    assert!(!boxes(cx, handle).contains_key("chat-peek"));
}

#[gpui_kit::test]
fn a_picture_that_is_too_much_to_decode_says_so_in_a_note(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("peek-huge");
    std::fs::create_dir_all(dir.join("shots")).unwrap();
    std::fs::write(dir.join("shots/huge.png"), crate::testkit::picture_heads::png(crate::picture_cache::MOST_HEADER_SIDE + 1, 8)).unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("show me"), said("It is in `shots/huge.png`.")]);
    pass(cx, handle, &view, 1_000);
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-huge.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).peek.note_words()), Some("Too large to preview"));
    assert!(boxes(cx, handle).contains_key("chat-peek"), "the note is drawn in the card's place");
}

#[gpui_kit::test]
fn a_file_that_is_no_picture_has_no_card_and_asks_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-text", "It is in `README.md`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-README.md"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(!asked(cx, &view) && !waiting(cx, &view), "a chip of a file that is no picture has the tip that it had");
    assert!(stops_of_chips(cx, &view).is_empty(), "and is no stop of the keyboard for a card");
}

#[gpui_kit::test]
fn a_card_goes_where_the_thread_is_another_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view, _dir) = thread_saying(cx, "peek-switch", "The screen is in `shots/login.png`.");
    let stops = stops_of_chips(cx, &view);
    focus_stop(cx, handle, &view, &stops[0]);
    assert!(up(cx, &view));
    // The same folder, another session: what the card was asked in is not what the Thread is.
    tell(cx, handle, &terminal, &view, vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }]);
    settle(cx, handle);
    assert!(!asked(cx, &view), "a card of the Thread that was is not shown in the one that is");
}

#[gpui_kit::test]
fn a_reading_that_comes_late_is_let_go(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-late", "The screen is in `shots/login.png`.");
    let picture = dir.join("shots/login.png");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    let turn = cx.update(|cx| view.read(cx).peek.turn());
    let info = crate::chat_ui::peek::vet(&dir, &picture).expect("a picture");
    // The pointer leaves; a reading of the card that was asked for before comes after that.
    move_to(cx, handle, 4.0, 4.0);
    assert!(!asked(cx, &view));
    cx.update(|cx| view.update(cx, |view, cx| view.deliver(turn, Some(Ok(info)), cx)));
    settle(cx, handle);
    assert!(!asked(cx, &view) && !boxes(cx, handle).contains_key("chat-peek"), "what a card that was put away is told is not drawn");
}

#[gpui_kit::test]
fn the_wheel_over_the_thread_puts_the_card_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-wheel", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    wheel(cx, handle, x, y);
    assert!(!asked(cx, &view), "the list moves under the pointer: the card goes with it");
}

#[gpui_kit::test]
fn the_wheel_over_the_chip_calls_off_the_wait_for_the_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-wheel-wait", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    assert!(waiting(cx, &view), "the pointer is on the chip and the wait has begun");
    wheel(cx, handle, x, y);
    assert!(!waiting(cx, &view), "the list moves under the pointer: nothing is waited for");
    wait(cx, handle, REST * 2);
    assert!(!asked(cx, &view), "and no card comes where the pointer has not moved since");
}

#[gpui_kit::test]
fn the_card_is_a_layer_that_moves_nothing_and_sends_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-still", "The screen is in `shots/login.png`, and `README.md` is there.");
    forget_told();
    let before = boxes(cx, handle);
    let (x, y) = middle(at(&before, "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    let during = boxes(cx, handle);
    for name in ["chat-file-chip-login.png", "chat-file-chip-README.md"] {
        assert_eq!(at(&before, name), at(&during, name), "{name} stands where it stood while the card is up");
    }
    press_key(cx, handle, "escape");
    move_to(cx, handle, 4.0, 4.0);
    focus_first_stop(cx, handle, &view);
    press_key(cx, handle, "escape");
    assert!(said_so().is_empty(), "nothing was said to the agent: {:?}", said_so());
    let field = cx.update(|cx| view.read(cx).draft(cx));
    assert!(field.is_empty(), "no word was put in the field: {field:?}");
}
