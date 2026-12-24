//! The relay's door on this computer: a private socket in the window's process that the tool's program speaks to, one line in and one line out, and the system's words that
//! make the line's sender known (`peer::pid`, `procinfo::parent_of`, and what `procinfo` says of the programs on the way up and of what the engine started, to tell the agent that runs
//! from one that its engine has replaced). What is read of a call is what the tool sends; who sends it is read from the connection (`relay::sender_of`).

use super::relay::{Answered, Facts, Kin, Kind, Relay};
use std::io::{self, BufRead as _, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The most that a call may be, in bytes: the arguments of the tool are a few words and a selector.
pub const MOST_CALL: u64 = 256 * 1024;

/// The most that an answer may be, in bytes: a tree of a window and a few words.
const MOST_ANSWER: u64 = 8 * 1024 * 1024;

/// How long a program waits for the answer: the window may ask the person, and the person takes the time that it takes.
pub const WAIT_FOR_THE_ANSWER: Duration = Duration::from_secs(120);

/// How long a program that connected has to say its call, and how long its answer may take to be taken.
const SAY_WITHIN: Duration = Duration::from_secs(10);
const TAKE_WITHIN: Duration = Duration::from_secs(30);

/// How often a wait for an answer that may be ended (`speak_until`) looks whether it was.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// How the programs of this computer came to run, as the system says it now.
pub struct System;

impl Kin for System {
    fn parent(&self, pid: u32) -> Option<u32> {
        let parent = crate::procinfo::parent_of(i32::try_from(pid).ok()?)?;
        u32::try_from(parent).ok().filter(|parent| *parent > 0)
    }

    /// Nothing for a program that has ended (it is listed still and is nobody's) or that the system lists no more. Of one that runs, when it began where the system says, and what it is by its
    /// words (`kind_of`); a program that runs and whose words the system will not say is not left out, for what asks after it refuses on that (`Kind::Unsaid`).
    fn facts(&self, pid: u32) -> Option<Facts> {
        let number = i32::try_from(pid).ok()?;
        if crate::procinfo::is_zombie(number) {
            return None;
        }
        crate::procinfo::parent_of(number)?;
        let kind = crate::procinfo::process_args(number).map_or(Kind::Unsaid, |args| kind_of(&args));
        Some(Facts { began: crate::procinfo::started_secs(number), kind })
    }

    /// The programs that `pid` started, as the system lists them. A list as long as the system gives at most (`CHILDREN_LISTED_AT_MOST`) may have been cut and is not given: what asks for it does not
    /// find the program it looks for, and refuses.
    fn started_by(&self, pid: u32) -> Vec<u32> {
        let Ok(number) = i32::try_from(pid) else { return Vec::new() };
        let started = crate::procinfo::children_of(number);
        if started.len() >= crate::procinfo::CHILDREN_LISTED_AT_MOST {
            return Vec::new();
        }
        started.into_iter().filter_map(|child| u32::try_from(child).ok()).collect()
    }
}

/// What the words of a program (its arguments, the program first) say it is: the shell that an engine starts beside an agent to hold the agent's group (`os_process::is_holder`; the number of the group
/// is its last word), the engine (a file of Cursio's, and `acp`), or any other. A program is Cursio's by its file and never by what it was typed with, and the name that a program gives itself is not
/// read: an agent is told by its holder, whatever program it is.
fn kind_of(args: &[String]) -> Kind {
    if crate::os_process::is_holder(args) {
        return args.last().and_then(|group| group.parse().ok()).map_or(Kind::Unsaid, Kind::Holder);
    }
    let ours = args.first().is_some_and(|program| crate::remote_update::is_cursio_path(program.trim_start_matches('-').to_ascii_lowercase()));
    if ours && args.get(1).map(String::as_str) == Some("acp") { Kind::Engine } else { Kind::Plain }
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

/// Why a call got no answer. What the window's process did with it differs: a call that was never said did nothing, and one that was said and not answered may have been carried out.
#[derive(Debug)]
pub enum Spoke {
    /// The call never reached the door whole: nothing was done.
    NotSent(io::Error),
    /// The call was said and no answer came back (the door hung up, or the time was over): the window's process may have carried it out all the same.
    Unanswered(io::Error),
}

#[cfg(test)]
impl Spoke {
    pub fn error(self) -> io::Error {
        match self {
            Spoke::NotSent(error) | Spoke::Unanswered(error) => error,
        }
    }
}

/// What a program in a pane says to window control: one call, and the one line that comes back, or whether the call was said at all. The door knows who is calling from the
/// connection; nothing in the call says it.
pub fn speak_for(path: &Path, call: &str) -> Result<String, Spoke> {
    let mut stream = UnixStream::connect(path).map_err(Spoke::NotSent)?;
    stream.set_write_timeout(Some(SAY_WITHIN)).map_err(Spoke::NotSent)?;
    stream.set_read_timeout(Some(WAIT_FOR_THE_ANSWER)).map_err(Spoke::NotSent)?;
    stream.write_all(call.trim().as_bytes()).map_err(Spoke::NotSent)?;
    stream.write_all(b"\n").map_err(Spoke::NotSent)?;
    let mut answer = String::new();
    io::BufReader::new((&stream).take(MOST_ANSWER)).read_line(&mut answer).map_err(Spoke::Unanswered)?;
    if !answer.ends_with('\n') {
        return Err(Spoke::Unanswered(io::Error::new(io::ErrorKind::UnexpectedEof, "the door hung up without an answer")));
    }
    Ok(answer.trim_end().to_string())
}

/// The receiver requires the final newline. A cancellation during connect or a blocked write can still withdraw
/// the whole call until that byte is sent, even when the JSON itself is already at the receiver.
pub(super) fn write_until(out: &mut impl io::Write, call: &str, give_up: &AtomicBool) -> Result<(), Spoke> {
    let line = call.trim();
    if line.contains('\n') {
        return Err(Spoke::NotSent(io::Error::new(io::ErrorKind::InvalidInput, "expected one window call")));
    }
    let check = || {
        if give_up.load(Ordering::SeqCst) {
            return Err(Spoke::NotSent(io::Error::new(io::ErrorKind::Interrupted, "the window call was cancelled")));
        }
        Ok(())
    };
    check()?;
    out.write_all(line.as_bytes()).map_err(Spoke::NotSent)?;
    check()?;
    out.write_all(b"\n").map_err(Spoke::NotSent)
}

/// What a server of tools says to window control for an agent: `speak_for`, with a bound of its own on the wait for the answer and a way to end the wait. It looks every `LOOK_EVERY` whether
/// `give_up` is set, and when it is, or when `wait` is over, it returns and the connection is closed: the window's process carries the call out all the same, finds nobody to tell, and keeps what
/// it came to for the Thread (`Relay::undelivered`), as it does for a program that was stopped.
pub fn speak_until(path: &Path, call: &str, wait: Duration, give_up: &AtomicBool) -> Result<String, Spoke> {
    let mut stream = UnixStream::connect(path).map_err(Spoke::NotSent)?;
    stream.set_write_timeout(Some(SAY_WITHIN)).map_err(Spoke::NotSent)?;
    stream.set_read_timeout(Some(LOOK_EVERY.min(wait).max(Duration::from_millis(1)))).map_err(Spoke::NotSent)?;
    write_until(&mut stream, call, give_up)?;
    let began = Instant::now();
    let mut answer = Vec::new();
    let mut reader = io::BufReader::new((&stream).take(MOST_ANSWER));
    // What was read before a look stays in `answer`: the line may come in pieces.
    loop {
        match reader.read_until(b'\n', &mut answer) {
            Ok(_) => break,
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                if give_up.load(Ordering::SeqCst) {
                    return Err(Spoke::Unanswered(io::Error::new(io::ErrorKind::Interrupted, "the wait for the answer was ended")));
                }
                if began.elapsed() >= wait {
                    return Err(Spoke::Unanswered(io::Error::new(io::ErrorKind::TimedOut, "no answer came in time")));
                }
            }
            Err(error) => return Err(Spoke::Unanswered(error)),
        }
    }
    if answer.last() != Some(&b'\n') {
        return Err(Spoke::Unanswered(io::Error::new(io::ErrorKind::UnexpectedEof, "window control hung up without an answer")));
    }
    let answer = String::from_utf8(answer).map_err(|_| Spoke::Unanswered(io::Error::new(io::ErrorKind::InvalidData, "the answer is not text")))?;
    Ok(answer.trim_end().to_string())
}

/// What a program in a pane says to window control: one call, and the one line that comes back, for what has no use for whether the call was said.
#[cfg(test)]
pub fn speak(path: &Path, call: &str) -> io::Result<String> {
    speak_for(path, call).map_err(Spoke::error)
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

pub(super) fn call(relay: &Relay, mut stream: UnixStream) {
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
    deliver(relay, &mut stream, relay.answer_for(peer, &line));
}

/// Writes the answer to the program that asked. One that cannot be written (the program was stopped, or did not wait) was made all the same, and the step it tells of was carried out:
/// the relay keeps it for the Thread, whose next answer says so. One that was written tells the screen of the Thread what picture the agent was given (`Relay::delivered`).
fn deliver(relay: &Relay, out: &mut impl io::Write, told: Answered) {
    if out.write_all(told.text.as_bytes()).and_then(|()| out.write_all(b"\n")).is_err() {
        relay.undelivered(told);
    } else {
        relay.delivered(&told);
    }
}

#[cfg(test)]
mod cli_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod undelivered_tests;
