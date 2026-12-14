//! What the list under the three rows of the `+` holds, by how many windows of other apps there are to take (`lines`): the law of the dead lines walked over the counts. A line stands where it does
//! something; the one dimmed line is the one that tells a person who switched the capture on that nothing can be taken, and it is not said twice.

use super::*;

#[test]
fn the_list_has_the_one_dimmed_line_where_there_is_no_window_and_the_submenu_only_where_there_are_others_to_choose_from() {
    assert_eq!(lines(0), Lines::Nothing);
    assert_eq!(lines(1), Lines::One, "one window is the first row, and there is nothing to choose between");
    assert_eq!(lines(2), Lines::Several);
    assert_eq!(lines(40), Lines::Several);
}

#[test]
fn no_count_of_windows_has_a_dimmed_line_that_repeats_another() {
    for windows in 0..8 {
        let (dimmed, takes, chooses) = match lines(windows) {
            Lines::Nothing => (1, 0, 0),
            Lines::One => (0, 1, 0),
            Lines::Several => (0, 1, 1),
        };
        assert!(dimmed <= 1, "{windows} windows: one dimmed line at most");
        assert_eq!(takes == 1, windows >= 1, "{windows} windows: the row that takes one is there where there is one");
        assert_eq!(chooses == 1, windows >= 2, "{windows} windows: `Choose another window` is there where there are others");
        assert_eq!(dimmed == 1, windows == 0, "{windows} windows: a dimmed line only where nothing can be taken");
    }
}
