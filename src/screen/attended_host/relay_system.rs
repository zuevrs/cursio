//! The relay's door on this computer: a private socket in the window's process that the tool's program speaks to, one line in and one line out, and the system's two words that
//! make the line's sender known (`peer::pid`, `procinfo::parent_of`). What is read of a call is what the tool sends; who sends it is read from the connection (`relay::sender_of`).

use super::relay::{Kin, Relay};
use std::io::{self, BufRead as _, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The most that a call may be, in bytes: the arguments of the tool are a few words and a selector.
pub const MOST_CALL: u64 = 256 * 1024;

/// The most that an answer may be, in bytes: a tree of a window and a few words.
const MOST_ANSWER: u64 = 8 * 1024 * 1024;

/// How long a program waits for the answer: the window may ask the person, and the person takes the time that it takes.
const WAIT_FOR_THE_ANSWER: Duration = Duration::from_secs(120);

/// How long a program that connected has to say its call, and how long its answer may take to be taken.
const SAY_WITHIN: Duration = Duration::from_secs(10);
const TAKE_WITHIN: Duration = Duration::from_secs(30);

/// How the programs of this computer came to run, as the system says it now.
pub struct System;

impl Kin for System {
    fn parent(&self, pid: u32) -> Option<u32> {
        let parent = crate::procinfo::parent_of(i32::try_from(pid).ok()?)?;
        u32::try_from(parent).ok().filter(|parent| *parent > 0)
    }
}

/// Where the window's process listens: a folder of this user's alone, and the socket in it.
pub fn socket_path() -> PathBuf {
    crate::config::data_dir().join("attended").join("attended.sock")
}

/// Listens at `path` for the programs of this user's and answers each call on a thread of its own. Nobody is let in that the system does not say is this user's, and a name that another
/// program answers at is left to it.
pub fn start(relay: Arc<Relay>, path: &Path) -> io::Result<()> {
    if let Some(problem) = crate::config::socket_path_problem(path) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, problem));
    }
    if let Some(folder) = path.parent() {
        crate::peer::private_folder(folder)?;
    }
    // One program answers at a name: a second window's process does not take it over, for its panes are not the first's and every call of the first's would then be refused.
    if UnixStream::connect(path).is_ok() {
        return Err(io::Error::new(io::ErrorKind::AddrInUse, "another Cursio already answers window control on this computer"));
    }
    let listener = crate::peer::bind_private(path)?;
    std::thread::Builder::new().name("window-control-relay".to_string()).spawn(move || serve(&relay, &listener))?;
    Ok(())
}

/// What a program in a pane says to window control: one call, and the one line that comes back. The door knows who is calling from the connection; nothing in the call says it.
pub fn speak(path: &Path, call: &str) -> io::Result<String> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_write_timeout(Some(SAY_WITHIN))?;
    stream.set_read_timeout(Some(WAIT_FOR_THE_ANSWER))?;
    stream.write_all(call.trim().as_bytes())?;
    stream.write_all(b"\n")?;
    let mut answer = String::new();
    io::BufReader::new((&stream).take(MOST_ANSWER)).read_line(&mut answer)?;
    if !answer.ends_with('\n') {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the door hung up without an answer"));
    }
    Ok(answer.trim_end().to_string())
}

fn serve(relay: &Arc<Relay>, listener: &UnixListener) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let relay = relay.clone();
        // A call waits for the window and the person for as long as it takes: each has a thread, and none holds up another. Where a thread cannot be made the call is dropped.
        let _ = std::thread::Builder::new().name("window-control-call".to_string()).spawn(move || call(&relay, stream));
    }
}

fn call(relay: &Relay, mut stream: UnixStream) {
    if !crate::peer::same_user(&stream) {
        return;
    }
    let peer = crate::peer::pid(&stream);
    let _ = stream.set_read_timeout(Some(SAY_WITHIN));
    let _ = stream.set_write_timeout(Some(TAKE_WITHIN));
    let mut line = String::new();
    let said = io::BufReader::new((&stream).take(MOST_CALL)).read_line(&mut line);
    // A line that did not end, or that was not said in time, is no call.
    if said.is_err() || !line.ends_with('\n') {
        return;
    }
    let answer = relay.answer(peer, &line);
    let _ = stream.write_all(answer.as_bytes());
    let _ = stream.write_all(b"\n");
}

#[cfg(test)]
mod cli_tests;
#[cfg(test)]
mod tests;
