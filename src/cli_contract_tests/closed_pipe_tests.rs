//! The closed pipe (check 6 of the audit): `cursio ... | head -1` ends quietly, as the commands of a shell do. Before the mend the
//! write that met the closed pipe was a panic, `failed printing to stdout: Broken pipe (os error 32)`, and the code 101, for 194 of the
//! 293 runs of the matrix (the rest print nothing). What the real binary does at a real pipe is `e2e/cli_contract_gui.sh`.

use crate::closed_pipe::{install_with, is_closed_pipe};
use std::io::{BufRead as _, Write as _};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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

// ---- the second pass (`night_cli_contract`, Windows): what a closed pipe is, where `Broken pipe` is not a word of the system ----

/// What a write to a pipe whose reader has gone is answered with on this system: `EPIPE` on a Unix, and on Windows `ERROR_NO_DATA` (232, `the pipe is being closed`:
/// the reader closed its end first, which `| more` and `q`, or `| head -1` of Git Bash, do) and `ERROR_BROKEN_PIPE` (109, `the pipe has been ended`).
fn closed_pipe_numbers() -> &'static [i32] {
    if cfg!(windows) { &[232, 109] } else { &[libc::EPIPE] }
}

/// Windows has no `Broken pipe`: it says `The pipe is being closed. (os error 232)` in the language of the person's system (`Идет закрытие канала.` on a Russian one),
/// so before the mend `cursio --help | more` and `q` ended in a panic with those words over a backtrace hint, and the code 101, which a script reads as a fault of Cursio.
/// The number ends the words in every language, and it is what is read where the system is Windows.
#[test]
fn the_panic_that_a_print_on_a_closed_pipe_makes_is_known_by_the_number_that_the_system_ends_its_words_with() {
    for number in closed_pipe_numbers() {
        for label in ["stdout", "stderr"] {
            let said = said_by_std(label, std::io::Error::from_raw_os_error(*number));
            assert!(is_closed_pipe(&said), "{said}");
        }
    }
}

/// Windows only: its faults have numbers that the words end with, and the two of a closed pipe are told from the rest by them. A Unix knows `Broken pipe` alone (the test
/// above has its number), and the words of its other faults end in no number.
#[cfg(windows)]
#[test]
fn a_print_that_failed_on_windows_for_another_reason_keeps_its_panic() {
    // A full disk (112), access denied (5), a file that a program holds (32): faults to be told, whatever the words.
    for number in [112, 5, 32] {
        let said = said_by_std("stdout", std::io::Error::from_raw_os_error(number));
        assert!(!is_closed_pipe(&said), "{said}");
    }
    // The number of a closed pipe is no closed pipe where the words are not those of a print.
    for other in ["(os error 232)", "failed printing to a file: Идет закрытие канала. (os error 232)", "cannot write x: the pipe is being closed (os error 232)"] {
        assert!(!is_closed_pipe(other), "{other:?}");
    }
}

/// Set in the child that prints to a reader that is gone.
const PRINTER: &str = "CURSIO_TEST_CLOSED_PIPE_PRINTER";
const PRINTER_TEST: &str = "cli_contract_tests::closed_pipe_tests::a_child_prints_to_its_reader_when_the_test_that_started_it_asks";

/// What a child that is this test program does when the test that started it says so (`PRINTER`): it takes the hook as `main` does, says that it is ready, waits for
/// a line on its input (the reader of its output has gone by then) and prints. It does nothing in a plain run of the tests.
#[test]
fn a_child_prints_to_its_reader_when_the_test_that_started_it_asks() {
    if std::env::var_os(PRINTER).is_none() {
        return;
    }
    crate::closed_pipe::install();
    println!("READY");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    println!("said to a reader that is not there");
    // Not reached when the hook ended the program at the closed pipe, as it must.
    std::process::exit(86);
}

/// A child that is ended, and waited for, when this is dropped, so that a test that fails leaves no program behind it.
struct Held(std::process::Child);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The whole of it, at a real pipe: a program that prints after the reader of its output has gone leaves as the signal of a closed pipe leaves it (the code 141 on
/// Windows, which has no signal; the signal itself on a Unix), and not by the panic of the print (the code 101) or by reaching the end of what it was doing.
#[test]
fn a_program_that_prints_after_its_reader_has_gone_ends_quietly_as_a_closed_pipe_does() {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", PRINTER_TEST, "--nocapture", "--test-threads=1"]).env(PRINTER, "1");
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = Held(command.spawn().expect("this test program starts again"));
    let mut reader = std::io::BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0, "the child ended before it said that it is ready");
        if line.trim_end().ends_with("READY") {
            break;
        }
    }
    // The reader goes, as `head -1` does, and then the child is told to print.
    drop(reader);
    let mut input = child.0.stdin.take().unwrap();
    input.write_all(b"go\n").unwrap();
    drop(input);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < until, "the child did not end in 30 seconds");
        std::thread::sleep(Duration::from_millis(25));
    };
    #[cfg(windows)]
    assert_eq!(status.code(), Some(141), "{status:?}");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        assert_eq!(status.signal(), Some(libc::SIGPIPE), "{status:?}");
    }
}
