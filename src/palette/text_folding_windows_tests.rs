//! The letters marked in the row of a file when the path is typed with the separator of a Windows. The paths that the palette ranks are the project's, with `/` between the folders on every
//! system, and a person on a PC types `\`: where `\` is the separator the file is found as the same path with `/` finds it (`goto::rank_paths`), and its letters are marked as that path marks
//! them; on a Unix `\` is a letter that a name may have, and these paths have none.
use super::*;

const REL: &str = "src/workspace/card.rs";

#[test]
fn a_path_typed_with_backslashes_marks_the_letters_that_the_same_path_with_slashes_marks_where_a_backslash_is_a_separator() {
    for (typed, slashed) in [("src\\work", "src/work"), ("workspace\\card", "workspace/card"), ("src\\workspace\\card.rs", "src/workspace/card.rs")] {
        let with_slashes = path_marks(slashed, REL, false);
        assert!(!with_slashes.0.is_empty() || !with_slashes.1.is_empty(), "{slashed:?} marks letters of {REL:?} on every system");
        if cfg!(windows) {
            assert_eq!(path_marks(typed, REL, false), with_slashes, "{typed:?} is the way down that {slashed:?} is");
        } else {
            assert_eq!(path_marks(typed, REL, false), (Vec::new(), Vec::new()), "{typed:?} is no way down on a Unix, where a name may have a backslash in it");
        }
    }
}

#[test]
fn a_query_with_no_backslash_marks_the_letters_as_it_did() {
    assert_eq!(path_marks("card", "src/card.rs", true), (vec![0, 1, 2, 3], Vec::new()));
    assert_eq!(path_marks("src/work", REL, false), (Vec::new(), vec![0, 1, 2, 3, 4, 5, 6, 7]));
    assert_eq!(path_marks("no\\such\\file", REL, false), (Vec::new(), Vec::new()));
    assert_eq!(path_marks("", REL, false), (Vec::new(), Vec::new()));
}
