//! The size of a file and the words of a path, said so that they are true (b4846): a size just under a megabyte is not `1024 KB`, and a path that has a quote in it is put into
//! the words of a message so that the words read back as that one path.

use super::*;
use std::path::PathBuf;

#[test]
fn a_size_is_said_in_the_unit_that_it_does_not_round_up_out_of() {
    assert_eq!(cards::bytes_shown(0), "0 B");
    assert_eq!(cards::bytes_shown(1023), "1023 B");
    assert_eq!(cards::bytes_shown(1024), "1 KB");
    assert_eq!(cards::bytes_shown(1_048_063), "1023 KB");
    // The kilobytes of these round to 1024, which is a megabyte, so they are said as one.
    assert_eq!(cards::bytes_shown(1_048_064), "1.0 MB");
    assert_eq!(cards::bytes_shown(1_048_575), "1.0 MB");
    assert_eq!(cards::bytes_shown(1_048_576), "1.0 MB");
    assert_eq!(cards::bytes_shown(1_572_864), "1.5 MB");
    for bytes in (0..2_200_000u64).step_by(7) {
        let said = cards::bytes_shown(bytes);
        assert!(!said.starts_with("1024 "), "{bytes} B is said as {said:?}");
    }
}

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
