//! The words of a path, said so that they are true: a path that has a quote in it is put into the words of a message so that the words read back as that one path.

use super::*;
use std::path::PathBuf;

#[test]
fn a_path_that_has_a_space_or_a_quote_in_it_is_one_quoted_word_with_the_quote_escaped() {
    let words = |path: &str| path_words(&[PathBuf::from(path)]);
    assert_eq!(words("/tmp/a.png"), "/tmp/a.png");
    assert_eq!(words("/tmp/my pic.png"), "\"/tmp/my pic.png\"");
    assert_eq!(words("/tmp/the \"best\" one.png"), r#""/tmp/the \"best\" one.png""#);
    // A quote in a path that has no space in it opens a word that would never be closed, so it is quoted too.
    assert_eq!(words("/tmp/a\"b.png"), r#""/tmp/a\"b.png""#);
    // A backslash is as it is, in a plain word and in a quoted one: it is what separates the folders of a Windows path, and no path has its words changed for it.
    assert_eq!(words("/tmp/a\\ b.png"), r#""/tmp/a\ b.png""#);
    assert_eq!(words("/tmp/a\\b.png"), r"/tmp/a\b.png");
    assert_eq!(words(r"C:\Users\Jo Doe\a b.png"), r#""C:\Users\Jo Doe\a b.png""#);
    assert_eq!(words(r"\\server\share\my file.png"), r#""\\server\share\my file.png""#);
    assert_eq!(path_words(&[PathBuf::from("/tmp/a b.png"), PathBuf::from("/tmp/c.png")]), "\"/tmp/a b.png\" /tmp/c.png");
}

#[test]
fn the_words_of_a_path_read_back_as_that_path_whatever_is_in_it() {
    for path in [
        "/tmp/a.png",
        "/tmp/my pic.png",
        "/tmp/the \"best\" one.png",
        "/tmp/a\"b.png",
        "/tmp/a\\ b.png",
        "/tmp/a\\\"b c.png",
        "/tmp/a\\b.png",
        "/tmp/tab\tname.png",
        "/tmp/\"\" \"\".png",
        r"C:\Users\Jo Doe\a b.png",
        r"\\server\share\my file.png",
        "/tmp/ends with a backslash \\",
        "/tmp/a\\\\\"b c.png",
        "/tmp/\u{65e5}\u{672c} \u{8a9e}.png",
    ] {
        let words = path_words(&[PathBuf::from(path)]);
        assert_eq!(path_of_word(&words), path, "{words:?}");
    }
}
