//! The place in a file that a program words after the path and does not write as `:line` (`paths::worded_place`): Python's `File "p.py", line 12`, bash's `./x.sh: line 5:`, PHP's
//! `in /p.php on line 7`, Perl's `at p.pl line 9.`, TypeScript's and C#'s `src/app.ts(12,5)` and Maven's `Foo.java:[12,5]`. A click on the path opens the file at that line; the
//! words are read only where they stand straight after the path, and a name that is no path by itself gets no place from them.

use super::odd_names_tests::around;
use super::paths;

#[test]
fn the_line_that_the_words_after_a_path_name_is_the_line_of_the_file() {
    for (text, needle, path, line, column) in [
        (r#"  File "p.py", line 12, in <module>"#, "p.py", "p.py", Some(12), None),
        (r#"File "src/app/p.py", line 12, in main"#, "app", "src/app/p.py", Some(12), None),
        ("./x.sh: line 5: foo: command not found", "x.sh", "./x.sh", Some(5), None),
        ("PHP Parse error:  syntax error in /var/www/p.php on line 7", "p.php", "/var/www/p.php", Some(7), None),
        (r#"syntax error at lib/p.pl line 9, near "}""#, "p.pl", "lib/p.pl", Some(9), None),
        ("syntax error at lib/p.pl line 9.", "p.pl", "lib/p.pl", Some(9), None),
        ("src/app.ts(12,5): error TS2322: Type", "app", "src/app.ts", Some(12), Some(5)),
        ("Program.cs(12): error CS1002", "Program", "Program.cs", Some(12), None),
        ("[ERROR] /p/src/Foo.java:[12,5] error: cannot find symbol", "Foo", "/p/src/Foo.java", Some(12), Some(5)),
        (r#"File "p.ml", line 3, characters 4-9:"#, "p.ml", "p.ml", Some(3), None),
        ("Build file '/p/build.gradle' line: 12", "build.gradle", "/p/build.gradle", Some(12), None),
    ] {
        let written = around(text, needle).unwrap_or_else(|| panic!("no path in {text:?} at {needle}"));
        assert_eq!((written.path.as_str(), written.line, written.column), (path, line, column), "{text:?} at {needle}");
    }
}

#[test]
fn only_the_path_is_under_the_underline_and_the_line_that_is_written_with_a_colon_comes_first() {
    let written = around(r#"File "p.py", line 12"#, "p.py").expect("a path");
    assert_eq!((written.range, written.line), (6..10, Some(12)), "the words after the path are not under the underline");
    let written = around("src/a.rs:5 on line 9", "a.rs").expect("a path");
    assert_eq!((written.line, written.column), (Some(5), None), "what is written as :line is the line");
    let found = paths::all_written(&"at lib/p.pl line 9, <STDIN> line 1.".chars().collect::<Vec<_>>());
    assert_eq!(found.iter().map(|written| (written.path.as_str(), written.line)).collect::<Vec<_>>(), [("lib/p.pl", Some(9))]);
}

#[test]
fn words_after_a_path_that_are_no_place_give_none() {
    for (text, needle) in [
        ("see ./a/b.rs and ../c.rs for the line", "b.rs"),
        ("see ./a/b.rs and ../c.rs for the line", "c.rs"),
        ("Cargo.toml: not found", "Cargo"),
        ("src/a.rs online 5", "a.rs"),
        ("src/a.rs line", "a.rs"),
        ("src/a.rs line 12abc", "a.rs"),
        ("src/a.rs line 123456789", "a.rs"),
        ("src/a.rs(12 files)", "a.rs"),
        ("src/a.rs(x)", "a.rs"),
        ("src/a.rs, then line 3 of b", "a.rs"),
        ("src/a.rs:[x]", "a.rs"),
        ("the main line 3", "main"),
        ("Makefile line 3", "Makefile"),
    ] {
        let written = around(text, needle);
        assert!(written.as_ref().is_none_or(|written| written.line.is_none()), "{text:?} at {needle}: {written:?}");
    }
}
