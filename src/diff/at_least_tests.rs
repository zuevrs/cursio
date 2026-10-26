//! The count of a list that may have been cut (`diff::at_least`, b52): a whole list says its count, and a cut one says that there are at
//! least that many, with a plus. Both have their thousands told apart, so that one number is one writing (b205). Every place that shows a
//! count made from a cut list takes it from here.

use super::*;

/// Mended to the new fact of b205. A whole list was said as `to_string` writes it, so the badge of the Changes panel said `2999` where the
/// Branch view said `2,999` for the same number; the pin was `at_least(3000, false) == "3000"`.
#[test]
fn a_whole_list_says_its_count_with_its_thousands_told_apart_and_a_cut_one_says_at_least() {
    // Under a thousand there is nothing to tell apart, and no line that was said before is said another way.
    assert_eq!(at_least(0, false), "0");
    assert_eq!(at_least(40, false), "40");
    assert_eq!(at_least(999, false), "999");
    // Whole, from a thousand: the number as `thousands` writes it, which is how the Branch view and every other count of the window write it.
    assert_eq!(at_least(1000, false), "1,000");
    assert_eq!(at_least(2999, false), "2,999");
    assert_eq!(at_least(3000, false), "3,000");
    // Cut: the same number with the plus after it.
    assert_eq!(at_least(3000, true), "3,000+");
    assert_eq!(at_least(20_000, true), "20,000+");
    assert_eq!(at_least(1_234_567, true), "1,234,567+");
    // A part of a cut list (the files staged among those that are kept, the files of a section) is at least that many too.
    assert_eq!(at_least(12, true), "12+");
    // One number, one writing: what is whole and what is cut differ by the plus and by nothing else.
    for count in [0, 1, 999, 1000, 1234, 2999, 3000, 20_000] {
        assert_eq!(at_least(count, true), format!("{}+", at_least(count, false)), "{count}");
        assert_eq!(at_least(count, false), thousands(count), "{count}");
    }
}
