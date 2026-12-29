//! What a pane is when a window asked for a program in place of the login shell (`Spawn.program`: the setting `terminal_command`, a shell of the menu of a new tab, a key that runs a program in a pane).
//!
//! A pane that was asked for NO program is the person's login shell. A pane that was asked for ONE is that program, or it is a pane that did not start, with the cause of the start. The login shell is not what was asked for, and a
//! pane that looks like it takes what was meant for the program: the line that starts an agent, the words of a script, the person's next answer. The window looked for the program a moment before (`terminal_command::resolve`), so
//! one that cannot start now went away or was refused since: a file taken away or in use, a security product, an image that is not a program of this system, a word that the launch line refuses. Where `STRICT` is on, that start
//! ends with its error, as the start of a login shell that cannot start does, and `start_carrying` tells the window as it tells it of that one (`Reply::Error`, then the exit 127 that a program that is not there has), which shows the line.
//!
//! What stays as it was: a pane that was asked for no program (a new tab, a restarted shell, a window that says nothing of one, a list with no word in it, and the window's own fall back to the login shell, which it says in a line of
//! its own) is the login shell; so is every pane where `STRICT` is off. A working folder that is not there is not a start that fails (`pty::spawn_shell` leaves it out and the program starts where the server is). `STRICT` is on for
//! Windows only, where it was reported and where it has been looked at.

use std::io;

use crate::wire::Spawn;

/// Whether a program that was asked for and cannot start is a pane that did not start, and not the login shell in its place. One word moves it to every system, once it has been looked at there.
pub(super) const STRICT: bool = cfg!(windows);

/// What a `Spawn` asks the pane to be.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Asked<'a> {
    /// No program: the login shell. A list with no word in it is no program either (`Spawn::program_to_run`).
    Nothing,
    /// A program to run: a path from the root, then its words, as the window said them.
    Program(&'a [String]),
    /// A program that was named, whose first word is no path from the root (`fish`, `./fish`, `C:fish.exe`, no letters at all): the window did not find it, and nothing is left to a PATH to look up (`Spawn::program_to_run`
    /// takes it for no program). It was asked for and it cannot start, which is not the same as not being asked for.
    Unusable(&'a str),
}

/// What `spec` asks the pane to be, by the one rule of what is a program to run (`Spawn::program_to_run`).
pub(super) fn asked(spec: &Spawn) -> Asked<'_> {
    if let Some(words) = spec.program_to_run() {
        return Asked::Program(words);
    }
    match spec.program.as_deref() {
        Some([first, ..]) => Asked::Unusable(first),
        _ => Asked::Nothing,
    }
}

/// Starts the pane that `spec` asks for: `program` starts the program with its words, `login` the person's login shell. Neither is asked more than once, `program` is asked only with a path from the root, and the words of a
/// program that did not start are never given to `login`. With `strict`, a program that was asked for and cannot start (it is not there, it is refused, it is no path from the root) ends the start with the error of that start,
/// and the login shell is not asked; without it, the login shell starts in its place, as it did before.
pub(super) fn start<T>(spec: &Spawn, strict: bool, program: impl FnOnce(&[String]) -> io::Result<T>, login: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    match asked(spec) {
        Asked::Nothing => login(),
        Asked::Program(words) => match program(words) {
            Ok(started) => Ok(started),
            Err(error) if strict => Err(error),
            Err(_) => login(),
        },
        Asked::Unusable(first) if strict => Err(unusable(first)),
        Asked::Unusable(_) => login(),
    }
}

/// The error of a program that was named and is no path from the root, worded as the start of a program that is not there (`cannot start PROGRAM: why`).
fn unusable(first: &str) -> io::Error {
    let words = if first.is_empty() { "cannot start the program: it has no name".to_string() } else { format!("cannot start {first}: it is not a full path") };
    io::Error::new(io::ErrorKind::InvalidInput, words)
}
