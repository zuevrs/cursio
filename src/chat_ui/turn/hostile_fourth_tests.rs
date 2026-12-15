//! What a press on a path that a tool said opens (`turn::open_target`) when the path is another computer's or a device's (the fourth pass of the hostile-agent audit).
//! A `file:` address of another host opens nothing (`windows_tests`), and the path that is the same file on Windows, `\\host\share\a.rs`, was opened: the Files asked the disk, and the disk asked the share.

use super::*;

/// What an agent writes in the path of a row: a share, in the three spellings that Windows has for one, and a device. The window must not go to the network, with the name of the person, for a
/// word that an agent wrote. A Unix has no share and no device in a path: `//host/share/a.rs` is a path of its own there, the others are names in the folder, and an address with two slashes
/// more is the path that it says.
#[test]
fn a_share_or_a_device_of_windows_is_no_file_to_open() {
    let cwd = Path::new(if cfg!(windows) { r"C:\work\alpha" } else { "/work/alpha" });
    for said in [
        r"\\evil.example\share\a.rs",
        "//evil.example/share/a.rs",
        r"\\evil.example\share\a.rs:12:5",
        r"\\?\UNC\evil.example\share\a.rs",
        r"\\.\pipe\a",
        r"\\?\GLOBALROOT\Device\a",
        "file:////evil.example/share/a.rs",
    ] {
        let target = open_target(cwd, said);
        assert_eq!(target.is_none(), cfg!(windows), "{said}: {target:?}");
    }
    // The files of this computer's own disks are opened as they were, with the drive in either spelling.
    let whole = if cfg!(windows) { r"C:\Users\me\a.rs" } else { "/Users/me/a.rs" };
    assert_eq!(open_target(cwd, whole), Some((PathBuf::from(whole), None)));
    // Mended to the new fact: the long form of a path on a drive is that path (`without_verbatim`), so the file is the one that a Thread in `C:\Users\me` is in, and the prefix does not stay.
    #[cfg(windows)]
    assert_eq!(open_target(cwd, r"\\?\C:\Users\me\a.rs:3"), Some((PathBuf::from(r"C:\Users\me\a.rs"), Some(3))));
}

/// A Thread that works in a folder of a share opens the files below it, in whichever spelling they are said, and a share that is another one, or none at all, as before.
#[cfg(windows)]
#[test]
fn on_windows_a_thread_that_works_on_a_share_opens_what_is_below_it_and_no_other_share() {
    let share = Path::new(r"\\server\share\proj");
    assert_eq!(open_target(share, r"src\a.rs"), Some((PathBuf::from(r"\\server\share\proj\src\a.rs"), None)));
    assert_eq!(open_target(share, r"\\SERVER\Share\proj\src\a.rs:7"), Some((PathBuf::from(r"\\SERVER\Share\proj\src\a.rs"), Some(7))));
    assert_eq!(open_target(share, "//server/share/proj/src/a.rs"), Some((PathBuf::from(r"\\server\share\proj\src\a.rs"), None)));
    assert_eq!(open_target(share, r"\\server\share\other\a.rs"), None);
    assert_eq!(open_target(share, r"\\evil.example\share\proj\a.rs"), None);
    assert_eq!(open_target(Path::new(""), r"\\server\share\proj\a.rs"), None, "no folder is no share to be below");
}
