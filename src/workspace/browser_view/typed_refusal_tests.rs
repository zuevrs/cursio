//! What the address field says of a line that is no page and no search. The command line (`cursio browser open`) words its refusals for itself, and the window says each of them in its own words
//! and never promises that a page of files or of script opens. Logic only: no test here reads a size, a colour or the look of a notice.
use super::*;
use crate::config::SearchEngine;

/// Every kind of line that the field refuses: nothing, a control character alone, the computer's own files (in the ways they are written, with a drive or a share too), what is made of script, a scheme
/// that is no page, and a search that is too long to be sent.
fn refused() -> Vec<String> {
    let mut lines: Vec<String> = [
        "", "   ", "\u{7}", "file:///etc/hosts", "FILE:notes.txt", "file: how to open one", r"C:\Users\me\a.html", r"\\host\share", "data:text/html,hi", "javascript:alert(1)", "mailto:a@b.c", "chrome://settings",
        "ftp://host/x",
    ]
        .into_iter()
        .map(str::to_string)
        .collect();
    lines.push("a ".repeat(stream::SEARCH_LETTERS));
    lines
}

#[test]
fn every_line_the_field_refuses_is_said_in_the_windows_own_words() {
    for typed in refused() {
        let said = stream::typed_address_with(&typed, SearchEngine::default()).expect_err("a line that is refused");
        let words = typed_refusal_words(&said);
        assert!(!words.is_empty() && words != said, "{typed:?}: the window does not say what the command line says: {words}");
    }
}

#[test]
fn a_scheme_that_is_no_page_is_named_and_nothing_is_promised_of_files_or_data() {
    for (typed, scheme) in [("mailto:a@b.c", "mailto"), ("chrome://settings", "chrome"), ("ftp://host/x", "ftp")] {
        let said = stream::typed_address_with(typed, SearchEngine::default()).expect_err("a scheme that is no page");
        let words = typed_refusal_words(&said);
        assert!(words.contains(scheme), "{typed:?} is named in what is said: {words}");
        // The command line opens `file` and `data` pages and says so; this field refuses both, so what it says must not.
        assert!(!words.contains("file") && !words.contains("data"), "{typed:?}: the field opens neither: {words}");
    }
}

#[test]
fn a_reason_that_is_none_of_those_is_said_as_it_came() {
    for said in ["Port 8080 is in use on this Mac: choose another, or end what listens on it.", "the connection was refused", ""] {
        assert_eq!(typed_refusal_words(said), said);
    }
}

#[test]
fn the_command_lines_own_words_for_the_same_lines_are_not_changed() {
    // The window's words stand beside these and not in their place: a script that reads what the command prints reads the same.
    assert_eq!(stream::typed_address("file:///etc/hosts"), Err(stream::FILES_REFUSED.to_string()));
    assert_eq!(stream::typed_address("data:text/html,hi"), Err(stream::SCRIPT_REFUSED.to_string()));
    assert_eq!(stream::typed_address(" "), Err(stream::NO_ADDRESS.to_string()));
    assert_eq!(crate::browser::address("mailto:a@b.c"), Err("mailto: pages are not opened (http, https, file and data are)".to_string()));
}
