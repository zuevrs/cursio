//! What a click on a link that opens nothing is told (`links::why_not_opened`): the reason follows the kind of address, and an address that a click does open is never one of them.

use super::*;
use crate::reasons::Reason;

#[test]
fn a_scheme_that_is_not_started_is_told_as_a_link_and_a_file_or_a_path_as_a_file() {
    for url in ["shortcuts://run-shortcut?name=x", "smb://server/share", "slack://open", "vscode://file/a", "  tel:+123"] {
        assert_eq!(why_not_opened(url), Reason::LinkNotOpened, "{url:?}");
    }
    for url in ["file:///no/such/file.rs", "FILE:///x", "file://other-host/a/b", "docs/readme.md", "./a.rs", "C:\\Users\\a\\b.txt", "", "no scheme here"] {
        assert_eq!(why_not_opened(url), Reason::FileNotThere, "{url:?}");
    }
}

#[test]
fn nothing_that_a_click_opens_has_a_reason_of_not_being_opened_in_the_first_place() {
    // The two are the two halves of one question: where `click_opens` says yes the Thread opens it and says nothing, so a kind that opens is no input of the reason.
    for url in ["https://example.com/", "http://localhost:3000/", "mailto:a@b.c", "ftp://example.com/x"] {
        assert!(click_opens(url), "{url:?}");
    }
    for url in ["shortcuts://run-shortcut?name=x", "file:///no/such/file.rs", "docs/readme.md"] {
        assert!(!click_opens(url), "{url:?} is a link that a click leaves alone, and the Thread says why");
    }
}
