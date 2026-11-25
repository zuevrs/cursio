//! The links of a screen (`links::screen`, b3628): which words of the lines are links, and in which order they are listed. Read from a screen of the test's own: no window, no pane and no program.

use super::FileAt;
use super::screen::{Found, MOST, Text, found_in};
use crate::lines;
use crate::lines::testing::{Quiet, feed, terminal};
use crate::testkit::scratch::Scratch;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::Term;
use std::path::{Path, PathBuf};

/// The logical lines of the screen, each once, as a pane reads them.
fn read(term: &Term<Quiet>) -> Vec<Text> {
    let mut starts: Vec<i32> = Vec::new();
    for row in 0..term.screen_lines() as i32 {
        let start = lines::line_start(term, Line(row)).0;
        if !starts.contains(&start) {
            starts.push(start);
        }
    }
    starts.into_iter().map(|start| Text::read(term, Line(start))).collect()
}

/// What a screen of this size holds, when a program has printed `text` on it and the pane's program runs in `folder`.
fn found(text: &str, columns: usize, rows: usize, folder: Option<&Path>) -> Vec<Found> {
    let mut term = terminal(columns, rows);
    feed(&mut term, text);
    found_in(&read(&term), folder, None)
}

fn uris(found: &[Found]) -> Vec<&str> {
    found.iter().map(|each| each.uri.as_str()).collect()
}

/// A folder with `src/main.rs` and `index.html` in it.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), "x").unwrap();
    std::fs::write(root.join("index.html"), "x").unwrap();
    (scratch, root)
}

#[test]
fn the_link_nearest_the_foot_of_the_screen_is_first_and_a_target_that_stands_twice_is_listed_once() {
    let found = found("see https://one.example/a and https://two.example/b\r\nagain https://one.example/a\r\nlast https://three.example/c\r\n", 80, 8, None);
    assert_eq!(uris(&found), ["https://three.example/c", "https://one.example/a", "https://two.example/b"]);
    assert!(found.iter().all(|each| each.file.is_none() && each.shown == each.uri), "an address is shown as it was written: {found:?}");
}

#[test]
fn an_address_that_the_screen_wrapped_over_rows_is_one_link() {
    let url = "https://example.com/a/rather/long/address/that/wraps";
    let found = found(&format!("go to {url} now\r\n"), 24, 8, None);
    assert_eq!(uris(&found), [url]);
}

#[test]
fn a_link_that_a_program_marked_is_listed_by_the_words_it_shows_and_goes_where_it_says() {
    let found = found("read \x1b]8;;https://docs.example/guide\x1b\\the guide\x1b]8;;\x1b\\ first\r\n", 80, 8, None);
    assert_eq!(found, [Found { uri: "https://docs.example/guide".to_string(), file: None, shown: "the guide".to_string() }]);
}

#[test]
fn an_address_written_inside_a_marked_link_is_not_a_second_link() {
    let found = found("\x1b]8;;https://docs.example/guide\x1b\\https://docs.example/guide\x1b]8;;\x1b\\ and https://other.example\r\n", 80, 8, None);
    assert_eq!(uris(&found), ["https://other.example", "https://docs.example/guide"], "one row for the marked words, and the other address beside them");
}

#[test]
fn a_link_that_is_not_one_to_click_is_not_listed() {
    // A scheme that is never opened, and a file that is not there: the click leaves them as text, so the list has no row for them; a link to another program is listed.
    let found = found(
        "\x1b]8;;javascript:alert(1)\x1b\\not me\x1b]8;;\x1b\\ \x1b]8;;file:///no/such/Calculator.app\x1b\\nor me\x1b]8;;\x1b\\ \x1b]8;;x-evil://go\x1b\\or me\x1b]8;;\x1b\\\r\n",
        80,
        8,
        None,
    );
    assert_eq!(uris(&found), ["x-evil://go"]);
}

#[test]
fn a_path_that_names_a_file_is_listed_with_the_line_it_wrote_and_a_path_with_no_file_is_not() {
    let (_scratch, root) = project("screen-links-files");
    let found = found("error in src/main.rs:12:5 and in gone.rs:3\r\n", 80, 8, Some(&root));
    assert_eq!(found.len(), 1, "{found:?}");
    // Joined a part at a time: a `/` in a name that is joined to the folder stays a `/` on Windows, and the word of the click (`uri`) is the path as that system spells it, with `\`.
    let file = root.join("src").join("main.rs");
    assert_eq!(found[0].file, Some(FileAt { path: file.clone(), line: Some(12), column: Some(5) }));
    assert_eq!(found[0].shown, "src/main.rs:12:5", "as the screen wrote it");
    assert_eq!(found[0].uri, format!("{}:12", file.display()), "the word that a click on it gives the window");
}

#[test]
fn with_no_folder_a_path_names_no_file_and_an_address_is_still_a_link() {
    let (_scratch, root) = project("screen-links-nofolder");
    let text = format!("{}/src/main.rs and src/main.rs and https://example.com/x\r\n", root.display());
    let found = found(&text, 200, 4, None);
    assert_eq!(uris(&found), ["https://example.com/x"]);
}

#[test]
fn a_path_in_an_address_is_the_addresses_and_not_a_file_of_the_folder() {
    let (_scratch, root) = project("screen-links-inurl");
    let found = found("open https://example.com/index.html and index.html\r\n", 80, 8, Some(&root));
    assert_eq!(uris(&found), [root.join("index.html").display().to_string().as_str(), "https://example.com/index.html"]);
    assert_eq!(found[1].file, None);
    assert!(found[0].file.is_some());
}

#[test]
fn a_screen_with_nothing_on_it_that_links_has_no_rows() {
    let (_scratch, root) = project("screen-links-none");
    assert!(found("just words, a number 42 and a name\r\n", 80, 8, Some(&root)).is_empty());
    assert!(found("", 80, 8, Some(&root)).is_empty());
}

#[test]
fn a_screen_full_of_links_is_cut_at_the_most_and_keeps_the_ones_at_the_foot() {
    let text: String = (0..MOST + 40).map(|number| format!("https://example.com/{number}\r\n")).collect();
    let found = found(&text, 80, MOST + 50, None);
    assert_eq!(found.len(), MOST);
    assert_eq!(found[0].uri, format!("https://example.com/{}", MOST + 39), "the last one printed is first");
}
