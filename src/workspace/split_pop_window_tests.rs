//! A pane that comes in and a pane that goes out, in a window, on the motion clock that a test pins (`split_motion.rs`): the box of a new pane is its place made smaller about
//! its own centre, with its card, laid out at the size it will have, in the middle of it; the panes that were there glide; a pane that was closed goes out in a box where it stood.
//! How clear a box is, and the order that the boxes are drawn in, are `split_pop_tests.rs`. GPUI's test window on the test clock; the panes are stand-ins that the server does not
//! know (nothing is spawned).

use super::popover_kit::spots;
use super::split_motion_window_tests::{A, B, C, boxes, close, open, pass, place, split, the_box, the_box_that_went};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

#[gpui_kit::test]
fn a_split_brings_the_new_pane_in_at_its_own_place_and_the_old_one_glides_to_what_is_left(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    assert!(boxes(cx, handle).is_empty(), "nothing is in a box at rest");
    let whole = place(cx, &view, A);
    let new = split(cx, handle, &view, Axis::Columns);
    let (left, right) = (place(cx, &view, A), place(cx, &view, new));
    let begun = boxes(cx, handle);
    let (old_at, new_at) = (the_box(&begun, A), the_box(&begun, new));
    assert!((old_at[0] - whole.x).abs() < 1.0 && (old_at[2] - whole.w).abs() < 1.0, "on the frame after the key the old pane is as large as it was: {old_at:?} of {whole:?}");
    assert!(new_at[2] < right.w && new_at[3] < right.h && new_at[2] > right.w * 0.5, "and the new one is its place made smaller: {new_at:?} of {right:?}");
    let (box_centre, place_centre) = ((new_at[0] + new_at[2] / 2.0, new_at[1] + new_at[3] / 2.0), right.center());
    // The probe keeps whole points, so a centre is known to within two of them.
    assert!((box_centre.0 - place_centre.0).abs() < 2.0 && (box_centre.1 - place_centre.1).abs() < 2.0, "about its own centre: {new_at:?} of {right:?}");
    // The card in the box is laid out at the size it will have, and stands in the middle of the box: the program in it is told its size once.
    let heads = spots(cx, handle, "pane-head-");
    let head = heads.get(&format!("pane-head-{new}")).unwrap_or_else(|| panic!("the head of the new pane is drawn: {heads:?}"));
    assert!((head[2] - right.w).abs() < 4.0, "the card is the size that the pane will have: {head:?} of {right:?}");
    assert!((head[0] + head[2] / 2.0 - box_centre.0).abs() < 4.0, "and stands in the middle of its box: {head:?} in {new_at:?}");
    pass(cx, 100);
    let half = boxes(cx, handle);
    let (old_half, new_half) = (the_box(&half, A), the_box(&half, new));
    assert!(old_half[2] < whole.w - 1.0 && old_half[2] > left.w, "the old pane has shrunk, and not yet to what is left: {old_half:?} ({} to {})", whole.w, left.w);
    assert!(new_half[2] > new_at[2] + 1.0 && new_half[2] < right.w + 1.0, "the new pane has grown, and not yet to what it will be: {new_half:?} (from {new_at:?} to {})", right.w);
    pass(cx, 1000);
    assert!(boxes(cx, handle).is_empty(), "after its time every pane is its card, where the tree puts it");
    let heads = spots(cx, handle, "pane-head-");
    for (pane, at) in [(A, left), (new, right)] {
        let head = heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of pane {pane} is drawn: {heads:?}"));
        assert!((head[0] - at.x).abs() < 3.0 && (head[2] - at.w).abs() < 4.0, "pane {pane} stands where the tree puts it: {head:?} of {at:?}");
    }
}

/// A row of three is laid out as the first pane and, beside it, the other two (`door_tests::tab_of`), so the first pane is the one whose closing moves both of the others.
#[gpui_kit::test]
fn a_close_beside_two_panes_glides_both_and_shows_the_closed_pane_going_out_where_it_stood(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A, B, C]]);
    assert!(boxes(cx, handle).is_empty());
    let (closed, near_one, far_one) = (place(cx, &view, A), place(cx, &view, B), place(cx, &view, C));
    close(cx, handle, &view, A);
    let begun = boxes(cx, handle);
    assert_eq!(begun.len(), 3, "the two panes that take its room and the place of the closed pane are in boxes: {begun:?}");
    let (second, third, out) = (the_box(&begun, B), the_box(&begun, C), the_box_that_went(&begun, A));
    assert!((second[0] - near_one.x).abs() < 1.0 && (second[2] - near_one.w).abs() < 1.0, "the pane beside it is as it was on the frame after the close: {second:?} of {near_one:?}");
    assert!((third[0] - far_one.x).abs() < 1.0 && (third[2] - far_one.w).abs() < 1.0, "and so is the last one: {third:?} of {far_one:?}");
    assert!((out[0] - closed.x).abs() < 1.0 && (out[2] - closed.w).abs() < 1.0, "the closed pane's box stands where the pane stood: {out:?} of {closed:?}");
    pass(cx, 100);
    let half = boxes(cx, handle);
    let (second, third) = (the_box(&half, B), the_box(&half, C));
    assert!(second[2] > near_one.w + 1.0 && second[0] < near_one.x - 1.0, "the pane beside it has begun to take the room: {second:?} of {near_one:?}");
    assert!(third[2] > far_one.w + 1.0 && third[0] < far_one.x - 1.0, "and so has the last one: {third:?} of {far_one:?}");
    pass(cx, 1000);
    assert!(boxes(cx, handle).is_empty());
    assert_eq!(cx.update(|cx| view.read(cx).tabs[view.read(cx).active].root.leaves().len()), 2);
}

#[gpui_kit::test]
fn a_pane_closed_as_it_comes_in_goes_out_from_the_box_it_was_in_and_leaves_no_box_behind(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let _ = boxes(cx, handle);
    let new = split(cx, handle, &view, Axis::Columns);
    let _ = boxes(cx, handle);
    pass(cx, 60);
    let coming = the_box(&boxes(cx, handle), new);
    close(cx, handle, &view, new);
    let begun = boxes(cx, handle);
    let out = the_box_that_went(&begun, new);
    for (a, b) in out.iter().zip(coming.iter()) {
        assert!((a - b).abs() < 1.0, "it goes out from the box it was in: {out:?} after {coming:?}");
    }
    assert!(!begun.contains_key(&format!("pane-motion-{new}")), "and it is no longer a pane that comes in: {begun:?}");
    pass(cx, 1000);
    assert!(boxes(cx, handle).is_empty());
    assert_eq!(cx.update(|cx| view.read(cx).tabs[view.read(cx).active].root.leaves().len()), 1);
}

/// How clear a box is, as the frame that drew it says (the probe's table keeps it with the box's place).
fn clearness(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> f32 {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_named(name);
        window.render_frame(cx);
        crate::probe::drawn_of(name).map(|seen| seen.4)
    })
    .expect("the window is open")
    .unwrap_or_else(|| panic!("{name} is drawn"))
}

#[gpui_kit::test]
fn a_new_pane_clears_as_it_comes_in_and_the_pane_that_was_there_never_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    assert!(boxes(cx, handle).is_empty());
    let new = split(cx, handle, &view, Axis::Columns);
    let (old, name) = (format!("pane-motion-{A}"), format!("pane-motion-{new}"));
    let mut coming = vec![clearness(cx, handle, &name)];
    for _ in 0..4 {
        pass(cx, 40);
        coming.push(clearness(cx, handle, &name));
        assert_eq!(clearness(cx, handle, &old), 1.0, "the pane that was there is as clear as ever");
    }
    assert_eq!(coming[0], 0.0, "the new pane is not seen on the frame that it is put in: {coming:?}");
    assert!(coming.windows(2).all(|pair| pair[1] > pair[0]), "and the longer it is there the more clear it is: {coming:?}");
    assert!(coming[4] < 1.0, "it is not yet whole at 160 ms: {coming:?}");
    pass(cx, 40);
    assert_eq!(clearness(cx, handle, &name), 1.0, "and it is whole at 200 ms, while its box is still on its way");
}

#[gpui_kit::test]
fn a_closed_pane_clears_as_it_goes_out(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    assert!(boxes(cx, handle).is_empty());
    close(cx, handle, &view, B);
    let name = format!("pane-motion-gone-{B}");
    let mut going = vec![clearness(cx, handle, &name)];
    for _ in 0..3 {
        pass(cx, 40);
        going.push(clearness(cx, handle, &name));
    }
    assert_eq!(going[0], 1.0, "the closed pane is seen as it was on the frame after the close: {going:?}");
    assert!(going.windows(2).all(|pair| pair[1] < pair[0]), "and the longer it goes the less it is seen: {going:?}");
    assert!(going[3] > 0.0, "it is not gone at 120 ms: {going:?}");
    pass(cx, 1000);
    assert!(boxes(cx, handle).is_empty());
}
