//! The places that a tool of a Windows names, as the system spells them: the folders of a path told with backslashes, and a drive before the first of them (`C:\proj\a.rs:12:text`). What is asked: the
//! row of a file and the chip of a place of a search cut the path after its last folder as they do a path with slashes, so that a narrow row keeps the name, and a search that prints its places with
//! a drive is read for them. A Unix reads a `\` as a letter of a name and a `C:` as the start of a name, so what it says is asked too.

use super::*;

#[test]
fn a_path_is_cut_after_its_last_folder_by_a_slash_and_where_the_system_reads_it_so_by_a_backslash() {
    assert_eq!(split_path("src/workspace/card.rs"), ("src/workspace/", "card.rs"));
    let said = r"src\workspace\card.rs";
    if cfg!(windows) {
        assert_eq!(split_path(said), (r"src\workspace\", "card.rs"));
        assert_eq!(split_path(r"C:\Users\me\p\NOTES.md"), (r"C:\Users\me\p\", "NOTES.md"));
        assert_eq!(split_path(r"`src\a.rs`"), (r"src\", "a.rs"));
        assert_eq!(split_path(r"src/mixed\of\both.rs"), (r"src/mixed\of\", "both.rs"), "the cut is at the last of either");
        assert_eq!(split_path(r"C:\Users\me\folder\"), ("", r"C:\Users\me\folder\"), "a folder told with its backslash at the end is no file's folder, as `src/` is not");
        assert_eq!(split_path("NOTES.md"), ("", "NOTES.md"));
    } else {
        assert_eq!(split_path(said), ("", said), "a `\\` is a letter of a name on a Unix");
    }
}