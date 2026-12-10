//! A count of tokens that rounds up into the next range is said in that range: `9_999` is `10k`, and never `10.0k`, which is wider than the `10k` that ten thousand is; a count that is cut and not rounded
//! (`999_999` is `999k`) is never said as `1000k`.

use super::*;

#[test]
fn a_count_just_under_the_next_range_is_said_in_the_next_range() {
    assert_eq!(
        [0, 999, 1000, 1049, 1050, 9_949, 9_950, 9_999, 10_000, 99_999, 999_999, 1_000_000, 9_949_999, 9_950_000, 9_999_999, 10_000_000].map(tokens_said),
        ["0", "999", "1.0k", "1.0k", "1.1k", "9.9k", "10k", "10k", "10k", "99k", "999k", "1.0M", "9.9M", "10M", "10M", "10M"]
    );
}
