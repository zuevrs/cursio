//! Who may be the session server of a folder (b228). The socket is the server's name: a window finds the server by it, and the server that
//! owns it is the one that holds the panes. Two servers that come to it together (two windows that began at once each start one when none
//! answers, `connect`) must leave ONE that owns it.
//!
//! The check and the taking of the socket were two steps with nothing between them: both servers saw nobody, the first bound, the second
//! took the first one's file away and bound its own. The first went on listening on a file that no name led to, with the panes of the window
//! that had reached it, and when it ended by itself (nothing left to keep) it took away the file of the second.
//!
//! The turn is what stands between the steps: a file beside the socket (`cursio.lock`) that one server holds, with `flock`, for as long as
//! it lives. The system lets go of it when that server ends, however it ends, so no turn is left behind by a server that was killed.

use super::*;
use std::path::Path;

/// What a server that comes to the socket finds there.
pub(super) enum Claim {
    /// The socket is this server's to listen on. The turn is held as long as the server lives: it is what keeps another server that comes
    /// now from taking the socket away. It is none where the folder cannot be locked at all (some network disks): there the server goes on as
    /// it did before there was a turn.
    Mine { listener: UnixListener, _turn: Option<std::fs::File> },
    /// Another server answers there, or has the turn and is taking the socket this moment: this one has nothing to do.
    Theirs,
}

/// How long a server waits for a turn that another has, when nobody answers at the socket yet: the one that has it is on its way up (it
/// answers within a moment) or on its way out (it ends within a moment). A server that is neither is not this one's to put out.
const TURN_WAIT: Duration = Duration::from_secs(1);

/// Takes the socket at `path` for this server, or says that another has it. An error is only what the system said of a socket that cannot be
/// made there (a path that is too long is told in one plain line, `config::socket_path_problem`).
pub(super) fn claim(path: &Path) -> std::io::Result<Claim> {
    claim_within(path, TURN_WAIT)
}

/// Takes away the key file at `path` and the file of the server's pid beside it (`PID_FILE`): what a server that is gone leaves. A file that is
/// not there is no matter.
#[cfg(windows)]
fn forget_what_a_dead_server_left(path: &Path) {
    let _ = std::fs::remove_file(path);
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_file(folder.join(PID_FILE));
    }
}

/// `claim` with the time to wait for a turn that another has and nobody answers for: the turn comes to this server when the other ends, and
/// `Theirs` is what it gets when the other answers, or has gone on holding the turn for the whole of `wait`.
pub(super) fn claim_within(path: &Path, wait: Duration) -> std::io::Result<Claim> {
    #[cfg(unix)]
    use crate::os_fs::OpenOptionsExt as _;
    if let Some(problem) = config::socket_path_problem(path) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, problem));
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    // The turn file holds nothing, so no one gains by reading it; the mode is for the Unix account of a shared machine, and the folder it is in
    // is the person's own on Windows.
    #[cfg(unix)]
    options.mode(0o600);
    let file = options.open(path.with_extension("lock")).ok();
    let mut turn = None;
    if let Some(file) = file {
        let started = Instant::now();
        loop {
            // `flock` on Unix and `File::try_lock` on Windows (`os_socket::try_lock`).
            match crate::os_socket::try_lock(&file) {
                crate::os_socket::Lock::Taken => {
                    turn = Some(file);
                    break;
                }
                // The place does not know locks: this server goes on as it did before there was a turn.
                crate::os_socket::Lock::Unknown => break,
                crate::os_socket::Lock::Busy => {}
            }
            // Another has the turn: it is the server if it answers, and the socket is bound before it does anything else. (Asked quickly: the key file of one that was killed
            // names a port that nothing listens on, which the system refuses only after two seconds on Windows, and this is asked at every turn of the loop.)
            if crate::os_socket::connect_quickly(path).is_ok() || started.elapsed() >= wait {
                return Ok(Claim::Theirs);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    // Windows: no server there ever began before there was a turn, so the turn in this hand says that none is alive, and a key file that is
    // found is the one that a server left when it was killed. Its port may be held by now by a program that is not a server, which takes a
    // connection and so is taken for one by the check below; the file and the pid file beside it are taken away before that is asked.
    #[cfg(windows)]
    if turn.is_some() {
        forget_what_a_dead_server_left(path);
    }
    // Whoever answers is the server: one that began before there was a turn does not hold it.
    if crate::os_socket::connect_quickly(path).is_ok() {
        return Ok(Claim::Theirs);
    }
    // What stood there is taken away (a link too, which is never followed) and the file is shut the moment it is made (`peer::bind_private`).
    let listener = crate::peer::bind_private(path)?;
    Ok(Claim::Mine { listener, _turn: turn })
}
