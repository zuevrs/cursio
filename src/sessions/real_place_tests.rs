//! Where a folder that a session or a project names really is: the system is asked, and for a share or a device of Windows it is not (b2834 c). Making a path real is a question to
//! the system, and for `\\host\share\x` the system puts it to the network: a list that was drawn waited for the computer that a stored folder named, and a session file that
//! says `\\host\share` would make this one ask a computer of the file's choosing. These tests hold the question back with a closure that counts how often it is asked, and
//! never ask a computer that is not this one.

use super::*;
use std::cell::Cell;
use std::time::Duration;

/// Folders that name a share or a device, in the spellings that a stored session may have: with `\` and with `/`, with the long prefix, as a device, and as a drive in the long
/// spelling (which is a device too: the system is not asked of it).
const OF_ANOTHER_COMPUTER_OR_A_DEVICE: &[&str] = &[
    r"\\host\share\proj",
    "//host/share/proj",
    r"\\host\share",
    r"\\?\UNC\host\share\proj",
    "//?/UNC/host/share/proj",
    r"\\.\pipe\x",
    r"\\?\C:\proj",
    r"\\?\GLOBALROOT\Device\HarddiskVolume1\proj",
    r"/\host\share",
    r"\/host/share",
];

/// Folders of this computer in every way that a person writes them: the system is asked of each of them, as it always was.
const OF_THIS_COMPUTER: &[&str] = &[r"C:\Users\me\proj", "C:/Users/me/proj", "/Users/me/proj", r"\Users\me\proj", "proj/sub", "x", ".", "/", ""];

#[test]
fn a_folder_that_names_a_share_or_a_device_is_never_asked_of_the_system_and_is_read_as_it_is_spelled() {
    for name in OF_ANOTHER_COMPUTER_OR_A_DEVICE {
        let asked = Cell::new(0);
        let made = real_place_by(Path::new(name), |path| {
            asked.set(asked.get() + 1);
            Ok(path.join("real"))
        });
        if cfg!(windows) {
            assert_eq!((asked.get(), made), (0, None), "{name:?} was asked of the system");
        } else {
            // A Unix has no shares, and these are names of folders like any other, which the system is asked of as it always was.
            assert_eq!((asked.get(), made), (1, Some(Path::new(name).join("real"))), "{name:?}");
        }
    }
}

#[test]
fn a_folder_of_this_computer_is_asked_of_the_system_once_and_what_the_system_says_is_where_it_is() {
    for name in OF_THIS_COMPUTER {
        let asked = Cell::new(0);
        let made = real_place_by(Path::new(name), |path| {
            asked.set(asked.get() + 1);
            Ok(path.join("real"))
        });
        assert_eq!((asked.get(), made), (1, Some(Path::new(name).join("real"))), "{name:?}");
    }
    // Where the system cannot say (the folder is gone, or is shut to this program) there is no place, and not the folder as it was said.
    let gone = real_place_by(Path::new("/gone"), |_| Err(std::io::ErrorKind::NotFound.into()));
    assert_eq!(gone, None);
}

#[test]
fn a_session_in_a_folder_that_names_a_share_is_not_looked_for_on_the_disk_and_is_a_project_session_by_its_words_alone() {
    let asks = Cell::new(0);
    let in_the_project = |roots: &[PathBuf], cwd: &str| {
        within_by(
            roots,
            Path::new(cwd),
            |_| {
                asks.set(asks.get() + 1);
                None
            },
            |_| {
                asks.set(asks.get() + 10);
                None
            },
        )
    };
    if cfg!(windows) {
        // A project that lives on a share has the sessions that were in it, by what they say, with nothing asked of the share.
        let on_a_share = vec![PathBuf::from(r"\\host\share\proj")];
        assert!(in_the_project(&on_a_share, r"\\host\share\proj"));
        assert!(in_the_project(&on_a_share, r"\\host\share\proj\sub"));
        assert!(in_the_project(&on_a_share, "//host/share/proj/sub"));
        assert!(!in_the_project(&on_a_share, r"\\host\share\other"));
        assert!(!in_the_project(&on_a_share, r"\\host\share"));
        // What names a share or a device is no folder of a project that is on a drive, and the disk is not asked about it.
        let on_a_drive = vec![PathBuf::from(r"D:\other\proj")];
        for name in OF_ANOTHER_COMPUTER_OR_A_DEVICE {
            assert!(!in_the_project(&on_a_drive, name), "{name:?} is in D:\\other\\proj");
        }
        assert_eq!(asks.get(), 0, "a folder that names a share or a device was asked of the disk (1 is where it really is, 10 which project it is a copy of)");
        // The folders of this computer are asked, where their words do not say.
        assert!(!in_the_project(&on_a_drive, r"D:\elsewhere"));
        assert_eq!(asks.get(), 11, "both questions are put for a folder that is neither in the project nor named as a share");
    } else {
        // A Unix has none of it: the disk is asked for a folder that the words do not place in the project, as it always was.
        let roots = vec![PathBuf::from("/proj")];
        assert!(!in_the_project(&roots, "//host/share/other"));
        assert_eq!(asks.get(), 11);
    }
}

/// A new folder of this test's own, and the folder that is the same one spelled as a device: `\\?\C:\...` on Windows (which names the same folder, and which the system is not
/// asked of), and on a Unix a name with one more slash in front, which is the same folder and is asked of as ever.
fn here_and_as_a_device(name: &str) -> (crate::testkit::scratch::Scratch, PathBuf, PathBuf) {
    let scratch = crate::testkit::scratch::Scratch::new(name);
    let real = crate::os_fs::canonical(scratch.create()).unwrap();
    let spelled = if cfg!(windows) { PathBuf::from(format!(r"\\?\{}", real.display())) } else { PathBuf::from(format!("/{}", real.display())) };
    (scratch, real, spelled)
}

#[test]
fn a_live_session_that_says_its_folder_as_a_device_is_not_taken_for_one_in_the_project_by_asking_where_that_is() {
    let (_scratch, real, spelled) = here_and_as_a_device("real-place-live");
    let past = |cwd: &Path| Past {
        product: Product::Claude,
        id: "s1".to_string(),
        title: "a session".to_string(),
        cwd: cwd.to_path_buf(),
        at: UNIX_EPOCH + Duration::from_secs(1_000),
        file: None,
        archived: false,
        named: false,
    };
    let roots = vec![real.clone()];
    let since = UNIX_EPOCH + Duration::from_secs(10);
    // The folder as the project says it is the project's, whatever the spelling of the others.
    assert_eq!(live::choose_live([past(&real)], &roots, since, &[]).map(|found| found.id), Some("s1".to_string()));
    let spelled_as_a_device = live::choose_live([past(&spelled)], &roots, since, &[]);
    if cfg!(windows) {
        assert!(spelled_as_a_device.is_none(), "a session in {spelled:?} was found for {real:?} by asking the system where {spelled:?} is");
    } else {
        assert_eq!(spelled_as_a_device.map(|found| found.id), Some("s1".to_string()), "a Unix asks, as it always did");
    }
    // On a Unix `spelled` is the project's by its words alone (a path takes no notice of a doubled slash), so it does not show that the system is asked: a folder that is only a link to
    // the project does, for it is the project's because the system says where it leads.
    #[cfg(unix)]
    {
        let holder = crate::testkit::scratch::Scratch::new("real-place-live-link");
        let link = holder.create().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(live::choose_live([past(&link)], &roots, since, &[]).map(|found| found.id), Some("s1".to_string()), "a link to the project is asked where it leads");
    }
}
