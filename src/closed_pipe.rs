//! A command whose output goes to a reader that has gone (`cursio git log | head -1`, `cursio read 3 | grep -q done`) ends as the commands
//! of a shell do: at once and quietly, by the signal of a closed pipe, which the shell reports as the code 141 and a pipeline ignores.
//! Rust turns that signal off when a program starts, so the write fails instead, and `println!` answers with a panic: a message about
//! `Broken pipe` over a backtrace hint and the code 101, which a script reads as a fault of Cursio.
//!
//! The signal is NOT turned back on for the whole program: the server's own sockets rely on a failed write being an error that it can
//! handle. Only the panic that says a print to the output or the error stream met a closed pipe is answered by the signal's default.

use std::panic::PanicHookInfo;

/// Whether the text of a panic is what `println!` and `eprintln!` say of a closed pipe (`failed printing to stdout: Broken pipe (os
/// error 32)`). Any other failure of a print (a full disk) is a real fault and keeps its message.
pub fn is_closed_pipe(message: &str) -> bool {
    (message.starts_with("failed printing to stdout: ") || message.starts_with("failed printing to stderr: "))
        && (message.contains("Broken pipe") || ends_with_a_number_of_a_closed_pipe(message))
}

/// Windows has no `Broken pipe`: it says `The pipe is being closed. (os error 232)` in the language of the person's system, so what a closed pipe is
/// known by there is the number that ends the words: 232 (`ERROR_NO_DATA`, the reader closed its end first, as `| more` and `q` do) and 109
/// (`ERROR_BROKEN_PIPE`). On a Unix the words are the same in every language, and 32 is another failure on Windows (a file that a program holds).
fn ends_with_a_number_of_a_closed_pipe(message: &str) -> bool {
    cfg!(windows) && ["(os error 232)", "(os error 109)"].iter().any(|number| message.ends_with(number))
}

/// The text of a panic when it is one the code wrote or `std` formatted.
fn message_of(info: &PanicHookInfo<'_>) -> Option<String> {
    let payload = info.payload();
    payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|text| (*text).to_string()))
}

/// Ends the program as the signal of a closed pipe does. The default action of the signal is put back first, because Rust ignores it.
pub(crate) fn die_of_the_signal() {
    // Windows has no such signal, so there the program leaves with the same code at once.
    // SAFETY: `signal` and `raise` are called with the number of a signal, and nothing here reads memory that another thread writes.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        libc::raise(libc::SIGPIPE);
    }
    // The signal does not return; the code a shell gives a program that it ended is the one to leave by if it is held.
    std::process::exit(141);
}

/// Makes the panic of a print on a closed pipe end the program as the signal would. Every other panic goes to the hook that was there.
pub fn install() {
    install_with(die_of_the_signal);
}

/// `install`, with what is done at a closed pipe given: the tests give a note instead of an end.
pub(crate) fn install_with(at_closed_pipe: fn()) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| match message_of(info) {
        Some(message) if is_closed_pipe(&message) => at_closed_pipe(),
        _ => before(info),
    }));
}
