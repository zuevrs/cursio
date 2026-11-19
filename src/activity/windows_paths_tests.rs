//! A path of Windows, which an agent reports and which is the folder of a program, is cut between its folders as a path with slashes is: the name of the
//! file stays whole, and the cut puts back the letter that the path has between its names.

use super::*;

#[test]
fn a_path_with_backslashes_is_cut_between_its_folders_and_keeps_them_where_a_windows_reads_them() {
    let path = r"C:\proj\src\parser\expression\lexer.rs";
    let cut = cut_path(path, 24);
    assert!(cut.chars().count() <= 24, "{cut}");
    let deep = cut_path(r"D:\a\b\c\d\e\f\lexer.rs", 10);
    assert!(deep.chars().count() <= 10, "{deep}");
    // A Unix has nothing between the names of a path but a slash: a backslash is a letter of a name there, and the path is cut as a word is.
    if cfg!(windows) {
        assert_eq!(cut, "C:\\proj\\src\\\u{2026}\\lexer.rs");
        assert_eq!(deep, "\u{2026}\\lexer.rs");
    }
}

#[test]
fn a_path_that_fits_is_as_it_is_and_one_that_ends_in_a_separator_is_cut_as_a_word_is() {
    assert_eq!(cut_path(r"C:\proj\lexer.rs", 40), r"C:\proj\lexer.rs");
    for path in [r"C:\proj\src\parser\expression\", "C:/proj/src/parser/expression/"] {
        let cut = cut_path(path, 20);
        assert!(cut.chars().count() <= 20 && cut.contains('\u{2026}'), "{cut}");
    }
}

#[test]
fn a_path_with_slashes_is_cut_with_slashes_on_every_system() {
    assert_eq!(cut_path("C:/proj/src/parser/expression/lexer.rs", 24), "C:/proj/src/\u{2026}/lexer.rs");
}
