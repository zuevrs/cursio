//! When the effort card asks for a frame (`chat_ui::effort_card::rhythm`, `design16_effort_slider`): the show of the top stop is a frame every
//! twelfth of a second while the card is open, the handle is at the top stop, the window is in front and motion is wanted; the short moves of a
//! choice (the handle's glide and the letters of the name) are a frame each sixtieth of a second for a third of a second at most; and anywhere
//! else NO frame is asked for. A frame is asked for by a timer that the card makes (`Asks`) and that goes off, and these tests count the timers
//! that went off while time went by on the executor's clock, which is the clock that the card lives by.

use super::*;
use crate::chat_ui::effort_card::frames_asked;
use crate::widgets;
use std::time::Duration;

/// Claude's five levels, the first the agent's own default.
const FIVE: [(&str, &str, &str); 5] = [("default", "Default", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", "Max", "")];

/// The steps that time goes by in: finer than a tick of the show (a twelfth of a second).
const STEP: Duration = Duration::from_millis(20);

fn settings_with(current: &str) -> Vec<chat::Setting> {
    let choices = FIVE.iter().map(|(value, name, _)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect();
    vec![
        models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a"),
        chat::Setting { id: "effort".into(), name: "Effort".into(), category: "thought_level".into(), current: current.into(), choices, note: String::new() },
    ]
}

/// Time goes by on the executor's clock, which the card lives by, and the window is drawn at each step as it would be where something asked
/// for a frame: the card asks again from the frame that it is given, so a window that is drawn more often than asked changes nothing.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration) {
    let mut gone = Duration::ZERO;
    while gone < by {
        cx.executor().advance_clock(STEP);
        widgets::advance_clock(STEP);
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        gone += STEP;
    }
}

/// How many frames the card asked for while `span` went by: the timers that went off.
fn frames_in(cx: &mut TestAppContext, handle: AnyWindowHandle, span: Duration) -> u32 {
    let before = frames_asked();
    pass(cx, handle, span);
    frames_asked() - before
}

/// The window is in front, as it is for a person who has clicked it (a window of the test platform is not in front until something brings it).
fn bring_to_front(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
}

/// The card open over Claude's five levels with `lit` the agent's, opened by a press on the chip and on the row of `Effort`.
fn card_open(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, lit: &str) {
    let items = settings_with(lit);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(&items, "model")), cx);
        window.render_frame(cx);
    })
    .unwrap();
    // The keyboard opens it (Down to the row of Effort, Right), so that the card has the keys: the handle is moved by the arrows below.
    key(cx, handle, "down");
    key(cx, handle, "right");
    let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-effort-card"), "the card is open: {:?}", names_with(&boxes, "chat-"));
}

/// The agent says the level that it is at now, as an engine does a moment after it has taken a choice (the card's own ask waits for that for
/// three seconds and then goes back to the level in use, which a test that lasts longer than that must not meet).
fn confirm(cx: &mut TestAppContext, terminal: &Entity<Terminal>, level: &str) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: settings_with(level) }], cx)));
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
}

#[gpui_kit::test]
fn a_card_at_a_lower_stop_asks_for_no_frame_and_the_show_asks_for_twelve_a_second_at_the_top_and_none_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "high");
    // The first frames of the card (it has just come) settle: the card at a lower stop with nothing moving asks for nothing.
    pass(cx, handle, Duration::from_millis(500));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "at a lower stop, at rest, the card asks for no frame at all");

    // End: the handle goes to the top stop and the name comes in; after that the show asks for a frame each twelfth of a second.
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    pass(cx, handle, Duration::from_millis(600));
    let shown = frames_in(cx, handle, Duration::from_secs(2));
    assert!((22..=26).contains(&shown), "twelve frames a second for two seconds at the top stop: {shown}");

    // Home: the handle leaves the top stop, the show is called off and so is every frame that it asked for.
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    pass(cx, handle, Duration::from_millis(600));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "off the top stop, after the short moves, no frame is asked for");
    key(cx, handle, "escape");
    cx.run_until_parked();
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_short_moves_of_a_choice_ask_for_at_most_a_frame_each_sixtieth_for_a_third_of_a_second(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "low");
    pass(cx, handle, Duration::from_millis(500));
    // One stop up: the handle glides (140 ms) and the name of the new level comes in (a third of a second at most).
    key(cx, handle, "right");
    confirm(cx, &terminal, "medium");
    let moving = frames_in(cx, handle, Duration::from_millis(500));
    assert!((1..=24).contains(&moving), "a glide and a name coming in are some frames and not a stream of them: {moving}");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(1)), 0, "and then nothing");
    key(cx, handle, "escape");
    cx.run_until_parked();
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_shows_no_show_and_asks_for_no_frame_at_the_top_stop(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(500));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "the handle is at the top, but nobody is looking at the window: no frame is asked for");
    bring_to_front(cx, handle);
    pass(cx, handle, Duration::from_millis(100));
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!((10..=14).contains(&shown), "the window comes to the front and the show moves at twelve a second: {shown}");
    key(cx, handle, "escape");
    cx.run_until_parked();
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn where_motion_is_off_the_top_stop_is_one_still_frame_and_no_timer_is_made(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        card_open(cx, handle, &terminal, &view, "max");
        let before = frames_asked();
        pass(cx, handle, Duration::from_secs(2));
        assert_eq!(frames_asked() - before, 0, "motion is off: the show is drawn once, standing still, and nothing asks for another frame");
        key(cx, handle, "home");
        pass(cx, handle, Duration::from_secs(1));
        assert_eq!(frames_asked() - before, 0, "and no short move asks for frames either");
    }));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn a_card_that_is_shut_asks_for_nothing_after_it_and_its_timer_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!(shown >= 10, "the show runs while the card is open at the top: {shown}");
    key(cx, handle, "escape");
    cx.run_until_parked();
    let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!boxes.contains_key("chat-effort-card"), "Escape shuts the card");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "a card that is shut asks for no frame");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

/// What a script says of the window (`active yes` and `active no`, `notify::pretend_active`) stands for the window being in front or not, as it does
/// for the notices: an offscreen window never gets the keyboard, so a script that wants to see the show has no other way to ask for it.
struct Pretend;

impl Drop for Pretend {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

#[gpui_kit::test]
fn a_script_that_says_the_window_is_in_front_gets_the_show_and_one_that_says_it_is_behind_gets_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let _pretend = Pretend;
    // Nothing has brought the window to the front, and the script says that it is there.
    crate::notify::pretend_active(Some(true));
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(500));
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!((10..=14).contains(&shown), "the script says the window is in front: the show moves at twelve a second: {shown}");
    // The window is brought to the front for real and the script says that it is not: its word is the one that counts.
    bring_to_front(cx, handle);
    crate::notify::pretend_active(Some(false));
    pass(cx, handle, Duration::from_millis(300));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "the script says the window is behind: no frame is asked for");
    key(cx, handle, "escape");
    cx.run_until_parked();
    key(cx, handle, "escape");
    cx.run_until_parked();
}
