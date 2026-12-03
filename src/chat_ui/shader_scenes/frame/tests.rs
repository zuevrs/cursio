//! The table of a frame (the places its numbers lie in, which the programs' own text depends on) and the size a frame is drawn at.

use super::*;

fn moment<'a>(slots: &'a [Slot; SLOTS], params: &'a [f32; 16]) -> Moment<'a> {
    Moment { points: (1512.0, 945.0), px: 0.5, tick: Tick { time: 2.5, dt: 0.0333, frame: 75 }, dark: true, count: 2, slots, params, still: (3024.0, 1890.0) }
}

#[test]
fn every_number_of_the_frame_lies_where_the_programs_prelude_says() {
    let mut slots = [[0.0; SLOT_FLOATS]; SLOTS];
    slots[0] = [1.0, 2.0, 3.0, 4.0, 1.0, 0.5, 0.75, 0.0, 1.0, 0.0, 0.0, 0.0];
    slots[3] = [9.0; SLOT_FLOATS];
    let mut params = [0.0f32; 16];
    params[0] = 11.0;
    params[15] = 26.0;
    let floats = pack(&moment(&slots, &params));
    assert_eq!(floats.len(), 76);
    assert_eq!(floats[..2], [1512.0, 945.0], "size");
    assert_eq!(floats[2..5], [0.5, 2.5, 0.0333], "points in a pixel, time, step");
    assert_eq!(floats[5].to_bits(), 75, "the frame's number is written as its bits");
    assert_eq!(floats[6], 1.0, "dark");
    assert_eq!(floats[7].to_bits(), 2, "how many pointers");
    assert_eq!(floats[8..10], [1.0, 945.0 - 2.0], "the first pointer follows the count, its place counted upward from the lower edge");
    assert_eq!(floats[10..12], [3.0, 945.0 - 4.0], "and so is the place it was at");
    assert_eq!(floats[12..20], slots[0][4..], "the rest of the first pointer is as it was");
    assert_eq!(floats[44..56], [9.0; 12], "the fourth pointer ends the pointers at 56 (past the count, it is left as it came)");
    assert_eq!((floats[56], floats[71]), (11.0, 26.0), "the scene's own numbers, 56 to 71");
    assert_eq!(floats[72..74], [3024.0, 1890.0], "the still's size");
    assert_eq!(floats[74..], [0.0, 0.0], "padding");
}

#[test]
fn a_window_that_is_light_says_so() {
    let (slots, params) = ([[0.0; SLOT_FLOATS]; SLOTS], [0.0f32; 16]);
    let mut said = moment(&slots, &params);
    said.dark = false;
    assert_eq!(pack(&said)[6], 0.0);
}

#[test]
fn a_picture_is_drawn_at_every_pixel_the_screen_has_while_that_is_not_more_than_the_most() {
    assert_eq!(fit((1512.0, 945.0), 1.0, 2_600_000), (1512, 945));
    assert_eq!(fit((1512.0, 945.0), 2.0, 6_000_000), (3024, 1890), "a retina window up to the most");
}

#[test]
fn a_picture_that_would_be_more_than_the_most_keeps_its_shape_and_fits() {
    let (across, down) = fit((1512.0, 945.0), 2.0, 2_600_000);
    assert!(u64::from(across) * u64::from(down) <= 2_600_000 + 4_000, "within the most (a rounded pixel over)");
    assert!(((across as f32 / down as f32) - 1512.0 / 945.0).abs() < 0.01, "the shape is the window's");
    assert!(across < 3024 && across > 1512, "smaller than the screen's own pixels and larger than the points: {across}");
}

#[test]
fn a_tiny_picture_is_never_fewer_than_sixteen_pixels_each_way() {
    assert_eq!(fit((4.0, 2.0), 1.0, 2_600_000), (16, 16));
}

#[test]
fn a_pointer_near_the_top_of_the_window_is_near_the_top_of_the_drawing_which_counts_upward() {
    let mut slots = [[0.0; SLOT_FLOATS]; SLOTS];
    slots[0] = [300.0, 20.0, 300.0, 20.0, 0.0, 0.0, 0.1, 0.0, 1.0, 0.0, 0.0, 0.0];
    slots[1] = [10.0, 940.0, 10.0, 940.0, 1.0, 0.0, 0.1, 0.0, 1.0, 0.0, 0.0, 0.0];
    let params = [0.0f32; 16];
    let mut said = moment(&slots, &params);
    said.count = 2;
    let floats = pack(&said);
    assert_eq!(floats[9], 925.0, "20 points below the top is 925 above the foot");
    assert_eq!(floats[8 + SLOT_FLOATS + 1], 5.0, "940 below the top is 5 above the foot");
}
