//! A path with the backslashes of Windows in a string in double quotes (b2462). TOML reads `\U` there as the start of an escape of eight digits and `\m` as one that is none, and says what
//! the escape lacks (`too few unicode value digits`, `missing escaped value`), which a person who wrote a path does not know the meaning of; the whole file is not read. The line says
//! that a backslash begins an escape in such a string, puts its place at the backslash, and says what to write. Every other mistake of a file is told in TOML's own words, as it was.

use super::*;

/// What is told of a file that is not read: the line, as `load_from` puts it after the name of the file.
fn told(text: &str) -> String {
    Config::mistake_in(text, &Config::parse(text).expect_err("a file that is not read"))
}

#[test]
fn a_backslash_of_a_path_in_double_quotes_is_told_as_the_start_of_an_escape_and_at_the_backslash() {
    // `\U` wants eight digits after it, `\m` and `\Р` are no escape at all: the place is the backslash in each, counted from 1 in bytes.
    for (text, line, column) in [
        ("[font]\nfamily = \"C:\\Users\\me\\fonts\"\n", 2, 13),
        ("[font]\nfamily = \"D:\\my fonts\"\n", 2, 13),
        ("language = \"ru\"\n[font]\nfamily = \"C:\\Роман\\шрифт\"\n", 3, 13),
        // `\xa` has one digit of the two that it wants: the place that TOML gives is after them, and the backslash is the one that begins them.
        ("project_roots = [\"~/code\", \"C:\\xampp\\htdocs\"]\n", 1, 31),
    ] {
        let said = told(text);
        assert!(said.starts_with(&format!("line {line}, column {column}: ")), "{text:?} is told as {said:?}");
        assert!(said.contains("a backslash begins an escape in a string in double quotes"), "{said}");
        assert!(said.contains("single quotes") && said.contains("each backslash twice"), "what to write instead is said: {said}");
        assert!(!said.contains("unicode") && !said.contains("expected"), "TOML's own words are not the line: {said}");
    }
}

#[test]
fn a_path_that_is_written_as_the_line_says_is_read_whole() {
    // The two ways of the line: in single quotes the backslashes are what they are, and in double quotes each is written twice.
    let literal = Config::parse("[font]\nfamily = 'C:\\Users\\me\\fonts'\n").expect("single quotes take a path whole");
    assert_eq!(literal.font.family, "C:\\Users\\me\\fonts");
    let doubled = Config::parse("[font]\nfamily = \"C:\\\\Users\\\\me\\\\fonts\"\n").expect("a backslash written twice is one");
    assert_eq!(doubled.font.family, "C:\\Users\\me\\fonts");
}

#[test]
fn what_is_wrong_in_any_other_way_is_told_in_the_words_of_toml_as_it_was() {
    for text in ["[font\nfamily = 1\n", "language = \n", "language = \"ru\n", "[font]\nfamily = \"a\"\nfamily = \"b\"\n", "size = \"\\uD800\"\n"] {
        let said = told(text);
        assert!(!said.contains("backslash"), "{text:?} is told as {said:?}");
        assert!(said.starts_with("line "), "{said}");
    }
}

#[test]
fn the_file_that_is_not_read_says_where_the_backslash_is_after_its_name() {
    let dir = crate::testkit::scratch::fresh("backslash-words");
    let file = dir.join("config.toml");
    std::fs::write(&file, "language = \"ru\"\n[font]\nfamily = \"C:\\Users\\Роман\\шрифт\"\n").unwrap();
    let (config, said) = Config::load_from(&file);
    let said = said.expect("a file that is not read is told");
    assert!(said.starts_with(&format!("{}: line 3, column 13: a backslash begins an escape", file.display())), "{said}");
    assert_eq!(config.language, Config::default().language, "nothing of a file that is not read is used");
}
