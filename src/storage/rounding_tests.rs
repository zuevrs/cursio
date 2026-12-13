//! The rounding of the room that a file takes to the whole clusters that a disk gives (`rounded_up_to`), the same on every system: Windows counts a file by it, and a Unix counts the blocks that it was given.

use super::rounded_up_to;

#[test]
fn bytes_are_rounded_up_to_whole_units_and_a_unit_that_is_not_known_changes_nothing() {
    assert_eq!(rounded_up_to(0, 4096), 0, "a file with nothing in it takes nothing");
    assert_eq!(rounded_up_to(1, 4096), 4096, "a byte takes a cluster");
    assert_eq!(rounded_up_to(10, 4096), 4096, "ten bytes take a cluster");
    assert_eq!(rounded_up_to(4096, 4096), 4096, "a whole cluster takes just that");
    assert_eq!(rounded_up_to(4097, 4096), 8192, "a byte over takes the next one");
    assert_eq!(rounded_up_to(5000, 512), 5120, "a smaller cluster rounds to its own size");
    assert_eq!(rounded_up_to(5000, 1), 5000, "a unit of a byte changes nothing");
    assert_eq!(rounded_up_to(5000, 0), 5000, "a unit that the volume did not say changes nothing");
    assert_eq!(rounded_up_to(u64::MAX, 4096), u64::MAX, "a size too big to round is left at the most that there is");
}
