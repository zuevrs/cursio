//! When the effort card asks for a frame (`chat_ui::effort_card::rhythm`, `design16_effort_slider`, `build41_effort_show_polish`): the show of the top
//! stop is a frame at each refresh of the display, and no more than 83 a second, while the card is open, the handle is at the top stop, the window is
//! in front and motion is wanted; the short moves of a choice (the handle's glide and the name's blur) ask the same for a third of a
//! second at most, and for half a second more after the handle's last move (`drag::AFTER_MOVE`, build64 s4); and anywhere else NO frame is asked for. A frame is asked for by a callback for the next frame that the card makes (`Pace`),
//! and these tests deliver the next frame as a display does, at the pace of the refresh they are given, while time goes by on the executor's clock,
//! which is the clock that the card lives by, and count the frames that the card asked for.

use super::*;
use crate::chat_ui::effort_card::frames_asked;
use crate::widgets;
use std::time::Duration;

/// Claude's five levels, the first the agent's own default.
const FIVE: [(&str, &str, &str); 5] = [("default", "Default", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", "Max", "")];

/// The steps that time goes by in: a refresh of a display of 120 Hz (8 ms), so that the card takes every second one (62 frames a second). A
/// display of 60 Hz is `REFRESH_60`.
pub(super) const STEP: Duration = Duration::from_millis(8);
const REFRESH_60: Duration = Duration::from_millis(17);

fn settings_with(current: &str) -> Vec<chat::Setting> {
    let choices = FIVE.iter().map(|(value, name, _)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect();
    vec![
        models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a"),
        chat::Setting { id: "effort".into(), name: "Effort".into(), category: "thought_level".into(), current: current.into(), choices, note: String::new() },
    ]
}

/// Time goes by on the executor's clock, which the card lives by, a refresh at a time (`step`): the next frame is delivered to the window, as the
/// display does it (the callbacks that were asked for run), and the window is drawn, where the card asks again from the frame that it is given.
fn pass_at(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration, step: Duration) {
    let mut gone = Duration::ZERO;
    while gone < by {
        cx.executor().advance_clock(step);
        widgets::advance_clock(step);
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
            window.render_frame(cx)
        })
        .unwrap();
        gone += step;
    }
}

pub(super) fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration) {
    pass_at(cx, handle, by, STEP);
}

/// How many frames the card asked for while `span` went by.
fn frames_in(cx: &mut TestAppContext, handle: AnyWindowHandle, span: Duration) -> u32 {
    let before = frames_asked();
    pass(cx, handle, span);
    frames_asked() - before
}

/// The window is in front, as it is for a person who has clicked it (a window of the test platform is not in front until something brings it).
pub(super) fn bring_to_front(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
}

/// The menu open over Claude's five levels with `lit` the agent's, opened by a press on the chip, and the block of the levels held by the keys.
pub(super) fn card_open(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, lit: &str) {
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
    // The keyboard holds the block (MENDED for `build43_effort_in_menu`: Up from a menu with no row lit goes to it, where it was Down to the row of
    // Effort and Right), so that the block has the keys: the handle is moved by the arrows below.
    key(cx, handle, "up");
    let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-effort-card"), "the card is open: {:?}", names_with(&boxes, "chat-"));
}

/// The agent says the level that it is at now, as an engine does a moment after it has taken a choice (the card's own ask waits for that for
/// three seconds and then goes back to the level in use, which a test that lasts longer than that must not meet).
pub(super) fn confirm(cx: &mut TestAppContext, terminal: &Entity<Terminal>, level: &str) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: settings_with(level) }], cx)));
}

pub(super) fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
}

#[gpui_kit::test]
fn a_card_at_a_lower_stop_asks_for_no_frame_and_the_show_asks_at_the_pace_of_the_display_at_the_top_and_none_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "high");
    // The first frames of the card (it has just come) settle: the card at a lower stop with nothing moving asks for nothing.
    pass(cx, handle, Duration::from_millis(500));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "at a lower stop, at rest, the card asks for no frame at all");

    // End: the handle goes to the top stop and the name comes in; after that the show asks for a frame at the pace of the display. A display of
    // 120 Hz (the steps of 8 ms) gets every second refresh: 62 or 63 frames a second, never more than 66.
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    pass(cx, handle, Duration::from_millis(600));
    let shown = frames_in(cx, handle, Duration::from_secs(2));
    assert!((118..=132).contains(&shown), "sixty frames a second for two seconds at the top stop on a display of 120 Hz: {shown}");

    // Home: the handle leaves the top stop, the show is called off and so is every frame that it asked for.
    // MENDED for build64 s4: the trail and the press of the handle settle for half a second after its last move (`drag::AFTER_MOVE`), and the move
    // itself, the glide and the sweep out, takes some 0.3 s, so the count of "no frame at all" begins after 0.9 s and not after 0.6 s.
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    pass(cx, handle, Duration::from_millis(900));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "off the top stop, after the short moves, no frame is asked for");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_short_moves_of_a_choice_ask_for_a_frame_at_the_pace_of_the_display_for_a_third_of_a_second_at_most(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "low");
    pass(cx, handle, Duration::from_millis(500));
    // One stop up: the handle glides (140 ms) and the name of the new level comes out of its blur (a quarter of a second at most).
    // MENDED for build64 s4: the card asks for frames for half a second after the handle's last move too (`drag::AFTER_MOVE`: the trail thins out and
    // the press settles), so 500 ms after the key are still asked at the pace of the display (at most 36 frames) and the nothing after it
    // begins at 0.8 s.
    key(cx, handle, "right");
    confirm(cx, &terminal, "medium");
    let moving = frames_in(cx, handle, Duration::from_millis(500));
    assert!((1..=36).contains(&moving), "a glide and a name coming out of its blur are some frames and not a stream of them: {moving}");
    pass(cx, handle, Duration::from_millis(300));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(1)), 0, "and then nothing");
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
    assert!((58..=66).contains(&shown), "the window comes to the front and the show moves at the pace of the display: {shown}");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn where_motion_is_off_the_top_stop_is_one_still_frame_and_no_frame_is_asked_for(cx: &mut TestAppContext) {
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
fn a_card_that_is_shut_asks_for_nothing_after_it_and_its_callback_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!(shown >= 50, "the show runs while the card is open at the top: {shown}");
    key(cx, handle, "escape");
    cx.run_until_parked();
    let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-model-menu"), "one Escape shuts the menu with the block");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "a block that is shut asks for no frame");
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
    assert!((58..=66).contains(&shown), "the script says the window is in front: the show moves at the pace of the display: {shown}");
    // The window is brought to the front for real and the script says that it is not: its word is the one that counts.
    bring_to_front(cx, handle);
    crate::notify::pretend_active(Some(false));
    pass(cx, handle, Duration::from_millis(300));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "the script says the window is behind: no frame is asked for");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_display_of_sixty_hertz_gets_a_frame_at_each_refresh_and_one_of_two_hundred_and_fifty_gets_no_more_than_eighty_three_a_second(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(500));
    // A refresh every 17 ms: the card asks at every one of them, which is as many frames as there are refreshes (59 in a second).
    let before = frames_asked();
    pass_at(cx, handle, Duration::from_secs(1), REFRESH_60);
    let at_sixty = frames_asked() - before;
    assert!((57..=60).contains(&at_sixty), "a refresh of 17 ms gets a frame each: {at_sixty}");
    // A refresh every 4 ms (250 Hz, finer than any display) is held to a frame each 12 ms: 83 a second at the most. MENDED for `build73_effort_signatures`
    // (t4): the gap was 15 ms (66 a second, 125 to 134 in two seconds) and a display of 60 Hz whose refresh came 2 ms early lost a frame to it.
    let before = frames_asked();
    pass_at(cx, handle, Duration::from_secs(2), Duration::from_millis(4));
    let at_fast = frames_asked() - before;
    assert!((160..=170).contains(&at_fast), "a refresh of 4 ms is held to a frame each 12 ms, 83 a second: {at_fast} in two seconds");
    key(cx, handle, "escape");
    cx.run_until_parked();
}
