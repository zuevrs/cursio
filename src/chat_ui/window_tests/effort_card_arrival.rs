//! What the track does as the handle comes to the top stop and as it leaves (`chat_ui::effort_card::arrival`, `build41_effort_show_polish`, e4): the
//! grid of the show is brought in by a sweep from the handle's end of the track, and taken out by one; the burst, the ring and the sparks are drawn
//! for a handle that came by a move and not for a card that opened on the top stop; where motion is not wanted the grid is there or not at once;
//! and a sweep that is turned round goes on from where it was. The tests read what the painter drew last (`effort_card::drawn`), and time goes by on
//! the executor's clock, a refresh of 8 ms at a time, as it does for `effort_card_frames`.

use super::effort_card_frames::{STEP, bring_to_front, card_open, confirm, key, pass};
use super::*;
use crate::chat_ui::effort_card::{ARRIVAL_LONGEST, SWEEP_IN, SWEEP_OUT, drawn};
use crate::widgets;
use std::time::Duration;

/// How much of the track the grid covered at each of the next `steps` refreshes (none drawn is none covered).
fn covers(cx: &mut TestAppContext, handle: AnyWindowHandle, steps: usize) -> Vec<f32> {
    (0..steps)
        .map(|_| {
            pass(cx, handle, STEP);
            drawn().map_or(0.0, |show| show.cover)
        })
        .collect()
}

/// The time, in seconds from the first of `covers`, of the refresh that `at` is the place of in them.
fn seconds(at: usize) -> f32 {
    (at + 1) as f32 * STEP.as_secs_f32()
}

/// Shuts the menu with the block: one Escape (MENDED for `build43_effort_in_menu`: it took two, the card first and the menu next).
fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    key(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_grid_is_swept_in_from_the_handles_end_when_the_handle_comes_to_the_top_and_swept_out_when_it_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "high");
    pass(cx, handle, Duration::from_millis(500));
    assert!(drawn().is_none(), "at a lower stop there is no grid and no handle at the top stop");

    // End: the handle glides to the top stop (140 ms), and from there the grid is brought in.
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    let way_in = covers(cx, handle, 130);
    assert!(way_in.windows(2).all(|pair| pair[1] >= pair[0]), "the grid only comes further in: {way_in:?}");
    assert!(way_in.windows(2).all(|pair| pair[1] - pair[0] < 0.12), "and in no step is a jump: {way_in:?}");
    let begins = way_in.iter().position(|&cover| cover > 0.0).expect("the grid begins to come in");
    assert!((0.10..=0.30).contains(&seconds(begins)), "it begins when the handle has glided to the top: {} s", seconds(begins));
    let done = way_in.iter().position(|&cover| cover >= 1.0).expect("the grid is all in");
    let took = seconds(done) - seconds(begins);
    assert!((SWEEP_IN - 0.05..=SWEEP_IN + 0.08).contains(&took), "the sweep in takes {SWEEP_IN} s: {took} s");
    assert!(way_in[done..].iter().all(|&cover| cover == 1.0), "and it stays in");

    // Home: the handle leaves, and the grid is taken out from where it was.
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    let mut way_out = Vec::new();
    for _ in 0..90 {
        pass(cx, handle, STEP);
        way_out.push(drawn().map_or(0.0, |show| show.cover));
    }
    assert!(way_out.windows(2).all(|pair| pair[1] <= pair[0]), "the grid only goes further out: {way_out:?}");
    assert!(way_out.windows(2).all(|pair| pair[0] - pair[1] < 0.12), "and in no step is a jump: {way_out:?}");
    assert!(way_out[0] > 0.8, "it begins at once, from all of it: {}", way_out[0]);
    let gone = way_out.iter().position(|&cover| cover <= 0.0).expect("the grid is all out");
    assert!((SWEEP_OUT - 0.06..=SWEEP_OUT + 0.10).contains(&seconds(gone)), "the sweep out takes {SWEEP_OUT} s: {} s", seconds(gone));
    assert!(drawn().is_none(), "when it is out there is no grid, and the handle is not at the top stop");
    shut(cx, handle);
}

#[gpui_kit::test]
fn the_burst_the_ring_and_the_sparks_are_drawn_for_a_handle_that_came_by_a_move_and_not_for_a_card_that_opened_on_the_top_stop(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    // The card opened on the top stop: all of its grid is there from the first frame and nothing of an arrival is drawn, for as long as it stays.
    let first = drawn().expect("the show of the top stop is drawn");
    assert!(first.cover == 1.0 && first.arrival.is_none(), "{first:?}");
    for _ in 0..125 {
        pass(cx, handle, STEP);
        let show = drawn().expect("the show is drawn");
        assert!(show.cover == 1.0 && show.arrival.is_none(), "{show:?}");
    }

    // Down to the first stop and up to the top again: now the handle comes by a move.
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    pass(cx, handle, Duration::from_millis(800));
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    // MENDED for build64: the arrival lasts a second now (the burst's last sparkle is alight to 0.95 s), so the run is long enough to see it end.
    let seen: Vec<Option<f32>> = (0..160)
        .map(|_| {
            pass(cx, handle, STEP);
            drawn().and_then(|show| show.arrival)
        })
        .collect();
    let (first, last) = (seen.iter().position(Option::is_some).expect("an arrival is drawn"), seen.iter().rposition(Option::is_some).unwrap());
    assert!(seen[first..=last].iter().all(Option::is_some), "it is drawn at each frame while it lasts: {seen:?}");
    assert!(last + 1 < seen.len() && seen[last + 1..].iter().all(Option::is_none), "and at none after it");
    let moments: Vec<f32> = seen[first..=last].iter().flatten().copied().collect();
    assert!(moments.windows(2).all(|pair| pair[1] > pair[0]), "each frame is later in it than the one before: {moments:?}");
    assert!(moments[0] < 0.05 && *moments.last().unwrap() < ARRIVAL_LONGEST, "it begins as the handle comes and is over by {ARRIVAL_LONGEST} s: {moments:?}");
    assert!(moments.len() > 60, "and it is drawn for most of the time between: {} frames", moments.len());
    shut(cx, handle);
}

#[gpui_kit::test]
fn where_motion_is_off_the_grid_is_there_or_gone_at_once_and_nothing_of_an_arrival_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        card_open(cx, handle, &terminal, &view, "high");
        pass(cx, handle, Duration::from_millis(200));
        assert!(drawn().is_none());
        key(cx, handle, "end");
        confirm(cx, &terminal, "max");
        pass(cx, handle, STEP * 3);
        let shown = drawn().expect("the show is drawn at the top stop");
        assert!(shown.cover == 1.0 && shown.arrival.is_none(), "the grid is all there at the first frame, and no arrival: {shown:?}");
        pass(cx, handle, Duration::from_millis(900));
        assert!(drawn().is_some_and(|show| show.cover == 1.0 && show.arrival.is_none()));
        key(cx, handle, "home");
        confirm(cx, &terminal, "default");
        pass(cx, handle, STEP * 3);
        assert!(drawn().is_none(), "and it is gone at the first frame of the handle leaving");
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
fn a_sweep_that_is_turned_round_goes_on_from_where_it_was_and_never_jumps(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "high");
    pass(cx, handle, Duration::from_millis(500));
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    // The glide and a part of the sweep in, then the handle goes back down.
    let mut all = covers(cx, handle, 40);
    let turned = *all.last().unwrap();
    assert!((0.2..0.98).contains(&turned), "the sweep is under way when the handle turns: {turned}");
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    all.extend(covers(cx, handle, 90));
    assert!(all.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.12), "no step of the grid is a jump, also where the sweep turns: {all:?}");
    let peak = all.iter().copied().fold(0.0_f32, f32::max);
    assert!(peak >= turned && peak < 1.0, "the grid went out from where it was and never came all in: peak {peak}");
    assert_eq!(*all.last().unwrap(), 0.0);
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_has_the_grid_there_or_gone_at_once_and_no_sweep_and_no_arrival_is_drawn(cx: &mut TestAppContext) {
    // Not brought to the front: a window of the test platform is not in front until something brings it, and a card there draws no sweep.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    card_open(cx, handle, &terminal, &view, "high");
    pass(cx, handle, Duration::from_millis(300));
    assert!(drawn().is_none(), "at a lower stop there is no grid");
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    let mut seen = 0;
    for _ in 0..60 {
        pass(cx, handle, STEP);
        if let Some(show) = drawn() {
            seen += 1;
            assert!(show.cover == 1.0 && show.arrival.is_none(), "from its first frame the grid is all there, and no arrival: {show:?}");
        }
    }
    assert!(seen > 20, "the show is drawn at the top stop: {seen} frames");
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    for _ in 0..60 {
        pass(cx, handle, STEP);
        if let Some(show) = drawn() {
            assert!(show.cover == 1.0, "the grid is all there or gone, never half taken out: {show:?}");
        }
    }
    assert!(drawn().is_none(), "and it is gone once the handle has left");
    shut(cx, handle);
}
