//! The count of a list that may have been cut (`diff::at_least`, b52): a whole list says its count as it always did, and a cut one says that
//! there are at least that many, with its thousands told apart and a plus. Every place that shows a count made from a cut list takes it
//! from here.

use super::*;

#[test]
fn a_whole_list_says_its_count_as_it_always_did_and_a_cut_one_says_at_least() {
    // Whole: the number as `to_string` writes it, so that no line that was said before is said another way (`3000 files`, `ship_head_tests`).
    assert_eq!(at_least(0, false), "0");
    assert_eq!(at_least(40, false), "40");
    assert_eq!(at_least(3000, false), "3000");
    // Cut: the number with its thousands told apart (`thousands`), then the plus.
    assert_eq!(at_least(3000, true), "3,000+");
    assert_eq!(at_least(20_000, true), "20,000+");
    assert_eq!(at_least(1_234_567, true), "1,234,567+");
    // A part of a cut list (the files staged among those that are kept, the files of a section) is at least that many too.
    assert_eq!(at_least(12, true), "12+");
}
