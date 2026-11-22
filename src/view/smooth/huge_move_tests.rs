//! A move of the view by more points than a count of rows can hold (4e10 points are 2.3 billion rows of 17, and a count of rows is an `i32`): the view goes as far as the history goes,
//! and the count does not run over. The wheel can say such a number (a system that is set to turn one screen at a time says four billion lines for a notch), and the state is
//! the last one to see it.

use super::*;

fn room(back: usize, forward: usize) -> Room {
    Room { back, forward }
}

#[test]
fn a_hand_that_moves_more_rows_than_a_count_holds_goes_to_the_end_of_the_history() {
    let now = Instant::now();
    for dy in [4.0e10_f32, 1.0e12, f32::MAX] {
        let mut towards_the_top = Smooth::default();
        assert_eq!(towards_the_top.push(dy, now, 17.0, room(100, 50)), 100, "{dy} points back");
        assert_eq!(towards_the_top.drawn(), 0.0, "{dy} points back: the view is at a row");
        let mut towards_the_live_screen = Smooth::default();
        assert_eq!(towards_the_live_screen.push(-dy, now, 17.0, room(100, 50)), -50, "{dy} points on");
        assert_eq!(towards_the_live_screen.drawn(), 0.0, "{dy} points on: the view is at a row");
    }
}

#[test]
fn a_wheel_that_owes_more_rows_than_a_count_holds_pays_them_to_the_end_of_the_history() {
    for owed in [1.0e12_f32, f32::MAX / 2.0] {
        for sign in [1.0_f32, -1.0] {
            let (history, mut offset) = (100_i32, 20_i32);
            let mut state = Smooth::default();
            let mut now = Instant::now();
            state.glide(sign * owed, now);
            for _ in 0..200 {
                now += Duration::from_millis(16);
                offset += state.advance(now, 17.0, room((history - offset) as usize, offset as usize));
                assert!((0..=history).contains(&offset), "the grid went out of its history: {offset}");
                if !state.active() {
                    break;
                }
            }
            assert!(!state.active(), "{sign} x {owed} points owed: the glide ends");
            assert_eq!(offset, if sign > 0.0 { history } else { 0 }, "{sign} x {owed} points owed: the view is at the end that the wheel turned to");
        }
    }
}
