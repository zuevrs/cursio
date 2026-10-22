//! What the Projects page says about a scan of the folders named in the settings, without a window. A project is a folder that was
//! opened or a folder with a git repository; looking finds the second kind only, and the line must not say what a project is.

use super::*;
use std::path::PathBuf;

#[test]
fn a_scan_that_finds_nothing_says_that_no_git_repository_was_found_and_never_what_a_project_is() {
    let line = roots_found_line(Some(&[]), true).expect("a folder is named, so there is a line");
    assert_eq!(line, "No git repository found in these folders");
    assert!(!line.contains("a project is"), "{line}");
}

#[test]
fn with_no_folder_named_there_is_no_line_and_while_looking_it_says_so() {
    assert_eq!(roots_found_line(Some(&[]), false), None);
    assert_eq!(roots_found_line(None, false), None);
    assert_eq!(roots_found_line(None, true).as_deref(), Some("Looking for git repositories\u{2026}"));
}

#[test]
fn a_scan_that_finds_some_names_the_first_eight_and_counts_the_rest() {
    let found: Vec<PathBuf> = (1..=11).map(|n| PathBuf::from(format!("/Users/me/Projects/app{n}"))).collect();
    let line = roots_found_line(Some(&found), true).expect("a line");
    assert!(line.starts_with("Found 11: app1, app2, app3"), "{line}");
    assert!(line.ends_with("app8 and 3 more"), "{line}");
    let two = roots_found_line(Some(&found[..2]), true).expect("a line");
    assert_eq!(two, "Found 2: app1, app2");
}
