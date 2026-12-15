//! What the path of a tool opens (`turn::open_target`) when an agent writes it as a `file:` address, with the `%` of an address in it and, on Windows, with the drive in front of it
//! (`file:///C:/Users/me/a.rs`). Before `build263` the address was cut at its scheme and the rest was read as a path of the Thread's folder: `my%20proj` was a folder with a `%20` in its name,
//! the drive of a Windows address made `C:\work\C:\Users\me\a.rs`, and the file of another computer was looked for under this one's folder; the press that was meant to show the file in the Files
//! showed nothing and said nothing.

use super::*;

#[test]
fn a_file_address_with_escapes_names_the_file_that_the_escapes_say() {
    let cwd = Path::new("/work/alpha");
    assert_eq!(open_target(cwd, "file:///work/my%20proj/a%C3%A9.rs:7"), Some((PathBuf::from("/work/my proj/a\u{e9}.rs"), Some(7))));
}

#[test]
fn a_file_address_of_another_computer_opens_nothing() {
    assert_eq!(open_target(Path::new("/work/alpha"), "file://some-other-computer.example/work/a.rs"), None);
}

#[cfg(windows)]
#[test]
fn on_windows_a_file_address_with_a_drive_names_the_file_on_that_drive() {
    let cwd = Path::new(r"C:\work\alpha");
    assert_eq!(open_target(cwd, "file:///C:/Users/me/a.rs:12"), Some((PathBuf::from(r"C:\Users\me\a.rs"), Some(12))));
    assert_eq!(open_target(cwd, "file:///D:/My%20Files/%D0%BF.txt"), Some((PathBuf::from("D:\\My Files\\\u{43f}.txt"), None)));
}

/// A file address that an agent writes with the backslashes of Windows behind its `file:///` (`file:///C:\Users\me\a.rs`), or with them as `%5C`, names the file that the path says. The drive was read as the first
/// part of the path only where a slash followed it, so the rest was taken for a path of the Thread's folder (`C:\work\alpha\C:\Users\me\a.rs`) and the press showed nothing.
#[cfg(windows)]
#[test]
fn a_file_address_with_backslashes_behind_its_drive_names_the_file_on_that_drive() {
    let cwd = Path::new(r"C:\work\alpha");
    assert_eq!(open_target(cwd, r"file:///C:\Users\me\a.rs:12"), Some((PathBuf::from(r"C:\Users\me\a.rs"), Some(12))));
    assert_eq!(open_target(cwd, "file:///C:%5CUsers%5Cme%5Ca.rs"), Some((PathBuf::from(r"C:\Users\me\a.rs"), None)));
    assert_eq!(open_target(cwd, r"file:///D:\My Files\p.txt"), Some((PathBuf::from(r"D:\My Files\p.txt"), None)));
    assert_eq!(open_target(cwd, r"file:///C:/Users\me/a.rs"), Some((PathBuf::from(r"C:\Users\me\a.rs"), None)), "the two kinds of separator in one path");
}

/// The long form of a path of a drive (`\\?\C:\Users\me\a.rs`, which `canonicalize` says and a program prints) names that path: the file of the Thread's own folder lies under the folder (a press and a chip look
/// for it there), and the words that name it are not turned away for the `?` in them.
#[cfg(windows)]
#[test]
fn the_long_form_of_a_path_of_a_drive_is_that_path() {
    let cwd = Path::new(r"C:\work\alpha");
    assert_eq!(open_target(cwd, r"\\?\C:\Users\me\a.rs:12"), Some((PathBuf::from(r"C:\Users\me\a.rs"), Some(12))));
    assert_eq!(open_target(cwd, r"\\?\C:\work\alpha\src\main.rs"), Some((PathBuf::from(r"C:\work\alpha\src\main.rs"), None)));
    assert_eq!(crate::chat_ui::file_chip::file_of_link(r"\\?\C:\work\alpha\src\main.rs:7").as_deref(), Some(r"C:\work\alpha\src\main.rs:7"));
    // What the prefix stands before and is no drive stays as it was: a share is another computer's file, and a device is none.
    assert_eq!(open_target(cwd, r"\\?\UNC\server\share\a.rs"), None);
    assert_eq!(without_verbatim(r"\\.\pipe\x"), r"\\.\pipe\x");
    assert_eq!(without_verbatim(r"\\?\C:"), r"\\?\C:", "a drive with no folder is no path of the long form");
}

/// `without_verbatim` is text only, so this reads the same on every system (the test above is for Windows, where the paths are made into files): the prefix of the long form goes from a drive that a
/// backslash follows, and from nothing else.
#[test]
fn the_prefix_of_the_long_form_is_taken_off_before_a_drive_and_before_nothing_else() {
    assert_eq!(without_verbatim(r"\\?\C:\Users\me\a.rs"), r"C:\Users\me\a.rs");
    assert_eq!(without_verbatim(r"\\?\c:\a.rs"), r"c:\a.rs", "the letter of a drive may be small");
    assert_eq!(without_verbatim(r"\\?\D:\"), r"D:\", "a drive and its root");
    for left in [
        r"\\?\UNC\server\share\a.rs",
        r"\\.\pipe\x",
        r"\\?\C:",
        r"\\?\C:a.rs",
        r"\\?\1:\a.rs",
        "\\\\?\\\u{43f}:\\a.rs",
        r"\\?\",
        r"\\?\Volume{1}\a.rs",
        r"C:\Users\me\a.rs",
        r"/work/alpha/a.rs",
        "",
    ] {
        assert_eq!(without_verbatim(left), left, "{left:?} is no path of a drive in the long form, and stays as it is");
    }
}

/// A name with a drive and no root (`C:notes.md`) is below the current folder of that drive. Joined as it stood it was `C:notes.md` itself, which the system reads against the folder that Cursio is in:
/// the file of another folder, or none, for a press on a line of the Thread that names a file of the Thread's own folder.
#[cfg(windows)]
#[test]
fn a_name_with_a_drive_and_no_root_is_below_the_folder_of_the_thread_when_that_is_on_the_drive() {
    let cwd = Path::new(r"C:\work\alpha");
    assert_eq!(open_target(cwd, "C:notes.md"), Some((PathBuf::from(r"C:\work\alpha\notes.md"), None)));
    assert_eq!(open_target(cwd, r"c:src\main.rs:7"), Some((PathBuf::from(r"C:\work\alpha\src\main.rs"), Some(7))));
    assert_eq!(open_target(cwd, r"C:..\beta\a.rs"), Some((PathBuf::from(r"C:\work\beta\a.rs"), None)));
    assert_eq!(open_target(cwd, "(`C:notes.md`)"), Some((PathBuf::from(r"C:\work\alpha\notes.md"), None)));
}

#[cfg(windows)]
#[test]
fn a_name_with_a_drive_and_no_root_on_another_drive_is_below_the_root_of_that_drive() {
    let cwd = Path::new(r"D:\work\alpha");
    assert_eq!(open_target(cwd, "C:notes.md"), Some((PathBuf::from(r"C:\notes.md"), None)));
    assert_eq!(open_target(cwd, r"d:src\main.rs:3"), Some((PathBuf::from(r"D:\work\alpha\src\main.rs"), Some(3))));
}

#[cfg(windows)]
#[test]
fn a_path_as_windows_writes_it_and_as_an_agent_writes_it_with_slashes_is_the_same_file() {
    let cwd = Path::new(r"C:\work\alpha");
    assert_eq!(open_target(cwd, r"C:\Users\me\a.rs:12:5"), Some((PathBuf::from(r"C:\Users\me\a.rs"), Some(12))));
    assert_eq!(open_target(cwd, "C:/Users/me/a.rs"), Some((PathBuf::from(r"C:\Users\me\a.rs"), None)));
    assert_eq!(open_target(cwd, r"src\main.rs"), Some((PathBuf::from(r"C:\work\alpha\src\main.rs"), None)));
    assert_eq!(open_target(cwd, "src/main.rs:3"), Some((PathBuf::from(r"C:\work\alpha\src\main.rs"), Some(3))));
}
