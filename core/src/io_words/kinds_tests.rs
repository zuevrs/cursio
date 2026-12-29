//! The words for a thing that is not a file where a file was asked for (a socket, a pipe, a device), for a link that leads round to itself, for a name that is too long, and for a file
//! that Windows will not open because of its name. Each thing is made by the test and each failure is the system's own, as the code that asks for the file meets it.

use super::*;
use crate::testkit::scratch::Scratch;
use std::path::Path;

fn os(code: i32) -> Error {
    Error::from_raw_os_error(code)
}

#[cfg(unix)]
fn pipe_at(path: &Path) {
    let at = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made at {}", path.display());
}

/// What opening `path` for writing says, without waiting: a pipe is opened for writing only where a reader is there, and for reading only where a writer is, and a read that waits for one waits
/// for good, so the test opens the pipe the one way that is refused at once.
#[cfg(unix)]
fn refused(path: &Path) -> Error {
    use std::os::unix::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(path).expect_err("the thing at the path is no file that is opened")
}

#[cfg(unix)]
#[test]
fn a_socket_and_a_pipe_that_were_opened_as_files_are_told_for_what_they_are_and_not_in_the_systems_words() {
    let place = Scratch::for_socket_in(&std::env::temp_dir(), "io-words-kinds", "s.sock");
    let dir = place.create();
    let (socket, pipe) = (dir.join("s.sock"), dir.join("p.fifo"));
    let _bound = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    pipe_at(&pipe);
    for (path, words) in [(&socket, "it is a socket, not a file"), (&pipe, "it is a pipe, not a file")] {
        let error = refused(path);
        assert_eq!(why_at(path, &error), words, "{error:?}");
        assert_eq!(cannot_at("read", path, &error), format!("cannot read {}: {words}", path.display()));
        assert!(!why(&error).contains("os error"), "`why` has no path to ask and says what the system says, with no number: {error:?}");
    }
    // A device is told as one, and a folder, a file and a link are none of these.
    assert_eq!(kind_words(&std::fs::metadata("/dev/null").unwrap().file_type()), Some("it is a device, not a file"));
    assert_eq!(kind_words(&std::fs::metadata(dir).unwrap().file_type()), None);
    // What is at the path says what it is, and not the number: the same failure of a file that is a file is told as the system tells it, and so is a path that has nothing at its end.
    let plain = dir.join("plain.txt");
    std::fs::write(&plain, "x").unwrap();
    for code in [libc::ENXIO, libc::EOPNOTSUPP, libc::ENODEV] {
        assert_eq!(why_at(&plain, &os(code)), why(&os(code)), "{code}");
        assert_eq!(why_at(&dir.join("gone"), &os(code)), why(&os(code)), "{code}");
    }
    // A message that a program wrote for itself is kept, whatever the path is.
    assert_eq!(why_at(&socket, &Error::other("the agent's socket is not read")), "the agent's socket is not read");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_round_to_itself_and_a_name_that_is_too_long_are_told_in_a_few_plain_words() {
    use std::os::unix::fs::symlink;
    let place = Scratch::new("io-words-loop");
    let dir = place.create();
    let (one, two, itself) = (dir.join("one"), dir.join("two"), dir.join("itself"));
    symlink("two", &one).unwrap();
    symlink("one", &two).unwrap();
    symlink("itself", &itself).unwrap();
    let words = "a link in its path leads back to itself";
    // A link that points at itself, two that point at each other, and a path that goes through one of them: the open, the read of the folder and the size say it as one number.
    for path in [one.clone(), itself.clone(), one.join("below")] {
        let error = std::fs::File::open(&path).unwrap_err();
        assert_eq!(why(&error), words, "{error:?}");
        assert_eq!(why_at(&path, &error), words);
        assert_eq!(cannot_at("read", &path, &error), format!("cannot read {}: {words}", path.display()));
        assert_eq!(why(&std::fs::metadata(&path).unwrap_err()), words);
    }
    // The link itself is a link and is looked at as one without following it, and it is no failure.
    assert!(std::fs::symlink_metadata(&one).unwrap().file_type().is_symlink());
    // A name that no disk takes, and a path that is longer than a disk takes.
    let name = dir.join("n".repeat(300));
    let error = std::fs::File::open(&name).unwrap_err();
    assert_eq!(why_at(&name, &error), "the name is too long", "{error:?}");
    let path = dir.join(vec!["n".repeat(200); 40].join("/"));
    let error = std::fs::File::open(&path).unwrap_err();
    assert_eq!(why_at(&path, &error), "the name is too long", "{error:?}");
    // The numbers are told as `why` tells them where there is no path, and one that is the system's own is still told in the system's words.
    assert_eq!(why(&os(libc::ELOOP)), words);
    assert_eq!(why(&os(libc::ENAMETOOLONG)), "the name is too long");
}

/// A file that is called `nul` is listed by Windows and not opened, and what it says is `Incorrect function`: the name says why. This is `why_at_on`, which the number and the name decide, so it is asked
/// of a Windows wherever the test runs. The path has slashes, which both kinds of system take.
#[test]
fn a_file_called_by_the_name_of_a_device_says_so_where_windows_will_not_open_it_and_only_there() {
    let said = why_at_on(true, Path::new("C:/work/app/nul"), &os(1));
    assert_eq!(said, "NUL is a name that Windows keeps for a device");
    assert_eq!(why_at_on(true, Path::new("C:/work/app/Nul.txt"), &os(1)), said, "the name is the device's in any case and with any ending after a dot");
    assert_eq!(why_at_on(true, Path::new("C:/work/app/com1"), &os(1)), "COM1 is a name that Windows keeps for a device");
    // The console's two names, a port with a superscript digit and a device with a blank before its ending are the table's too (the Files panel says the same of them), and the device is said in capitals without the blank.
    for (name, device) in [("CONOUT$", "CONOUT$"), ("conin$.log", "CONIN$"), ("com\u{b9}.txt", "COM\u{b9}"), ("LPT\u{b3}", "LPT\u{b3}"), ("nul .txt", "NUL")] {
        assert_eq!(why_at_on(true, &Path::new("C:/work/app").join(name), &os(1)), format!("{device} is a name that Windows keeps for a device"), "{name}");
    }
    assert_eq!(why_at_on(true, Path::new("C:/work/app/CONOUT"), &os(1)), why(&os(1)), "a name that only looks like the console's is told as the number is");
    // Another file of the same number is told as the number is, and so is a file of that name on a system that keeps no such names.
    assert_eq!(why_at_on(true, Path::new("C:/work/app/notes.txt"), &os(1)), why(&os(1)));
    assert_eq!(why_at_on(true, Path::new("C:/work/app/nulls"), &os(1)), why(&os(1)));
    assert_eq!(why_at_on(false, Path::new("/work/app/nul"), &os(1)), why(&os(1)));
    // The name is said for the number that Windows gives it and no other, and a message that a program wrote is kept.
    assert_eq!(why_at_on(true, Path::new("C:/work/app/nul"), &os(2)), why(&os(2)));
    assert_eq!(why_at_on(true, Path::new("C:/work/app/nul"), &Error::other("nul is the program's own word")), "nul is the program's own word");
}

#[cfg(windows)]
#[test]
fn a_link_that_windows_cannot_resolve_is_told_as_one_that_leads_round_to_itself() {
    assert_eq!(why(&os(1921)), "a link in its path leads back to itself");
}
