//! How the engine says the folder of a Thread (`fix186` t5, b760): the home folder is `~` only as a whole name of a folder.
//!
//! `tidy_home` writes the folder of a Thread for a person, and the places that turn the words back into a folder (`projects::expand_root`, `govern::folder_of`) know `~` and
//! `~/rest` and a whole path, and nothing else. With the home `/Users/me`, the folder `/Users/me2/x` begins with the same letters but is another person's: it was written
//! `~2/x`, which no place can turn back.

use crate::acp::engine::tidy_home_in;
use std::path::{Path, PathBuf};

#[test]
fn the_home_is_written_as_a_tilde_only_where_it_is_the_whole_name_of_the_folder() {
    let home = "/Users/me";
    assert_eq!(tidy_home_in("/Users/me", home), "~");
    assert_eq!(tidy_home_in("/Users/me/proj", home), "~/proj");
    assert_eq!(tidy_home_in("/Users/me/proj/src", home), "~/proj/src");
    // A folder whose name only begins with the home's is not under it.
    for other in ["/Users/me2/x", "/Users/me2", "/Users/meg", "/Users/me.old/x", "/Users/me-work", "/Users/mean/x"] {
        assert_eq!(tidy_home_in(other, home), other);
    }
}

#[test]
fn a_home_with_a_slash_at_its_end_is_the_same_home_and_no_home_or_the_root_is_none() {
    assert_eq!(tidy_home_in("/Users/me/proj", "/Users/me/"), "~/proj");
    assert_eq!(tidy_home_in("/Users/me", "/Users/me/"), "~");
    assert_eq!(tidy_home_in("/Users/me2/x", "/Users/me/"), "/Users/me2/x");
    assert_eq!(tidy_home_in("/srv/app", ""), "/srv/app");
    // A home that is the root of the disk makes no `~` of every folder.
    assert_eq!(tidy_home_in("/srv/app", "/"), "/srv/app");
}

#[test]
fn the_words_that_tidy_home_writes_come_back_to_the_folder_by_the_expansion_that_reads_them() {
    let home = Path::new("/Users/me");
    for folder in ["/Users/me", "/Users/me/proj", "/Users/me2/x", "/Users/meg/proj", "/srv/app", "/tmp"] {
        let words = tidy_home_in(folder, "/Users/me");
        let back = if words == "~" { Some(home.to_path_buf()) } else { crate::projects::expand_root(&words, Some(home)) };
        assert_eq!(back, Some(PathBuf::from(folder)), "{folder} was said as {words}");
    }
}
