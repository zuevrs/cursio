//! A path in quotes that has a space in it is one path (b2463): the quotes are where it begins and ends, which the text alone does not tell (`paths::written_in_quotes`), and the link of
//! it is the cells between the quotes. What is no path, a quote that has no mate, a run that has a space at either end and a quote that is far off are none, and where the quoted words
//! are no file, the run of path characters under the pointer is read as it always was (`paths::written_around`).

use super::paths::{self, Written, written_in_quotes};
use super::*;
use crate::lines::testing::{feed, terminal};
use crate::testkit::odd::Odd;
use alacritty_terminal::index::{Column, Line};

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

/// The characters (not the bytes) that `inner` takes in `text`, the first time it is there.
fn run_of(text: &str, inner: &str) -> Range<usize> {
    let start = text[..text.find(inner).expect("the words are in the text")].chars().count();
    start..start + inner.chars().count()
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn a_path_with_a_space_in_quotes_is_what_stands_between_the_quotes_from_any_letter_of_it_and_from_none_beside_it() {
    for (text, inner) in [
        (r#"error in "src/my file.rs" here"#, "src/my file.rs"),
        ("error in 'src/my file.rs' here", "src/my file.rs"),
        ("error in `src/my file.rs` here", "src/my file.rs"),
        (r#"File "/Users/me/My Project/файл.rs", line 4"#, "/Users/me/My Project/файл.rs"),
        (r#"> "../other folder/a b.txt""#, "../other folder/a b.txt"),
        (r#"--config="etc/my app.toml""#, "etc/my app.toml"),
        (r#"home "/Users/Роман O'Neil & Co/a b.rs" is it"#, "/Users/Роман O'Neil & Co/a b.rs"),
        ("don't open 'src/my file.rs' now", "src/my file.rs"),
    ] {
        let line = chars(text);
        let run = run_of(text, inner);
        for at in 0..line.len() {
            let found = written_in_quotes(&line, at);
            if run.contains(&at) {
                assert_eq!(found, Some(Written { range: run.clone(), path: inner.to_string(), line: None, column: None }), "{text:?} at {at}");
            } else {
                assert_eq!(found, None, "{text:?} at {at}: a quote, and the words round the quotes, are no part of the path");
            }
        }
    }
}

#[test]
fn where_quotes_stand_in_quotes_the_inner_pair_is_the_path() {
    let text = r#"she said "go to 'src/my file.rs' now""#;
    let run = run_of(text, "src/my file.rs");
    for at in run.clone() {
        let found = written_in_quotes(&chars(text), at).expect("a path in quotes");
        assert_eq!((found.path.as_str(), found.range), ("src/my file.rs", run.clone()), "at {at}: the pair that is nearest to the pointer");
    }
}

#[test]
fn the_line_and_the_column_in_the_quotes_are_the_place_and_are_under_the_underline_too() {
    for (text, inner, place) in [
        (r#"at "src/my file.rs:12:5" now"#, "src/my file.rs:12:5", (Some(12), Some(5))),
        (r#"at "src/my file.rs:7" now"#, "src/my file.rs:7", (Some(7), None)),
        (r#"at "src/my file.rs:x" now"#, "src/my file.rs:x", (None, None)),
    ] {
        let run = run_of(text, inner);
        let found = written_in_quotes(&chars(text), run.start + 5);
        // A colon that is no line's is in the path, which is then none that a file has: it is asked of the disk and not of the text.
        let expected = (place != (None, None)).then(|| Written { range: run, path: "src/my file.rs".to_string(), line: place.0, column: place.1 });
        assert_eq!(found, expected, "{text:?}");
    }
}

#[test]
fn what_is_in_quotes_and_is_not_a_path_with_a_space_in_it_is_none_and_the_words_between_two_quoted_things_are_none() {
    for (text, needle, why) in [
        (r#"open "src/main.rs" now"#, "main", "no space in it: a quote ends a path in the run of path characters, which has it already"),
        (r#"error: "cannot find the file" here"#, "find", "words, with no separator and no extension"),
        (r#"say "a b" now"#, "a b", "a name of two words"),
        (r#"say "src/a b.rs now"#, "a b", "a quote that has no mate"),
        (r#"say "src/a b.rs' now"#, "a b", "two quotes of two kinds are no pair"),
        (r#"one "x" and "src/a b.rs""#, "and", "the words between two quoted things are not quoted"),
        (r#"a "  src/a b.rs" z"#, "src", "a space at the start of the run"),
        (r#"a "src/a b.rs  " z"#, "src", "a space at the end of the run"),
        (r#"it's "src/a b.rs" and don't"#, "and", "the apostrophe of a word is no quote"),
        ("don't open 'src/my file.rs' now", "open", "the apostrophe of a word, and the quote that opens a path after it, are no pair"),
        (r#"see "cd C:/my dir" now"#, "cd", "a colon that is neither a drive's nor a line's is no path's"),
        (r#"a "x" b "y z.rs" c"#, "b", "the letter between two quoted things"),
        (r#"he said"src/a b.rs"now"#, "src", "a quote glued to a word is no quote of a path"),
    ] {
        let at = text[..text.find(needle).expect("the needle is in the text")].chars().count();
        assert_eq!(written_in_quotes(&chars(text), at), None, "{why}: {text:?}");
    }
    assert_eq!(written_in_quotes(&[], 0), None);
    assert_eq!(written_in_quotes(&chars("\"a b.rs\""), 99), None, "a place that is not in the text");
}

#[test]
fn a_quote_that_is_further_off_than_the_longest_run_is_no_end_of_a_path_and_a_long_line_is_not_read_through() {
    let far = format!("\"{} src/a b.rs\"", "x".repeat(paths::LONGEST + 10));
    let line = chars(&far);
    assert_eq!(written_in_quotes(&line, line.len() - 4), None, "the opening quote is beyond what is read");
    let near = format!("\"{} src/a b.rs\"", "x".repeat(paths::LONGEST - 40));
    let line = chars(&near);
    assert!(written_in_quotes(&line, line.len() - 4).is_some(), "and a run that is within what is read is found");
    let long = chars(&format!("{}\"a b/c.rs\" {}", "z ".repeat(200_000), "z ".repeat(200_000)));
    let began = std::time::Instant::now();
    assert!(written_in_quotes(&long, 100_000).is_none());
    assert!(written_in_quotes(&long, 400_005).is_some_and(|written| written.path == "a b/c.rs"));
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "{:?}", began.elapsed());
}

#[cfg(windows)]
#[test]
fn a_drive_and_its_backslashes_and_the_place_after_them_are_read_in_quotes_as_a_path_of_windows() {
    let text = r#"File "C:\Users\Роман Иванов\my file.rs:12:5", in <module>"#;
    let run = run_of(text, r"C:\Users\Роман Иванов\my file.rs:12:5");
    let found = written_in_quotes(&chars(text), run.start + 12).expect("a path of Windows in quotes");
    assert_eq!((found.path.as_str(), found.line, found.column, found.range), (r"C:\Users\Роман Иванов\my file.rs", Some(12), Some(5), run));
}

#[test]
fn a_quoted_path_with_spaces_on_the_screen_is_a_link_to_its_file_over_the_cells_between_the_quotes() {
    let odd = Odd::new("links-quoted");
    // The folder of the pane has spaces and Cyrillic letters in its name, and so has the path that a program writes in quotes.
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    let file = odd.file(&project, "my file.rs", "fn main() {}\n");
    odd.file(&project, "main.rs", "fn main() {}\n");
    let written = file.display().to_string();
    let mut term = terminal(400, 6);
    feed(&mut term, &format!("saved \"{written}\" ok\r\n"));
    let (first, last) = ("saved \"".chars().count(), "saved \"".chars().count() + written.chars().count() - 1);

    let link = file_at(&term, at(0, last - 2), &project).expect("a path in quotes, with the spaces of its folder and of its name in it");
    assert_eq!(link.file, Some(FileAt { path: file.clone(), line: None, column: None }), "the whole of it is the file: no other file of the pane is the link");
    assert_eq!(link.uri, file.display().to_string());
    assert_eq!((link.span.start, link.span.end), (at(0, first), at(0, last)), "the cells between the quotes, and not the quotes");
    // The same link from any letter of it, the ones of a folder with a space in its name among them, and none from a cell beside it.
    for column in [first, first + 10, first + written.chars().count() / 2, last - 7, last] {
        assert_eq!(file_at(&term, at(0, column), &project).as_ref(), Some(&link), "column {column}");
    }
    for column in [0, 4, first - 2, first - 1, last + 1, last + 2, last + 3, 200] {
        assert!(file_at(&term, at(0, column), &project).is_none(), "column {column}");
    }

    // Quoted words that name no file give way to the run of path characters under the pointer: `main.rs` is there.
    let mut term = terminal(100, 4);
    feed(&mut term, "see \"main.rs now\" here\r\n");
    let link = file_at(&term, at(0, 6), &project).expect("the file that the run under the pointer names");
    assert_eq!(link.file.map(|file| file.path), Some(project.join("main.rs")));
    assert_eq!((link.span.start, link.span.end), (at(0, 5), at(0, 11)));
    assert!(file_at(&term, at(0, 14), &project).is_none(), "`now` names nothing");

    // A quoted path that is no file is none, a quoted path that leaves the folder is none, and an address in quotes is the address's.
    let mut term = terminal(100, 4);
    feed(&mut term, "see \"my dir/no file.rs\" and \"../out side.rs\" and \"https://example.com/a b.rs\"\r\n");
    assert!(file_at(&term, at(0, 12), &project).is_none(), "a path that is not there");
    assert!(file_at(&term, at(0, 35), &project).is_none(), "a path that leaves the folder");
    assert!(file_at(&term, at(0, 58), &project).is_none(), "an address is `link_at`'s");
}
