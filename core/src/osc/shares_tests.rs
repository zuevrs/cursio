//! A share or a device of Windows is no folder of this computer, and a shell that says one in `OSC 7` or `OSC 9;9` has not said where it is (b2830, b2834 d). A path that
//! begins with two separators of either kind names another computer's share (`\\host\share`, and `file:////host/share` for an address that has no host) or a device
//! (`\\.\pipe\x`, `\\?\C:\x`); what looks to see whether the folder is there (a pointer resting on a link, the list of a project's sessions) asks the network for it. A
//! Unix has no shares, a path of one may begin with two slashes and is as it was: every test says what each does.

use super::*;

fn taps(bytes: &[u8]) -> Vec<Tap> {
    Taps::default().hear(bytes).into_iter().map(|(_, tap)| tap).collect()
}

/// What a Unix reads in each address: the path that follows the host, as it was written (the host of each is this computer).
const OF_ANOTHER_COMPUTER_OR_A_DEVICE: &[(&str, &str)] = &[
    ("file:////host/share/x", "//host/share/x"),
    ("file://localhost//host/share/x", "//host/share/x"),
    ("file:////./pipe/x", "//./pipe/x"),
    ("file:////?/C:/x", "//?/C:/x"),
    ("file:///%5C%5Chost%5Cshare%5Cx", r"/\\host\share\x"),
    ("file:///%5C/host/share/x", r"/\/host/share/x"),
    ("file:///%2F%5Chost/share/x", r"//\host/share/x"),
];

#[test]
fn an_osc_7_that_says_a_share_or_a_device_is_no_folder_on_windows_and_is_the_path_that_it_says_where_two_slashes_are_a_path() {
    for (uri, unix) in OF_ANOTHER_COMPUTER_OR_A_DEVICE {
        let found = taps(format!("\x1b]7;{uri}\x07").as_bytes());
        if cfg!(windows) {
            assert!(found.is_empty(), "{uri} was read as the folder {found:?}");
        } else {
            assert_eq!(found, vec![Tap::Cwd((*unix).to_string())], "{uri}");
        }
    }
}

#[test]
fn a_link_that_says_a_share_or_a_device_is_no_file_of_this_computer_on_windows_the_way_a_shell_is_not_in_one() {
    // The address of a link (`OSC 8`) is read by the same reader as the folder of a shell, and a pointer that rests on the link asks whether the file is there.
    for (uri, unix) in OF_ANOTHER_COMPUTER_OR_A_DEVICE {
        let read = file_path(uri.as_bytes());
        if cfg!(windows) {
            assert_eq!(read, None, "{uri}");
        } else {
            assert_eq!(read.as_deref(), Some(*unix), "{uri}");
        }
    }
}

#[test]
fn an_osc_7_that_says_a_folder_of_this_computer_is_read_as_it_was_whatever_the_slashes_in_it_are() {
    let drive = if cfg!(windows) { r"C:\Users\me" } else { "/C:/Users/me" };
    assert_eq!(taps(b"\x1b]7;file:///C:/Users/me\x07"), vec![Tap::Cwd(drive.into())]);
    assert_eq!(taps(b"\x1b]7;file://localhost/Users/me/proj\x07"), vec![Tap::Cwd("/Users/me/proj".into())]);
    // Two slashes that are not the first two are no share.
    assert_eq!(taps(b"\x1b]7;file:///Users//me/proj\x07"), vec![Tap::Cwd("/Users//me/proj".into())]);
    assert_eq!(taps(b"\x1b]7;file:///a/b%2F%2Fc\x07"), vec![Tap::Cwd("/a/b//c".into())]);
}

/// The folders that a Windows shell may say in `OSC 9;9` for a share or a device, with the quotes that a prompt puts round it or without, and with `/` for `\`.
const SAID_IN_A_PROMPT: &[&str] = &[
    r"\\server\share\x",
    "//server/share/x",
    r#""\\server\share\x""#,
    r"\\server\share",
    r"\\?\UNC\server\share\x",
    r"\\.\pipe\x",
    r"\\?\C:\x",
];

#[test]
fn an_osc_9_9_that_says_a_share_or_a_device_is_no_folder_on_windows_and_is_the_folder_that_it_says_where_there_are_no_shares() {
    for folder in SAID_IN_A_PROMPT {
        let found = taps(format!("\x1b]9;9;{folder}\x07").as_bytes());
        if cfg!(windows) {
            assert!(found.is_empty(), "{folder} was read as the folder {found:?}");
        } else {
            assert!(matches!(found.as_slice(), [Tap::Cwd(_)]), "{folder}: {found:?}");
        }
    }
}

#[test]
fn an_osc_9_9_that_says_a_folder_on_a_drive_is_read_as_it_was_with_the_quotes_or_without() {
    assert_eq!(taps(b"\x1b]9;9;C:\\Users\\me\x07"), vec![Tap::Cwd(r"C:\Users\me".into())]);
    assert_eq!(taps(b"\x1b]9;9;\"C:\\My Folder\\\"\x1b\\"), vec![Tap::Cwd(r"C:\My Folder\".into())]);
    assert_eq!(taps(b"\x1b]9;9;D:/work/\xd0\xbf\x07"), vec![Tap::Cwd("D:\\work\\\u{43f}".into())]);
}
