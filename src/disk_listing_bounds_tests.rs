//! The listing of a folder is bounded in the work it does (`disk::list_within`, `MOST_LOOKED_AT`: a folder of a million entries is counted past the bound, not looked at) and asks the
//! ignore files about the name that the disk has, not the text that a row shows of it.

use super::*;

#[test]
fn a_folder_with_more_entries_than_are_looked_at_counts_the_rest_into_the_number_past_the_rows() {
    let dir = crate::atomic_file::kit::folder("disk-bounded-count");
    for number in 0..25 {
        std::fs::write(dir.join(format!("f{number:02}.txt")), "x").unwrap();
    }
    let whole = list_within(&dir, false, 100);
    assert_eq!((whole.entries.len(), whole.more), (25, 0), "a folder that is looked at whole is listed as it always was");
    assert_eq!(whole, list(&dir), "and `list` looks at a folder that size whole");
    let part = list_within(&dir, false, 10);
    assert_eq!((part.entries.len(), part.more), (10, 15), "what is past the bound is in the number that says how many more there are");
    let none = list_within(&dir, true, 0);
    assert_eq!((none.entries.len(), none.more), (0, 25));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_looked_at_of_a_big_folder_is_still_cut_to_the_rows_that_a_listing_has() {
    let dir = crate::atomic_file::kit::folder("disk-bounded-rows");
    for number in 0..MOST + 40 {
        std::fs::write(dir.join(format!("f{number:05}.txt")), "").unwrap();
    }
    let listing = list_within(&dir, false, MOST + 25);
    assert_eq!(listing.entries.len(), MOST, "the rows are the most that a folder has");
    assert_eq!(listing.more, 40, "the entries past the rows, those that were looked at and those that were not");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_ignore_files_are_asked_about_the_name_that_the_disk_has() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt as _;
    let dir = crate::atomic_file::kit::folder("disk-ignore-bytes");
    // `?` is one byte in a pattern. A name with a byte that is no letter has that one byte where the text of it, which a row shows, has the three of a mark.
    std::fs::write(dir.join(".gitignore"), "a?b.txt\n").unwrap();
    let rules = Rules::of(&dir);
    assert!(rules.leaves_out(OsStr::from_bytes(b"a\xffb.txt"), false), "the name that the disk has is what the pattern is asked about");
    assert!(!rules.leaves_out(OsStr::new("ab.txt"), false));
    assert!(rules.leaves_out(OsStr::new("axb.txt"), false));
    let _ = std::fs::remove_dir_all(&dir);
}
