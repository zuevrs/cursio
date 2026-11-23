//! The size that the code of a Thread is drawn at (`font.code_size`): the size it always was where nothing is said, and the height of a line of a command's well, which is made of it, moves with the share.

use super::*;

/// Puts the share back to what it always was, whether the test ends or fails: it belongs to the thread, and a test may run on the one that the next uses.
struct Back;

impl Drop for Back {
    fn drop(&mut self) {
        crate::code_look::set(100.0);
    }
}

#[test]
fn code_is_drawn_at_the_size_it_always_was_and_the_lines_of_a_well_follow_the_share_that_is_asked_for() {
    let _back = Back;
    crate::code_look::set(100.0);
    let (size, line, cap) = (code_text_size(), well::line(), well::cap());
    assert_eq!(size, CODE, "at 100 per cent, which is what a file that says nothing has, the code is as large as it always was");
    assert_eq!(line, CODE * well::LINE_RATIO, "and so are the lines of a well");
    for percent in [70.0_f32, 130.0, 200.0] {
        crate::code_look::set(percent);
        let share = percent / 100.0;
        assert!((code_text_size() - size * share).abs() < 1e-3, "{percent}: the size of code is {} and not {} times {size}", code_text_size(), share);
        assert!((well::line() - line * share).abs() < 1e-3, "{percent}: a line of a well is {} and not {} times {line}", well::line(), share);
        assert_eq!(percent > 100.0, well::cap() > cap, "{percent}: the box of a well that is capped is as tall as its whole lines, more of them and it is taller, fewer and it is shorter");
    }
}
