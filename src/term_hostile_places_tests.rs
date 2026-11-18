//! The places that the stream of a pane names: the folder that a shell says with `OSC 7` (`file://host/path`) or, on Windows, with `OSC 9;9`, and the file that
//! a `file:` address of a link says. The first pass fed these what a Unix could print; this one is what only a Windows can make of the same bytes.
//!
//! A path that begins with two separators is, on Windows, not a path of this computer: `//host/share` and `\\host\share` name a share of another one, and
//! `//./pipe/x` and `//?/C:/x` a device. A `file:` address with no host is what says one in a link (`file:////host/share`, RFC 8089), so the host that was
//! said to be this computer is not where it leads, and what reads the address looks to see whether the file is there (a pointer that rests on the link
//! is enough), which on a share is a call to the network that the program that printed the bytes chose the end of. A Unix reads the same bytes as a path
//! with a slash too many, and it is kept as it was said.

use crate::marks;
use crate::osc;
use crate::testkit::mutate::{self, INPUTS};

/// What a program may put in a `file:` address to name a share or a device, and the path that a Unix reads out of it (a Windows reads none).
const SHARES: &[(&str, &str)] = &[
    ("file:////evil.example/share/x", "//evil.example/share/x"),
    ("file://localhost//evil.example/share", "//evil.example/share"),
    ("file://///evil.example/share", "///evil.example/share"),
    ("file:///%5C%5Cevil.example%5Cshare%5Cx", "/\\\\evil.example\\share\\x"),
    ("file:///%2F%2Fevil.example/share", "///evil.example/share"),
    ("file:///%5C%2Fevil.example/share", "/\\/evil.example/share"),
    ("file:///%5C%5C%3F%5CUNC%5Cevil.example%5Cshare", "/\\\\?\\UNC\\evil.example\\share"),
    ("file:////./pipe/x", "//./pipe/x"),
    ("file:////?/C:/x", "//?/C:/x"),
    ("FILE://LocalHost//192.0.2.1/c$/x", "//192.0.2.1/c$/x"),
];

/// Whether a path begins with two separators of either kind, as Windows reads the name of a share or of a device.
fn begins_with_two_separators(path: &str) -> bool {
    matches!(path.as_bytes(), [b'/' | b'\\', b'/' | b'\\', ..])
}

#[test]
fn a_file_address_that_names_a_share_or_a_device_is_no_folder_of_this_computer_on_windows() {
    for (uri, on_a_unix) in SHARES {
        let read = osc::file_path(uri.as_bytes());
        if cfg!(windows) {
            assert_eq!(read, None, "{uri}: a path of another computer's share was taken for a folder of this one");
        } else {
            assert_eq!(read.as_deref(), Some(*on_a_unix), "{uri}: a Unix reads the path that was said");
        }
    }
}

#[test]
fn the_ways_that_a_file_address_names_a_place_of_this_computer_are_still_read_on_every_system() {
    // A host that is not this computer is none on any system, and a path with one slash at its head is a place of this one.
    assert_eq!(osc::file_path(b"file://evil.example/share/x"), None);
    assert_eq!(osc::file_path(b"file://evil.example//share/x"), None);
    assert_eq!(osc::file_path(b"file:///home/me/a%20b").as_deref(), Some("/home/me/a b"));
    assert_eq!(osc::file_path(b"file://localhost/home/me").as_deref(), Some("/home/me"));
    // The drive of Windows, said the three ways that a shell says it.
    let drive = |unix: &str, windows: &str| if cfg!(windows) { windows.to_string() } else { unix.to_string() };
    assert_eq!(osc::file_path(b"file:///C:/Users/me/a%20b").as_deref(), Some(drive("/C:/Users/me/a b", r"C:\Users\me\a b").as_str()));
    assert_eq!(osc::file_path(b"file://localhost/c/Users/me").as_deref(), Some(drive("/c/Users/me", r"C:\Users\me").as_str()));
    assert_eq!(osc::file_path(b"file://localhost/mnt/d/work").as_deref(), Some(drive("/mnt/d/work", r"D:\work").as_str()));
    // A drive that is told with a share after it is the drive's, and the share is a name below it.
    assert_eq!(osc::file_path(b"file:///C:/evil.example/share").as_deref(), Some(drive("/C:/evil.example/share", r"C:\evil.example\share").as_str()));
}

/// The bytes that a shell or a program says after `OSC 7 ;` and `OSC 9 ; 9 ;`, as a stranger would write them for a Windows pane.
fn corpus() -> Vec<Vec<u8>> {
    let mut corpus: Vec<Vec<u8>> = SHARES.iter().map(|(uri, _)| uri.as_bytes().to_vec()).collect();
    for text in [
        &b"file:///C:/Users/me/my%20proj"[..],
        b"file://localhost/c/Users/me/a%20b",
        b"file://localhost/mnt/d/work/%2e%2e/%2e%2e",
        b"file:///C:%5CUsers%5Cme",
        b"file:///C:/a%00b",
        b"file:///c:/\xff\xfe",
        b"file:///%",
        b"file:///C:",
        b"file:///C:/",
        b"file:///mnt/c",
        b"file:///mnt/c/",
        b"file:///mnt//c/x",
        b"file:///mnt/\xc3\xa9/x",
        br"C:\Users\me",
        b"\"C:\\My Folder\\\"",
        b"d:/work/a b",
        br"\\server\share\x",
        br"\\?\C:\x",
        br"\\.\pipe\x",
        br"\\?\UNC\evil.example\share",
        b"//evil.example/share",
        b"C:",
        b"C:\\\x1b[31m",
        b"\"\"",
        b"\"",
    ] {
        corpus.push(text.to_vec());
    }
    corpus
}

#[test]
fn what_a_stranger_says_of_a_folder_comes_out_as_a_folder_that_is_whole_or_as_none() {
    let corpus = corpus();
    let given = mutate::run("the folders of a pane", &corpus, INPUTS, 0x7e51_0f01, |input| {
        if let Some(path) = osc::file_path(input) {
            assert!(!path.is_empty() && !path.chars().any(char::is_control), "file_path gave {path:?}");
            assert!(!(cfg!(windows) && begins_with_two_separators(&path)), "file_path gave {path:?}, which Windows reads as a share or a device");
        }
        if let Some(folder) = marks::windows_folder(input) {
            assert!(marks::is_a_whole_place(&folder), "windows_folder gave {folder:?}");
            assert!(!folder.chars().any(|letter| letter.is_control() || letter == '"' || letter == '/'), "windows_folder gave {folder:?}");
        }
        let text = String::from_utf8_lossy(input);
        if let Some(folder) = marks::drive_folder(&text) {
            let bytes = folder.as_bytes();
            assert!(bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && !folder.contains('/'), "drive_folder gave {folder:?}");
        }
        if let Some(folder) = marks::unix_drive_folder(&text) {
            let bytes = folder.as_bytes();
            assert!(bytes[0].is_ascii_uppercase() && bytes[1] == b':' && bytes[2] == b'\\', "unix_drive_folder gave {folder:?}");
            assert!(!folder.chars().any(|letter| letter.is_control() || letter == '/'), "unix_drive_folder gave {folder:?}");
        }
    });
    assert!(given >= INPUTS);
}

#[test]
fn a_folder_of_ten_megabytes_and_a_million_separators_are_read_in_time_and_say_what_they_say() {
    let long = format!("file:///home/{}", "a%2f".repeat(2_500_000));
    mutate::within("a file address of 10 MB", 2, || {
        let read = osc::file_path(long.as_bytes()).expect("a long path is a path");
        assert_eq!(read.len(), "/home/".len() + 2_500_000 * 2);
    });
    let separators = format!("file:///{}", "/".repeat(1_000_000));
    mutate::within("a million separators", 1, || {
        let read = osc::file_path(separators.as_bytes());
        // A Windows reads the first two as a share; a Unix keeps what it was given.
        assert_eq!(read.is_some(), !cfg!(windows));
    });
    mutate::within("a folder of a million letters on a drive", 1, || {
        let drive = format!("C:\\{}", "x".repeat(1_000_000));
        assert!(marks::windows_folder(drive.as_bytes()).is_some_and(|folder| folder.len() == drive.len()));
    });
}
