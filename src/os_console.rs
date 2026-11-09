//! The console that Windows makes for a program of the console subsystem, and what the window does with it. Cursio is one file for the window and for
//! every verb, so that file is a console program: when Explorer, a shortcut or `start` runs it, Windows makes it a console, and a window of that console
//! stands beside the app for as long as it runs. Closing that window ends the app, and the log has no word of why. A program that is native to Windows has no such window.
//!
//! So the window lets go of its console when the console was made for it alone (`GetConsoleProcessList` counts one program in it), and leaves one that
//! a person typed it into, which another program shares: a terminal stays the terminal. A verb never comes here, and keeps its console, which is where
//! its words go.
//!
//! What is let go of is more than the console. The standard handles that were its (a program that Explorer starts has all three) stay in the process as
//! values that no longer lead anywhere, and a child that is started with its standard input, output or error inherited then fails to start with "the handle is
//! invalid" (os error 6; measured with `FreeConsole` alone, for every way of starting a child but a piped one). So each of them that was the console's is set to
//! none, which is what a program with no console has from its start: a write then goes nowhere without a word, as `println!` does there, and a child starts.
//!
//! What a double-click starts is `cursio-launch.exe` (`release/windows/cursio_launch.rs`), a program of the window subsystem that starts this one with
//! `CREATE_NO_WINDOW`: the console that Windows still makes for this program has no window to be seen, is this program's alone, and is let go of here. The
//! launcher does the same for a start with no words. Nothing of ours starts the window minimised, so a window that a person started minimised (a shortcut
//! of their own that runs it so) opens minimised, as they asked.
//!
//! The calls are declared here, as `os_identity` declares its own, and nothing is linked but the system library that has them. On any other system the
//! window has no console of its own to let go of, and what this file has outside of tests is nothing.

/// Whether the console is this program's alone: `programs` is how many programs `GetConsoleProcessList` says are attached to it. One is this program itself,
/// so the console was made for it; none is a program that has no console to let go of; more is a console that a shell, or whatever started this program,
/// still uses.
#[cfg(any(all(windows, feature = "gui"), test))]
fn is_alone(programs: u32) -> bool {
    programs == 1
}

/// Lets go of the console of the window when it is the window's alone, and of the standard handles that led to it. It is asked once, before anything else of
/// the window starts, and writes nothing anywhere; a console that is shared, or none, is left as it is.
#[cfg(all(windows, feature = "gui"))]
pub fn let_go_when_alone() {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
        fn FreeConsole() -> i32;
    }

    // Input, output and error, by the numbers that the system names them with (minus 10, 11 and 12 as the unsigned number that a call takes).
    const STANDARD: [u32; 3] = [-10i32 as u32, -11i32 as u32, -12i32 as u32];

    let mut room = [0u32; 8];
    // SAFETY: the call counts the programs that share the console of this one and writes at most the room it is told it has.
    let programs = unsafe { GetConsoleProcessList(room.as_mut_ptr(), room.len() as u32) };
    if !is_alone(programs) {
        return;
    }
    // Which of the standard handles are the console's, asked while it is still there: after `FreeConsole` none can say, and one that was redirected to a
    // file or a pipe (what a person who started the program from a script did) is not the console's and must stay.
    let consoles = STANDARD.map(|which| {
        let mut mode = 0u32;
        // SAFETY: both calls only read; a handle that is none, or is not a console's, makes the second say no.
        unsafe { GetConsoleMode(GetStdHandle(which), &mut mode) != 0 }
    });
    // SAFETY: the console is this program's alone, and nothing here holds a handle to it that is not one of the standard ones.
    if unsafe { FreeConsole() } == 0 {
        return;
    }
    for (which, console) in STANDARD.into_iter().zip(consoles) {
        if console {
            // SAFETY: a standard handle that led to the console that is gone is set to none, the state of a program that never had one.
            let _ = unsafe { SetStdHandle(which, std::ptr::null_mut()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_console_is_let_go_of_only_when_this_program_is_the_one_in_it() {
        assert!(!is_alone(0), "no console at all: there is nothing to let go of");
        assert!(is_alone(1), "made for this program alone (Explorer, a shortcut, `start`): the window lets it go");
        assert!(!is_alone(2), "a shell that a person types in shares it: it stays the terminal");
        assert!(!is_alone(9), "so does a console with many programs in it");
    }
}
