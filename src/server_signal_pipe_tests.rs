//! The pipe that the server's shutdown signals are written to (`shutdown_pipe`, b1420): a program that a pane starts must hold neither end of it.
//! A descriptor that is not marked close-on-exec goes to every program the server starts, so a pane's program held the read end (it could take
//! the byte that a signal wrote, and the server would never hear its own stop) and the write end (one byte from it ends the server).
//!
//! The first two tests start no pane and no terminal: the flags of the two ends, and a plain program that lists its own descriptors. The third
//! is the pane itself, a program on a pseudo-terminal (`pty::spawn_program`, what a pane starts through), which a Mac of macOS 26 does not run
//! (the list of the tests that open a pty names it); it asks the same of the whole start, between the fork and the exec included.
//!
//! What a program lists is never counted: a process that a launcher or a test runner started holds descriptors of its own that no one marked
//! close-on-exec (the runner's pipes, 3 to 6 on the first run of these tests), and every program it starts holds them too. So the two ends of the
//! pipe are looked for by their numbers, and a pane's program is compared with a plain program that this process starts in the same moment.
//!
//! Unix only (`server.rs` builds this file under `cfg(all(test, unix))`): `shutdown_pipe` is itself `cfg(unix)`, because Windows has no signals to catch and
//! its server has no such pipe, and the tests read the ends through `std::os::fd` and have a program list its descriptors with `ls /dev/fd`.

use super::*;
use crate::pty;
use std::os::fd::{FromRawFd as _, OwnedFd};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The pipe of the server, both ends owned (so that they are closed when the test ends, also when it fails) and their numbers.
///
/// The low numbers are taken first, by files that the standard library marks close-on-exec, so that the two ends are well above the three of a program
/// and the one that `ls` opens: a number that a program has of its own is told from an end of the pipe by nobody.
fn open() -> (Vec<std::fs::File>, [OwnedFd; 2], [libc::c_int; 2]) {
    let padding: Vec<std::fs::File> = (0..16).map(|_| std::fs::File::open("/dev/null").expect("/dev/null")).collect();
    let fds = shutdown_pipe().expect("a pipe");
    // SAFETY: both descriptors were just made and nothing else owns them.
    let owned = fds.map(|fd| unsafe { OwnedFd::from_raw_fd(fd) });
    (padding, owned, fds)
}

/// The numbers that `ls /dev/fd` printed: the descriptors the program held, its own three and the one that `ls` opens on that folder.
fn listed(printed: &[u8]) -> Vec<libc::c_int> {
    String::from_utf8_lossy(printed).split_whitespace().filter_map(|word| word.parse().ok()).collect()
}

/// A program held neither end of the server's pipe, and has its own three.
fn holds_none_of_them(held: &[libc::c_int], ends: [libc::c_int; 2]) {
    for (name, end) in [("read", ends[0]), ("write", ends[1])] {
        assert!(!held.contains(&end), "the program holds the {name} end of the server's pipe, descriptor {end}: it lists {held:?}");
    }
    assert!(held.contains(&0) && held.contains(&1) && held.contains(&2), "its own three are there: {held:?}");
}

#[cfg(unix)]
#[test]
fn both_ends_of_the_pipe_that_a_signal_is_written_to_are_closed_when_a_program_is_started() {
    let (_padding, _owned, [read, write]) = open();
    for (name, fd) in [("read", read), ("write", write)] {
        // SAFETY: a plain query of a descriptor that is open.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0, "the {name} end stays open in every program that is started (flags {flags})");
    }
}

#[cfg(unix)]
#[test]
fn a_program_that_is_started_while_the_pipe_is_open_holds_neither_end_of_it() {
    let (_padding, _owned, ends) = open();
    let out = Command::new("/bin/sh").args(["-c", "ls /dev/fd"]).stdin(Stdio::null()).output().expect("a shell");
    holds_none_of_them(&listed(&out.stdout), ends);
}

/// What `sh -c 'ls /dev/fd'` lists when a pane starts it (`pty::spawn_program`).
#[cfg(unix)]
fn what_a_pane_lists() -> Vec<libc::c_int> {
    let size = pty::Size { cols: 100, rows: 24, cell_w: 8, cell_h: 16 };
    let words = ["/bin/sh".to_string(), "-c".to_string(), "ls /dev/fd".to_string()];
    let pty::Spawned { mut child, master } = pty::spawn_program(&words, None, size, &[]).expect("a program on a pseudo-terminal");
    let mut printed = Vec::new();
    let mut buffer = [0u8; 1024];
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < until {
        match pty::read_timeout(&master, &mut buffer, 100) {
            // The program ended and nothing more will come, or the terminal is gone.
            Ok(Some(0)) | Err(_) => break,
            Ok(Some(read)) => printed.extend_from_slice(&buffer[..read]),
            Ok(None) => {}
        }
    }
    // The master is let go of before the program is waited for: one that ended with output nobody read is not let go of until then.
    drop(master);
    let _ = child.wait();
    listed(&printed)
}

/// What the same program lists when this process starts it plainly: the descriptors that this process hands on to every program it starts, and the one that `ls` opens.
#[cfg(unix)]
fn what_a_plain_program_lists() -> Vec<libc::c_int> {
    let out = Command::new("/bin/sh").args(["-c", "ls /dev/fd"]).stdin(Stdio::null()).output().expect("a shell");
    listed(&out.stdout)
}

/// The pane itself: its program lists its own 0, 1 and 2 (the pane's terminal), the one that `ls` opens and what any program of this process would hold, and neither end of the
/// server's pipe. Nothing of the start (the terminal's two ends, the forked child before its exec) is left open in it: a number that the plain program does not list is one that
/// the pane's start leaked.
///
/// A neighbour test of this process that has a descriptor open for a moment, one that no one marked close-on-exec, is held by the program that is started in that moment, so the
/// two lists are asked for together up to three times; the two ends of the pipe are looked for in every answer.
#[cfg(unix)]
#[test]
fn a_program_that_a_pane_starts_lists_its_own_three_and_the_one_that_ls_opens_and_none_of_the_servers() {
    let (_padding, _owned, ends) = open();
    let (mut plain, mut pane) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        plain = what_a_plain_program_lists();
        pane = what_a_pane_lists();
        holds_none_of_them(&pane, ends);
        if pane.iter().all(|fd| plain.contains(fd)) {
            return;
        }
    }
    panic!("a pane's program holds a descriptor that a plain program of this process does not, three times in a row: it lists {pane:?}, the plain one {plain:?}");
}
