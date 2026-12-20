//! The card of a picture that an answer names when a hand changes from the pointer to the keyboard, or back, and when the picture is not there: the pointer rests on the chip and the keyboard
//! comes to it, the pointer goes and the keyboard stays, the card is put away and asked for again, and a file that was taken off the disk says so to the keyboard as it does to the pointer. A
//! card belongs to the last hand that asked for it, and goes where that hand goes. No agent runs: the Thread is told by hand and the pictures are of this run's own.
use super::*;

/// The keyboard is in the Thread, as it is where a person types (Escape goes where the keyboard is: the Thread's own handler of it is on the path from the field).
fn keyboard_in_the_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).unwrap();
}

#[gpui_kit::test]
fn the_keyboard_that_comes_to_a_chip_the_pointer_rests_on_keeps_its_card_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-hands-over", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view), "the pointer rested on the chip: its card is up");
    let stops = stops_of_chips(cx, &view);
    focus_stop(cx, handle, &view, &stops[0]);
    assert!(up(cx, &view), "the keyboard came to the chip that has its card up: the card is as it was");
    // The pointer goes: the keyboard is on the chip, so the card is not taken from it.
    move_to(cx, handle, 4.0, 4.0);
    assert!(up(cx, &view) && boxes(cx, handle).contains_key("chat-peek"), "the keyboard is on the chip: the card stays where the pointer leaves");
    // The keyboard goes on, and the card goes with it.
    press_key(cx, handle, "tab");
    assert!(!asked(cx, &view) && !boxes(cx, handle).contains_key("chat-peek"), "the keyboard left the chip: the card goes");
}

#[gpui_kit::test]
fn a_card_that_the_keyboard_asked_for_stays_while_the_pointer_comes_and_goes_and_escape_puts_it_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-hands-back", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    focus_first_stop(cx, handle, &view);
    assert!(up(cx, &view), "the keyboard on the chip brings the card with no wait");
    // The pointer comes to the chip, rests there and goes: the card is the keyboard's, and neither the pointer's coming nor its going moves it.
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view), "the pointer on the chip changes nothing");
    move_to(cx, handle, 4.0, 4.0);
    assert!(up(cx, &view), "the pointer left the chip, and the keyboard is on it: the card stays");
    // Escape puts the card away, and the keyboard stays on the chip.
    let stop = stops_of_chips(cx, &view).remove(0);
    press_key(cx, handle, "escape");
    assert!(!asked(cx, &view), "Escape puts the card away");
    assert_eq!(here(cx, handle).as_deref(), Some(stop.as_str()), "the keyboard is where it was");
}

#[gpui_kit::test]
fn the_keyboard_coming_to_a_chip_whose_card_escape_put_away_brings_the_card_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _dir) = thread_saying(cx, "peek-hands-again", "The screen is in `shots/login.png`.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-login.png"));
    keyboard_in_the_thread(cx, handle, &view);
    move_to(cx, handle, x, y);
    rest(cx, handle);
    assert!(up(cx, &view));
    press_key(cx, handle, "escape");
    assert!(!asked(cx, &view), "Escape puts the card away while the pointer is on the chip");
    wait(cx, handle, REST * 3);
    assert!(!asked(cx, &view), "and it does not come back by itself");
    // The keyboard coming to the chip is a hand that asks again.
    focus_first_stop(cx, handle, &view);
    assert!(up(cx, &view), "the keyboard on the chip brings the card");
    move_to(cx, handle, 4.0, 4.0);
    assert!(up(cx, &view), "and the card is the keyboard's: the pointer is gone and it stays");
}

#[gpui_kit::test]
fn a_picture_that_is_gone_says_so_to_the_keyboard_and_escape_puts_the_card_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, dir) = thread_saying(cx, "peek-hands-gone", "The screen is in `shots/login.png`.");
    let stops = stops_of_chips(cx, &view);
    assert_eq!(stops.len(), 1, "{stops:?}");
    std::fs::remove_file(dir.join("shots/login.png")).unwrap();
    focus_stop(cx, handle, &view, &stops[0]);
    let (caption, facts, gone) = cx.update(|cx| view.read(cx).peek.card_words(cx)).expect("a card that says the picture is gone");
    assert!(gone && facts.is_none(), "it says that the file is not there: {caption:?} {facts:?} {gone}");
    assert_eq!(caption.as_deref(), Some("shots/login.png"), "and where it was");
    assert!(boxes(cx, handle).contains_key("chat-peek"), "the card is drawn");
    press_key(cx, handle, "escape");
    assert!(!asked(cx, &view) && !boxes(cx, handle).contains_key("chat-peek"), "Escape puts it away");
    assert_eq!(here(cx, handle).as_deref(), Some(stops[0].as_str()), "the keyboard is on the chip, and nothing was opened or sent");
    assert!(boxes(cx, handle).contains_key("chat-file-chip-login.png"), "the chip is as it was");
}
