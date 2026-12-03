//! A path typed with the separator of a Windows, in the Files kind of Go to. The paths that it ranks are the project's, with `/` between the folders on every system, and a person on a PC types `\`:
//! where `\` is the separator it is read as `/`, and on a Unix it is a letter that a name may have, as it was.
use super::*;

fn paths() -> Vec<String> {
    ["src/workspace/card.rs", "src/main.rs", "docs/GUIDE.md", "README.md"].iter().map(ToString::to_string).collect()
}

fn found(query: &str) -> Vec<String> {
    let paths = paths();
    rank_paths(query, &paths, 10).best.iter().map(|one| paths[one.at].clone()).collect()
}

#[test]
fn a_path_typed_with_backslashes_goes_to_the_file_that_the_same_path_with_slashes_goes_to_where_a_backslash_is_a_separator() {
    for (typed, slashed) in [("src\\work", "src/work"), ("src\\main", "src/main"), ("docs\\gu", "docs/gu"), ("workspace\\card.rs", "workspace/card.rs")] {
        let with_slashes = found(slashed);
        assert!(!with_slashes.is_empty(), "{slashed:?} goes to a file on every system");
        if cfg!(windows) {
            assert_eq!(found(typed), with_slashes, "{typed:?} is the way down that {slashed:?} is");
        } else {
            assert!(found(typed).is_empty(), "{typed:?} is no way down on a Unix, where a name may have a backslash in it");
        }
    }
}

#[test]
fn a_query_with_no_backslash_ranks_the_files_as_it_did() {
    assert_eq!(found("main"), ["src/main.rs"]);
    assert_eq!(found("src/main"), ["src/main.rs"]);
    assert!(found("no\\such\\file").is_empty());
}
