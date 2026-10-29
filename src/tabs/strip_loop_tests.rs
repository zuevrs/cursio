//! The strip of tabs and the list of all tabs beside it, as a loop of frames (b382, the window that never came to rest): the list takes room
//! from the strip while it stands, and it stands while the strip runs over, and the strip runs over when its tabs are in cells, which are made
//! from the room that the last frame measured. This file says that loop in numbers, with the decision of the bar as a parameter, so that the
//! one the bar had (`cell_width` on the measured room alone) is shown to loop, and the one it has (`strip_cell`) is shown to settle.

use super::*;

/// The bar, as far as the strip and the list of all tabs are concerned: the room it has for the strip and the free space after it when the
/// list does not stand (`total`), the room the list takes when it does (`chip`), what the bar believes that room to be (`known`: what it
/// measured when the list was last drawn) and how many tabs are in the strip (`count`: the unpinned ones, the pinned stand before it).
struct Bar {
    total: f32,
    chip: f32,
    known: f32,
    count: usize,
}

/// What the bar did in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    /// The list of all tabs stood in the frame.
    listed: bool,
    /// The tabs were in cells of this width (None: of their own widths).
    cell: Option<f32>,
}

/// The four ways a window can come to a frame: the list stood in the last one or not, and its strip ran over or not.
const FIRST_FRAMES: [(bool, bool); 4] = [(false, false), (true, true), (false, true), (true, false)];

impl Bar {
    /// A bar whose list is `chip` wide and known to be.
    fn of(total: f32, chip: f32, count: usize) -> Bar {
        Bar { total, chip, known: chip, count }
    }

    /// `frames` frames after a first one that had the list (`listed`) and in which the strip ran over (`ran_over`), in the order the bar takes
    /// the steps: the list stands when the last frame ran over, the tabs get the width that `decide` says (from the room that the last frame
    /// measured, which is all of the room there is less the list's if it stood, what the list took of it, and what it takes), and the strip
    /// runs over where the tabs are wider than it is, which is where they are in cells that do not all fit, or are of the least width that
    /// they can shrink to and do not fit either.
    fn frames(&self, decide: impl Fn(f32, f32, f32, usize) -> Option<f32>, listed: bool, ran_over: bool, frames: usize) -> Vec<Frame> {
        let mut measured = self.total - if listed { self.chip } else { 0.0 };
        let (mut was_listed, mut was_over) = (listed, ran_over);
        let mut seen = Vec::new();
        for _ in 0..frames {
            let stands = was_over;
            let strip = self.total - if stands { self.chip } else { 0.0 };
            let cell = decide(measured, if was_listed { self.known } else { 0.0 }, self.known, self.count);
            let gaps = (self.count - 1) as f32 * GAP;
            let wide = match cell {
                Some(width) => self.count as f32 * width + gaps,
                None => self.count as f32 * MIN_WIDTH + gaps,
            };
            seen.push(Frame { listed: stands, cell });
            (measured, was_listed, was_over) = (strip, stands, wide > strip + 0.001);
        }
        seen
    }

    /// Whether the bar settles from every first frame: the last frames of twelve are all the same.
    fn settles(&self, decide: impl Fn(f32, f32, f32, usize) -> Option<f32> + Copy) -> Result<(), String> {
        for (listed, ran_over) in FIRST_FRAMES {
            let frames = self.frames(decide, listed, ran_over, 12);
            if !frames[6..].iter().all(|frame| *frame == frames[6]) {
                return Err(format!(
                    "{} points, {} tabs, a list of {} (believed {}), first frame {listed}/{ran_over}: the bar went on changing: {frames:?}",
                    self.total, self.count, self.chip, self.known
                ));
            }
        }
        Ok(())
    }
}

/// What the bar did until this was mended: the room alone, whether the list stood or not.
fn the_room_alone(measured: f32, _taken: f32, _chip: f32, count: usize) -> Option<f32> {
    cell_width(measured, count)
}

/// The numbers of the first window that was seen to loop: the strip and the free space with the list standing are 229.6 points, and 277.6
/// without it (a window of 1,100 points at 125 per cent, five pinned tabs and two more, which need 244 points).
fn the_window_of_b382() -> Bar {
    Bar::of(277.6, ALL_TABS_ROOM, 2)
}

/// The rooms to try: 100 to 1,700 points in half points. Two to fourteen tabs, and lists of the widths that one, two and three digits make
/// (a digit is about 7 points) and some between.
const ROOMS: std::ops::RangeInclusive<u32> = 200..=3400;
const CHIPS: [f32; 6] = [40.0, ALL_TABS_ROOM, 52.0, 55.0, 60.0, 64.0];

#[test]
fn the_room_alone_makes_the_list_stand_on_every_other_frame_in_the_band_where_the_tabs_fit_only_without_the_list() {
    // The model reproduces the fault that was seen: two tabs need 244 points, 277.6 is enough, 229.6 (with the list) is not.
    let frames = the_window_of_b382().frames(the_room_alone, true, false, 10);
    let listed: Vec<bool> = frames.iter().map(|frame| frame.listed).collect();
    assert_eq!(listed[4..], [false, true, false, true, false, true], "the list was seen to stand and go on every other frame: {frames:?}");
    assert!(frames[4].cell.is_some() && frames[5].cell.is_none(), "the tabs were in cells and of their own widths on every other frame: {frames:?}");
    assert!(the_window_of_b382().settles(the_room_alone).is_err());
}

#[test]
fn the_room_alone_loops_in_a_band_as_wide_as_the_list_above_what_the_tabs_need_for_every_count() {
    for count in 2..=5 {
        let needed = count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP;
        let looping: Vec<f32> = ROOMS.map(|step| step as f32 / 2.0).filter(|total| Bar::of(*total, ALL_TABS_ROOM, count).settles(the_room_alone).is_err()).collect();
        assert_eq!((looping.first().copied(), looping.last().copied()), (Some(needed), Some(needed + ALL_TABS_ROOM - 0.5)), "{count} tabs");
    }
}

#[test]
fn the_decision_of_the_bar_settles_in_the_same_window_and_the_tabs_stay_where_they_fit() {
    for (listed, ran_over) in FIRST_FRAMES {
        let frames = the_window_of_b382().frames(strip_cell, listed, ran_over, 10);
        assert!(frames[3..].iter().all(|frame| *frame == frames[3]), "the bar did not settle (first frame {listed}/{ran_over}): {frames:?}");
        // 277.6 holds the two tabs at 120 points (244), so they are not in cells and the list does not stand.
        assert_eq!(frames[9], Frame { listed: false, cell: None }, "{frames:?}");
    }
}

#[test]
fn the_bar_settles_for_every_room_every_count_and_every_width_of_the_list_from_any_first_frame() {
    for count in 2..=14 {
        for chip in CHIPS {
            for step in ROOMS {
                if let Err(fault) = Bar::of(step as f32 / 2.0, chip, count).settles(strip_cell) {
                    panic!("{fault}");
                }
            }
        }
    }
}

#[test]
fn a_list_whose_room_is_taken_for_another_is_the_loop_again_in_a_band_that_wide() {
    // Why the bar measures the list and keeps no number for it: a list 60 wide that is believed to be 48 loops in the 12 points above what
    // two tabs need, and one that is 40 and believed 48 loops in the 8 below.
    let wide = Bar { total: 248.0, chip: 60.0, known: ALL_TABS_ROOM, count: 2 };
    assert!(wide.settles(strip_cell).is_err(), "a list wider than it is believed to be");
    let narrow = Bar { total: 240.0, chip: 40.0, known: ALL_TABS_ROOM, count: 2 };
    assert!(narrow.settles(strip_cell).is_err(), "a list narrower than it is believed to be");
}

#[test]
fn where_the_tabs_do_not_fit_even_without_the_list_the_cells_are_the_ones_they_always_were() {
    // The list stands for certain there, so the room that was measured with it is the room the cells were made for: no change of a tab's width.
    for count in 2..=14 {
        for chip in [ALL_TABS_ROOM, 55.0] {
            for step in ROOMS {
                let total = step as f32 / 2.0;
                let needed = count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP;
                if total >= needed || total - chip < CROWDED_WIDTH {
                    continue;
                }
                let room = total - chip;
                assert_eq!(strip_cell(room, chip, chip, count), cell_width(room, count), "{total} points, {count} tabs, a list of {chip}");
            }
        }
    }
}

#[test]
fn a_room_that_holds_the_tabs_is_never_in_cells_whether_the_list_stood_in_the_last_frame_or_not() {
    for count in 2..=14 {
        let needed = count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP;
        for chip in [ALL_TABS_ROOM, 55.0] {
            for step in ROOMS {
                let total = step as f32 / 2.0;
                if total >= needed {
                    assert_eq!(strip_cell(total, 0.0, chip, count), None, "{total} points, {count} tabs, no list in the last frame");
                    assert_eq!(strip_cell(total - chip, chip, chip, count), None, "{total} points, {count} tabs, the list in the last frame");
                }
            }
        }
    }
    // A lone tab and a room that is not known yet are never in cells.
    assert_eq!(strip_cell(0.0, 0.0, ALL_TABS_ROOM, 5), None);
    assert_eq!(strip_cell(500.0, ALL_TABS_ROOM, ALL_TABS_ROOM, 1), None);
}
