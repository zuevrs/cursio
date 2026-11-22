//! The three arrows of a Browser head fade in and out over 0.12 s (the table's `FOLLOW_LONG`, an ease-out) as the pointer comes onto the head and leaves it, and a fade that is turned round
//! on its way goes on from the clearness that the person was shown (a part of a pane head that comes with the pointer does that in Rex: 0.12 s ease-out, from the presented opacity, in
//! and out alike). They used to fade in over 100 ms and be gone in the frame after the pointer left. Only their clearness moves: the address and the tools stand where they stood in every frame
//! (`head_steady_tests`). Where motion is not wanted they are whole in the frame that the pointer comes and gone in the frame that it goes.
//!
//! What is read is the opacity that the window recorded for each arrow (`probe::drawn_of`), with the motion clock pinned and stepped by hand: the pointer is where the test puts it, and time
//! goes by only when the test says so.
use super::head_like_thread_tests::{ARROWS, frames, head_of, idle_browser, native_browser, on_and_away, point_at, same};
use super::*;
use crate::workspace::popover_kit as kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

/// The clock goes on by `ms` and the head is drawn at it.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    frames(cx, handle);
}

/// What the last frames drew of the head: how clear each arrow is (none: it is not drawn), and where every other part with a name of the Browser's bar stands.
struct Seen {
    arrows: [Option<f32>; 3],
    parts: BTreeMap<String, [f32; 4]>,
}

fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Seen {
    let spots = kit::spots(cx, handle, "browser-");
    let arrows = ARROWS.map(|name| crate::probe::drawn_of(name).map(|drawn| drawn.4));
    let parts = spots.into_iter().filter(|(name, _)| !ARROWS.contains(&name.as_str())).collect();
    Seen { arrows, parts }
}

/// How clear the arrows are, as one number: they come and go together, and each is as clear as the others. None where they are not drawn.
fn clearness(seen: &Seen, when: &str) -> Option<f32> {
    let drawn: Vec<f32> = seen.arrows.iter().flatten().copied().collect();
    assert!(drawn.is_empty() || drawn.len() == 3, "{when}: the three arrows come and go together: {:?}", seen.arrows);
    assert!(drawn.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 1e-4), "{when}: each is as clear as the others: {:?}", seen.arrows);
    drawn.first().copied()
}

/// The parts that stood in the head at rest stand where they stood: nothing but the arrows' clearness moves.
fn nothing_else_moves(seen: &Seen, rest: &BTreeMap<String, [f32; 4]>, when: &str) {
    for (name, at) in rest {
        let now = seen.parts.get(name).unwrap_or_else(|| panic!("{when}: {name} is drawn: {:?}", seen.parts.keys().collect::<Vec<_>>()));
        assert!(same(*now, *at), "{when}: {name} stands where it stood at rest: {at:?} then {now:?}");
    }
}

/// The arrows fade in over 120 ms as the pointer comes onto the head and out over 120 ms as it leaves, in a head of this pane.
fn fade_both_ways(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) {
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    later(cx, handle, 300);
    let rest = seen(cx, handle);
    assert_eq!(clearness(&rest, "at rest"), None, "the arrows are not drawn at rest: {:?}", rest.arrows);

    // The pointer comes onto the head: the arrows are laid in the frame that it came in, clear, and are on their way after 60 ms, whole after 120.
    point_at(cx, handle, on);
    let begun = clearness(&seen(cx, handle), "the pointer has just come").expect("the arrows are drawn from the first frame, so that nothing is laid out late");
    assert!(begun < 0.05, "the pointer has just come: they are still clear, not whole in one frame: {begun}");
    later(cx, handle, 60);
    let half = seen(cx, handle);
    let coming = clearness(&half, "60 ms after the pointer came").expect("drawn");
    assert!(coming > 0.5 && coming < 0.99, "60 ms in they are on their way, an ease-out is past the middle of its way at half its time, and not whole: {coming}");
    nothing_else_moves(&half, &rest.parts, "60 ms after the pointer came");
    later(cx, handle, 60);
    let whole = seen(cx, handle);
    assert_eq!(clearness(&whole, "120 ms after the pointer came"), Some(1.0), "120 ms in they are whole: {:?}", whole.arrows);
    nothing_else_moves(&whole, &rest.parts, "120 ms after the pointer came");

    // The pointer leaves: they are still whole in the frame that it left, on their way out after 60 ms, and gone after 120 (not drawn: a part that is only clear is a hole).
    point_at(cx, handle, away);
    let left = clearness(&seen(cx, handle), "the pointer has just gone").expect("still drawn: they are not gone in one frame");
    assert!(left > 0.95, "the pointer has just gone: they are still there: {left}");
    later(cx, handle, 60);
    let half = seen(cx, handle);
    let going = clearness(&half, "60 ms after the pointer left").expect("still drawn, and on their way out");
    assert!(going > 0.01 && going < 0.5, "60 ms out they are on their way, neither whole nor gone: {going}");
    nothing_else_moves(&half, &rest.parts, "60 ms after the pointer left");
    later(cx, handle, 60);
    let gone = seen(cx, handle);
    assert_eq!(clearness(&gone, "120 ms after the pointer left"), None, "120 ms out they are gone, not drawn: {:?}", gone.arrows);
    nothing_else_moves(&gone, &rest.parts, "120 ms after the pointer left");
    later(cx, handle, 300);
    assert_eq!(clearness(&seen(cx, handle), "long after"), None, "and they stay gone");
}

#[gpui_kit::test]
fn the_arrows_fade_in_over_120_ms_and_out_over_120_ms_and_nothing_else_of_the_head_moves(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    fade_both_ways(cx, handle, pane);
}

#[gpui_kit::test]
fn the_arrows_of_the_persons_own_pages_fade_the_same_way(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let ((_guard, handle, _ws), pane) = native_browser(cx);
    fade_both_ways(cx, handle, pane);
}

/// A fade that is turned round half way begins from the clearness that the arrows had, so they do not jump to whole or to gone first (neither way).
#[gpui_kit::test]
fn a_fade_that_is_turned_round_at_60_ms_goes_on_from_the_clearness_it_had(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    later(cx, handle, 300);

    // On its way in at 60 ms, the pointer leaves: they start to go from where they are.
    point_at(cx, handle, on);
    later(cx, handle, 60);
    let was = clearness(&seen(cx, handle), "on the way in").expect("drawn");
    assert!(was > 0.5 && was < 0.99, "on its way in: {was}");
    point_at(cx, handle, away);
    let turned = clearness(&seen(cx, handle), "turned round on the way in").expect("still drawn");
    assert!((turned - was).abs() < 0.01, "turned round, they are as clear as they were ({was}), not whole and not gone: {turned}");
    later(cx, handle, 10);
    let next = clearness(&seen(cx, handle), "10 ms after the turn").expect("still drawn");
    assert!(next < turned && next > 0.0, "and they go on out from there: {turned} then {next}");

    // Gone, then on its way out at 60 ms the pointer comes back: they start to come from where they are.
    later(cx, handle, 300);
    point_at(cx, handle, on);
    later(cx, handle, 300);
    point_at(cx, handle, away);
    later(cx, handle, 60);
    let was = clearness(&seen(cx, handle), "on the way out").expect("drawn");
    assert!(was > 0.01 && was < 0.5, "on its way out: {was}");
    point_at(cx, handle, on);
    let turned = clearness(&seen(cx, handle), "turned round on the way out").expect("drawn");
    assert!((turned - was).abs() < 0.01, "turned round, they are as clear as they were ({was}), not gone and not whole: {turned}");
    later(cx, handle, 10);
    let next = clearness(&seen(cx, handle), "10 ms after the turn").expect("drawn");
    assert!(next > turned && next < 1.0, "and they go on in from there: {turned} then {next}");
}

/// Where motion is not wanted (`widgets::moves()` says no: a person who asked the system for less, a run of a script, a picture that is kept still) the arrows are whole in the frame that
/// the pointer comes onto the head and gone in the frame that it leaves, and they stay so when motion is wanted again: no frame of theirs is a step of a fade.
#[gpui_kit::test]
fn with_motion_off_the_arrows_are_whole_in_the_frame_that_the_pointer_comes_and_gone_in_the_frame_that_it_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let (on, away) = on_and_away(head_of(cx, handle, pane));
    point_at(cx, handle, away);
    later(cx, handle, 300);

    crate::widgets::still(|| point_at(cx, handle, on));
    let come = seen(cx, handle);
    assert_eq!(clearness(&come, "the pointer has just come"), Some(1.0), "no motion is wanted: they are whole in the frame that the pointer comes: {:?}", come.arrows);
    later(cx, handle, 10);
    assert_eq!(clearness(&seen(cx, handle), "motion is wanted again"), Some(1.0), "and they stay whole when motion is wanted again, they do not begin to come");

    crate::widgets::still(|| point_at(cx, handle, away));
    let gone = seen(cx, handle);
    assert_eq!(clearness(&gone, "the pointer has just gone"), None, "and gone in the frame that it goes: {:?}", gone.arrows);
    later(cx, handle, 10);
    assert_eq!(clearness(&seen(cx, handle), "motion is wanted again"), None, "and they stay gone when motion is wanted again");
}
