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
//! The launcher starts the window with `start /min`, so that the console that Windows makes for it is a blink in the taskbar and not a terminal window on the
//! screen for most of a second (measured under Windows Terminal). A minimised start is a command in the start-up information of the process, and the first window
//! that a process shows takes that command in place of the one it asks for, so the window of the app would open in the taskbar too (measured: minimised 5 seconds
//! after the start). The first call is therefore spent on a window that has no place on the screen (its parent is `HWND_MESSAGE`), and the real window opens as it asks.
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

/// Whether the start-up information of a process says that its first window is to open minimised: `flags` is the `dwFlags` and `show` the `wShowWindow` of
/// `STARTUPINFO`, which says anything only when `STARTF_USESHOWWINDOW` (1) is in the flags. The commands that leave a window minimised are
/// `SW_SHOWMINIMIZED` (2), `SW_MINIMIZE` (6), `SW_SHOWMINNOACTIVE` (7), which is what `start /min` gives, and `SW_FORCEMINIMIZE` (11).
#[cfg(any(all(windows, feature = "gui"), test))]
fn starts_minimised(flags: u32, show: u16) -> bool {
    flags & 1 != 0 && matches!(show, 2 | 6 | 7 | 11)
}

/// Lets go of the console of the window when it is the window's alone, and of the standard handles that led to it, and then sees that the minimised start that
/// the launcher asks for, for the sake of that console, does not reach the window. It is asked once, before anything else of the window starts, and writes
/// nothing anywhere; a console that is shared, or none, is left as it is.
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
    spend_a_minimised_start();
}

/// When the program was started minimised (what the launcher's `start /min` does, for the sake of its console), shows a window that cannot be seen, so that
/// the first call of `ShowWindow` of the process, which takes the minimised command of the start-up information, is spent there and not on the real window.
/// Only an overlapped window takes it, and one whose parent is `HWND_MESSAGE` is never on the screen. A program started any other way is left as it is.
#[cfg(all(windows, feature = "gui"))]
fn spend_a_minimised_start() {
    use std::ffi::c_void;

    // `STARTUPINFOW`, of which only `flags` and `show` are read; the others are there for the size and the places of the rest.
    #[repr(C)]
    struct StartupInfo {
        _size: u32,
        _reserved: *mut u16,
        _desktop: *mut u16,
        _title: *mut u16,
        _position: [u32; 2],
        _extent: [u32; 2],
        _characters: [u32; 2],
        _fill: u32,
        flags: u32,
        show: u16,
        _reserved_size: u16,
        _reserved_bytes: *mut u8,
        _input: *mut c_void,
        _output: *mut c_void,
        _error: *mut c_void,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStartupInfoW(info: *mut StartupInfo);
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            extended: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            instance: *mut c_void,
            parameter: *mut c_void,
        ) -> *mut c_void;
        fn ShowWindow(window: *mut c_void, command: i32) -> i32;
        fn DestroyWindow(window: *mut c_void) -> i32;
    }

    const WS_EX_TOOLWINDOW: u32 = 0x80;
    const SW_SHOWNORMAL: i32 = 1;
    // The parent that makes a window a message window: -3 as the pointer that a call takes.
    const HWND_MESSAGE: isize = -3;

    // SAFETY: an all-zero start-up information is a valid one to fill in (null pointers, zero numbers), and the call writes no more than its size says.
    let mut info: StartupInfo = unsafe { std::mem::zeroed() };
    info._size = std::mem::size_of::<StartupInfo>() as u32;
    unsafe { GetStartupInfoW(&mut info) };
    if !starts_minimised(info.flags, info.show) {
        return;
    }
    let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
    let none = std::ptr::null_mut();
    // SAFETY: a window of a class that the system has, of no size and with no parent but the message one, made and ended here, on this thread, before any other window.
    let window = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE as *mut c_void, none, none, none) };
    if window.is_null() {
        return;
    }
    // SAFETY: the window is this thread's own and is ended at once.
    unsafe {
        ShowWindow(window, SW_SHOWNORMAL);
        DestroyWindow(window);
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

    #[test]
    fn a_start_is_minimised_when_the_start_up_information_asks_for_it_and_only_then() {
        for minimising in [2, 6, 7, 11] {
            assert!(starts_minimised(1, minimising), "`start /min` is 7; the other commands that leave a window minimised are the same: {minimising}");
        }
        for other in [0, 1, 3, 4, 5, 8, 9, 10] {
            assert!(!starts_minimised(1, other), "a command that shows the window, or leaves it as it is: {other}");
        }
        assert!(!starts_minimised(0, 7), "without the flag that says the command is to be read, the number is nothing");
        assert!(starts_minimised(0x101, 7), "the other flags of the start-up information do not matter");
    }
}
