//! A socket's path is cut at 104 bytes on a Mac and 108 on Linux, and the path of the session server's is the data folder and `cursio.sock`
//! (`config::socket_path`, b231). A person whose folder is deep (a long name, a `CURSIO_HOME` in a deep place) must be told what is wrong in
//! one plain line, not by the system's words for a path that does not fit; the socket of a person whose folder is short is not moved.
//!
//! Real sockets in folders of the tests' own, made as deep as a test needs: a file system takes no name of more than 255 bytes, so a long path is
//! several folders one in another.

#[cfg(unix)]
use super::claim::{Claim, claim};
#[cfg(unix)]
use super::*;

/// What the system takes of a socket's path, in bytes: 103 on a Mac, 107 on Linux (the room of `sun_path` less the byte that ends the path).
#[cfg(target_os = "macos")]
const TAKES: usize = 103;
#[cfg(target_os = "linux")]
const TAKES: usize = 107;

/// A folder whose own path is `length` bytes long, in the folder for temporary files that a Mac and Linux both have. A name of the path is
/// at most 100 letters, because a file system does not take a longer one; the folder is made of as many as it takes.
#[cfg(unix)]
fn deep_folder(length: usize) -> PathBuf {
    let top = PathBuf::from(format!("/tmp/cursio-deep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let mut dir = top;
    while dir.as_os_str().len() + 1 < length {
        let left = length - dir.as_os_str().len() - 1;
        dir.push("d".repeat(left.min(100)));
    }
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(dir.as_os_str().len(), length);
    dir
}

#[cfg(unix)]
#[test]
fn a_socket_path_that_does_not_fit_is_told_in_one_plain_line_and_one_that_fits_is_bound() {
    // The data folder's own length, and the socket in it takes 12 more (`/cursio.sock`): 90 bytes of folder is a socket path of 102.
    for folder in [60, 90, TAKES - 12, TAKES - 11, 120, 300] {
        let dir = deep_folder(folder);
        let path = dir.join("cursio.sock");
        match claim(&path) {
            Ok(Claim::Mine { listener, .. }) => {
                assert!(path.as_os_str().len() <= TAKES, "{} bytes bound on a system that takes {TAKES}", path.as_os_str().len());
                assert!(UnixStream::connect(&path).is_ok(), "the socket is the one that is reached by the name");
                drop(listener);
            }
            Ok(Claim::Theirs) => panic!("nobody was there to answer"),
            Err(error) => {
                let line = error.to_string();
                assert!(path.as_os_str().len() > TAKES, "a path of {} bytes was refused though the system takes {TAKES}: {line}", path.as_os_str().len());
                assert!(!line.contains('\n') && !line.is_empty(), "one line: {line:?}");
                assert!(!line.contains("SUN_LEN") && !line.contains("os error"), "the system's words are not the line: {line}");
                assert!(line.contains("too long"), "it says what is wrong: {line}");
                assert!(line.contains(&format!("{} bytes", path.as_os_str().len())), "it says how long the path is: {line}");
                assert!(line.contains(&format!("at most {TAKES}")), "it says how long it may be: {line}");
                assert!(line.contains("CURSIO_HOME"), "it says what to do: {line}");
            }
        }
        let _ = std::fs::remove_dir_all(format!("/tmp/cursio-deep-{}", std::process::id()));
    }
}

#[cfg(unix)]
#[test]
fn the_socket_of_a_folder_that_is_short_is_where_it_always_was() {
    // The mend of a path that is too long must not move anyone else's: the data folder and `cursio.sock`, as before. (How long the folder is
    // is the temporary folder's and not this test's: it lies in it, and a gate whose temporary folder is long has a long one. What it must
    // not be is moved, which the equality says, and a socket that does fit is bound where it is by the test above.)
    assert_eq!(config::socket_path(), config::data_dir().join("cursio.sock"));
}

#[cfg(unix)]
#[test]
fn the_room_of_a_socket_path_is_what_the_system_takes_and_nothing_less() {
    // The numbers of the system itself: a path of this many bytes binds, one byte more is the "path must be shorter than SUN_LEN" of `bind`.
    let dir = PathBuf::from(format!("/tmp/cursio-room-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let named = |length: usize| dir.join("s".repeat(length - dir.as_os_str().len() - 1));

    let fits = named(TAKES);
    assert_eq!(fits.as_os_str().len(), TAKES);
    assert_eq!(config::socket_path_problem(&fits), None);
    drop(UnixListener::bind(&fits).expect("the system takes a path of this length"));

    let over = named(TAKES + 1);
    let line = config::socket_path_problem(&over).expect("one byte over is a path that does not fit");
    assert!(line.contains(&format!("{} bytes", TAKES + 1)) && line.contains(&format!("at most {TAKES}")), "{line}");
    assert!(UnixListener::bind(&over).is_err(), "and the system does not take it");
    let _ = std::fs::remove_dir_all(&dir);
}
