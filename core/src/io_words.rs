//! What the system says when a file, a folder or a program does not work, in the words a person can use. The system's own text reads
//! `No such file or directory (os error 2)`, a library's `stream did not contain valid UTF-8` or `expected value at line 1 column 1`: the
//! number says nothing, the library's words are the library's, and none of them says what happened to the thing the person asked for.
//! A line that tells of such a failure puts the cause in the words below, after what was being done and to what (`cannot read
//! ~/.claude/settings.json: permission was denied`), and keeps the path, the program or the position that the code already holds.
//!
//! The words are plain, in lower case and with no full stop, because they go after a colon or inside a sentence that a caller makes; a
//! caller that starts a sentence with one gives it a capital (`tasks::sentence`). Nothing here guesses: a failure that has no words of its
//! own below is told as the system told it, with only its number taken off.

use std::fmt::Display;
use std::io::{Error, ErrorKind};

/// What `read_to_string` says of a file that is not text. It is the library's own sentence, matched as the library wrote it, and no text of the window's:
/// it is English in every language.
const NOT_TEXT: &str = "stream did not contain valid UTF-8";

/// What a person is told of a file that is not text, for the code that has read the bytes itself (`String::from_utf8` says
/// `invalid utf-8 sequence of 1 bytes from index 5`). It is the English key of its words, which `why` asks for.
pub const NOT_TEXT_WORDS: &str = tr_const!("it is not text that Cursio can read");

/// What a person is told of a folder that was read or written as if it were a file.
const A_FOLDER: &str = tr_const!("it is a folder, not a file");

/// What a person is told of a path that goes through a file as if it were a folder.
const NOT_A_FOLDER: &str = tr_const!("part of the path is not a folder");

/// What a person is told of a path whose links lead round in a circle (a link that points at itself, or two that point at each other).
const LINK_LOOP: &str = tr_const!("a link in its path leads back to itself");

/// What a program that macOS will not run on this CPU is told as (`why`): it is there, and it is the wrong build.
#[cfg(target_os = "macos")]
const BUILT_FOR_ANOTHER_CPU: &str = tr_const!("it was built for another CPU");

/// What `why` says, for the failure of STARTING a program. There `Resource temporarily unavailable` (`EAGAIN`) is the answer of a system that has no room for one more program (the
/// limit of programs that one user may run is spent, or the memory is) and not of a read that was given its time and did not take it, which is what `why` tells it as.
pub fn why_not_started(error: &Error) -> String {
    #[cfg(unix)]
    if error.get_ref().is_none() && error.raw_os_error() == Some(libc::EAGAIN) {
        return tr!("there are too many programs running").to_string();
    }
    why(error)
}

/// The cause of a failure of the system, in words that go after a colon: `it is not there`, `permission was denied`, `the disk is full`.
/// A cause that has no words below is what the system said, without its ` (os error 22)`, and with a small first letter where the
/// system wrote the sentence (a message that a program made for itself is left as it is).
pub fn why(error: &Error) -> String {
    // A message that a program wrote for itself says more than the kind of the failure does (`the folder for pasted pictures is not
    // the user's alone` is a `PermissionDenied`): it is kept.
    if error.get_ref().is_some() {
        return said(error);
    }
    let words = match error.kind() {
        ErrorKind::NotFound => tr!("it is not there"),
        ErrorKind::PermissionDenied => tr!("permission was denied"),
        ErrorKind::AlreadyExists => tr!("it is there already"),
        ErrorKind::NotADirectory => tr!(NOT_A_FOLDER),
        ErrorKind::IsADirectory => tr!(A_FOLDER),
        ErrorKind::StorageFull => tr!("the disk is full"),
        ErrorKind::ReadOnlyFilesystem => tr!("the disk is read-only"),
        // A read or a write that was given a time to take and did not take it says `Resource temporarily unavailable` on a socket.
        ErrorKind::TimedOut | ErrorKind::WouldBlock => tr!("it took too long"),
        ErrorKind::ConnectionRefused => tr!("the connection was refused"),
        ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted => tr!("the connection was lost"),
        // A folder that has something in it is told by the system in the language of the system on Windows (`ERROR_DIR_NOT_EMPTY`), and a read that found its file or stream over before it was
        // filled in the library's words (`failed to fill whole buffer`).
        ErrorKind::DirectoryNotEmpty => tr!("the folder is not empty"),
        ErrorKind::UnexpectedEof => tr!("it ends too soon"),
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable | ErrorKind::NetworkDown => tr!("the network cannot be reached"),
        ErrorKind::InvalidData if error.to_string() == NOT_TEXT => tr!(NOT_TEXT_WORDS),
        // A program that was built for the other kind of CPU (an Intel-only build on an Apple chip with no Rosetta, or the reverse) is there and is
        // not run: macOS says `Bad CPU type in executable` (86), which reads as a fault of the file. What mends it is the build for this CPU. The
        // number is macOS's alone (on Linux 86 is another failure).
        #[cfg(target_os = "macos")]
        _ if error.raw_os_error() == Some(libc::EBADARCH) => tr!(BUILT_FOR_ANOTHER_CPU),
        // A link that leads back to itself, or round through others (`ELOOP`: the system's own sentence is `Too many levels of symbolic links`), and a name that is too long for the disk
        // (`ENAMETOOLONG`, `File name too long`): both are in the system's English and have no kind.
        #[cfg(unix)]
        _ if error.raw_os_error() == Some(libc::ELOOP) => tr!(LINK_LOOP),
        #[cfg(unix)]
        _ if error.raw_os_error() == Some(libc::ENAMETOOLONG) => tr!("the name is too long"),
        // Windows says it as `ERROR_CANT_RESOLVE_FILENAME` (1921), in the language of the computer.
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(1921) => tr!(LINK_LOOP),
        // A file that another program has open (one that reads it, a scan of the disk) is `ERROR_SHARING_VIOLATION` (32) or `ERROR_LOCK_VIOLATION` (33) on Windows, which gives neither a kind:
        // the system's own sentence is in the language of the system, which is not always the window's, and the numbers are Windows's alone (on a Unix 32 is a broken pipe).
        #[cfg(windows)]
        _ if matches!(error.raw_os_error(), Some(32 | 33)) => tr!("another program is using it"),
        // A name that Windows does not take (`ERROR_INVALID_NAME`: a mark that no name has, a name that is the system's own, a name of more than 255 letters) and a path that is too long
        // (`ERROR_FILENAME_EXCED_RANGE`): both are `InvalidFilename`, which cannot tell them apart (`why_at` tells a name of too many letters by the path).
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(123) => tr!("the name is not allowed"),
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(206) => tr!("the name is too long"),
        // A program that Windows will not run is a file that is no program of this Windows (`ERROR_BAD_EXE_FORMAT`, 193) or was built for another processor (`ERROR_EXE_MACHINE_TYPE_MISMATCH`, 216), one that the
        // virus scanner stops (`ERROR_VIRUS_INFECTED`, 225), one that asks for the rights of an administrator (`ERROR_ELEVATION_REQUIRED`, 740) and one that a policy of the computer blocks
        // (`ERROR_ACCESS_DISABLED_BY_POLICY`, 1260). None has a kind, so each was said in the system's own sentence, in the language of the system; the numbers are Windows's alone.
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(193) => tr!("it is not a program that Windows can run"),
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(216) => tr!("it was built for another CPU"),
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(225) => tr!("it was blocked as a virus or unwanted software"),
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(740) => tr!("it asks to be run as an administrator"),
        #[cfg(windows)]
        _ if error.raw_os_error() == Some(1260) => tr!("a policy of this computer blocks it"),
        _ => return said(error),
    };
    words.to_string()
}

/// `why` for a failure of the path that was being read or written. A folder that is read as a file is answered by a Unix as what it is (`Is a
/// directory`), and by Windows with `access denied` and nothing else (error 5), which would send the person looking for a permission that is not
/// missing: where the path is a folder that is what is said. A path that goes through a file is answered by a Unix as that (`Not a directory`)
/// and by Windows as a path that is not there (error 3), or as a name that is there already (error 183) where the folders below it were to be made: where a part of
/// the path above it is a file that is what is said. A name that Windows does not take is told as too long where a part of the path has more than 255 letters. Everywhere
/// else, and for every other failure, the words are `why`'s.
pub fn why_at(path: &std::path::Path, error: &Error) -> String {
    why_at_on(cfg!(windows), path, error)
}

/// `why_at` for a system that is said, so that what is Windows's alone is tested wherever the tests run.
fn why_at_on(windows: bool, path: &std::path::Path, error: &Error) -> String {
    if windows && error.get_ref().is_none() {
        match (error.kind(), error.raw_os_error()) {
            (ErrorKind::PermissionDenied, _) if path.is_dir() => return tr!(A_FOLDER).to_string(),
            (ErrorKind::NotFound | ErrorKind::AlreadyExists, _) if through_a_file(path) => return tr!(NOT_A_FOLDER).to_string(),
            (_, Some(123)) if has_a_name_of_too_many_letters(path) => return tr!("the name is too long").to_string(),
            _ => {}
        }
        // A file that is called by the name of a device (a `> nul` in a Git Bash makes one) is listed, and Windows will not open it: `Incorrect function` (`ERROR_INVALID_FUNCTION`, 1), in the
        // language of the computer, which says nothing of the name.
        if error.raw_os_error() == Some(1)
            && let Some(device) = path.file_name().and_then(|name| name.to_str()).and_then(crate::os_fs::device_named)
        {
            return device_words(&device);
        }
    }
    if let Some(words) = what_is_no_file(path, error) {
        return words.to_string();
    }
    why(error)
}

/// What is said of a name that Windows keeps for a device, as words that stand alone or follow a colon (`NUL is a name that Windows keeps for a device`); `device` is the one that `os_fs::device_named`
/// gives, in capitals. The Files panel, a fetch that turns a name away and a file that Windows will not open for its name all say it so, one sentence for one name.
pub fn device_words(device: &str) -> String {
    tr_f!("{device} is a name that Windows keeps for a device", device = device)
}

/// What a socket, a pipe or a device is, in the words that go where a file was asked for: `it is a socket, not a file`. None for a file, a folder or a link, and on a system that keeps none of them
/// among its files (Windows).
pub fn kind_words(kind: &std::fs::FileType) -> Option<&'static str> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt as _;
        if kind.is_socket() {
            return Some(tr!("it is a socket, not a file"));
        }
        if kind.is_fifo() {
            return Some(tr!("it is a pipe, not a file"));
        }
        if kind.is_char_device() || kind.is_block_device() {
            return Some(tr!("it is a device, not a file"));
        }
    }
    let _ = kind;
    None
}

/// What the thing at `path` is, when it is a socket, a pipe or a device that was opened as a file and the system said so in the words that it has for that: `Operation not supported on socket` on a
/// Mac, `No such device or address` on Linux. A link is followed, as the open was. The disk is asked only for these failures.
fn what_is_no_file(path: &std::path::Path, error: &Error) -> Option<&'static str> {
    #[cfg(unix)]
    {
        let code = error.raw_os_error().filter(|_| error.get_ref().is_none())?;
        if [libc::EOPNOTSUPP, libc::ENXIO, libc::ENODEV].contains(&code) {
            return kind_words(&std::fs::metadata(path).ok()?.file_type());
        }
    }
    let _ = (path, error);
    None
}

/// Whether a part of the path is a name of more than 255 letters, as Windows counts them (UTF-16): no disk of Windows takes one.
fn has_a_name_of_too_many_letters(path: &std::path::Path) -> bool {
    path.components().any(|part| part.as_os_str().to_string_lossy().encode_utf16().count() > 255)
}

/// Whether a part of the path above `path` is a file, so that nothing can be at `path`: a Unix answers such a path with `Not a directory`, and Windows
/// with `the system cannot find the path` (error 3), which a reader that takes a file that is not there for no file at all must not take for that.
pub fn through_a_file(path: &std::path::Path) -> bool {
    path.ancestors().skip(1).any(std::path::Path::is_file)
}

/// `cannot` for a failure of a path, as `why_at` words its cause: `cannot read ~/x: it is a folder, not a file`.
pub fn cannot_at(verb: &str, path: &std::path::Path, error: &Error) -> String {
    tr_f!("cannot {verb} {path}: {why}", verb = verb, path = path.display(), why = why_at(path, error))
}

/// What the system said, as it said it, with no number: `Too many open files (os error 24)` is `too many open files`.
fn said(error: &Error) -> String {
    let text = error.to_string();
    let text = text.find(" (os error ").map_or(text.as_str(), |at| &text[..at]).trim().trim_end_matches('.');
    if text.is_empty() {
        return tr!("the system gave no reason").to_string();
    }
    // Only the system's own sentence starts with a capital that is not a name; a message that a program wrote for itself is kept.
    if error.raw_os_error().is_none() {
        return text.to_string();
    }
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// `cannot read ~/x: it is not there`: what was being done (`read`, `write`, `make`), to what, and why.
pub fn cannot(verb: &str, what: impl Display, error: &Error) -> String {
    tr_f!("cannot {verb} {what}: {why}", verb = verb, what = what, why = why(error))
}

/// Why a link is made as a junction or a copy: one reason for all of them, so it ends the line once (`stood_in_words`).
const LINKS_NEED: &str = tr_const!("as making links needs Developer Mode or an administrator");

/// What is said of links that were made as what an account that may not make a link can make (`os_fs::Linked`): `1 link to a folder was made as a junction, 2 links to files were made as
/// copies, as making links needs Developer Mode or an administrator`. A kind that was not made is not said, and the reason is said once, at the end, whichever kinds were. A link that was made
/// as a link is not said, and the line is empty where every one was.
pub fn stood_in_words(made: &[crate::os_fs::Linked]) -> String {
    use crate::os_fs::Linked;
    let count = |how: Linked| made.iter().filter(|one| **one == how).count();
    let (junctions, copies) = (count(Linked::Junction), count(Linked::Copy));
    let mut said = Vec::new();
    if junctions > 0 {
        said.push(tr_n!(
            junctions,
            "{shown} link to a folder was made as a junction",
            "{shown} links to folders were made as junctions",
            shown = crate::diff::thousands(junctions)
        ));
    }
    if copies > 0 {
        said.push(tr_n!(copies, "{shown} link to a file was made as a copy", "{shown} links to files were made as copies", shown = crate::diff::thousands(copies)));
    }
    if said.is_empty() {
        return String::new();
    }
    said.push(tr!(LINKS_NEED).to_string());
    said.join(", ")
}

/// What a program that did not start says: `git was not found` where it is not there, and else why it did not start.
pub fn not_started(program: impl Display, error: &Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => tr_f!("{program} was not found", program = program),
        _ => tr_f!("{program} did not start: {why}", program = program, why = why_not_run(&program, error)),
    }
}

/// `why` for a program that was found and was not run, for a line that says `cannot run PROGRAM: WHY`. Windows words some of what it will not run in a sentence of its own, in the language of the computer,
/// with `%1` where the name of the program goes (`%1 is not a valid Win32 application`, error 193; `This version of %1 is not compatible with the version of Windows you're running`, error 216): a failed
/// start does not fill that place in, so the name is put there, and no `%1` is left in the line. Every other cause is `why`'s.
pub fn why_not_run(program: impl Display, error: &Error) -> String {
    why(error).replace("%1", &program.to_string())
}

/// What a program that was to start in the folder `cwd` and did not start is told as. A start in a folder that is no folder fails in the system's words about a path, which name no folder:
/// Windows says `the directory name is invalid` (error 267), which `why` reads as `part of the path is not a folder` after `cannot run cmd:` and sends a person to look at the program, and a
/// Unix says `No such file or directory` of the folder as it says it of a program, so that the start is taken for one of a program that is not installed. Where `cwd` is no folder the failure is
/// the folder's, in the words of every start in a folder (`start_folder::is_folder`: `C:\work is not a folder: it is not there`), and of the kind of a path that is no folder, which nothing
/// takes for a program that was not found. Where it is a folder, or none was named, the failure is the one it was, but for a folder that Windows starts nothing in because of the length of its path
/// (`too_long_to_start_in`).
pub fn start_failure_in(cwd: &std::path::Path, error: Error) -> Error {
    if cwd.as_os_str().is_empty() {
        return error;
    }
    match crate::start_folder::is_folder(cwd, &cwd.display().to_string()) {
        Ok(()) => too_long_to_start_in(cwd, error),
        Err(words) => Error::new(ErrorKind::NotADirectory, words),
    }
}

/// The most letters (UTF-16, as Windows counts them) of the path of a folder that a program is started in. A start in a longer one is refused whatever the folder is and whatever the computer lets every other call
/// do with a long path.
#[cfg(windows)]
const MOST_LETTERS_TO_START_IN: usize = 258;

/// A folder that is there and that Windows starts no program in for the length of its path says `the directory name is invalid` (`ERROR_DIRECTORY`, 267), which `why` reads as `part of the path is not a folder`
/// and which sends a person looking for a file where there is a folder. It is told as what it is: a path that is too long (`ERROR_FILENAME_EXCED_RANGE`, which `why` has words for). A failure of a path that is
/// not longer than that, and any other failure, is the one it was.
#[cfg(windows)]
fn too_long_to_start_in(cwd: &std::path::Path, error: Error) -> Error {
    use std::os::windows::ffi::OsStrExt as _;
    const ERROR_DIRECTORY: i32 = 267;
    const ERROR_FILENAME_EXCED_RANGE: i32 = 206;
    if error.raw_os_error() == Some(ERROR_DIRECTORY) && cwd.as_os_str().encode_wide().count() > MOST_LETTERS_TO_START_IN {
        return Error::from_raw_os_error(ERROR_FILENAME_EXCED_RANGE);
    }
    error
}

/// Only Windows refuses a start for the length of the path of the folder.
#[cfg(not(windows))]
fn too_long_to_start_in(_: &std::path::Path, error: Error) -> Error {
    error
}

/// A sentence that says that something is missing or has failed, with the way on after it: `what` is the plain sentence and `next` is what a person does
/// now (a button's name, a line to paste, a place in Settings), as a sentence of its own. A note of the window has no full stop at its end, so the one at the
/// end of either is taken off (a card that wants its own puts it back). Every function of the window named `*_missing_words` or `*_failed_words` says its
/// next step through this one, and `words_test.rs` reads the source for it: a "not found" with nothing after it leaves a person where they were.
pub fn with_next(what: &str, next: &str) -> String {
    let what = what.trim();
    let what = what.strip_suffix('.').unwrap_or(what);
    let next = next.trim();
    let next = next.strip_suffix('.').unwrap_or(next);
    if next.is_empty() {
        return what.to_string();
    }
    format!("{what}. {next}")
}

/// Where a JSON text stops making sense, as a person counts: `line 3, column 5`. The library's own message (`expected value at line 3
/// column 5`, `key must be a string at ...`) is its parser's and not a person's; the place is what a person can go to.
pub fn json_place(error: &serde_json::Error) -> String {
    if error.line() == 0 {
        return tr!("it is not read as JSON").to_string();
    }
    tr_f!("line {line}, column {column}", line = error.line(), column = error.column().max(1))
}

#[cfg(test)]
mod kinds_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn a_missing_thing_is_said_with_the_way_on_in_a_sentence_of_its_own() {
        assert_eq!(with_next("Zed was not found", "Install it"), "Zed was not found. Install it");
        assert_eq!(with_next("Zed was not found.", "Install it."), "Zed was not found. Install it", "a note has no full stop at its end, and never two inside");
        assert_eq!(with_next("copied: brew install x...", "Paste it"), "copied: brew install x... Paste it", "a line that ends in dots keeps all but the last");
        assert_eq!(with_next("It is not there", ""), "It is not there", "no way on, no empty sentence");
        assert_eq!(with_next("Not found", "Is it on?"), "Not found. Is it on?", "a question stays one");
        assert_eq!(with_next("Not found", "Paste it: brew install x"), "Not found. Paste it: brew install x", "a line to copy is the last thing said, as it is");
    }

    /// The reason that a link was made as something else is one for every kind, so a line of two kinds says it once, at its end, and not after each (the line that an undo says, and a paste).
    #[test]
    fn links_made_as_something_else_say_why_once_at_the_end_whichever_kinds_were_made() {
        use crate::os_fs::Linked;
        let reason = tr!(LINKS_NEED);
        for (made, counts) in [
            (vec![Linked::Junction], "1"),
            (vec![Linked::Copy, Linked::Copy], "2"),
            (vec![Linked::Junction, Linked::Copy, Linked::Copy, Linked::Copy], "13"),
            (vec![Linked::Copy, Linked::Symbolic, Linked::Junction, Linked::Junction], "12"),
        ] {
            let said = stood_in_words(&made);
            assert_eq!(said.matches(reason).count(), 1, "the reason is said once: {said}");
            assert!(said.ends_with(reason) && said.len() > reason.len(), "it is the end of the line, after what was made: {said}");
            // The line says how many of each kind was made and no other number (the reason has none), whichever kind it says first.
            let mut digits: Vec<char> = said.chars().filter(char::is_ascii_digit).collect();
            digits.sort_unstable();
            assert_eq!(digits.into_iter().collect::<String>(), counts, "a count for each kind that was made, and none for the link that was made as a link: {said}");
        }
        assert_eq!(stood_in_words(&[]), "", "nothing was made as anything else: nothing is said");
        assert_eq!(stood_in_words(&[Linked::Symbolic, Linked::Symbolic]), "", "a link that was made as a link is not said");
    }

    use super::*;

    fn os(code: i32) -> Error {
        Error::from_raw_os_error(code)
    }

    #[cfg(unix)]
    #[test]
    fn the_failures_that_come_most_are_told_in_a_few_plain_words() {
        for (error, words) in [
            (os(libc::ENOENT), "it is not there"),
            (os(libc::EACCES), "permission was denied"),
            (os(libc::EPERM), "permission was denied"),
            (os(libc::EEXIST), "it is there already"),
            (os(libc::ENOTDIR), "part of the path is not a folder"),
            (os(libc::EISDIR), "it is a folder, not a file"),
            (os(libc::ENOSPC), "the disk is full"),
            (os(libc::EROFS), "the disk is read-only"),
            (os(libc::ETIMEDOUT), "it took too long"),
            (os(libc::ECONNREFUSED), "the connection was refused"),
            (os(libc::EPIPE), "the connection was lost"),
            (os(libc::ECONNRESET), "the connection was lost"),
        ] {
            assert_eq!(why(&error), words, "{error:?}");
        }
    }

    /// A program that cannot be started because the user has as many running as the system allows is not "too slow": the one answer of the system (`EAGAIN`) that a read with a time to take
    /// also gives is told for the start as what it is there, and every other failure of a start is told as it always was.
    #[cfg(unix)]
    #[test]
    fn a_start_that_found_no_room_for_one_more_program_is_told_so_and_not_as_a_wait_that_ran_out() {
        assert_eq!(why(&os(libc::EAGAIN)), "it took too long", "a read that was given its time says it so");
        assert_eq!(why_not_started(&os(libc::EAGAIN)), "there are too many programs running");
        for code in [libc::ENOENT, libc::EACCES, libc::ENOSPC, libc::ETIMEDOUT] {
            assert_eq!(why_not_started(&os(code)), why(&os(code)), "{code}");
        }
        let own = Error::new(ErrorKind::WouldBlock, "the program says so itself");
        assert_eq!(why_not_started(&own), "the program says so itself", "a message that a program wrote for itself is kept");
    }

    /// A folder that has something in it, a read that found its file over too soon and a network that is not there are told in the window's words on every system, and not in the sentence of the system
    /// (in its language on Windows) or in a library's (`failed to fill whole buffer`).
    #[test]
    fn a_folder_that_is_not_empty_a_read_that_ends_too_soon_and_a_network_that_is_not_there_are_told_in_words() {
        for (kind, words) in [
            (ErrorKind::DirectoryNotEmpty, "the folder is not empty"),
            (ErrorKind::UnexpectedEof, "it ends too soon"),
            (ErrorKind::HostUnreachable, "the network cannot be reached"),
            (ErrorKind::NetworkUnreachable, "the network cannot be reached"),
            (ErrorKind::NetworkDown, "the network cannot be reached"),
        ] {
            assert_eq!(why(&Error::from(kind)), words, "{kind:?}");
        }
        let mut short: &[u8] = b"ab";
        let error = std::io::Read::read_exact(&mut short, &mut [0u8; 4]).unwrap_err();
        assert_eq!(why(&error), "it ends too soon", "{error:?}");
        let dir = std::env::temp_dir().join(format!("cursio-io-words-not-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("inside"), "x").unwrap();
        let error = std::fs::remove_dir(&dir).unwrap_err();
        assert_eq!(why(&error), "the folder is not empty", "{error:?}");
        assert_eq!(cannot("remove", "the old copy", &error), "cannot remove the old copy: the folder is not empty");
        // A message that a program wrote for itself is kept, whatever its kind.
        assert_eq!(why(&Error::new(ErrorKind::UnexpectedEof, "the header is cut short")), "the header is cut short");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_text_says_so_and_no_other_invalid_data_is_made_to() {
        let dir = std::env::temp_dir().join(format!("cursio-io-words-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("binary");
        std::fs::write(&file, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        let error = std::fs::read_to_string(&file).unwrap_err();
        assert_eq!(why(&error), "it is not text that Cursio can read");
        let other = Error::new(ErrorKind::InvalidData, "the header is cut short");
        assert_eq!(why(&other), "the header is cut short", "a message that a program made is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn what_the_system_said_has_no_number_and_no_capital_where_it_has_no_words_here() {
        assert_eq!(why(&os(libc::EMFILE)), "too many open files");
        assert_eq!(why(&os(libc::EINVAL)), "invalid argument");
        // A message of a program's own keeps its capital and loses nothing but a full stop.
        assert_eq!(why(&Error::other("Permission denied (publickey).")), "Permission denied (publickey)");
        assert_eq!(why(&Error::other("")), "the system gave no reason");
    }

    /// What Windows gives a person's files most is told in the window's words: the system's own sentence for a file that another program has open (32, 33) or a name that it does not
    /// take (123, 206) has no kind of its own and was said as the system says it, in the language of the system (Russian on a Russian Windows, in a line of English).
    #[cfg(windows)]
    #[test]
    fn the_numbers_that_windows_gives_to_a_file_are_told_in_the_windows_words_and_not_in_the_language_of_the_system() {
        for (code, words) in [
            (2, "it is not there"),
            (3, "it is not there"),
            (5, "permission was denied"),
            (19, "the disk is read-only"),
            (32, "another program is using it"),
            (33, "another program is using it"),
            (80, "it is there already"),
            (112, "the disk is full"),
            (123, "the name is not allowed"),
            (183, "it is there already"),
            (206, "the name is too long"),
            (267, "part of the path is not a folder"),
        ] {
            assert_eq!(why(&os(code)), words, "error {code} said {:?}", os(code).to_string());
        }
        // The line of a caller carries them as it carries every cause, and no number.
        assert_eq!(cannot("write", "settings.json", &os(32)), "cannot write settings.json: another program is using it");
        assert_eq!(not_started("claude", &os(33)), "claude did not start: another program is using it");
        // A message that a program wrote for itself is kept, whatever number the error has.
        assert_eq!(why(&Error::other("the lock file is held by Cursio")), "the lock file is held by Cursio");
    }

    /// 32, 33 and 123 are numbers of Windows alone (on a Unix 32 is a broken pipe): what a Unix gives under them is not told in the words of Windows.
    #[cfg(unix)]
    #[test]
    fn the_numbers_of_windows_are_not_claimed_on_a_unix() {
        assert_eq!(why(&os(32)), "the connection was lost");
        assert!(!why(&os(33)).contains("another program"), "{}", why(&os(33)));
        assert!(!why(&os(123)).contains("name is not allowed"), "{}", why(&os(123)));
        for code in [193, 216, 225, 740, 1260] {
            assert!(!why(&os(code)).contains("Windows") && !why(&os(code)).contains("administrator"), "{code}: {}", why(&os(code)));
        }
    }

    /// A program that Windows will not run is told in the window's words and not in the sentence of the system, which is in the language of the system and, for a file that is no program, begins
    /// with `%1` where the system leaves the place of the name. A file of text that is run as a program is the real one of them, and which number the system gives for it depends on the name: a file of
    /// text that is called `agent.exe` is a program of another kind of machine to this Windows (216), and the same file called `agent.txt` is no program (193).
    #[cfg(windows)]
    #[test]
    fn a_program_that_windows_will_not_run_is_told_in_the_windows_words_and_not_in_the_language_of_the_system() {
        for (code, words) in [
            (193, "it is not a program that Windows can run"),
            (216, "it was built for another CPU"),
            (225, "it was blocked as a virus or unwanted software"),
            (740, "it asks to be run as an administrator"),
            (1260, "a policy of this computer blocks it"),
        ] {
            assert_eq!(why(&os(code)), words, "error {code} said {:?}", os(code).to_string());
        }
        assert_eq!(not_started("claude", &os(1260)), "claude did not start: a policy of this computer blocks it");
        let dir = std::env::temp_dir().join(format!("cursio-io-words-no-program-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["agent.exe", "agent.txt"] {
            let file = dir.join(name);
            std::fs::write(&file, "this is text and no program").unwrap();
            let error = std::process::Command::new(&file).spawn().expect_err("a file of text was run");
            let words = why(&error);
            assert!(words == "it is not a program that Windows can run" || words == "it was built for another CPU", "{name} is told as {words:?}: {error:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A name of more than 255 letters is `ERROR_INVALID_NAME` on Windows, as a mark that no name has is, and the path says which of them it was: the person who typed a long name is told
    /// that it is long, and not that it is not allowed.
    #[cfg(windows)]
    #[test]
    fn a_name_of_too_many_letters_is_told_so_and_a_name_with_a_mark_that_no_name_has_is_told_that_it_is_not_allowed() {
        let long = std::path::Path::new(r"C:\work\app").join("n".repeat(300));
        assert_eq!(why_at(&long, &os(123)), "the name is too long");
        // The letters are counted as Windows counts them (UTF-16), and 255 of them are a name.
        let wide = std::path::Path::new(r"C:\work\app").join("\u{1F600}".repeat(128));
        assert_eq!(why_at(&wide, &os(123)), "the name is too long");
        let fits = std::path::Path::new(r"C:\work\app").join("n".repeat(255));
        assert_eq!(why_at(&fits, &os(123)), "the name is not allowed");
        let marked = std::path::Path::new(r"C:\work\app").join("what?.txt");
        assert_eq!(why_at(&marked, &os(123)), "the name is not allowed");
        // The same number of another path is told as `why` tells it, and a message that a program wrote is kept.
        assert_eq!(why_at(&long, &os(5)), "permission was denied");
        assert_eq!(why_at(&long, &Error::other("a name that the user typed is not kept")), "a name that the user typed is not kept");
    }

    /// The folders below a file cannot be made: a Unix says that the path is not a folder, and Windows says that the name is there already (error 183), of the file that is in the way.
    #[test]
    fn a_folder_that_cannot_be_made_for_a_file_in_the_way_says_so_where_windows_says_that_it_is_there_already() {
        let dir = std::env::temp_dir().join(format!("cursio-io-words-in-the-way-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("in-the-way");
        std::fs::write(&file, "x").unwrap();
        let below = file.join("a").join("b");
        let error = std::fs::create_dir_all(&below).unwrap_err();
        assert_eq!(why_at(&below, &error), "part of the path is not a folder", "{error:?}");
        assert_eq!(cannot_at("make", &below, &error), format!("cannot make {}: part of the path is not a folder", below.display()));
        // The file itself is the name that is there already, and that is what is said of it.
        let error = std::fs::create_dir_all(&file).unwrap_err();
        assert_eq!(why_at(&file, &error), "it is there already", "{error:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_message_that_a_program_wrote_is_kept_even_where_its_kind_has_words_of_its_own() {
        for (kind, message) in [
            (ErrorKind::PermissionDenied, "the folder for pasted pictures is not the user's alone"),
            (ErrorKind::NotFound, "no such agent in the list"),
            (ErrorKind::AlreadyExists, "a task of that name is there"),
        ] {
            assert_eq!(why(&Error::new(kind, message)), message);
        }
        // A kind with no message of its own is told in the words of the kind.
        assert_eq!(why(&Error::from(ErrorKind::NotFound)), "it is not there");
    }

    #[test]
    fn a_folder_that_was_read_as_a_file_is_told_as_a_folder_where_the_system_says_only_that_access_was_denied() {
        let dir = std::env::temp_dir().join(format!("cursio-io-words-folder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        std::fs::write(&file, "{}").unwrap();
        // What reading the folder gives is what the system gives: a Unix says it is a folder, Windows says access was denied.
        let error = std::fs::read_to_string(&dir).unwrap_err();
        assert_eq!(why_at(&dir, &error), "it is a folder, not a file", "{error:?}");
        // A file that cannot be read for want of permission is not a folder, and a failure of another kind is told as it always was.
        let denied = Error::from(ErrorKind::PermissionDenied);
        assert_eq!(why_at(&file, &denied), "permission was denied");
        assert_eq!(why_at(&dir.join("gone.json"), &denied), "permission was denied");
        assert_eq!(why_at(&dir, &Error::from(ErrorKind::NotFound)), "it is not there");
        // A path that goes through a file: a Unix says so, Windows says the path is not there, and what stands in the way is what is told.
        let through = file.join("inside.json");
        let error = std::fs::read_to_string(&through).unwrap_err();
        assert_eq!(why_at(&through, &error), "part of the path is not a folder", "{error:?}");
        assert_eq!(why_at(&dir.join("gone").join("inside.json"), &Error::from(ErrorKind::NotFound)), "it is not there");
        // A message that a program wrote for itself is kept, even for a folder.
        assert_eq!(why_at(&dir, &Error::new(ErrorKind::PermissionDenied, "the folder is not the user's alone")), "the folder is not the user's alone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failure_that_the_disk_makes_is_told_for_what_was_asked() {
        let dir = std::env::temp_dir().join(format!("cursio-io-words-ask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("settings.json");
        let error = std::fs::read_to_string(&missing).unwrap_err();
        assert_eq!(cannot("read", missing.display(), &error), format!("cannot read {}: it is not there", missing.display()));
        let error = std::fs::read_to_string(&dir).unwrap_err();
        // The words of the failure alone are a Unix's: Windows answers a folder with `access denied`, and only the path says what it is.
        #[cfg(unix)]
        assert_eq!(cannot("read", "the folder", &error), "cannot read the folder: it is a folder, not a file");
        assert_eq!(cannot_at("read", &dir, &error), format!("cannot read {}: it is a folder, not a file", dir.display()));
        let error = std::fs::create_dir(dir.join("a").join("b")).unwrap_err();
        assert_eq!(cannot("make", "b", &error), "cannot make b: it is not there");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_not_there_is_not_found_and_one_that_will_not_run_says_why() {
        assert_eq!(not_started("git", &os(libc::ENOENT)), "git was not found");
        assert_eq!(not_started("/bin/zsh", &os(libc::EACCES)), "/bin/zsh did not start: permission was denied");
        assert_eq!(not_started("ssh", &os(libc::ENOEXEC)), "ssh did not start: exec format error");
    }

    /// A start in a folder that is gone fails in the words of a path (Windows: `the directory name is invalid`; a Unix: `No such file or directory`, as it says of a program that is not
    /// there). They are told as the folder is, with the folder in them, and not as `NotFound`, which `cursio acp` takes for a program that is not installed (code 127).
    #[test]
    fn a_start_in_a_folder_that_is_gone_is_told_as_the_folder_and_not_as_the_program() {
        let dir = std::env::temp_dir().join(format!("cursio-io-words-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let gone = dir.join("work");
        let said = format!("{} is not a folder: it is not there", gone.display());
        for given in [Error::from(ErrorKind::NotADirectory), Error::from(ErrorKind::NotFound)] {
            let told = start_failure_in(&gone, given);
            assert_eq!(told.kind(), ErrorKind::NotADirectory, "{told:?}");
            assert_eq!(why(&told), said);
            assert_eq!(not_started("cmd", &told), format!("cmd did not start: {said}"));
        }
        // A file is no folder either.
        let file = dir.join("notes.txt");
        std::fs::write(&file, "text").unwrap();
        assert_eq!(why(&start_failure_in(&file, Error::from(ErrorKind::NotADirectory))), format!("{} is not a folder", file.display()));
        // A folder that is there leaves the failure as it was, and so does a start that names no folder.
        for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied] {
            assert_eq!(start_failure_in(&dir, Error::from(kind)).kind(), kind);
            assert_eq!(start_failure_in(std::path::Path::new(""), Error::from(kind)).kind(), kind);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder that is there, and whose path is longer than Windows starts a program in, fails the start as `the directory name is invalid` (267), which was read as a path through a file. It is told as a path
    /// that is too long; a folder with a short path, a folder that is not there and a failure that is another one are told as they were.
    #[cfg(windows)]
    #[test]
    fn a_start_in_a_folder_that_is_there_and_whose_path_is_too_long_is_told_as_a_path_that_is_too_long() {
        // The folders are taken off by the guard, so that a failed check does not leave a path that is too long for a person to delete.
        let scratch = crate::testkit::scratch::Scratch::new("io-words-long");
        let dir = scratch.path().to_path_buf();
        let mut long = dir.clone();
        while long.as_os_str().len() <= 270 {
            long.push("a-folder-of-some-letters");
        }
        std::fs::create_dir_all(&long).unwrap();
        let invalid = || Error::from_raw_os_error(267);
        let told = start_failure_in(&long, invalid());
        assert_eq!(why(&told), "the name is too long");
        assert_eq!(not_started("tar", &told), "tar did not start: the name is too long");
        assert_eq!(start_failure_in(&dir, invalid()).raw_os_error(), Some(267), "a path of a short length keeps the failure it had");
        assert_eq!(start_failure_in(&long, Error::from_raw_os_error(5)).raw_os_error(), Some(5), "so does another failure");
        let gone = long.join("gone");
        assert_eq!(why(&start_failure_in(&gone, invalid())), format!("{} is not a folder: it is not there", gone.display()), "a folder that is not there is still told as that");
    }

    /// A program built for the other kind of CPU (an Intel-only build on an Apple chip with no Rosetta, or the reverse) is not run by macOS, which
    /// says `Bad CPU type in executable` (86). A person read that as a fault of the file; what mends it is the build for this CPU.
    #[test]
    #[cfg(target_os = "macos")]
    fn a_program_that_was_built_for_another_cpu_says_so_and_is_not_called_missing() {
        assert_eq!(why(&os(libc::EBADARCH)), "it was built for another CPU");
        assert_eq!(not_started("claude", &os(libc::EBADARCH)), "claude did not start: it was built for another CPU");
        assert_eq!(cannot("run", "claude", &os(libc::EBADARCH)), "cannot run claude: it was built for another CPU");
        // The words of the other failures of a program that is there do not move.
        assert_eq!(why(&os(libc::EBADEXEC)), "bad executable (or shared library)");
    }

    /// The line that `cursio acp` keeps for a Thread whose agent did not start (`Details`) carries those words: the program was there, so the code is
    /// 126 and not the 127 of a program that is not found, and the card does not say `not installed`.
    #[test]
    #[cfg(all(target_os = "macos", feature = "gui"))]
    fn the_line_kept_for_an_agent_that_did_not_start_says_the_cpu_and_not_that_it_is_missing() {
        let args: Vec<String> = ["--cwd", "/tmp", "--", "/opt/homebrew/bin/claude"].iter().map(|word| word.to_string()).collect();
        let options = crate::acp::parse_args(&args, true, true, 80).expect("valid acp arguments");
        let (code, technical, _) = crate::acp::spawn_failure_events(&options, "/opt/homebrew/bin/claude", &os(libc::EBADARCH));
        assert_eq!(code, 126, "a program that is there and will not run is not the 127 of one that is not found");
        assert_eq!(technical, "cursio: acp: cannot run /opt/homebrew/bin/claude: it was built for another CPU");
    }

    /// 86 is a number of macOS: on Linux it is another failure, and no CPU is named for it.
    #[test]
    #[cfg(not(target_os = "macos"))]
    fn the_number_of_a_cpu_that_does_not_fit_is_not_claimed_where_it_means_something_else() {
        assert!(!why(&os(86)).contains("CPU"), "{}", why(&os(86)));
    }

    #[test]
    fn a_json_text_that_breaks_says_where_and_none_of_the_parsers_words() {
        // The parser's own sentence (`key must be a string at line 1 column 3`) is cut down to its place.
        let error = serde_json::from_str::<serde_json::Value>("{ no").unwrap_err();
        assert_eq!(json_place(&error), "line 1, column 3", "{error}");
        // The line is the line of the break, not of the start.
        let error = serde_json::from_str::<serde_json::Value>("{\"a\": 1,\n  \"b\": }").unwrap_err();
        assert!(json_place(&error).starts_with("line 2, column "), "{error}");
        // Whatever the break, a place is named, never column 0, and no word of the parser is.
        for text in ["{\"a\": 1,\n  \"b\": }", "", "[1, 2", "{\"a\": 1}}"] {
            let error = serde_json::from_str::<serde_json::Value>(text).unwrap_err();
            let said = json_place(&error);
            assert!(said.starts_with("line ") && said.contains(", column "), "{text:?} read as {error}: {said}");
            assert!(!said.contains("expected") && !said.contains("EOF") && !said.contains(" at ") && !said.ends_with("column 0"), "{said}");
        }
        // A text that is JSON but not what was asked for has no place of its own.
        let error = serde_json::from_value::<u8>(serde_json::json!(300)).unwrap_err();
        assert_eq!(json_place(&error), "it is not read as JSON", "{error}");
    }
}
