//! A size that is just under the next unit is said in the next unit: one decimal of 1023.99 KiB would be `1024.0 KiB`, and no decimal of 1023.9 KB would be `1024 KB`. The two places that say a size
//! by a ladder of units of 1,024 (the limit of a checkpoint, the Worktree of a Task) choose the unit from the figure as it is SAID, as the other sizes of the window do (the sizes of an
//! attachment, `uninstall::size_words`).

use super::*;

#[test]
fn a_checkpoint_size_just_under_the_next_unit_is_said_in_the_next_one() {
    assert_eq!([1023, 1024, 1_048_524, 1_048_525, 1_048_575, 1_048_576].map(size_words), ["1023 B", "1.0 KiB", "1023.9 KiB", "1.0 MiB", "1.0 MiB", "1.0 MiB"]);
    assert_eq!([1_073_741_823, 1_073_741_824].map(size_words), ["1.0 GiB", "1.0 GiB"]);
}

#[test]
fn a_worktree_size_just_under_the_next_unit_is_said_in_the_next_one() {
    use crate::worktree::size::bytes_said;
    assert_eq!(
        [1_048_063, 1_048_064, 1_048_575, 1_073_217_535, 1_073_217_536, 1_073_741_823].map(bytes_said),
        ["1023 KB", "1.0 MB", "1.0 MB", "1023 MB", "1.0 GB", "1.0 GB"]
    );
}
