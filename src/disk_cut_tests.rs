//! Whether the list of changes of a project may have been cut (`disk::is_cut`, b52): `parse_status` keeps no more than `MOST_CHANGES` of what
//! git said and the list does not say how many were past its end, so one as long as the most that are kept is taken to be cut, and the
//! count of it is written as a least (`diff::at_least`).

use super::*;

/// What `git status --porcelain=v1 -z` says of `count` files that git does not know yet.
fn said(count: usize) -> Vec<u8> {
    let mut said = Vec::new();
    for ix in 0..count {
        said.extend_from_slice(format!("?? src/new_{ix:05}.rs\0").as_bytes());
    }
    said
}

#[test]
fn a_list_as_long_as_the_most_that_are_kept_is_taken_to_be_cut_and_a_shorter_one_is_not() {
    for (count, cut) in [(0, false), (1, false), (40, false), (MOST_CHANGES - 1, false), (MOST_CHANGES, true), (MOST_CHANGES + 1, true)] {
        assert_eq!(is_cut(count), cut, "{count} kept");
    }
    // What `parse_status` keeps of the 20,000 files that git said is the most that are kept, and that is a list that was cut.
    let kept = parse_status(&said(20_000)).len();
    assert_eq!((kept, is_cut(kept)), (MOST_CHANGES, true));
    let short = parse_status(&said(40)).len();
    assert_eq!((short, is_cut(short)), (40, false));
}
