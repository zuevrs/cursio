//! A program that is started in a group of its own can be asked to end, whichever thread started it.
//!
//! A program inherits the signal mask of the thread that starts it, and the threads of the system's pool, which the window's background work runs on, block nearly every signal: a program
//! started from one never hears the request to end (it stays pending for as long as the program lives), and only the kill, which cannot be blocked, ends it. The tests start a shell that
//! asks itself to end and then says that it was not ended, from a thread that blocks what a pool thread blocks.

use super::*;
use std::io::Read as _;
use std::process::Stdio;

/// What a shell prints when it asks itself to end (`SIGTERM`), after `start` has set `command` up, started from a thread that has blocked the signals that end a program. A shell
/// that hears the request ends before it prints anything.
fn what_a_shell_prints_after_asking_itself_to_end(start: fn(&mut Command)) -> String {
    std::thread::spawn(move || {
        // SAFETY: a set of signals of our own and the mask of this thread, which ends with it.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM] {
                libc::sigaddset(&mut set, signal);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "kill -s TERM $$; echo not-ended"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        start(&mut command);
        let mut child = command.spawn().expect("a shell starts");
        let mut printed = String::new();
        child.stdout.take().expect("its output is piped").read_to_string(&mut printed).expect("its output is read");
        let _ = child.wait();
        printed
    })
    .join()
    .expect("the thread that starts the shell ends well")
}

#[test]
fn a_program_in_a_group_of_its_own_hears_the_request_to_end_from_a_thread_that_blocks_it() {
    // The control, which says that the way of looking sees what it looks for: a plain start hands on what the thread blocks.
    let plain = what_a_shell_prints_after_asking_itself_to_end(|_| {});
    assert_eq!(plain.trim(), "not-ended", "the control: a shell that is started plainly from such a thread is not ended by the request");
    let own = what_a_shell_prints_after_asking_itself_to_end(|command| {
        own_group(command);
    });
    assert_eq!(own.trim(), "", "a shell in a group of its own is ended by the request, and printed: {own:?}");
}
