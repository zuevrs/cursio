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

#[cfg(windows)]
#[test]
fn a_path_as_windows_writes_it_and_as_an_agent_writes_it_with_slashes_is_the_same_file() {
    let cwd = Path::new(r"C:\work\alpha");
    assert_eq!(open_target(cwd, r"C:\Users\me\a.rs:12:5"), Some((PathBuf::from(r"C:\Users\me\a.rs"), Some(12))));
    assert_eq!(open_target(cwd, "C:/Users/me/a.rs"), Some((PathBuf::from(r"C:\Users\me\a.rs"), None)));
    assert_eq!(open_target(cwd, r"src\main.rs"), Some((PathBuf::from(r"C:\work\alpha\src\main.rs"), None)));
    assert_eq!(open_target(cwd, "src/main.rs:3"), Some((PathBuf::from(r"C:\work\alpha\src\main.rs"), Some(3))));
}
