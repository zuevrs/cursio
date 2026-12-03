//! The line that an error of a manifest is said to be at (b4917): the line of the key, never a comment that says its word.

use super::*;

#[test]
fn an_error_is_said_to_be_at_the_line_of_the_key_and_not_at_a_comment_that_says_its_word() {
    let raw = "# the name of this plugin, and what it is called\nid = \"demo\"\nname = \"\" # name\nversion = \"0.1.0\"\nprotocol = 1\n";
    let why = parse_manifest(raw, "demo").unwrap_err();
    assert!(why.starts_with("line 3: name cannot be empty"), "{why}");
    assert_eq!(line_of(raw, "name"), 3);
    assert_eq!(line_of(raw, "version"), 4);
    assert_eq!(line_of(raw, "missing"), 1, "a word that is not in the text is the first line, as it was");
    assert_eq!(line_of("# name only here\nid = 1\n", "name"), 1, "and a word that is only in a comment is not found");
    assert_eq!(line_of("a = 1\r\nname = 2\r\n", "name"), 2);
    assert_eq!(line_of("a = 1\n", ""), 1);
}

#[test]
fn a_hash_that_stands_in_a_string_is_not_the_start_of_a_comment() {
    assert_eq!(without_comment("# whole line"), "");
    assert_eq!(without_comment("name = \"a # b\" # c"), "name = \"a # b\" ");
    assert_eq!(without_comment("name = 'a # b' # c"), "name = 'a # b' ");
    assert_eq!(without_comment("name = \"a \\\" # b\" # c"), "name = \"a \\\" # b\" ", "an escaped quote does not close the string");
    assert_eq!(without_comment("no comment here"), "no comment here");
    assert_eq!(line_of("description = \"see #version\"\nversion = \"1\"\n", "version"), 1, "a word in a string is a word of the line");
}
