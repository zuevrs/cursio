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
fn a_path_whose_backslash_made_a_tab_or_a_line_end_is_left_out_and_told_and_the_rest_of_the_file_is_read() {
    // b2597: `"C:\temp"` is a string that TOML reads without a word: `\t` is a tab, and the path is `C:`, a tab and `emp`. `project_roots` dropped it as no root, and a folder for tasks or a
    // browser was a path that no disk has, with nothing said anywhere. TOML reads the same on every system, so a Mac's file gets the same line. A tab, a line end or another control
    // character is no part of a path: the value is left out, as a value that is not what its key takes is, and the line says what the backslash did.
    for (text, key, line, column) in [
        ("project_roots = [\"~/code\", \"C:\\temp\"]\n", "project_roots", 1, 17),
        ("language = \"ru\"\nworktree_dir = \"D:\\new\\tasks\"\n", "worktree_dir", 2, 16),
        ("browser_path = \"C:\\temp\\browser.exe\"\n", "browser_path", 1, 16),
        ("[terminal]\nhistory_file = \"C:\\temp\"\n", "terminal.history_file", 2, 16),
    ] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(text).expect("a file that is TOML is read");
        assert_eq!(left_out.len(), 1, "{text:?} leaves out {left_out:?}");
        let left = &left_out[0];
        assert_eq!((left.key.as_str(), left.line, left.column), (key, line, column), "{text:?}");
        assert!(left.said.contains("a backslash begins an escape in a string in double quotes") && left.said.contains("tab"), "{}", left.said);
        assert!(left.said.contains("single quotes") && left.said.contains("each backslash twice"), "what to write instead is said: {}", left.said);
        let default = Config::default();
        assert_eq!((config.worktree_dir, config.browser_path, config.project_roots), (default.worktree_dir, default.browser_path, default.project_roots), "{text:?}: a value that is left out is the one that the key has with no word of the file");
        assert_eq!(config.terminal.history_file, default.terminal.history_file);
    }
    // What stands beside the path is read.
    let (config, left_out) = Config::parse_keeping_the_good_keys("language = \"ru\"\nworktree_dir = \"D:\\new\"\n").unwrap();
    assert_eq!(left_out.len(), 1);
    assert_ne!(config.language, Config::default().language, "the rest of the file is used");
    // Written as the line says, the same paths are read whole: in single quotes, and with each backslash twice.
    let (config, left_out) = Config::parse_keeping_the_good_keys("worktree_dir = 'D:\\new'\nbrowser_path = \"C:\\\\tools\\\\chrome.exe\"\n").unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    assert_eq!((config.worktree_dir.as_deref(), config.browser_path.as_deref()), (Some("D:\\new"), Some("C:\\tools\\chrome.exe")));
}

#[test]
fn the_file_that_leaves_a_path_out_says_so_after_its_name_with_the_place_of_the_path() {
    let dir = crate::testkit::scratch::fresh("backslash-words");
    let file = dir.join("config.toml");
    std::fs::write(&file, "project_roots = [\"~/code\", \"C:\\temp\"]\n").unwrap();
    let (_, said) = Config::load_from(&file);
    let said = said.expect("a path that is left out is told");
    assert!(said.starts_with(&format!("{}: line 1, column 17: project_roots is left out, a backslash begins an escape", file.display())), "{said}");
    assert!(said.ends_with(REST_IS_USED), "{said}");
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
