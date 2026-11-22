//! What a `.worktreeinclude` takes is what git would take for the same lines (b3063): the four places where it did not. Case is folded on Windows, where git sets `core.ignorecase`, a space after three
//! backslashes is the one that the last of them quotes, a name of a folder that is not text is not made into another, and a folder is read for no more entries than are looked at; and a double slash names nothing.
//! The sets of lines that git itself is asked about are in `git_tests`.

use super::*;
use std::ffi::OsString;

/// Whether the rules that these lines say take a path.
fn takes(lines: &str, path: &str, folder: bool) -> bool {
    let names: Vec<&str> = path.split('/').collect();
    taken(&parse(lines).0, &names, folder)
}

#[test]
fn case_is_folded_where_git_folds_it_which_is_on_windows_and_not_elsewhere() {
    // Windows sets `core.ignorecase` in every repository it makes, and git then names `.env` by `.ENV` and a folder `certs` by `CERTS/`. A Unix does not set it, and there a name is the name that was written.
    assert_eq!(takes(".ENV\n", ".env", false), cfg!(windows));
    assert!(!takes(".env\n", ".ENV.local", false), "a name that is longer is another name, folded or not");
    assert_eq!(takes("CERTS/\n", "certs/ca.pem", false), cfg!(windows));
    assert_eq!(takes("web/*.ENV\n", "Web/B.env", false), cfg!(windows));
    // The name that was written is the name in every system.
    assert!(takes(".ENV\n", ".ENV", false));
}

#[test]
fn the_space_after_three_backslashes_is_the_one_that_the_last_of_them_quotes() {
    // git's own rule (`trim_trailing_spaces`): a backslash quotes the letter after it, so a pair of them is one backslash and the space after it is trailing, and a third quotes the space.
    assert!(takes("a\\\\\\ \n", "a\\ ", false), "`a`, a backslash, and a quoted space: the name has the space");
    assert!(!takes("a\\\\\\ \n", "a\\", false), "and not the name without it");
    assert!(takes("a\\\\ \n", "a\\", false), "two backslashes are one, and the space after them is trailing");
    assert!(takes("a\\ \n", "a ", false), "one quotes the space");
    assert!(takes("a\\\\\\\\\\ \n", "a\\\\ ", false), "five: two pairs and a quote");
    assert!(takes("a\\\\\\\\  \n", "a\\\\", false), "four: two pairs, and the spaces are trailing");
}

#[test]
fn a_double_slash_names_nothing_as_in_git() {
    // The empty name between two slashes is no name of a path: git matches nothing for the line. It was read as the one slash it was meant for.
    assert!(!takes("foo//bar\n", "foo/bar", false));
    assert!(!takes("foo//bar\n", "foo/bar/baz", false));
    assert!(!takes("foo//\n", "foo", true));
    assert!(!takes("//foo\n", "foo", false));
    assert!(!takes("foo/**//bar\n", "foo/x/bar", false));
    // A line that names nothing leaves the other lines as they are; a single slash is read as it was.
    assert!(takes("a//b\nc\n", "c", false));
    assert!(takes("foo/bar\n", "foo/bar", false));
    assert!(takes("/foo/\n", "foo", true));
}

/// A name that is not text, as the system makes one: bytes that are no UTF-8 on a Unix, and a lone surrogate on Windows.
fn name_that_is_not_text() -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(b"ca\xff.pem".to_vec())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        OsString::from_wide(&[u16::from(b'c'), u16::from(b'a'), 0xD800, u16::from(b'.'), u16::from(b'p'), u16::from(b'e'), u16::from(b'm')])
    }
}

#[test]
fn a_name_in_a_folder_that_is_not_text_is_not_made_into_another_name() {
    let place = crate::testkit::scratch::Scratch::new("include-not-text");
    let top = place.create().to_path_buf();
    fs::create_dir_all(top.join("certs")).unwrap();
    fs::write(top.join("certs").join("ok.pem"), "ok").unwrap();
    // A disk that keeps only text in names (the Mac's) refuses the name: there is nothing to look at there.
    if fs::write(top.join("certs").join(name_that_is_not_text()), "odd").is_err() {
        println!("SKIPPED: this disk takes no name that is not text");
        return;
    }
    // `to_string_lossy` made `ca\u{fffd}.pem` of it, a name that no file has: taken, it would be copied from nowhere, and the names of two such files would be one.
    assert_eq!(inside(&top, "certs"), ["ok.pem"], "the files that are named in text are listed, and the one that is not is left out");
}

#[test]
fn a_folder_is_read_for_no_more_entries_than_are_looked_at_and_one_that_holds_more_is_said_to() {
    let place = crate::testkit::scratch::Scratch::new("include-inside-bound");
    let top = place.create().to_path_buf();
    fs::create_dir_all(top.join("big")).unwrap();
    for n in 0..MOST_LOOKED + 10 {
        fs::write(top.join("big").join(format!("f{n:05}.pem")), "").unwrap();
    }
    let names = inside(&top, "big");
    assert!(names.len() <= MOST_LOOKED + 1, "{} entries of a folder were read where {MOST_LOOKED} are looked at", names.len());
    // A folder that holds more than that is not looked through, and the file says so.
    let found = select(&parse("big/*.pem\n").0, vec!["big/".to_string()], |_| (0..=MOST_LOOKED).map(|n| format!("f{n:05}.pem")).collect());
    assert!(found.trouble.as_deref().is_some_and(|words| words.contains("too many entries")), "{:?}", found.trouble);
}
