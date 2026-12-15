//! `cursio --stdio`: the far end of a remote machine.
//!
//! A window on one computer shows the shells of another by having ssh run
//! this program there. It joins its input and output to the session server of
//! that computer (starting it when it is not running), so that the window can
//! talk to it as if the socket were its own. The shells and what they run
//! belong to the server, and stay when this program, the ssh connection and
//! the window are gone.

use crate::{server, wire};
use std::fs::File;
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::thread;
// Where the standard library has no Unix socket the same name is the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;

/// What this program says once it is connected. Anything before it on the
/// way (a banner, a message of the day, whatever the login prints) is not
/// part of the conversation: the window skips to this line.
pub const READY: &str = "cursio-stdio-ready";

/// The line that says the far end is ready, and speaks this protocol.
pub fn ready_line() -> String {
    format!("{READY} {}", wire::VERSION)
}

/// Whether a line is the far end saying it is ready.
pub fn is_ready_line(line: &str) -> bool {
    line.trim_end().strip_prefix(READY).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

/// Whether a line is the far end's ready line with the login's own unfinished line run into its front: a prompt, a title that is set or a
/// colour that is reset, printed with no newline, leaves the line that the far end says next on the same line. Something other than blanks
/// must stand in front, and only the word and its number may follow: a ready line that is only indented is a banner that quotes it
/// (`is_ready_line` does not take it either), and so is a line that goes on in its own words.
pub fn is_glued_ready_line(line: &str) -> bool {
    let line = line.trim_end();
    let Some(at) = line.rfind(READY) else {
        return false;
    };
    let (before, after) = (&line[..at], &line[at + READY.len()..]);
    let numbered = after.strip_prefix(' ').is_some_and(|number| !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit()));
    (after.is_empty() || numbered) && before.chars().any(|letter| letter != ' ' && letter != '\t')
}

/// A copy of standard output as a file of its own, for a program whose standard output is only protocol from here on (`--stdio` and `--far`): it is written to as a file, without the buffering of
/// `println!`. The copy is close-on-exec (`try_clone_to_owned`; a `dup` is not), so that a program that this one starts, and that may leave a daemon of its own behind (git does, for a repository that
/// asks for it), does not hold the pipe that this one answers on: the other end of a pipe is not at its end until the last holder lets go of it, and the window waits for its end.
pub(crate) fn protocol_out() -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd as _;
        Ok(File::from(io::stdout().as_fd().try_clone_to_owned()?))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsHandle as _;
        Ok(File::from(io::stdout().as_handle().try_clone_to_owned()?))
    }
}

pub fn run() -> io::Result<()> {
    let stream = server::connect()?;

    // Standard output is only ever protocol from here on (`protocol_out`).
    let mut out = protocol_out()?;
    out.write_all(format!("{}\n", ready_line()).as_bytes())?;
    out.flush()?;

    let mut to_server = stream.try_clone()?;
    let from_server = stream;
    // What the window says goes to the server. When the window hangs up, so
    // does this side: the server then lets go of the connection.
    let upstream = thread::Builder::new().name("stdio up".into()).spawn(move || {
        let mut input = io::stdin().lock();
        let _ = copy(&mut input, &mut to_server);
        let _ = to_server.shutdown(std::net::Shutdown::Both);
    })?;

    // What the server says goes to the window. When the server hangs up (it
    // ended, or it lost patience with a window that was not listening), the
    // window finds out from the end of the stream.
    let mut from_server = from_server;
    let _ = copy(&mut from_server, &mut out);
    let _ = from_server.shutdown(std::net::Shutdown::Both);
    // Standard input may be blocked in a read nobody will answer; the process
    // ends, which ends that too.
    drop(upstream);
    Ok(())
}

/// Copies until either end stops, passing on what came as soon as it comes.
fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        to.write_all(&buffer[..read])?;
        to.flush()?;
    }
}

/// Joins two sockets the same way, for the window's side of a connection:
/// whatever ssh says becomes the socket's, and the other way round.
pub fn bridge(socket: UnixStream, mut input: impl Read + Send + 'static, mut output: impl Write + Send + 'static) {
    let mut writing = match socket.try_clone() {
        Ok(writing) => writing,
        Err(_) => return,
    };
    let mut reading = socket;
    let _ = thread::Builder::new().name("ssh in".into()).spawn(move || {
        let _ = copy(&mut input, &mut writing);
        let _ = writing.shutdown(std::net::Shutdown::Both);
    });
    let _ = thread::Builder::new().name("ssh out".into()).spawn(move || {
        let _ = copy(&mut reading, &mut output);
        let _ = reading.shutdown(std::net::Shutdown::Both);
    });
}

#[cfg(all(test, unix))]
mod protocol_out_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ready_line_is_recognised_and_nothing_else_is() {
        assert!(is_ready_line(&ready_line()));
        assert!(is_ready_line(&format!("{}\r\n", ready_line())));
        assert!(is_ready_line("cursio-stdio-ready"));
        assert!(!is_ready_line("Welcome to Ubuntu 24.04"));
        assert!(!is_ready_line("cursio-stdio-readyish"));
        assert!(!is_ready_line("  cursio-stdio-ready"));
        assert!(!is_ready_line(""));
    }

    #[test]
    fn a_ready_line_with_the_logins_unfinished_line_in_front_of_it_is_found_and_an_indented_one_is_not() {
        for glued in [
            "Password: cursio-stdio-ready 2",
            "loading...cursio-stdio-ready 2\r",
            "\u{1b}]0;devbox\u{7}\u{1b}[0mcursio-stdio-ready 12",
            "\0\0\0cursio-stdio-ready 2",
            "Welcome\rcursio-stdio-ready 2",
            "\rcursio-stdio-ready 2",
        ] {
            assert!(is_glued_ready_line(glued), "{glued:?}");
        }
        for banner in [
            "  cursio-stdio-ready 2",
            "\tcursio-stdio-ready 2",
            "cursio-stdio-ready 2",
            "see cursio-stdio-readyish",
            "run cursio-stdio-ready soon",
            "run cursio-stdio-ready 2 now",
            "Welcome to Ubuntu 24.04",
            "",
        ] {
            assert!(!is_glued_ready_line(banner), "{banner:?}");
        }
    }

    #[test]
    fn copy_passes_everything_on() {
        let data: Vec<u8> = (0..200_000).map(|n| (n % 251) as u8).collect();
        let mut out = Vec::new();
        copy(&mut data.as_slice(), &mut out).unwrap();
        assert_eq!(out, data);
    }

    #[test]
    fn a_bridge_carries_bytes_both_ways_and_ends_with_either_side() {
        let (window, far) = UnixStream::pair().unwrap();
        let (ssh_in_tx, ssh_in_rx) = UnixStream::pair().unwrap();
        let (ssh_out_tx, ssh_out_rx) = UnixStream::pair().unwrap();
        // The bridge reads what "ssh" says, and writes what the window says.
        bridge(far, ssh_in_rx, ssh_out_tx);

        let mut window_write = window.try_clone().unwrap();
        let mut window_read = window;
        let mut ssh_says = ssh_in_tx;
        let mut ssh_hears = ssh_out_rx;

        window_write.write_all(b"hello far end").unwrap();
        let mut heard = [0_u8; 13];
        ssh_hears.read_exact(&mut heard).unwrap();
        assert_eq!(&heard, b"hello far end");

        ssh_says.write_all(b"hello window").unwrap();
        let mut heard = [0_u8; 12];
        window_read.read_exact(&mut heard).unwrap();
        assert_eq!(&heard, b"hello window");

        // ssh ending ends the window's socket.
        drop(ssh_says);
        let mut rest = Vec::new();
        window_read.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty());
    }
}
