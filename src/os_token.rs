//! The token that the standalone session server runs with, on Windows (`b2447`).
//!
//! A program has the token of whoever started it. A terminal that was started as an administrator, and a session that an administrator opens by ssh (which has no
//! second token with fewer rights to fall back on), give every program in them the full token of an administrator. The session server that such a terminal starts stays
//! after the terminal is closed, and it would run as an administrator, and so would every program in every one of its panes, the agents among them. The server is also the one
//! program of the person's that another program of theirs can ask to run a command: on Windows its socket is a port of this computer and a key file in the person's own folder
//! (`os_socket`), and any program of the person's that can read the key may use it. A server that has the rights of an administrator is a way up for a program that has none.
//!
//! So the server never runs with them. A program that is elevated starts it with a reduced copy of its own token (`spawn_reduced`): the groups that make an administrator can
//! only deny, every privilege is taken away but the one that every program has, and the level of integrity is the ordinary one (medium), which is what the same person has in a
//! terminal that was not run as an administrator. Where the copy cannot be made the server is not started, and it is never started with the elevated token instead. The server
//! asks the same of itself when it starts (`refuse_elevated`), so that one that is started by hand from an elevated terminal (`cursio --daemon`), or by an older program, does
//! not run either.
//!
//! A person who is not an administrator, or is one and uses a terminal that was not run as an administrator, is not affected: the token is not elevated and the server is
//! started as it always was (`os_process::spawn_detached`).

use std::io;

#[cfg(any(windows, test))]
use std::ffi::OsString;
#[cfg(any(windows, test))]
use std::process::Command;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub(crate) use win::{compared_program, is_elevated, is_elevated_program, start_detached};
#[cfg(all(test, windows))]
pub(crate) use win::{Compared, Spawned, spawn_reduced, start_detached_as};

#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
pub(crate) mod win_tests;

/// How the standalone server is to be started by a program that has the token that it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// With the token of the program that starts it, which is not elevated.
    AsIs,
    /// With a reduced copy of that token: the program that starts it is elevated, or could not say.
    Reduced,
}

/// The way for the answer to "is this program elevated?". Only a plain no lets the server have the token as it is: an answer that could not be had is none, and a token that
/// was not looked at is not trusted with the server.
pub fn way(elevated: io::Result<bool>) -> Way {
    match elevated {
        Ok(false) => Way::AsIs,
        Ok(true) | Err(_) => Way::Reduced,
    }
}

/// What the server that is started by `start_detached` is told of its own token: nothing for a token that is not elevated, and for one that is (or that could not be asked) the
/// words of why it ends at once, which say what a person does about it. It is asked before the server touches its folder or its socket.
pub fn refuse_elevated(elevated: io::Result<bool>) -> io::Result<()> {
    match elevated {
        Ok(false) => Ok(()),
        Ok(true) => Err(io::Error::new(io::ErrorKind::PermissionDenied, ELEVATED)),
        Err(error) => Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{UNKNOWN}: {}", crate::io_words::why(&error)))),
    }
}

/// Whether a window that finds the person's session server running (`server::connect`) ends it before it uses it: when the server is elevated and this program is not. A server that this
/// module starts is never elevated, but one that an older program started, or that was started by hand from an elevated terminal before it asked of itself (`refuse_elevated`), may
/// be, and it keeps every program in its panes elevated, and its key a way up for any program of the person's, for as long as it runs. Ending one ends its panes: that is done only for
/// an answer that is a plain yes about the server and a plain no about this program. A server whose token could not be read is used as it was (the question may fail for a server that
/// is not elevated too), and a program that is itself elevated uses the elevated server it finds: it has not got less.
pub fn ends_the_running_server(server_is_elevated: impl FnOnce() -> io::Result<bool>, this_program_is_elevated: impl FnOnce() -> io::Result<bool>) -> bool {
    matches!(server_is_elevated(), Ok(true)) && matches!(this_program_is_elevated(), Ok(false))
}

/// What a server that is elevated and was asked to end, and did not, leaves a person to do.
pub fn did_not_end() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "the session server runs as an administrator and did not end when it was asked to: end it from a terminal that is run as an administrator (`cursio --kill-server`), and start Cursio again",
    )
}

/// The most that is read of the file that names the server: a number of the system is ten digits, and a program of the person's may have made the file anything.
#[cfg(any(windows, test))]
const MOST_NUMBER_BYTES: u64 = 32;

/// The number of the server in the file that names it (`server.pid`), or an error for a file that is not there or that holds anything else than a number of a program.
#[cfg(any(windows, test))]
pub(crate) fn number_in(file: &std::path::Path) -> io::Result<u32> {
    use std::io::Read as _;
    let mut text = String::new();
    std::fs::File::open(file)?.take(MOST_NUMBER_BYTES).read_to_string(&mut text)?;
    text.trim().parse::<u32>().ok().filter(|number| *number > 0).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "the file that names the session server does not hold a number"))
}

/// Whether the session server that `pid_file` names is elevated, from the token of the program that has that number.
#[cfg(windows)]
pub fn server_is_elevated(pid_file: &std::path::Path) -> io::Result<bool> {
    is_elevated_program(number_in(pid_file)?)
}

/// The start that `way` says, made by `as_is` (with the token that this program has) or by `reduced` (with a reduced copy of it), each given what it is to start. A start that is to
/// be reduced and cannot be is an error that says what a person does about it, and the start with the token as it is is not made in its place: that is the point of it.
#[cfg(any(windows, test))]
pub(crate) fn start_by<C, T>(way: Way, context: &mut C, as_is: impl FnOnce(&mut C) -> io::Result<T>, reduced: impl FnOnce(&mut C) -> io::Result<T>) -> io::Result<T> {
    match way {
        Way::AsIs => as_is(context),
        Way::Reduced => reduced(context).map_err(|error| {
            let said = format!("cannot start the session server with the rights of an ordinary program ({}): start Cursio from a terminal that is not run as an administrator", crate::io_words::why(&error));
            io::Error::new(io::ErrorKind::PermissionDenied, said)
        }),
    }
}

/// The SID of the system itself (`S-1-5-18`): revision 1, one number, the authority of the system (5) and the number 18.
#[cfg(any(windows, test))]
pub(crate) const SYSTEM_SID: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];

/// The SID of the administrators of a computer (`S-1-5-32-544`): revision 1, two numbers, the authority of the system (5), the number 32 (the groups that every computer has) and 544.
#[cfg(any(windows, test))]
pub(crate) const ADMINISTRATORS_SID: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0];

/// Whether a group with these attributes counts for what its token may do: it is enabled, and is not one that can only deny. A group that is only for denying says what the token may
/// not do and nothing that it may, which is what the groups of the administrators are in the ordinary token of an administrator, and are not in the token of an elevated program.
#[cfg(any(windows, test))]
pub(crate) fn lets_through(attributes: u32) -> bool {
    const ENABLED: u32 = 0x4;
    const FOR_DENYING_ONLY: u32 = 0x10;
    attributes & ENABLED != 0 && attributes & FOR_DENYING_ONLY == 0
}

/// The access list that lets each of `sids` do what `mask` says and nobody else do anything, as the system keeps one in memory: a header (revision 2, the size of all of it, the number
/// of entries) and for each SID an entry that allows (its type, its flags, its size, the mask, and the SID). A SID is a multiple of four bytes long, so the list is too, as it must be.
#[cfg(any(windows, test))]
pub(crate) fn acl_of(sids: &[&[u8]], mask: u32) -> Vec<u8> {
    const ACL_REVISION: u8 = 2;
    const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
    let entries: Vec<Vec<u8>> = sids
        .iter()
        .map(|sid| {
            let size = u16::try_from(8 + sid.len()).unwrap_or(u16::MAX);
            let mut entry = vec![ACCESS_ALLOWED_ACE_TYPE, 0];
            entry.extend(size.to_le_bytes());
            entry.extend(mask.to_le_bytes());
            entry.extend_from_slice(sid);
            entry
        })
        .collect();
    let size = u16::try_from(8 + entries.iter().map(Vec::len).sum::<usize>()).unwrap_or(u16::MAX);
    let mut acl = vec![ACL_REVISION, 0];
    acl.extend(size.to_le_bytes());
    acl.extend(u16::try_from(entries.len()).unwrap_or(u16::MAX).to_le_bytes());
    acl.extend([0, 0]);
    acl.extend(entries.concat());
    acl
}

/// What the server says when its own token is elevated.
const ELEVATED: &str = "this program runs as an administrator, and the session server does not: it and every program in its panes would have the rights of one. Start Cursio from a terminal that is not run as an administrator";

/// What the server says when it cannot tell what its token is.
const UNKNOWN: &str = "cannot tell whether this program runs as an administrator, and the session server does not start without knowing";

/// The variables that a program that `command` starts has: the ones that are given (this program's own, for `Command`), with what the command sets and without what it removes.
/// Windows does not tell capitals from small letters in a name, so a variable is the same one by whichever it is written. `Command::env_clear` is not looked at: the commands that
/// start the server never clear the environment.
#[cfg(any(windows, test))]
pub(crate) fn environment_of(command: &Command, inherited: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<(Vec<u16>, Vec<u16>)> {
    let folded = |name: &std::ffi::OsStr| name.to_string_lossy().to_uppercase();
    let mut variables: Vec<(OsString, OsString)> = inherited.into_iter().collect();
    for (name, value) in command.get_envs() {
        variables.retain(|(have, _)| folded(have) != folded(name));
        if let Some(value) = value {
            variables.push((name.to_os_string(), value.to_os_string()));
        }
    }
    variables.iter().map(|(name, value)| (crate::os_conpty::wide(name), crate::os_conpty::wide(value))).collect()
}
