//! When the effort card asks for a frame (`chat_ui::effort_card::rhythm`): the cells of a level that is on are drawn at the pace of the level, at most 30 frames a second at
//! the top level and fewer at the lower ones, while the card is open, the window is in front and motion is wanted; the short moves of a choice (the handle's glide, the
//! name coming out of its blur, the press settling) ask at each refresh of the display for half a second at most; and anywhere else (the stop that turns thinking off, a card
//! that is shut, a window that is behind, motion off) NO frame is asked for. A frame is asked for by a callback for the next frame that the card makes (`Pace`), and these
//! tests deliver the next frame as a display does, at the pace of the refresh they are given, while time goes by on the executor's clock, which is the clock that the card
//! lives by, and count the frames that the card asked for.

use super::*;
use crate::chat_ui::effort_card::{drawn, frames_asked};
use crate::widgets;
use std::time::Duration;

/// Claude's five levels, the first the agent's own default.
const FIVE: [(&str, &str, &str); 5] = [("default", "Default", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", "Max", "")];

/// Five levels whose first turns thinking off.
const WITH_OFF: [(&str, &str, &str); 5] = [("off", "Off", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", "Max", "")];

/// The steps that time goes by in: a refresh of a display of 120 Hz (8 ms), so that the card takes every fourth one at the top level. A display of 60 Hz is `REFRESH_60`.
pub(super) const STEP: Duration = Duration::from_millis(8);
const REFRESH_60: Duration = Duration::from_millis(17);

fn settings_of(levels: &[(&str, &str, &str)], current: &str) -> Vec<chat::Setting> {
    let choices = levels.iter().map(|(value, name, _)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect();
    vec![
        models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a"),
        chat::Setting { id: "effort".into(), name: "Effort".into(), category: "thought_level".into(), current: current.into(), choices, note: String::new() },
    ]
}

fn settings_with(current: &str) -> Vec<chat::Setting> {
    settings_of(&FIVE, current)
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

/// The menu open over `levels` with `lit` the agent's, opened by a press on the chip, and the block of the levels held by the keys.
fn card_open_over(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, levels: &[(&str, &str, &str)], lit: &str) {
    let items = settings_of(levels, lit);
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

/// The menu open over Claude's five levels (the first the agent's own default).
pub(super) fn card_open(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, lit: &str) {
    card_open_over(cx, handle, terminal, view, &FIVE, lit);
}

/// The agent says the level that it is at now, as an engine does a moment after it has taken a choice (the card's own ask waits for that for
/// three seconds and then goes back to the level in use, which a test that lasts longer than that must not meet).
pub(super) fn confirm(cx: &mut TestAppContext, terminal: &Entity<Terminal>, level: &str) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: settings_with(level) }], cx)));
}

/// The same for a card over `levels`.
fn confirm_over(cx: &mut TestAppContext, terminal: &Entity<Terminal>, levels: &[(&str, &str, &str)], level: &str) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: settings_of(levels, level) }], cx)));
}

pub(super) fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
}

/// What the last frame of the track drew.
fn seen() -> crate::chat_ui::effort_card::Drawn {
    drawn().expect("the track has been drawn")
}

#[gpui_kit::test]
fn the_stop_that_turns_thinking_off_is_a_still_rail_with_no_cells_and_no_frame_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open_over(cx, handle, &terminal, &view, &WITH_OFF, "off");
    // The first frames of the card (it has just come) settle: at Off, with nothing moving, the card asks for nothing and draws no cell.
    pass(cx, handle, Duration::from_millis(500));
    assert!(seen().cells.is_none(), "at Off there are no cells to draw: {:?}", seen());
    assert_eq!(seen().laid.quads, 0);
    assert_eq!(frames_in(cx, handle, Duration::from_secs(3)), 0, "at the stop that turns thinking off the card asks for no frame at all");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn every_level_that_is_on_draws_its_cells_and_a_higher_one_asks_for_more_frames_and_none_for_more_than_thirty_a_second(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open_over(cx, handle, &terminal, &view, &WITH_OFF, "off");
    pass(cx, handle, Duration::from_millis(500));
    let mut asked = Vec::new();
    let mut strengths = Vec::new();
    for level in ["low", "medium", "high", "max"] {
        key(cx, handle, "right");
        confirm_over(cx, &terminal, &WITH_OFF, level);
        // The glide, the name coming out of its blur and the press settling take a second at most.
        pass(cx, handle, Duration::from_millis(900));
        let cells = seen().cells.unwrap_or_else(|| panic!("{level} is a level that is on and has its cells"));
        strengths.push(cells.strength);
        asked.push(frames_in(cx, handle, Duration::from_secs(2)));
    }
    assert!(strengths.windows(2).all(|pair| pair[0] < pair[1]), "a higher level is a stronger one: {strengths:?}");
    assert!(asked.windows(2).all(|pair| pair[0] <= pair[1]), "a higher level asks for as many frames and more: {asked:?}");
    assert!(asked[0] > 0 && asked[0] < asked[3], "the lowest level that is on asks for fewer than the highest, and for some: {asked:?}");
    assert!(asked.iter().all(|&frames| frames <= 66), "no level asks for more than thirty a second: {asked:?}");
    assert!((50..=66).contains(&asked[3]), "the highest level is drawn about thirty times a second: {asked:?}");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_jump_from_the_highest_level_to_off_stops_every_frame_after_the_short_moves_and_the_way_back_starts_them_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open_over(cx, handle, &terminal, &view, &WITH_OFF, "max");
    pass(cx, handle, Duration::from_millis(500));
    assert!(frames_in(cx, handle, Duration::from_secs(1)) >= 20, "the cells run at the highest level");
    // Home: the handle leaves the top and goes to Off in one move. MENDED for the cells at every level: the glide and the press settle for some 0.7 s (`drag::AFTER_MOVE`),
    // and after that no frame is asked for and no cell is drawn.
    key(cx, handle, "home");
    confirm_over(cx, &terminal, &WITH_OFF, "off");
    pass(cx, handle, Duration::from_millis(900));
    assert!(seen().cells.is_none(), "Off has no cells: {:?}", seen());
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "at Off, after the short moves, no frame is asked for");
    // And one stop up again: the cells come back and so does the pace.
    key(cx, handle, "right");
    confirm_over(cx, &terminal, &WITH_OFF, "low");
    pass(cx, handle, Duration::from_millis(900));
    assert!(seen().cells.is_some(), "a level that is on has its cells again");
    assert!(frames_in(cx, handle, Duration::from_secs(2)) > 10, "and the frames that run them");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_short_moves_of_a_choice_ask_for_a_frame_at_the_pace_of_the_display_for_half_a_second_at_most_and_then_the_cells_go_at_their_own_pace(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open_over(cx, handle, &terminal, &view, &WITH_OFF, "low");
    pass(cx, handle, Duration::from_millis(1_000));
    let resting = frames_in(cx, handle, Duration::from_millis(500));
    // One stop up: the handle glides (140 ms), the name of the new level comes out of its blur (a quarter of a second at most) and the press settles (`drag::AFTER_MOVE`).
    key(cx, handle, "right");
    confirm_over(cx, &terminal, &WITH_OFF, "medium");
    let moving = frames_in(cx, handle, Duration::from_millis(500));
    assert!(moving > resting, "a choice asks for more frames than the cells at rest do: {moving} against {resting}");
    assert!(moving <= 42, "a glide and a name coming out of its blur are the frames of half a second of a display of 120 Hz at the most: {moving}");
    pass(cx, handle, Duration::from_millis(600));
    let at_rest = frames_in(cx, handle, Duration::from_secs(1));
    assert!(at_rest <= 33 && at_rest >= 10, "after the short moves the cells run at their own pace, 30 a second at most: {at_rest}");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_asks_for_no_frame_and_the_clock_of_the_cells_holds_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let _pretend = Pretend;
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(500));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "the handle is at a level that is on, but nobody is looking at the window: no frame is asked for");
    bring_to_front(cx, handle);
    pass(cx, handle, Duration::from_millis(300));
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!((24..=33).contains(&shown), "the window comes to the front and the cells move at their pace: {shown}");
    let before = seen().cells.expect("cells").t;
    // The window goes behind for ten seconds, and when it comes back the cells go on from where they were: the time that was held is not a jump.
    crate::notify::pretend_active(Some(false));
    pass(cx, handle, Duration::from_millis(300));
    let held = seen().cells.expect("cells").t;
    assert_eq!(frames_in(cx, handle, Duration::from_secs(10)), 0, "a window that is behind asks for nothing");
    crate::notify::pretend_active(None);
    pass(cx, handle, Duration::from_millis(300));
    let after = seen().cells.expect("cells").t;
    assert!(held >= before, "the clock went on while the window was in front");
    assert!(after - held <= 1.5, "the cells did not jump for the ten seconds that the window was behind: {held} then {after}");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn where_motion_is_off_a_level_that_is_on_is_one_still_picture_and_off_is_the_bare_rail_and_no_frame_is_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        card_open_over(cx, handle, &terminal, &view, &WITH_OFF, "max");
        let before = frames_asked();
        pass(cx, handle, Duration::from_secs(2));
        assert_eq!(frames_asked() - before, 0, "motion is off: the cells are drawn once, standing still, and nothing asks for another frame");
        let cells = seen().cells.expect("a level that is on has its cells even where nothing moves");
        assert_eq!(cells.t, crate::chat_ui::effort_card::STILL_T, "and they are the still picture of the show");
        key(cx, handle, "home");
        pass(cx, handle, Duration::from_secs(1));
        assert!(seen().cells.is_none(), "at Off there is no cell");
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
    assert!(shown >= 24, "the cells run while the card is open at a level that is on: {shown}");
    key(cx, handle, "escape");
    cx.run_until_parked();
    let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!boxes.contains_key("chat-effort-card") && !boxes.contains_key("chat-model-menu"), "one Escape shuts the menu with the block");
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "a block that is shut asks for no frame");
}

/// What a script says of the window (`active yes` and `active no`, `notify::pretend_active`) stands for the window being in front or not, as it does
/// for the notices: an offscreen window never gets the keyboard, so a script that wants to see the cells move has no other way to ask for them.
struct Pretend;

impl Drop for Pretend {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

#[gpui_kit::test]
fn a_script_that_says_the_window_is_in_front_gets_the_cells_and_one_that_says_it_is_behind_gets_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let _pretend = Pretend;
    // Nothing has brought the window to the front, and the script says that it is there.
    crate::notify::pretend_active(Some(true));
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(500));
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!((24..=33).contains(&shown), "the script says the window is in front: the cells move at their pace: {shown}");
    // The window is brought to the front for real and the script says that it is not: its word is the one that counts.
    bring_to_front(cx, handle);
    crate::notify::pretend_active(Some(false));
    pass(cx, handle, Duration::from_millis(300));
    assert_eq!(frames_in(cx, handle, Duration::from_secs(2)), 0, "the script says the window is behind: no frame is asked for");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_display_of_sixty_hertz_gets_every_second_refresh_and_one_of_two_hundred_and_fifty_no_more_than_thirty_a_second(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(900));
    // A refresh every 17 ms: the highest level takes every second of them, 30 a second (29 in the whole second that the steps make up).
    let before = frames_asked();
    pass_at(cx, handle, Duration::from_secs(1), REFRESH_60);
    let at_sixty = frames_asked() - before;
    assert!((26..=30).contains(&at_sixty), "a refresh of 17 ms gets a frame at every second one: {at_sixty}");
    // A refresh every 4 ms (250 Hz, finer than any display) is held to a frame each 29 ms or more: 34 a second at the most, and the steps of 4 ms make it 32.
    let before = frames_asked();
    pass_at(cx, handle, Duration::from_secs(2), Duration::from_millis(4));
    let at_fast = frames_asked() - before;
    assert!((50..=68).contains(&at_fast), "a refresh of 4 ms is held to about thirty frames a second: {at_fast} in two seconds");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_frame_that_is_drawn_for_another_reason_never_makes_a_second_chain_of_callbacks(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    pass(cx, handle, Duration::from_millis(500));
    // A burst of redraws that the card did not ask for (the pointer over the menu, the Thread behind it): each renders the card, which sees that a callback is waiting.
    for _ in 0..80 {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx)
        })
        .unwrap();
    }
    let shown = frames_in(cx, handle, Duration::from_secs(1));
    assert!((24..=33).contains(&shown), "one chain of callbacks, at the pace of the level: {shown}");
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_model_switched_under_the_open_card_shows_the_new_levels_at_their_own_level_at_once_and_no_level_of_the_old_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open_over(cx, handle, &terminal, &view, &WITH_OFF, "max");
    pass(cx, handle, Duration::from_millis(500));
    let width = seen().handle_x;
    assert!(width > 200.0, "the handle is at the last stop of the first list: {width}");
    // The model changes under the card: three levels, none that turns thinking off, and the agent is at the first of them.
    const THREE: [(&str, &str, &str); 3] = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", "")];
    confirm_over(cx, &terminal, &THREE, "low");
    pass(cx, handle, STEP);
    let now = seen();
    assert!(now.handle_x < 20.0, "the handle is at the first stop of the new list at once and does not glide from the old place: {now:?}");
    let cells = now.cells.expect("a list with no off stop has its cells at every level");
    assert!((cells.strength - 1.0 / 3.0).abs() < 1e-3 && cells.presence == 1.0, "the first of three levels is a third strong: {cells:?}");
    key(cx, handle, "escape");
    cx.run_until_parked();
}
