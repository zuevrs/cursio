//! A path typed after `@` with the separator of a Windows. The files that the line completes are the project's, with `/` between the folders on every system, and a person on a PC types `\`:
//! where `\` is the separator the files that are offered are those that the same path with `/` offers; on a Unix `\` is a letter that a name may have, and these paths have none.
use super::*;

fn files() -> Vec<String> {
    ["src/workspace/card.rs", "src/main.rs", "docs/GUIDE.md", "README.md"].iter().map(ToString::to_string).collect()
}

#[test]
fn a_path_typed_with_backslashes_completes_the_files_that_the_same_path_with_slashes_completes_where_a_backslash_is_a_separator() {
    let files = files();
    for (typed, slashed) in [("src\\work", "src/work"), ("src\\main", "src/main"), ("docs\\gu", "docs/gu"), ("workspace\\card.rs", "workspace/card.rs")] {
        let with_slashes = complete_file_mentions(slashed, &files, 5);
        assert!(!with_slashes.is_empty(), "{slashed:?} completes a file on every system");
        if cfg!(windows) {
            assert_eq!(complete_file_mentions(typed, &files, 5), with_slashes, "{typed:?} is the way down that {slashed:?} is");
        } else {
            assert!(complete_file_mentions(typed, &files, 5).is_empty(), "{typed:?} is no way down on a Unix, where a name may have a backslash in it");
        }
    }
}

#[test]
fn a_query_with_no_backslash_completes_the_files_as_it_did() {
    let files = files();
    assert_eq!(complete_file_mentions("main", &files, 5), ["src/main.rs"]);
    assert_eq!(complete_file_mentions("src/main", &files, 5), ["src/main.rs"]);
    assert!(complete_file_mentions("no\\such\\file", &files, 5).is_empty());
}
