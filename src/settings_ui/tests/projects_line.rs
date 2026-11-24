//! What the Projects page says about a scan of the folders named in the settings, without a window. A project is a folder that was
//! opened or a folder with a git repository; looking finds the second kind only, and the line must not say what a project is.

use super::*;
use std::path::PathBuf;

#[test]
fn a_scan_that_finds_nothing_says_that_no_git_repository_was_found_and_never_what_a_project_is() {
    let line = roots_found_line(Some(&[]), true, &crate::projects::name_of).expect("a folder is named, so there is a line");
    assert_eq!(line, "No git repository found in these folders");
    assert!(!line.contains("a project is"), "{line}");
}

#[test]
fn with_no_folder_named_there_is_no_line_and_while_looking_it_says_so() {
    assert_eq!(roots_found_line(Some(&[]), false, &crate::projects::name_of), None);
    assert_eq!(roots_found_line(None, false, &crate::projects::name_of), None);
    assert_eq!(roots_found_line(None, true, &crate::projects::name_of).as_deref(), Some("Looking for git repositories\u{2026}"));
}

#[test]
fn a_scan_that_finds_some_names_the_first_eight_and_counts_the_rest() {
    let found: Vec<PathBuf> = (1..=11).map(|n| PathBuf::from(format!("/Users/me/Projects/app{n}"))).collect();
    let line = roots_found_line(Some(&found), true, &crate::projects::name_of).expect("a line");
    assert!(line.starts_with("Found 11: app1, app2, app3"), "{line}");
    assert!(line.ends_with("app8 and 3 more"), "{line}");
    let two = roots_found_line(Some(&found[..2]), true, &crate::projects::name_of).expect("a line");
    assert_eq!(two, "Found 2: app1, app2");
}

/// b2467: a folder named in the settings is as the person typed it, and the projects of the scan are as the disk says them. Windows reads the case of the letters and the slash that leans the other way
/// as nothing, so a folder that was typed in other letters has the projects that it has, and a Unix tells the letters apart.
#[test]
fn the_projects_of_a_folder_are_counted_in_any_spelling_that_windows_reads_alike_and_as_typed_on_a_unix() {
    let root = std::path::Path::new(if cfg!(windows) { r"C:\Users\Me\Projects" } else { "/Users/Me/Projects" });
    let found: Vec<PathBuf> = ["app", "tool", "lib"].iter().map(|name| root.join(name)).collect();
    assert_eq!(projects_in(&found, root), 3);
    assert_eq!(projects_in(&found, &root.join("tool")), 1, "a project is in itself");
    assert_eq!(projects_in(&found, &root.join("elsewhere")), 0);
    assert_eq!(projects_in(&found, &root.with_file_name("Projects2")), 0, "a folder with the same first letters is another");
    #[cfg(windows)]
    {
        for typed in [r"c:\users\me\projects", "C:/Users/Me/Projects", r"C:\USERS\ME\PROJECTS\"] {
            assert_eq!(projects_in(&found, std::path::Path::new(typed)), 3, "{typed}");
        }
        assert_eq!(projects_in(&found, std::path::Path::new(r"D:\Users\Me\Projects")), 0, "the same names on another drive");
    }
    #[cfg(not(windows))]
    {
        assert_eq!(projects_in(&found, std::path::Path::new("/users/me/projects")), 0, "a letter of another case is another folder");
    }
}
