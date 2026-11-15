//! The lit square of the rail is ONE plate that goes from the tile whose card was open to the one whose card is open now (design42, his way A): it used to go out on one tile
//! and come on another in the same frame. It goes on the Settle spring, 135 ms to its far end; where none was lit it comes where it is to be at once, and under Reduce motion
//! it is on the new tile in one step. The numbers of the spring are pinned in `design/springs_tests.rs`; what is read here is where the square is drawn.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::AnyWindowHandle;

/// A pill over `count` agents that are done, with the card of the agent of pane `open` open, and the window it is drawn in.
fn pill_over(count: u32, open: Option<u32>, cx: &mut gpui_kit::TestAppContext) -> (Entity<RailState>, AnyWindowHandle) {
    let agents: Vec<Agent> = (1..=count).map(|pane| agent(pane, Look::Done)).collect();
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        card: open.map(|pane| plain_card(agents[pane as usize - 1].clone())),
        agents,
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) =
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|cx| Pill::new(state.clone(), cx))).expect("a window");
        handle
    });
    (state, handle)
}

/// What the pill draws now, with the window as large as a pill of `count` is: the slots, and the lit square where there is one.
fn drawn_now(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, count: usize) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        let (w, h) = rail::rail_size(count);
        window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        drawn(window, cx, &["rail-slot-1"])
    })
    .unwrap()
}

/// The card of the agent of pane `pane` is the open one.
fn open_card_on(state: &Entity<RailState>, pane: u32, cx: &mut gpui_kit::TestAppContext) {
    state.update(cx, |state, cx| {
        let agent = state.agents[pane as usize - 1].clone();
        state.card = Some(plain_card(agent));
        cx.notify();
    });
}

/// The square stands on slot `slot` (1 for the first): its place to the point, a `DOT` square in the middle of the slot's width.
fn assert_on_the_slot(seen: &Seen, slot: usize, when: &str) {
    let (square, tile) = (seen.of("rail-lit"), seen.of(&format!("rail-slot-{slot}")));
    assert!(
        (square[0] - (tile[0] + plate_left())).abs() < 0.5 && (square[1] - tile[1]).abs() < 0.5,
        "{when}: the square is at {square:?}, and slot {slot} is at {tile:?}"
    );
    assert!(is(square[2], DOT) && is(square[3], DOT), "{when}: the square is a tile's size: {square:?}");
}

#[gpui_kit::test]
fn the_lit_square_glides_from_the_tile_that_was_open_to_the_one_that_is_open_now(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (state, handle) = pill_over(3, None, cx);
    assert!(!drawn_now(cx, handle, 3).has("rail-lit"), "no card is open: no tile is lit");
    // A card opens: the square is on its tile at once (it came from nowhere, and a glide from nowhere would be a thing that flies in).
    open_card_on(&state, 1, cx);
    let seen = drawn_now(cx, handle, 3);
    assert_on_the_slot(&seen, 1, "where the first card opened");
    let (first, last) = (seen.of("rail-slot-1")[1], seen.of("rail-slot-3")[1]);
    // The open card is another one: at the start the square is still where it was, in the middle it is on its way, in the end it is on the new tile.
    open_card_on(&state, 3, cx);
    assert_on_the_slot(&drawn_now(cx, handle, 3), 1, "at the start of the move");
    widgets::advance_clock(Duration::from_millis(67));
    let middle = drawn_now(cx, handle, 3).of("rail-lit")[1];
    assert!(middle > first + 0.25 * (last - first) && middle < last - 0.02 * (last - first), "half way it is between: {first} .. {middle} .. {last}");
    widgets::advance_clock(Duration::from_millis(500));
    assert_on_the_slot(&drawn_now(cx, handle, 3), 3, "at the end of the move");
    // The card is put away: the square goes with it, at once, and the pill is as it was before.
    state.update(cx, |state, cx| {
        state.card = None;
        cx.notify();
    });
    assert!(!drawn_now(cx, handle, 3).has("rail-lit"), "no card is open: no tile is lit");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn the_lit_square_goes_past_a_tile_it_does_not_stop_on_and_comes_back_to_where_it_was_asked_to_stand(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (state, handle) = pill_over(4, Some(1), cx);
    assert_on_the_slot(&drawn_now(cx, handle, 4), 1, "at the start");
    // Turned half way: the card that is open is the second now, and the square, which was on its way to the fourth, goes on from where it is.
    open_card_on(&state, 4, cx);
    drawn_now(cx, handle, 4);
    widgets::advance_clock(Duration::from_millis(60));
    let on_its_way = drawn_now(cx, handle, 4).of("rail-lit")[1];
    open_card_on(&state, 2, cx);
    widgets::advance_clock(Duration::from_millis(1));
    let after = drawn_now(cx, handle, 4);
    assert!((after.of("rail-lit")[1] - on_its_way).abs() < 6.0, "it does not jump when it is turned: {on_its_way} then {:?}", after.of("rail-lit"));
    widgets::advance_clock(Duration::from_millis(600));
    assert_on_the_slot(&drawn_now(cx, handle, 4), 2, "where it was asked to stand in the end");
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn under_reduce_motion_the_lit_square_is_on_the_new_tile_in_one_step(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let _clock = widgets::step_clock_in_test();
    rail::clear_slot_controls();
    let (state, handle) = pill_over(3, Some(1), cx);
    assert_on_the_slot(&drawn_now(cx, handle, 3), 1, "at the start");
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    open_card_on(&state, 3, cx);
    let seen = drawn_now(cx, handle, 3);
    // Put back first, so that an assertion that fails does not leave the flag turned for the next test.
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    widgets::forget_the_ask_for_less_in_test();
    assert_on_the_slot(&seen, 3, "in the first frame, with Reduce motion");
    rail::clear_slot_controls();
}

#[test]
fn a_tile_has_no_ground_while_the_square_is_on_it_and_all_of_it_when_the_square_is_a_slot_away() {
    assert_eq!(ground_of(None, 0), 1.0, "no square, every tile has its ground");
    // At rest on a slot: that tile has none and the others have all of it, exactly, so a picture at rest is what it was before the square could move.
    for on in 0..3 {
        for ix in 0..3 {
            let want = if ix == on { 0.0 } else { 1.0 };
            assert_eq!(ground_of(Some(slot_top(on)), ix), want, "the square on slot {on}, tile {ix}");
        }
    }
    let first = slot_top(1);
    assert_eq!(ground_of(Some(first + 2.0), 1), 0.0, "two points from it the plate is on the tile and the tile has none of its own");
    assert_eq!(ground_of(Some(first + slot_pitch() * (GROUND_BACK_BEYOND + 0.01)), 1), 1.0, "and when it is nearly a slot away the ground is whole again");
}

#[test]
fn the_ground_goes_and_comes_back_by_how_near_the_square_is_and_not_all_at_once_half_way() {
    // Between slot 1 and slot 2 the two tiles have the same part of their ground, and the square is seen between them: some of it, neither all nor none.
    let between = slot_top(1) + slot_pitch() / 2.0;
    let (a, b) = (ground_of(Some(between), 1), ground_of(Some(between), 2));
    assert!((a - b).abs() < 1e-5, "half way between, the two are the same: {a} and {b}");
    assert!(a > 0.05 && a < 0.5, "a part of the ground is there half way, not the most of it: {a}");
    // The nearer the square, the less of it, in one smooth run and never a step back.
    let run: Vec<f32> = (0..=60).map(|step| ground_of(Some(slot_top(1) + slot_pitch() * step as f32 / 60.0), 1)).collect();
    assert!(run.windows(2).all(|pair| pair[0] <= pair[1] + 1e-6), "the farther the square, the more ground: {run:?}");
    assert!(run.windows(2).all(|pair| pair[1] - pair[0] < 0.06), "no step bigger than a twentieth: {run:?}");
}
