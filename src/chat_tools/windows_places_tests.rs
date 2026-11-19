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
fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[test]
fn a_place_that_a_search_prints_with_a_drive_is_read_by_the_colon_of_its_line_and_not_by_the_one_of_its_drive() {
    let with_text = r"C:\proj\src\chat.rs:12:fn main() {";
    let bare = r"D:\other\notes.md:7";
    let no_extension = r"src\Makefile:5:all:";
    let (found, others) = hits(&lines(&[with_text, bare, no_extension, "No matches in docs"]));
    if cfg!(windows) {
        let hit = |path: &str, line| Hit { path: path.into(), line: Some(line) };
        assert_eq!(found, [hit(r"C:\proj\src\chat.rs", 12), hit(r"D:\other\notes.md", 7), hit(r"src\Makefile", 5)], "a folder with a backslash is a folder, as one with a slash is");
        assert_eq!(others, ["No matches in docs"]);
        let (found, others) = hits(&lines(&[r"C:/proj/src/chat.rs:3:x", r"C:\proj\README.md", "a:b", "12:30:45 started"]));
        assert_eq!(found, [Hit { path: "C:/proj/src/chat.rs".into(), line: Some(3) }, Hit { path: r"C:\proj\README.md".into(), line: None }], "a drive with slashes, and a path with a drive and no line");
        assert_eq!(others, ["a:b", "12:30:45 started"], "a word, a colon and a word, and a time, are no place with a drive");
    } else {
        // A Unix has no drive: the colon after the `C` ends what stands before it and no number follows it, so the lines are no places.
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(others, [with_text, bare, no_extension, "No matches in docs"]);
    }
}