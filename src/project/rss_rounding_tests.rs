//! How much memory a program holds is said in the unit of the number that is shown, and not of the number before it is rounded: a size that is a little under a unit
//! rounds up to it, so it is said in that unit.

use super::format_rss;

#[test]
fn a_size_that_rounds_up_to_the_next_unit_is_said_in_that_unit() {
    // 1,048,575 KB is a gigabyte but for one KB: in whole megabytes that is 1024 of them, which is 1.0 GB. 1,023.6 KB is 1024 KB in whole kilobytes, which is 1 MB.
    assert_eq!(format_rss(1_048_575 * 1024), "1.0 GB");
    assert_eq!(format_rss(1_048_166), "1 MB");
    // A size that the rounding does not take to the unit stays in the one below it.
    assert_eq!(format_rss((1 << 30) - (1 << 19) - 1), "1023 MB");
    assert_eq!(format_rss((1 << 20) - (1 << 9) - 1), "1023 KB");
}
