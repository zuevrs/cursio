//! A path typed with the separator of a Windows. The index of a project holds git's names, with `/` between the folders on every system, and a person on a PC types `\` (or pastes it from a
//! line of a compiler or a PowerShell prompt): where `\` is the separator the finder reads it as `/`, and on a Unix `\` is a letter that a name may have, as it was.
use super::*;

fn index() -> Vec<String> {
    ["src/workspace/files.rs", "src/main.rs", "docs/GUIDE.md", "README.md"].iter().map(ToString::to_string).collect()
}

#[test]
fn a_path_typed_with_backslashes_finds_what_the_same_path_with_slashes_finds_where_a_backslash_is_a_separator() {
    let index = index();
    for (typed, slashed) in [("src\\work", "src/work"), ("src\\workspace\\files", "src/workspace/files"), ("src\\main.rs", "src/main.rs"), ("docs\\", "docs/"), ("docs\\gu", "docs/gu")] {
        let with_slashes = find(&index, slashed, 10);
        assert!(!with_slashes.is_empty(), "{slashed:?} finds a file on every system");
        let with_backslashes = find(&index, typed, 10);
        if cfg!(windows) {
            assert_eq!(with_backslashes, with_slashes, "{typed:?} is the way down that {slashed:?} is");
        } else {
            assert!(with_backslashes.is_empty(), "{typed:?} is no way down on a Unix, where a name may have a backslash in it");
        }
    }
}

#[test]
fn the_letters_marked_for_a_path_typed_with_backslashes_are_those_of_the_same_path_with_slashes_where_a_backslash_is_a_separator() {
    let path = "src/workspace/files.rs";
    for (typed, slashed) in [("src\\work", "src/work"), ("workspace\\files", "workspace/files")] {
        let with_slashes = marks(path, slashed);
        assert!(!with_slashes.is_empty(), "{slashed:?} marks letters on every system");
        let with_backslashes = marks(path, typed);
        if cfg!(windows) {
            assert_eq!(with_backslashes, with_slashes, "{typed:?}");
        } else {
            assert!(with_backslashes.is_empty(), "{typed:?} is no part of a path on a Unix");
        }
    }
}

#[test]
fn a_query_with_slashes_and_one_with_no_separator_find_what_they_found_before() {
    let index = index();
    assert_eq!(find(&index, "src/main", 10), [1]);
    assert_eq!(find(&index, "main", 10), [1]);
    assert_eq!(find(&index, "guide", 10), [2]);
    assert!(find(&index, "no\\such\\file", 10).is_empty());
}
