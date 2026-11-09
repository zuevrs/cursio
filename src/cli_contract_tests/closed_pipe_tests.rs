//! The closed pipe (check 6 of the audit): `cursio ... | head -1` ends quietly, as the commands of a shell do. Before the mend the
//! write that met the closed pipe was a panic, `failed printing to stdout: Broken pipe (os error 32)`, and the code 101, for 194 of the
//! 293 runs of the matrix (the rest print nothing). What the real binary does at a real pipe is `e2e/cli_contract_gui.sh`.

use crate::closed_pipe::install_with;
#[cfg(unix)]
use crate::closed_pipe::is_closed_pipe;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(unix)]
fn said_by_std(label: &str, error: std::io::Error) -> String {
    format!("failed printing to {label}: {error}")
}

#[cfg(unix)]
#[test]
fn the_panic_that_a_print_on_a_closed_pipe_makes_is_known_by_its_words() {
    assert!(is_closed_pipe(&said_by_std("stdout", std::io::Error::from_raw_os_error(libc::EPIPE))));
    assert!(is_closed_pipe(&said_by_std("stderr", std::io::Error::from_raw_os_error(libc::EPIPE))));
}

#[cfg(unix)]
#[test]
fn a_print_that_failed_for_another_reason_keeps_its_panic() {
    assert!(!is_closed_pipe(&said_by_std("stdout", std::io::Error::from_raw_os_error(libc::ENOSPC))), "a full disk is a fault to be told");
    // Not a print at all, even where the words are near.
    for other in ["", "Broken pipe", "called `Result::unwrap()` on an `Err` value: Broken pipe (os error 32)", "failed printing to a file: Broken pipe"] {
        assert!(!is_closed_pipe(other), "{other:?}");
    }
}

static ENDED: AtomicBool = AtomicBool::new(false);

fn note_the_end() {
    ENDED.store(true, Ordering::SeqCst);
}

#[test]
fn the_hook_ends_the_program_for_a_closed_pipe_and_leaves_every_other_panic_to_the_hook_that_was_there() {
    let kept = std::panic::take_hook();
    install_with(note_the_end);
    let closed = std::panic::catch_unwind(|| panic!("failed printing to stdout: Broken pipe (os error 32)"));
    let ended_at_closed_pipe = ENDED.swap(false, Ordering::SeqCst);
    let other = std::panic::catch_unwind(|| panic!("an ordinary fault"));
    let ended_at_other = ENDED.load(Ordering::SeqCst);
    std::panic::set_hook(kept);
    assert!(closed.is_err() && other.is_err());
    assert!(ended_at_closed_pipe, "the hook did nothing at a closed pipe");
    assert!(!ended_at_other, "an ordinary panic ended the program as a closed pipe does");
}
