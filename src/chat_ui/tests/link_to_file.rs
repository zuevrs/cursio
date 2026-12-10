//! A link in the words whose destination is a path (`[main.rs](src/main.rs#L12)`) names a file of the folder, and is read as the chip of the same path is: the path as it was written and the first
//! line it named, after a colon, which is what the window is given to show the file at that line. What is an address, an anchor of the page or no file at all names none. Whether the file is there is
//! asked when the link is pressed, and that is the window test `link_to_file`.

use crate::chat_ui::file_chip::{file_of_link, target_of};

#[test]
fn a_destination_that_is_a_path_names_the_file_and_the_first_line_it_named() {
    for (url, target) in [
        ("src/main.rs", "src/main.rs"),
        ("src/main.rs#L12", "src/main.rs:12"),
        ("src/main.rs#L12-L20", "src/main.rs:12"),
        ("src/main.rs#L12C5", "src/main.rs:12"),
        ("docs/notes#1.md", "docs/notes#1.md"),
        // Mended to the new fact: `two words.rs` was in the list of the destinations that name no file; a blank is a letter of a name that an extension ends.
        ("two words.rs", "two words.rs"),
        ("My Docs/notes.md#L7", "My Docs/notes.md:7"),
        // A blank cannot stand in the destination of a link, so it is written as %20, and the same for the other characters of a name.
        ("my%20docs/a.md", "my docs/a.md"),
        ("My%20Docs/notes.md#L7", "My Docs/notes.md:7"),
        ("notes%231.md", "notes#1.md"),
        // The name of a macOS screenshot has U+202F before AM or PM, written %E2%80%AF in a link.
        ("Screenshot 2026-12-10 at 2.41.02\u{202f}PM.png", "Screenshot 2026-12-10 at 2.41.02\u{202f}PM.png"),
        ("Screenshot%202026-12-10%20at%202.41.02%E2%80%AFPM.png", "Screenshot 2026-12-10 at 2.41.02\u{202f}PM.png"),
        ("docs/%E2%9C%93.md", "docs/\u{2713}.md"),
        ("./src/main.rs:12", "./src/main.rs:12"),
        ("/Users/me/project/src/main.rs:12:5", "/Users/me/project/src/main.rs:12"),
        ("  README.md ", "README.md"),
    ] {
        assert_eq!(file_of_link(url).as_deref(), Some(target), "{url:?}");
    }
}

#[test]
fn an_address_an_anchor_and_words_that_are_no_file_name_none() {
    for url in ["https://example.com/a.rs", "http://localhost:3000/", "mailto:me@example.com", "#top", "#L12", "", "docs/", "two words", "100%.md", "a%2.md", "a%zz.md", "a%+f.md", "a%00b.md", "a%25b.md", "a%FF.md", "mailto:me%40example.com", "javascript:alert(1)", "shortcuts://run-shortcut?name=x", "README.md#install"] {
        assert_eq!(file_of_link(url), None, "{url:?}");
    }
}

#[test]
fn the_target_of_words_that_name_lines_carries_the_first_and_none_for_line_nought() {
    for (said, lines, target) in [
        ("src/a.rs", Some("12"), "src/a.rs:12"),
        ("src/a.rs", Some("12-20"), "src/a.rs:12"),
        ("src/a.rs", Some("1"), "src/a.rs:1"),
        ("src/a.rs", None, "src/a.rs"),
        ("src/a.rs", Some("0"), "src/a.rs"),
        ("src/a.rs", Some("0-5"), "src/a.rs"),
        ("src/a.rs", Some(""), "src/a.rs"),
        ("src/a.rs", Some("x"), "src/a.rs"),
    ] {
        assert_eq!(target_of(said, lines), target, "{said:?} {lines:?}");
    }
}
