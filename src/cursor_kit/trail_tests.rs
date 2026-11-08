//! The geometry of the cursor's trail as data: when a move is a jump, which cells a jump leaves behind and how strong each is, and how it fades.

use super::trail::*;
use std::time::Duration;

fn at(cells: &[Cell]) -> Vec<(usize, usize)> {
    cells.iter().map(|cell| (cell.row, cell.column)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn a_walk_along_the_row_is_no_jump_and_another_row_always_is() {
    // Typing, Backspace and the arrows: up to `WALK` cells along the row.
    for column in 0..=WALK {
        assert!(!is_jump((4, 10), (4, 10 + column)), "{column} to the right");
        assert!(!is_jump((4, 10), (4, 10 - column)), "{column} to the left");
    }
    assert!(is_jump((4, 10), (4, 10 + WALK + 1)));
    assert!(is_jump((4, 10), (4, 10 - WALK - 1)));
    // Another row is a jump, by one row too, at the same column.
    assert!(is_jump((4, 10), (5, 10)));
    assert!(is_jump((4, 10), (3, 10)));
    assert!(is_jump((0, 0), (23, 79)));
    assert_eq!(WALK, 3, "the cursor jumps from a fourth cell");
}

#[test]
fn a_jump_along_the_row_leaves_the_cells_it_crossed_and_not_the_cell_it_stands_on() {
    let right = cells((2, 3), (2, 9));
    assert_eq!(at(&right), [(2, 3), (2, 4), (2, 5), (2, 6), (2, 7), (2, 8)], "from the old place to the one before the new");
    let left = cells((2, 9), (2, 3));
    assert_eq!(at(&left), [(2, 9), (2, 8), (2, 7), (2, 6), (2, 5), (2, 4)], "the same the other way");
    // The weight grows toward the cursor: the cell beside it is the strongest, and every cell has some.
    for trail in [&right, &left] {
        assert!(near(trail[5].weight, 1.0) && near(trail[0].weight, 1.0 / 6.0), "{trail:?}");
        assert!(trail.windows(2).all(|pair| pair[0].weight < pair[1].weight), "{trail:?}");
    }
}

#[test]
fn a_jump_to_another_row_follows_the_straight_line_cell_by_cell() {
    assert_eq!(at(&cells((5, 10), (2, 10))), [(5, 10), (4, 10), (3, 10)], "straight up");
    assert_eq!(at(&cells((2, 10), (5, 10))), [(2, 10), (3, 10), (4, 10)], "straight down");
    assert_eq!(at(&cells((0, 0), (3, 3))), [(0, 0), (1, 1), (2, 2)], "a diagonal");
    assert_eq!(at(&cells((7, 0), (8, 0))), [(7, 0)], "one row down: the place the cursor left");
    // The Enter of a prompt: the cursor goes from the end of a line to the start of the next.
    assert_eq!(at(&cells((3, 5), (4, 0))), [(3, 5), (3, 4), (3, 3), (4, 2), (4, 1)]);
    // Any slope: no gap, no more than one cell of step, begins at the old place, and never holds the new one.
    for (from, to) in [((0, 0), (2, 6)), ((10, 40), (3, 2)), ((0, 79), (23, 0)), ((6, 6), (6, 70)), ((9, 9), (0, 10))] {
        let line = cells(from, to);
        let steps = from.0.abs_diff(to.0).max(from.1.abs_diff(to.1));
        assert_eq!(line.len(), steps.min(MOST), "{from:?} to {to:?}");
        assert!(line.iter().all(|cell| (cell.row, cell.column) != to), "the new place is the cursor's: {from:?} to {to:?}");
        assert!(
            line.windows(2).all(|pair| pair[0].row.abs_diff(pair[1].row) <= 1 && pair[0].column.abs_diff(pair[1].column) <= 1),
            "no gap in {from:?} to {to:?}: {line:?}"
        );
        if steps <= MOST {
            assert_eq!((line[0].row, line[0].column), from, "begins where the cursor was");
        }
        let last = line.last().expect("a cell");
        assert!(last.row.abs_diff(to.0) <= 1 && last.column.abs_diff(to.1) <= 1, "ends beside the new place: {from:?} to {to:?}");
        assert!(near(last.weight, 1.0), "the one beside the cursor is the strongest");
    }
}

#[test]
fn the_same_place_leaves_no_trail_and_a_long_jump_leaves_the_last_cells_before_the_cursor() {
    assert!(cells((3, 3), (3, 3)).is_empty());
    let far = cells((0, 0), (0, 200));
    assert_eq!(far.len(), MOST);
    assert_eq!((far[0].row, far[0].column), (0, 200 - MOST), "the cells nearest the cursor are kept");
    assert_eq!((far[MOST - 1].row, far[MOST - 1].column), (0, 199));
    assert!(near(far[MOST - 1].weight, 1.0) && near(far[0].weight, 1.0 / MOST as f32), "{:?} {:?}", far[0], far[MOST - 1]);
    assert!(far.iter().all(|cell| cell.weight > 0.0 && cell.weight <= 1.0));
}

#[test]
fn the_trail_fades_to_nothing_in_a_hundred_and_sixty_milliseconds_and_never_rises() {
    assert_eq!(LIFE, Duration::from_millis(160));
    assert!(near(fade(Duration::ZERO), 1.0));
    assert!(near(fade(Duration::from_millis(80)), 0.25), "a square: a quarter at the half");
    assert_eq!(fade(LIFE), 0.0);
    assert_eq!(fade(LIFE + Duration::from_millis(1)), 0.0);
    assert_eq!(fade(Duration::from_secs(60)), 0.0);
    let steps: Vec<f32> = (0..=16).map(|step| fade(Duration::from_millis(step * 10))).collect();
    assert!(steps.windows(2).all(|pair| pair[0] > pair[1] || pair[1] == 0.0), "{steps:?}");
    assert!(steps.iter().all(|value| (0.0..=1.0).contains(value)));
}

#[test]
fn a_cell_is_never_louder_than_35_in_100_of_the_cursor_and_the_weakest_is_the_farthest_and_the_oldest() {
    assert!(near(alpha(1.0, Duration::ZERO), STRENGTH) && STRENGTH <= 0.35 + 1e-6);
    assert!(near(alpha(0.5, Duration::ZERO), STRENGTH / 2.0));
    assert!(alpha(1.0, Duration::from_millis(40)) > alpha(1.0, Duration::from_millis(120)));
    assert!(alpha(0.2, Duration::from_millis(40)) < alpha(1.0, Duration::from_millis(40)));
    assert_eq!(alpha(1.0, LIFE), 0.0, "gone at the end of its life");
}

#[test]
fn the_frames_of_a_trail_are_a_frame_apart_from_its_start_and_the_last_is_its_end() {
    use super::FRAME;
    assert_eq!(next_frame(Duration::ZERO), Some(FRAME), "a frame after it began");
    assert_eq!(next_frame(Duration::from_millis(5)), Some(Duration::from_millis(11)), "to the step, which is fixed by the start of the trail");
    assert_eq!(next_frame(FRAME), Some(FRAME));
    assert_eq!(next_frame(Duration::from_millis(150)), Some(Duration::from_millis(10)), "the last step is cut at the end of its life");
    assert_eq!(next_frame(Duration::from_millis(159)), Some(Duration::from_millis(1)));
    assert_eq!(next_frame(LIFE), None, "a trail that is over asks for nothing");
    assert_eq!(next_frame(Duration::from_secs(5)), None);
    // Taken from the start, frames come at 16, 32 ... 160 ms and the last is exactly the end; then no more.
    let mut age = Duration::ZERO;
    let mut asked = Vec::new();
    while let Some(wait) = next_frame(age) {
        age += wait;
        asked.push(age.as_millis());
    }
    assert_eq!(asked, [16, 32, 48, 64, 80, 96, 112, 128, 144, 160]);
    // A frame that was drawn for another reason, at any time, asks for the step that comes next and not one of its own.
    for at in [1u64, 7, 17, 40, 95, 143] {
        let age = Duration::from_millis(at);
        let due = age + next_frame(age).expect("a trail is fading");
        assert_eq!(due.as_millis() % 16, 0, "{at} ms: the next frame is on a step");
    }
}
