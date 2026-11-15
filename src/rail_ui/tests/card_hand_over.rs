//! The card of the rail goes from one agent's tile to the next's as one card that moves (his A899f, `rail::hand_over`): the plate's window glides to the new card over `Motion::BASE` and does not hold the
//! new card's height in its first look, and what is in the card is handed over (the card that stood is still drawn in the first frame after the swap, goes, and the one that comes comes in after it). A
//! window of a test is not one that the system moves, so the plan of the glide is read from `way`, which both ways of it are made from, and the card's own view is drawn in a window of its own.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::AnyWindowHandle;

/// Three agents, of which the first has something to say and the third has not, so that their cards are of different heights.
fn three() -> (Vec<Agent>, Card, Card) {
    rail::clear_slot_controls();
    let agents: Vec<Agent> = (1..=3).map(|pane| agent(pane, Look::Done)).collect();
    let mut said = plain_card(agents[0].clone());
    said.agent.message = Some("All the tests pass and the branch is ready to merge.".into());
    said.tail = vec!["$ cargo test".into(), "ok".into()];
    let quiet = plain_card(agents[2].clone());
    (agents, said, quiet)
}

/// Where the card is in the plate's window, and where its top is on the screen: the system's coordinates grow upward and the plate's parts are measured down from the top of its window.
fn card_of(look: &PanelLook) -> rail::plate::Rect {
    look.parts.expect("the plate has parts").card
}

fn top_of(look: &PanelLook) -> f64 {
    look.frame.y + look.frame.h - card_of(look).y
}

#[test]
fn the_plate_goes_from_one_card_to_the_next_over_the_base_time_and_its_first_look_is_short_of_the_next_card() {
    let _turn = one_at_a_time();
    let (agents, said, quiet) = three();
    let plate = |card: &Card| {
        let (pill, look) = looks(screen(), Side::Right, rail::MIDDLE, &agents, Some(card), false);
        plate_look(&pill, look.as_ref(), Side::Right, false, None)
    };
    let (from, to) = (plate(&said), plate(&quiet));
    let (was, next) = (card_of(&from), card_of(&to));
    assert!((was.h - next.h).abs() > 8.0, "the two cards are of different heights: {} and {}", was.h, next.h);
    assert!((top_of(&from) - top_of(&to)).abs() > 8.0, "and stand at different tops: {} and {}", top_of(&from), top_of(&to));
    let path = way(&from, &to, HAND_STEPS);
    assert_eq!(path.len(), HAND_STEPS, "the glide has the steps of the base time");
    // The first look is on its way: between the two cards, and neither the next card's height nor its top.
    let first = &path[0];
    let (low, high) = (was.h.min(next.h), was.h.max(next.h));
    assert!(card_of(first).h > low && card_of(first).h < high && (card_of(first).h - next.h).abs() > 1.0, "the first look is {} high, between {} and {}", card_of(first).h, was.h, next.h);
    assert!((top_of(first) - top_of(&to)).abs() > 1.0, "and its top, {}, is not the next card's, {}", top_of(first), top_of(&to));
    // The last look is the next card's, to the rounding of the mix.
    let last = path.last().expect("a last look");
    assert!((card_of(last).h - next.h).abs() < 0.001 && (top_of(last) - top_of(&to)).abs() < 0.001, "the glide ends on the next card");
    // The time is the base time, not the 135 ms of a card that opens.
    let took = STEP * HAND_STEPS as u32;
    assert!(took <= widgets::Motion::BASE && widgets::Motion::BASE - took < STEP, "{took:?} of {:?}", widgets::Motion::BASE);
    assert!(STEP * (STEPS as u32) < took, "and it is longer than the move of a card that opens");
    rail::clear_slot_controls();
}

/// The card's view alone in a window, with the card of the agent of pane `open` shown, and the state it draws from.
fn card_view_over(open: u32, cx: &mut gpui_kit::TestAppContext) -> (Entity<RailState>, Entity<CardView>, AnyWindowHandle) {
    let agents: Vec<Agent> = (1..=3).map(|pane| agent(pane, Look::Done)).collect();
    let card = plain_card(agents[open as usize - 1].clone());
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents,
        card: Some(card),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx))).expect("a window")
    });
    (state, view, handle)
}

/// One frame of the card's window, and what the card's view says it drew: which agent's card, and how much of it showed.
fn frame(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, view: &Entity<CardView>) -> Option<(Key, f32)> {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    cx.update(|cx| view.read(cx).drawn())
}

/// The card of the agent of pane `pane` is the one that is shown.
fn swap_to(state: &Entity<RailState>, pane: u32, cx: &mut gpui_kit::TestAppContext) {
    state.update(cx, |state, cx| {
        state.card = Some(plain_card(state.agents[pane as usize - 1].clone()));
        cx.notify();
    });
}

/// The agent the reply of the card was last readied for.
fn readied_for(view: &Entity<CardView>, cx: &mut gpui_kit::TestAppContext) -> Option<Key> {
    cx.update(|cx| view.read(cx).prepared.clone().map(|(key, _)| key))
}

#[gpui_kit::test]
fn a_card_that_goes_to_another_agents_is_handed_over_and_is_not_swapped_in_one_frame(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    let (state, view, handle) = card_view_over(1, cx);
    cx.update(|cx| view.update(cx, |view, _| view.hands_over = true));
    let (first, second): (Key, Key) = ((None, 1), (None, 2));
    assert_eq!(frame(cx, handle, &view), Some((first.clone(), 1.0)), "the card of the first agent is drawn whole");
    swap_to(&state, 2, cx);
    // The first frame after the swap still draws the card that stood, whole: the card that comes is not drawn in it, and the reply is not readied for its agent yet.
    assert_eq!(frame(cx, handle, &view), Some((first.clone(), 1.0)), "the first frame after the swap is not the new card");
    assert_eq!(readied_for(&view, cx), Some(first.clone()), "and the reply is still the first agent's");
    // Half way through its half the card that stood is going.
    widgets::advance_clock(Duration::from_millis(25));
    let (key, shows) = frame(cx, handle, &view).expect("a card is drawn");
    assert!(key == first && shows > 0.0 && shows < 1.0, "the card that stood is going: {key:?} at {shows}");
    // After its half it is gone, and the card that comes is drawn, coming in, with the reply readied for its agent.
    widgets::advance_clock(Duration::from_millis(30));
    let (key, shows) = frame(cx, handle, &view).expect("a card is drawn");
    assert!(key == second && shows > 0.0 && shows < 1.0, "the card that comes is coming: {key:?} at {shows}");
    assert_eq!(readied_for(&view, cx), Some(second.clone()), "the reply is the new agent's from the turn");
    // At the end the card is whole, and nothing is left of the hand-over.
    widgets::advance_clock(Duration::from_millis(60));
    assert_eq!(frame(cx, handle, &view), Some((second.clone(), 1.0)), "the new card is whole");
    assert!(cx.update(|cx| view.read(cx).hand.is_none()), "and the hand-over is over");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_card_that_goes_to_a_third_while_the_second_is_coming_in_goes_on_from_where_the_second_stands(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    let (state, view, handle) = card_view_over(1, cx);
    cx.update(|cx| view.update(cx, |view, _| view.hands_over = true));
    frame(cx, handle, &view);
    swap_to(&state, 2, cx);
    frame(cx, handle, &view);
    widgets::advance_clock(Duration::from_millis(75));
    let (key, coming) = frame(cx, handle, &view).expect("a card is drawn");
    assert!(key == (None, 2) && coming > 0.0 && coming < 1.0, "the second card is half in: {key:?} at {coming}");
    // The third is asked for now: the second goes from the opacity it has, not from whole, and the third is not drawn before it is gone.
    swap_to(&state, 3, cx);
    let (key, shows) = frame(cx, handle, &view).expect("a card is drawn");
    assert!(key == (None, 2) && (shows - coming).abs() < 0.05, "the second card goes on from {coming}: {key:?} at {shows}");
    widgets::advance_clock(Duration::from_millis(60));
    let (key, _) = frame(cx, handle, &view).expect("a card is drawn");
    assert_eq!(key, (None, 3), "then the third comes");
    widgets::advance_clock(Duration::from_millis(100));
    assert_eq!(frame(cx, handle, &view), Some(((None, 3), 1.0)));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_card_in_a_window_that_nothing_moves_takes_the_place_of_the_other_in_one_frame(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    let (state, view, handle) = card_view_over(1, cx);
    frame(cx, handle, &view);
    swap_to(&state, 2, cx);
    frame(cx, handle, &view);
    assert_eq!(readied_for(&view, cx), Some((None, 2)), "the reply is readied for the new agent at once");
    assert!(cx.update(|cx| view.read(cx).hand.is_none()), "and nothing is handed over");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn under_reduce_motion_the_card_takes_the_place_of_the_other_in_one_frame(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    let (state, view, handle) = card_view_over(1, cx);
    cx.update(|cx| view.update(cx, |view, _| view.hands_over = true));
    frame(cx, handle, &view);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    swap_to(&state, 2, cx);
    let drawn = frame(cx, handle, &view);
    let (readied, handing) = (readied_for(&view, cx), cx.update(|cx| view.read(cx).hand.is_some()));
    // Put back first, so that an assertion that fails does not leave the flag turned for the next test.
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    widgets::forget_the_ask_for_less_in_test();
    assert_eq!(drawn, Some(((None, 2), 1.0)), "with Reduce motion the new card is drawn whole in the first frame");
    assert_eq!(readied, Some((None, 2)));
    assert!(!handing, "and nothing is handed over");
    rail::clear_slot_controls();
}
