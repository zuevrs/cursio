//! A link in the words whose destination is a path (`[main.rs](src/main.rs#L12)`) names a file of the folder, and is read as the chip of the same path is: the path as it was written, without its lines.
//! What is an address, an anchor of the page or no file at all names none. Whether the file is there is asked when the link is pressed, and that is the window test `link_to_file`.

use crate::chat_ui::file_chip::file_of_link;

#[test]
fn a_destination_that_is_a_path_names_the_file_without_its_lines() {
    for (url, file) in [
        ("src/main.rs", "src/main.rs"),
        ("src/main.rs#L12", "src/main.rs"),
        ("src/main.rs#L12-L20", "src/main.rs"),
        ("src/main.rs#L12C5", "src/main.rs"),
        ("./src/main.rs:12", "./src/main.rs"),
        ("/Users/me/project/src/main.rs:12:5", "/Users/me/project/src/main.rs"),
        ("  README.md ", "README.md"),
    ] {
        assert_eq!(file_of_link(url), Some(file), "{url:?}");
    }
}

#[test]
fn an_address_an_anchor_and_words_that_are_no_file_name_none() {
    for url in ["https://example.com/a.rs", "http://localhost:3000/", "mailto:me@example.com", "#top", "#L12", "", "docs/", "two words.rs", "javascript:alert(1)", "shortcuts://run-shortcut?name=x"] {
        assert_eq!(file_of_link(url), None, "{url:?}");
    }
}
