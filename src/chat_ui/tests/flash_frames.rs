//! The detector of a flash as logic (`flash_frames::find`): frames that are made by hand, with the places of a few rows, and what it says of them. A window draws the
//! frames for itself (`window_tests/no_flash_scenes.rs`); here there is no window, so each frame is what the test says it is.

use crate::chat_ui::flash_frames::{Frame, Found, Kind, ListFacts, Place, ROW_PREFIX, THUMB, THUMB_WIDTH, changed_share, events, family, find, frames_jsonl, jsonl, pixel_flashes, ranked, ranked_events, row_key, watched};
use image::{Rgba, RgbaImage};
use std::collections::BTreeMap;

fn row(ix: usize) -> String {
    format!("{ROW_PREFIX}{ix}.0")
}

/// A frame: its number (16 ms each) and the places that it drew.
fn frame(n: u64, places: &[(&str, Place)]) -> Frame {
    Frame { n, ms: n * 16, places: places.iter().map(|(name, place)| (name.to_string(), *place)).collect(), list: None, note: None }
}

fn in_list(mut frame: Frame, top: f32, viewport: f32, content: f32) -> Frame {
    frame.list = Some(ListFacts { follows: false, hands: 0, viewport_top: top, viewport, content });
    frame
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Place {
    Place::at(x, y, w, h)
}

fn of_kind(found: &[Found], kind: Kind) -> Vec<&Found> {
    found.iter().filter(|one| one.kind == kind).collect()
}

/// A row that stands where it stood in the frames from 1 to 14 but those that are named, in which it is not drawn.
fn row_gone_for(gone: &[u64]) -> Vec<Frame> {
    let name = row(3);
    (1..=14).map(|n| if gone.contains(&n) { frame(n, &[]) } else { frame(n, &[(&name, at(16.0, 100.0, 600.0, 50.0))]) }).collect()
}

#[test]
fn a_row_that_is_gone_for_one_frame_and_back_at_its_place_is_a_flash() {
    let found = find(&row_gone_for(&[4]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].kind, found[0].frame, found[0].element.as_str()), (Kind::Flash, 4, "thread-row-3.0"));
    assert!(found[0].why.contains("gone for 1 frame"), "{}", found[0].why);
}

#[test]
fn a_row_that_is_gone_for_less_than_the_beat_is_a_flash_and_for_longer_it_was_taken_away() {
    let two = find(&row_gone_for(&[4, 5]));
    assert_eq!(of_kind(&two, Kind::Flash).len(), 1, "{two:?}");
    assert!(two[0].why.contains("gone for 2 frames"), "{}", two[0].why);
    let six = find(&row_gone_for(&[4, 5, 6, 7, 8, 9]));
    assert_eq!(of_kind(&six, Kind::Flash).len(), 1, "six frames are 96 ms, less than the beat of a hundred: {six:?}");
    let seven = find(&row_gone_for(&[4, 5, 6, 7, 8, 9, 10]));
    assert!(of_kind(&seven, Kind::Flash).is_empty(), "seven frames away is a removal and a return, not a flash: {seven:?}");
}

#[test]
fn a_row_that_moves_on_by_its_own_ease_is_no_flash() {
    let name = row(1);
    let frames: Vec<Frame> = [100.0, 108.0, 118.0, 126.0, 130.0, 130.0].iter().enumerate().map(|(n, y)| frame(n as u64 + 1, &[(&name, at(16.0, *y, 600.0, 50.0))])).collect();
    assert_eq!(find(&frames), Vec::new());
}

#[test]
fn a_row_that_is_somewhere_else_for_a_frame_and_back_is_a_flash_that_says_how_far() {
    let name = row(2);
    let places = [100.0, 100.0, 140.0, 100.0, 100.0];
    let frames: Vec<Frame> = places.iter().enumerate().map(|(n, y)| frame(n as u64 + 1, &[(&name, at(16.0, *y, 600.0, 50.0))])).collect();
    let found = find(&frames);
    let flashes = of_kind(&found, Kind::Flash);
    assert_eq!(flashes.len(), 1, "{found:?}");
    assert_eq!(flashes[0].frame, 3);
    assert!(flashes[0].why.contains("moved by (+0.0, +40.0)"), "{}", flashes[0].why);
}

#[test]
fn a_clearness_that_dips_for_a_frame_is_a_flash_and_one_that_fades_on_is_not() {
    let name = "chat-live-line";
    let dip: Vec<Frame> = [1.0, 1.0, 0.3, 1.0, 1.0].iter().enumerate().map(|(n, o)| frame(n as u64 + 1, &[(name, Place { opacity: *o, ..at(16.0, 500.0, 300.0, 20.0) })])).collect();
    let found = find(&dip);
    assert_eq!(of_kind(&found, Kind::Flash).len(), 1, "{found:?}");
    assert!(found[0].why.contains("clearness 1.00 to 0.30"), "{}", found[0].why);
    let fade: Vec<Frame> = [0.0, 0.2, 0.5, 0.8, 1.0, 1.0].iter().enumerate().map(|(n, o)| frame(n as u64 + 1, &[(name, Place { opacity: *o, ..at(16.0, 500.0, 300.0, 20.0) })])).collect();
    assert_eq!(find(&fade), Vec::new(), "a fade in is a move that goes on");
}

#[test]
fn a_row_that_stands_at_the_edge_of_the_list_and_goes_for_a_frame_is_no_flash() {
    // A row whose last line is under the edge of the box comes and goes with half a point of rounding: nothing that an eye sees.
    let name = row(5);
    let frames: Vec<Frame> = (1..=6)
        .map(|n| {
            let places: Vec<(&str, Place)> = if n == 3 { vec![] } else { vec![(&name, at(16.0, 590.0, 600.0, 40.0))] };
            in_list(frame(n, &places), 0.0, 620.0, 2000.0)
        })
        .collect();
    assert!(of_kind(&find(&frames), Kind::Flash).is_empty());
}

#[test]
fn a_pill_that_is_shown_for_less_than_the_beat_and_goes_is_a_blink() {
    let pill = "chat-latest";
    let shown = |on: &[u64]| -> Vec<Frame> { (1..=14).map(|n| if on.contains(&n) { frame(n, &[(pill, at(300.0, 540.0, 36.0, 36.0))]) } else { frame(n, &[]) }).collect() };
    let found = find(&shown(&[3, 4]));
    assert_eq!(of_kind(&found, Kind::Blink).len(), 1, "{found:?}");
    assert_eq!((found[0].frame, found[0].element.as_str()), (3, "chat-latest"));
    assert!(found[0].why.contains("shown for 32 ms (2 frames)"), "{}", found[0].why);
    assert_eq!(of_kind(&find(&shown(&[3, 4, 5, 6, 7, 8])), Kind::Blink).len(), 1, "six frames are 96 ms: shorter than the beat");
    assert!(of_kind(&find(&shown(&[3, 4, 5, 6, 7, 8, 9])), Kind::Blink).is_empty(), "seven frames are 112 ms: a pill that was shown");
    assert!(of_kind(&find(&shown(&[1, 2])), Kind::Blink).is_empty(), "one that began before the recording has no 'before' to be a blink against");
    assert!(of_kind(&find(&shown(&[13, 14])), Kind::Blink).is_empty(), "and one that is still shown at its end is not over");
}

#[test]
fn a_row_that_is_scrolled_through_is_no_blink_and_one_that_comes_and_goes_in_place_is() {
    let name = row(9);
    // In from under the box at the bottom, out of it at the top: it stood nowhere.
    let through = vec![
        in_list(frame(1, &[]), 0.0, 600.0, 3000.0),
        in_list(frame(2, &[(&name, at(16.0, 590.0, 600.0, 50.0))]), 0.0, 600.0, 3000.0),
        in_list(frame(3, &[(&name, at(16.0, -45.0, 600.0, 50.0))]), 0.0, 600.0, 3000.0),
        in_list(frame(4, &[]), 0.0, 600.0, 3000.0),
    ];
    assert!(of_kind(&find(&through), Kind::Blink).is_empty(), "{:?}", find(&through));
    let in_place = vec![
        in_list(frame(1, &[]), 0.0, 600.0, 3000.0),
        in_list(frame(2, &[(&name, at(16.0, 300.0, 600.0, 50.0))]), 0.0, 600.0, 3000.0),
        in_list(frame(3, &[(&name, at(16.0, 300.0, 600.0, 50.0))]), 0.0, 600.0, 3000.0),
        in_list(frame(4, &[]), 0.0, 600.0, 3000.0),
    ];
    assert_eq!(of_kind(&find(&in_place), Kind::Blink).len(), 1);
}

#[test]
fn a_row_that_moves_against_the_row_over_it_is_a_jump_and_one_that_goes_with_its_growth_is_not() {
    let (a, b) = (row(1), row(2));
    let before = frame(1, &[(&a, at(16.0, 100.0, 600.0, 50.0)), (&b, at(16.0, 150.0, 600.0, 60.0))]);
    let jumped = frame(2, &[(&a, at(16.0, 100.0, 600.0, 50.0)), (&b, at(16.0, 160.0, 600.0, 60.0))]);
    let found = find(&[before.clone(), jumped]);
    assert_eq!(of_kind(&found, Kind::Jump).len(), 1, "{found:?}");
    assert_eq!((found[0].element.as_str(), found[0].frame), ("thread-row-2.0", 2));
    assert!(found[0].why.contains("from 0.0 to 10.0"), "{}", found[0].why);
    let grown = frame(2, &[(&a, at(16.0, 100.0, 600.0, 70.0)), (&b, at(16.0, 170.0, 600.0, 60.0))]);
    assert!(of_kind(&find(&[before.clone(), grown]), Kind::Jump).is_empty(), "the row under moved by the growth of the row over it");
    let scrolled = frame(2, &[(&a, at(16.0, 80.0, 600.0, 50.0)), (&b, at(16.0, 130.0, 600.0, 60.0))]);
    assert!(of_kind(&find(&[before.clone(), scrolled]), Kind::Jump).is_empty(), "a scroll moves both");
    let second_part = format!("{ROW_PREFIX}1.1");
    let between = frame(2, &[(&a, at(16.0, 100.0, 600.0, 50.0)), (&second_part, at(16.0, 150.0, 600.0, 30.0)), (&b, at(16.0, 180.0, 600.0, 60.0))]);
    assert!(of_kind(&find(&[before, between]), Kind::Jump).is_empty(), "a row that came between them is what moved the lower one");
}

#[test]
fn a_row_that_is_written_grows_at_its_end_and_nothing_is_found() {
    let (a, b) = (row(1), row(2));
    let frames: Vec<Frame> = (0..12u64)
        .map(|n| {
            let grown = 40.0 + n as f32 * 20.0;
            frame(n + 1, &[(&a, at(16.0, 100.0, 600.0, grown)), (&b, at(16.0, 100.0 + grown, 600.0, 30.0))])
        })
        .collect();
    assert_eq!(find(&frames), Vec::new());
}

fn heights_of_list(heights: &[f32]) -> Vec<Frame> {
    heights.iter().enumerate().map(|(n, content)| in_list(frame(n as u64 + 1, &[]), 0.0, 600.0, *content)).collect()
}

#[test]
fn a_list_that_gets_shorter_and_taller_again_inside_five_frames_is_a_reflow() {
    let found = find(&heights_of_list(&[1000.0, 1000.0, 980.0, 1000.0, 1000.0]));
    assert_eq!(of_kind(&found, Kind::Reflow).len(), 1, "{found:?}");
    assert_eq!((found[0].element.as_str(), found[0].frame), ("list", 3));
    let spike = find(&heights_of_list(&[1000.0, 1040.0, 1040.0, 1000.0, 1000.0]));
    assert_eq!(of_kind(&spike, Kind::Reflow).len(), 1, "taller and back is the same fault the other way up: {spike:?}");
}

#[test]
fn a_list_that_stays_taller_or_shorter_or_takes_longer_to_come_back_is_no_reflow() {
    assert!(find(&heights_of_list(&[1000.0, 1040.0, 1040.0, 1040.0])).is_empty(), "grown and stayed: the words changed it");
    assert!(find(&heights_of_list(&[1000.0, 1001.0, 1000.0, 1001.0])).is_empty(), "a point of rounding is none");
    assert!(find(&heights_of_list(&[1000.0, 970.0, 970.0, 970.0, 970.0, 970.0, 970.0, 1000.0])).is_empty(), "six frames away is a change and a change back");
}

#[test]
fn what_comes_back_only_after_a_long_time_is_a_change_and_a_change_back_and_no_flash() {
    // The same frames at 200 ms each, as a script on a busy machine draws them: a row that is gone for one frame was gone for a fifth of a second.
    let mut slow = row_gone_for(&[4]);
    slow.iter_mut().for_each(|frame| frame.ms = frame.n * 200);
    assert!(of_kind(&find(&slow), Kind::Flash).is_empty(), "{:?}", find(&slow));
    let mut tall = heights_of_list(&[1000.0, 1000.0, 980.0, 1000.0, 1000.0]);
    tall.iter_mut().for_each(|frame| frame.ms = frame.n * 200);
    assert!(of_kind(&find(&tall), Kind::Reflow).is_empty(), "{:?}", find(&tall));
}

#[test]
fn a_height_that_goes_ten_points_out_and_back_in_three_frames_is_a_reflow_of_its_element() {
    let name = row(4);
    let heights = [60.0, 60.0, 70.0, 70.0, 60.0, 60.0];
    let frames: Vec<Frame> = heights.iter().enumerate().map(|(n, h)| frame(n as u64 + 1, &[(&name, at(16.0, 100.0, 600.0, *h))])).collect();
    let found = find(&frames);
    let reflows = of_kind(&found, Kind::Reflow);
    assert_eq!(reflows.len(), 1, "{found:?}");
    assert_eq!((reflows[0].element.as_str(), reflows[0].frame), ("thread-row-4.0", 3));
    assert!(reflows[0].why.contains("+10.0"), "{}", reflows[0].why);
}

#[test]
fn the_scroll_thumb_is_an_element_like_any_other() {
    let frames: Vec<Frame> = (1..=6).map(|n| if n == 3 { frame(n, &[(THUMB, at(0.0, 10.0, THUMB_WIDTH, 80.0))]) } else { frame(n, &[]) }).collect();
    let found = find(&frames);
    assert_eq!(of_kind(&found, Kind::Blink).len(), 1, "a thumb for one frame is a blink: {found:?}");
}

/// Two rows, the lower one with the gap that the list says over the frames: the upper one stands still.
fn gaps(gaps: &[f32]) -> Vec<Frame> {
    let (a, b) = (row(1), row(2));
    gaps.iter().enumerate().map(|(n, gap)| frame(n as u64 + 1, &[(&a, at(16.0, 100.0, 600.0, 50.0)), (&b, at(16.0, 150.0 + gap, 600.0, 60.0))])).collect()
}

#[test]
fn a_gap_that_snaps_in_one_frame_or_two_is_a_jump_and_one_that_goes_on_by_an_ease_is_not() {
    let snap = find(&gaps(&[0.0, 0.0, 12.0, 12.0, 12.0]));
    assert_eq!(of_kind(&snap, Kind::Jump).len(), 1, "{snap:?}");
    assert!(snap[0].why.contains("from 0.0 to 12.0 points in 1 frame"), "{}", snap[0].why);
    let two = find(&gaps(&[0.0, 0.0, 8.0, 12.0, 12.0, 12.0]));
    assert_eq!(of_kind(&two, Kind::Jump).len(), 1, "two frames still make a snap: {two:?}");
    let ease = find(&gaps(&[25.0, 17.0, 11.5, 7.5, 5.0, 3.0, 2.0, 1.0, 1.0]));
    assert!(of_kind(&ease, Kind::Jump).is_empty(), "the gap that closes over seven frames, one way, is a move that is made: {ease:?}");
}

#[test]
fn a_gap_that_goes_back_the_way_it_came_is_a_jump_whatever_its_ease() {
    // Down by three points a frame, then up by four: the lower row is not back where it was, so it is no flash, and it is one jump of the gap, told once (the turn of the row is the same thing).
    let found = find(&gaps(&[10.0, 7.0, 4.0, 1.0, 5.0, 9.0, 9.0, 9.0]));
    let jumps = of_kind(&found, Kind::Jump);
    assert_eq!(jumps.len(), 1, "{found:?}");
    assert!(jumps[0].why.contains("went back, from 1.0 to 9.0 points in 2 frames"), "{}", jumps[0].why);
    assert!(of_kind(&found, Kind::Flash).is_empty(), "{found:?}");
}

#[test]
fn a_gap_that_goes_down_and_comes_back_the_same_is_one_flash_of_the_lower_row() {
    let found = find(&gaps(&[10.0, 7.0, 4.0, 1.0, 4.0, 7.0, 7.0, 7.0]));
    assert_eq!(found.len(), 1, "the row came back to where it was, and that is all that is told: {found:?}");
    assert_eq!((found[0].kind, found[0].frame, found[0].element.as_str()), (Kind::Flash, 4, "thread-row-2.0"));
}

#[test]
fn a_row_that_has_no_height_has_no_gap_that_anyone_sees() {
    // The footer of a turn that has nothing to show is a row of no height for the list's own sake: where it stands is no thing of the Thread's.
    let (a, footer) = (row(1), row(2));
    let frames: Vec<Frame> = (1..=6u64)
        .map(|n| frame(n, &[(&a, at(16.0, 100.0, 600.0, 50.0)), (&footer, at(16.0, if n < 3 { 188.0 } else { 150.0 }, 600.0, 0.0))]))
        .collect();
    assert_eq!(find(&frames), Vec::new());
}

/// One element at the heights that are given, one for each frame.
fn rising(heights: &[f32]) -> Vec<Frame> {
    heights.iter().enumerate().map(|(n, y)| frame(n as u64 + 1, &[("chat-copy-cells-1", at(700.0, *y, 24.0, 24.0))])).collect()
}

#[test]
fn an_element_that_rises_with_the_end_and_comes_down_for_a_frame_is_one_flash_and_its_way_back_is_not_told_again() {
    // The strip under a table while the table is written: the list follows the end up, and a new row of the table puts the strip down by more than the list went up.
    let found = find(&rising(&[474.5, 462.0, 453.0, 447.5, 453.0, 448.0, 440.0, 433.0]));
    assert_eq!(found.len(), 1, "the bounce of five points and a half that is back at once is one flash, and neither its two ends nor the frame after it are told again: {found:?}");
    assert_eq!((found[0].kind, found[0].frame), (Kind::Flash, 4));
    assert!(found[0].why.contains("moved by (+0.0, -5.5) for 1 frame and back"), "{}", found[0].why);
}

#[test]
fn an_element_that_goes_far_down_and_is_back_within_two_frames_is_one_flash() {
    let found = find(&rising(&[448.0, 448.0, 468.5, 456.5, 448.5, 440.0]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].kind, found[0].frame, found[0].span), (Kind::Flash, 3, 2));
    assert!(found[0].why.contains("moved by (+0.0, +20.5) for 2 frames and back"), "{}", found[0].why);
}

#[test]
fn an_element_that_turns_and_does_not_come_back_is_a_jump_that_turned() {
    // Rising by twelve points a frame, then going the other way by two: not back where it was within two frames, so no flash, and a turn of the least that is told.
    let found = find(&rising(&[474.0, 462.0, 450.0, 438.0, 440.0, 442.0, 444.0]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].kind, found[0].frame), (Kind::Jump, 5));
    assert!(found[0].why.contains("turned by +2.0 points after -12.0"), "{}", found[0].why);
}

#[test]
fn what_rides_on_the_end_of_a_list_whose_box_changes_its_height_goes_with_the_box_and_is_no_turn() {
    // The field under the list came down a line: the box grew by twenty-seven points in one frame, and the rows that follow its end went down by as much after rising a little.
    let heights = [474.0, 471.5, 497.5, 500.0, 502.0];
    let mut frames = rising(&heights);
    for (n, frame) in frames.iter_mut().enumerate() {
        let viewport = if n < 2 { 563.0 } else { 590.0 };
        frame.list = Some(ListFacts { follows: true, hands: 0, viewport_top: 0.0, viewport, content: 1500.0 });
    }
    assert!(of_kind(&find(&frames), Kind::Jump).is_empty(), "the change of the box is the box's, and what rides on it is not told for it");
    // The same rows in a box that stays as it was: a row that turned.
    let mut same = rising(&heights);
    for frame in same.iter_mut() {
        frame.list = Some(ListFacts { follows: true, hands: 0, viewport_top: 0.0, viewport: 563.0, content: 1500.0 });
    }
    let found = find(&same);
    assert_eq!((of_kind(&found, Kind::Jump).len(), found[0].frame), (1, 3), "{found:?}");
    assert!(found[0].why.contains("turned by +26.0 points after -2.5"), "{}", found[0].why);
}

#[test]
fn what_goes_and_comes_back_while_the_person_turns_the_list_is_the_persons_and_no_flash_or_blink() {
    // The card of the prompt that sticks to the top goes while the reader scrolls up past its row and is back when he scrolls down again; the way back to the latest is shown for two frames
    // while he turns the wheel: neither is a thing that the Thread did.
    let drawn = |hands: [u32; 6]| -> Vec<Frame> {
        (1..=6u64)
            .map(|n| {
                let there = !(3..=4).contains(&n);
                let mut places = vec![("chat-sticky-ground", at(16.0, 0.0, 700.0, 40.0))];
                places.retain(|_| there);
                let mut frame = frame(n, &places);
                frame.list = Some(ListFacts { follows: false, hands: hands[n as usize - 1], viewport_top: 0.0, viewport: 563.0, content: 1500.0 });
                frame
            })
            .collect()
    };
    let by_itself = find(&drawn([0; 6]));
    assert_eq!(of_kind(&by_itself, Kind::Flash).len(), 1, "gone for two frames with no hand on the list: {by_itself:?}");
    assert_eq!(find(&drawn([0, 0, 1, 1, 2, 2])), Vec::new(), "the reader turned the wheel in those frames");
    let shown = |hands: [u32; 6]| -> Vec<Frame> {
        (1..=6u64)
            .map(|n| {
                let places = if (3..=4).contains(&n) { vec![("chat-latest", at(700.0, 500.0, 40.0, 40.0))] } else { Vec::new() };
                let mut frame = frame(n, &places);
                frame.list = Some(ListFacts { follows: false, hands: hands[n as usize - 1], viewport_top: 0.0, viewport: 563.0, content: 1500.0 });
                frame
            })
            .collect()
    };
    assert_eq!(of_kind(&find(&shown([0; 6])), Kind::Blink).len(), 1, "shown for two frames with no hand on the list");
    assert_eq!(find(&shown([0, 0, 1, 1, 2, 2])), Vec::new(), "the reader turned the wheel in those frames");
}

#[test]
fn a_move_over_frames_that_came_far_apart_is_the_stall_of_the_window_and_no_jump() {
    // A window that is short of the processor draws a frame every 150 ms: what goes by its ease goes by half of its way between two frames, and is no row put somewhere and taken back.
    let apart = |mut frames: Vec<Frame>| {
        for frame in frames.iter_mut() {
            frame.ms *= 10;
        }
        frames
    };
    let turned = rising(&[474.0, 471.5, 497.5, 500.0, 502.0]);
    assert_eq!(of_kind(&find(&turned), Kind::Jump).len(), 1, "frames 16 ms apart: the row turned");
    assert!(of_kind(&find(&apart(turned)), Kind::Jump).is_empty(), "frames 160 ms apart: the window stalled");
    let snapped = gaps(&[0.0, 0.0, 12.0, 12.0, 12.0]);
    assert_eq!(of_kind(&find(&snapped), Kind::Jump).len(), 1, "frames 16 ms apart: the gap snapped");
    assert!(of_kind(&find(&apart(snapped)), Kind::Jump).is_empty(), "frames 160 ms apart: the window stalled");
}

#[test]
fn an_element_that_goes_on_rising_by_an_ease_or_is_turned_by_a_hand_is_no_jump() {
    let up = find(&rising(&[474.5, 462.0, 453.0, 447.5, 444.0, 442.0, 441.0, 441.0]));
    assert!(of_kind(&up, Kind::Jump).is_empty(), "an ease that goes the one way: {up:?}");
    let still = find(&rising(&[474.5, 474.5, 474.5, 474.5]));
    assert_eq!(still, Vec::new());
    let mut by_hand = rising(&[400.0, 380.0, 360.0, 380.0, 400.0]);
    for (n, frame) in by_hand.iter_mut().enumerate() {
        frame.list = Some(ListFacts { follows: false, hands: n as u32, viewport_top: 0.0, viewport: 563.0, content: 1500.0 });
    }
    assert!(of_kind(&find(&by_hand), Kind::Jump).is_empty(), "the reader turned the wheel: the list is theirs");
    let small = find(&rising(&[400.0, 395.0, 396.5, 391.0]));
    assert!(of_kind(&small, Kind::Jump).is_empty(), "a turn of one point and a half is less than a line of text shows as a start: {small:?}");
}

#[test]
fn names_have_a_family_and_rows_have_a_key() {
    assert_eq!(family("thread-row-12.1"), "thread-row");
    assert_eq!(family("chat-latest-3"), "chat-latest");
    assert_eq!(family("chat-live-line"), "chat-live-line");
    assert_eq!(family("msg-row-4"), "msg-row");
    assert_eq!(row_key("thread-row-12.1"), Some((12, 1)));
    assert_eq!(row_key("thread-row-x.1"), None);
    assert_eq!(row_key("chat-field"), None);
}

#[test]
fn what_is_watched_is_the_threads_own_and_not_what_comes_and_goes_by_design() {
    for name in ["chat-latest", "chat-field", "chat-live-line", "thread-row-3.0", "turn-hold", "msg-row-2", "plan-steps", "queue-take-back-0"] {
        assert!(watched(name), "{name}");
    }
    for name in ["tab-3", "rail-agent-1", "chat-ring-input", "chat-undrawn", "pane-1", "sidebar-tab-2", "chat-prompt-prev", "chat-prompt-next", "chat-live-mark-eyes-ahead", "chat-live-mark-turning", "chat-said-fade-13"] {
        assert!(!watched(name), "{name}");
    }
}

#[test]
fn the_findings_are_ranked_by_how_many_and_written_as_lines_without_a_word_of_the_thread() {
    let a = row(1);
    let b = row(2);
    let mut frames = row_gone_for(&[4]);
    frames.extend((8..=14).map(|n| if n == 11 { frame(n, &[(&b, at(16.0, 300.0, 600.0, 50.0))]) } else { frame(n, &[(&a, at(16.0, 100.0, 600.0, 50.0))]) }));
    let found = find(&frames);
    let ranked = ranked(&found);
    assert!(ranked.iter().all(|(_, _, count)| *count >= 1));
    assert!(ranked.windows(2).all(|pair| pair[0].2 >= pair[1].2), "most first: {ranked:?}");
    let mut kinds = BTreeMap::new();
    kinds.insert("thread-row-3.0".to_string(), "answer");
    let text = jsonl(&found, &kinds);
    let lines: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).expect("each line is JSON")).collect();
    assert_eq!(lines.len(), found.len());
    assert_eq!(lines[0]["frame"], 4);
    assert_eq!(lines[0]["kind"], "flash");
    assert_eq!(lines[0]["family"], "thread-row");
    assert_eq!(lines[0]["row"], "answer");
    let frames_text = frames_jsonl(&frames[..2]);
    assert_eq!(frames_text.lines().count(), 2);
}

#[test]
fn what_cannot_be_seen_does_nothing_that_is_seen() {
    let strip = "msg-strip-3";
    let hidden = |y: f32| Place { x: 52.0, y, w: 768.0, h: 24.0, opacity: 0.0 };
    let frames: Vec<Frame> = (1..=7).map(|n| frame(n, &[(strip, hidden(if n == 4 { 140.0 } else { 100.0 }))])).collect();
    assert!(find(&frames).is_empty(), "a strip that is clear of itself moved: nobody saw it");
    let shown = |y: f32| Place { x: 52.0, y, w: 768.0, h: 24.0, opacity: 1.0 };
    let frames: Vec<Frame> = (1..=7).map(|n| frame(n, &[(strip, shown(if n == 4 { 140.0 } else { 100.0 }))])).collect();
    assert_eq!(find(&frames).len(), 1, "the same move of a strip that is shown is a flash");
    let blink: Vec<Frame> = (1..=7).map(|n| if n == 4 || n == 5 { frame(n, &[(strip, hidden(100.0))]) } else { frame(n, &[]) }).collect();
    assert!(find(&blink).is_empty(), "an element that is clear of itself for two frames was not there for the eye");
}

/// A finding as `find` makes it, for the tests of what is done with findings.
fn finding(frame: u64, element: &str, kind: Kind, why: &str) -> Found {
    Found { frame, ms: frame * 16, element: element.to_string(), kind, why: why.to_string(), rect: [0.0; 4], span: 0 }
}

#[test]
fn the_elements_of_one_row_that_moved_together_are_one_event_and_are_counted_once() {
    let moved = "moved by (+0.0, -5.5) for 1 frame and back";
    let found = vec![
        finding(10, "chat-copy-3", Kind::Flash, moved),
        finding(10, "msg-strip-3", Kind::Flash, moved),
        finding(10, "chat-bullet-1", Kind::Flash, "moved by (+0.0, +2.0) for 1 frame and back"),
        finding(10, "chat-copy-3", Kind::Blink, "shown for 2 frames with nothing before or after"),
        finding(11, "chat-copy-3", Kind::Flash, moved),
    ];
    let events = events(&found);
    assert_eq!(events.len(), 4, "the same words in one frame and one kind are one event: {events:?}");
    let together = events.iter().find(|event| event.why == moved).expect("the event of the two");
    assert_eq!(together.elements, ["chat-copy-3", "msg-strip-3"], "the elements are in the order of their names");
    let ranked = ranked_events(&events, |name| family(name));
    assert_eq!(ranked[0], (Kind::Flash, "chat-copy".to_string(), 2), "an event is named by the element whose name comes first, and the most come first: {ranked:?}");
    assert_eq!(ranked.iter().map(|row| row.2).sum::<usize>(), 4);
}

/// A picture of 200 by 200 pixels (a scale of one) with a white ground, and, when `words` is true, a dark block where the words of the upper row are.
fn picture(words: Option<(u32, u32)>) -> RgbaImage {
    let mut image = RgbaImage::from_pixel(200, 200, Rgba([255, 255, 255, 255]));
    if let Some((from, to)) = words {
        for y in from..to {
            for x in 20..180 {
                image.put_pixel(x, y, Rgba([20, 20, 20, 255]));
            }
        }
    }
    image
}

/// Three frames of two rows that stand still: the upper one over the lower one, the lower one the row that is written.
fn still_rows(numbers: [u64; 3]) -> [Frame; 3] {
    let (a, b) = (row(1), row(2));
    numbers.map(|n| frame(n, &[(&a, at(0.0, 0.0, 200.0, 100.0)), (&b, at(0.0, 100.0, 200.0, 100.0))]))
}

#[test]
fn the_share_of_pixels_that_changed_is_read_from_the_pictures() {
    let (plain, written) = (picture(None), picture(Some((20, 60))));
    assert_eq!(changed_share(&plain, &plain, [0, 0, 200, 100]), 0.0);
    assert_eq!(changed_share(&plain, &written, [0, 0, 200, 100]), 160.0 * 40.0 / (200.0 * 100.0));
    assert_eq!(changed_share(&plain, &written, [0, 100, 200, 100]), 0.0, "what is outside the rectangle is not read");
    assert_eq!(changed_share(&plain, &written, [300, 300, 10, 10]), 0.0, "a rectangle outside the pictures reads nothing");
}

#[test]
fn a_row_whose_words_go_for_a_frame_and_come_back_is_a_flash_of_its_picture() {
    let frames = still_rows([1, 2, 3]);
    let (a, b, c) = (picture(Some((20, 60))), picture(None), picture(Some((20, 60))));
    let found = pixel_flashes([&frames[0], &frames[1], &frames[2]], [&a, &b, &c], 1.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].kind, found[0].frame, found[0].element.as_str()), (Kind::Flash, 2, "thread-row-1.0"));
    assert!(found[0].why.contains("32.0%"), "{}", found[0].why);
}

#[test]
fn words_that_are_written_stay_and_words_that_come_at_the_end_of_the_written_row_are_no_flash() {
    let frames = still_rows([1, 2, 3]);
    // The upper row keeps its words in all three pictures; the written row gets its words in its last lines, under what is compared.
    let (a, b, c) = (picture(Some((20, 60))), picture(Some((20, 60))), picture(Some((20, 60))));
    assert!(pixel_flashes([&frames[0], &frames[1], &frames[2]], [&a, &b, &c], 1.0).is_empty());
    let (late, later) = (picture(Some((150, 190))), picture(None));
    assert!(pixel_flashes([&frames[0], &frames[1], &frames[2]], [&later, &late, &later], 1.0).is_empty(), "the last 60 points of the written row are left out");
}

#[test]
fn a_row_that_moved_between_the_frames_is_not_compared_and_neither_is_one_that_changes_for_good() {
    let (a, b, c) = (picture(Some((20, 60))), picture(None), picture(Some((20, 60))));
    let (up, down) = (row(1), row(2));
    let moved = [
        frame(1, &[(&up, at(0.0, 0.0, 200.0, 100.0)), (&down, at(0.0, 100.0, 200.0, 100.0))]),
        frame(2, &[(&up, at(0.0, 4.0, 200.0, 100.0)), (&down, at(0.0, 104.0, 200.0, 100.0))]),
        frame(3, &[(&up, at(0.0, 0.0, 200.0, 100.0)), (&down, at(0.0, 100.0, 200.0, 100.0))]),
    ];
    assert!(pixel_flashes([&moved[0], &moved[1], &moved[2]], [&a, &b, &c], 1.0).is_empty());
    let still = still_rows([1, 2, 3]);
    assert!(pixel_flashes([&still[0], &still[1], &still[2]], [&a, &b, &b], 1.0).is_empty(), "words that went and stayed away were taken away, which is no flash");
}

/// What a page holds under its last row after a message was sent (`chat-send-room`), and what the list holds with it: the room is the whole box for one frame and what the message leaves
/// in the next, by design, and nothing that is drawn moves with it (his A1223: the numbers of a run counted 138 points of "motion" in every send). `last_y` is where the row stood in each frame.
fn sent_message(last_y: [f32; 6]) -> Vec<Frame> {
    let (last, room) = (row(1), "chat-send-room");
    [443.0, 581.0, 443.0, 443.0, 443.0, 443.0]
        .iter()
        .zip(last_y)
        .enumerate()
        .map(|(n, (room_h, y))| in_list(frame(n as u64 + 1, &[(&last, at(16.0, y, 600.0, 100.0)), (room, at(16.0, 100.0, 600.0, *room_h))]), 0.0, 581.0, 100.0 + room_h))
        .collect()
}

#[test]
fn the_blank_room_under_the_last_row_is_no_element_and_no_part_of_the_height_of_the_list() {
    let found = find(&sent_message([0.0; 6]));
    assert_eq!(found, Vec::new(), "the room goes to the whole box and back with nothing drawn moving: nothing is found");
}

#[test]
fn a_row_that_flashes_beside_the_blank_room_is_found_and_the_room_is_still_not() {
    let found = find(&sent_message([0.0, 0.0, 30.0, 0.0, 0.0, 0.0]));
    assert_eq!(of_kind(&found, Kind::Flash).len(), 1, "{found:?}");
    assert!(found.iter().all(|one| one.element != "chat-send-room" && one.element != "list"), "only the row is told: {found:?}");
}

#[test]
fn what_the_rows_themselves_add_to_the_list_is_still_a_reflow_with_a_room_beside_them() {
    // The rows are 100 points tall in all frames but the third, in which they are 120 and the room (blank) is 443 as it was: the list's own height went up by 20 and came back.
    let (last, room) = (row(1), "chat-send-room");
    let rows = [100.0, 100.0, 120.0, 100.0, 100.0, 100.0];
    let frames: Vec<Frame> = rows.iter().enumerate().map(|(n, h)| in_list(frame(n as u64 + 1, &[(&last, at(16.0, 0.0, 600.0, *h)), (room, at(16.0, *h, 600.0, 443.0))]), 0.0, 581.0, h + 443.0)).collect();
    let found = find(&frames);
    assert!(found.iter().any(|one| one.kind == Kind::Reflow && one.element == "list"), "{found:?}");
    assert!(found.iter().all(|one| one.element != "chat-send-room"), "{found:?}");
}
