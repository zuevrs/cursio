//! How large code is drawn: the share is 1 until it is told otherwise, follows the number of per cent that it is given held to the range that `font.code_size` may have, and a number that is
//! none is the share that moves nothing.

use super::*;

/// Puts the share back to what it always was, whether the test ends or fails: it belongs to the thread, and a test may run on the one that the next uses.
struct Back;

impl Drop for Back {
    fn drop(&mut self) {
        set(100.0);
    }
}

#[test]
fn the_share_is_one_until_it_is_told_and_follows_the_percent_it_is_given() {
    let _back = Back;
    assert_eq!(share(), 1.0, "code is as large as it always was until the window says otherwise");
    for (percent, want) in [(100.0_f32, 1.0_f32), (130.0, 1.3), (70.0, 0.7), (200.0, 2.0), (85.0, 0.85)] {
        set(percent);
        assert!((share() - want).abs() < 1e-5, "{percent} per cent is a share of {want}, and not {}", share());
    }
}

#[test]
fn a_number_out_of_the_range_is_held_to_it_and_one_that_is_none_moves_nothing() {
    let _back = Back;
    let (least, most) = crate::config::CODE_SIZES;
    for (percent, want) in [(0.0_f32, least), (-40.0, least), (3.0, least), (900.0, most), (1.0e9, most)] {
        assert_eq!(share_of(percent), want / 100.0, "{percent}");
    }
    for percent in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        set(percent);
        assert_eq!(share(), 1.0, "{percent} is no size: code stays as large as it always was");
    }
}

#[test]
fn the_share_belongs_to_the_thread_that_set_it() {
    let _back = Back;
    set(150.0);
    let elsewhere = std::thread::spawn(share).join().expect("the thread ran");
    assert_eq!(elsewhere, 1.0, "another thread, which is another window or another test, has not been told");
    assert!(share() > 1.0);
}
