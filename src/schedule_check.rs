//! The free check of an Automation (`only_if`): a program that is run before a run that starts by itself, in the Automation's folder, on this computer. What it prints is its whole
//! answer: something means that there is something to do and the run goes on, nothing means that there is not, and no agent is woken for it, so no request is spent on a look at nothing.
//!
//! It is asked on the scheduler's thread, so it has a time (`PATIENCE`) after which it is ended with everything that it started, and the run fails. What it says is read from what it
//! prints and how it ended, never from a pane: it has no pane, no input and no terminal. What it printed is not given to the agent; the agent is asked its own prompt.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// How long a check may take. It is meant to be cheap, and the scheduler waits for it.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// How much of what it prints is read: the rest is let go by, so that a program that prints a lot is not held up by a full pipe.
const MOST_PRINTED: u64 = 64 * 1024;

/// How many characters of what a check said as an error are kept to tell why the run failed.
const MOST_SAID: usize = 160;

/// What a check came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    /// It printed something: there is something to do, and the run starts.
    Said,
    /// Same launch behaviour as Said, with an explicit finding outcome for history.
    Reported(bool),
    /// It printed nothing and ended without an error message: there is nothing to do, and nothing starts.
    Quiet,
    /// It could not be run, did not end in time, or ended with an error message and nothing printed: the run has failed, and this is why.
    Failed(String),
}

/// The first line of what a program said, cut to what a line of the history holds.
fn first_line(text: &str) -> Option<String> {
    text.lines().map(str::trim).find(|line| !line.is_empty()).map(|line| crate::graphemes::head(line, MOST_SAID).to_string())
}

/// What a check came to from what it printed (`out`), what it said as an error (`err`) and how it ended (`code`, none when a signal ended it).
///
/// Something printed is a yes, whatever the code: a program that tells a difference may end with 1, as `git diff --exit-code` does. Nothing printed is a no, except for a check that
/// could not run (the codes 126 and 127 of a shell that found no such program), one that says why it stopped (an error message, with nothing printed) and one that a signal ended: those
/// are failures, for a check that is only a typo would otherwise be quiet for ever. A program that ends with a code and neither prints nor says anything (`test -n "$x"`, `grep -q`) is a no.
pub fn verdict(out: &str, err: &str, code: Option<i32>) -> Checked {
    if !out.trim().is_empty() {
        // A regular line, partial output or a failed command cannot certify an outcome.
        if code == Some(0) && err.trim().is_empty() && out.len() < MOST_PRINTED as usize {
            if let Some(number) = out.trim().strip_prefix("CURSIO_FINDINGS=") {
                if number.bytes().all(|b| b.is_ascii_digit()) {
                    if let Ok(count) = number.parse::<u64>() {
                        return Checked::Reported(count > 0);
                    }
                }
            }
        }
        return Checked::Said;
    }
    match (code, first_line(err)) {
        (Some(0), _) => Checked::Quiet,
        (Some(126 | 127), Some(line)) => Checked::Failed(line),
        (Some(code @ (126 | 127)), None) => Checked::Failed(format!("it ended with code {code}")),
        (Some(_), Some(line)) => Checked::Failed(line),
        (Some(_), None) => Checked::Quiet,
        (None, Some(line)) => Checked::Failed(line),
        (None, None) => Checked::Failed("it was ended by a signal".to_string()),
    }
}

/// Reads what a pipe says, up to `MOST_PRINTED` bytes, and lets the rest go by.
fn read_of<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = (&mut pipe).take(MOST_PRINTED).read_to_end(&mut bytes);
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// Ends the group that a check was started as: asked to end first, a moment to go, and then with no asking. The leader is waited for, so that its number is not another's.
fn end_group(child: &mut Child, group: crate::os_process::Pid) {
    let _ = crate::os_process::terminate_group(group);
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = crate::os_process::kill_hard_group(group);
    // Where the group could not be ended (a leader that the system will not open), the program that leads it is: the one thing `std` can do.
    #[cfg(windows)]
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs `command` as the shell of a line that no person typed reads it (`os_shell::plain_shell`), in `cwd` when there is one, and says what it came to. It has no input and no terminal,
/// a session of its own so that all it starts is ended with it, and `within` to end in.
pub fn run(command: &str, cwd: Option<&Path>, within: Duration) -> Checked {
    if let Some(dir) = cwd
        && !dir.is_dir()
    {
        return Checked::Failed(format!("{} is not a folder", dir.display()));
    }
    let shell = crate::os_shell::plain_shell();
    let mut process = crate::os_exec::command(&shell);
    process.args(crate::os_shell::command_args(&shell));
    crate::os_shell::push_line(&mut process, &shell, &crate::limits::spelt_for(&shell, command));
    if let Some(dir) = cwd {
        process.current_dir(dir);
    }
    process.env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::os_process::lead_session(&mut process);
    let mut child = match process.spawn() {
        Ok(child) => child,
        Err(error) => return Checked::Failed(format!("cannot run {}: {}", shell.display(), crate::io_words::why_not_run(shell.display(), &error))),
    };
    let group = child.id() as crate::os_process::Pid;
    let out = read_of(child.stdout.take());
    let err = read_of(child.stderr.take());
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                end_group(&mut child, group);
                let _ = (out.join(), err.join());
                return Checked::Failed(format!("cannot wait for it: {}", crate::io_words::why(&error)));
            }
        }
        if began.elapsed() >= within {
            end_group(&mut child, group);
            let _ = (out.join(), err.join());
            return Checked::Failed(format!("it did not end in {}", crate::elapsed::span(within.as_secs().max(1))));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // Whatever it left running goes with it, which is also what lets the pipes close.
    let _ = crate::os_process::kill_hard_group(group);
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    verdict(&out, &err, status.code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_printed_decides_and_a_check_that_could_not_run_is_no_quiet_one() {
        let said = |text: &str| Checked::Failed(text.to_string());
        let table: [(&str, &str, Option<i32>, Checked); 12] = [
            ("3 open\n", "", Some(0), Checked::Said),
            ("  \n", "", Some(0), Checked::Quiet),
            ("", "", Some(0), Checked::Quiet),
            ("a difference\n", "", Some(1), Checked::Said),
            ("", "", Some(1), Checked::Quiet),
            ("", "a warning\n", Some(0), Checked::Quiet),
            ("", "\n  boom: no network\nmore\n", Some(1), said("boom: no network")),
            ("", "sh: nope: command not found\n", Some(127), said("sh: nope: command not found")),
            ("", "", Some(126), Checked::Failed("it ended with code 126".to_string())),
            ("", "", Some(127), Checked::Failed("it ended with code 127".to_string())),
            ("", "killed\n", None, said("killed")),
            ("x", "oops", None, Checked::Said),
        ];
        for (out, err, code, want) in table {
            assert_eq!(verdict(out, err, code), want, "{out:?} {err:?} {code:?}");
        }
        assert!(matches!(verdict("", "", None), Checked::Failed(_)), "a signal that ended it, with nothing said, is a failure");
        let long = "x".repeat(1000);
        let Checked::Failed(line) = verdict("", &long, Some(2)) else { panic!("an error message is a failure") };
        assert!(line.chars().count() <= MOST_SAID, "the line of the history is cut");
    }

    #[cfg(unix)]
    mod real {
        use super::*;

        const WITHIN: Duration = Duration::from_secs(20);

        fn folder(name: &str) -> std::path::PathBuf {
            let dir = std::env::temp_dir().join(format!("cursio-check-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir.canonicalize().unwrap()
        }

        #[test]
        fn a_program_is_run_and_what_it_prints_and_how_it_ends_are_read() {
            assert_eq!(run("echo 3 open", None, WITHIN), Checked::Said);
            assert_eq!(run("true", None, WITHIN), Checked::Quiet);
            assert_eq!(run("exit 3", None, WITHIN), Checked::Quiet, "a code with nothing said is a no");
            assert_eq!(run("echo no network >&2; exit 2", None, WITHIN), Checked::Failed("no network".to_string()));
            assert!(matches!(run("cursio_no_such_program_here", None, WITHIN), Checked::Failed(_)), "a program that is not there is a failure");
            assert_eq!(run("echo tells a difference; exit 1", None, WITHIN), Checked::Said);
        }

        #[test]
        fn it_runs_in_the_folder_of_the_automation_and_a_folder_that_is_not_there_is_a_failure() {
            let dir = folder("cwd");
            let line = format!("test \"$(pwd -P)\" = '{}' && echo here", dir.display());
            assert_eq!(run(&line, Some(&dir), WITHIN), Checked::Said);
            assert!(matches!(run("echo hi", Some(&dir.join("nowhere")), WITHIN), Checked::Failed(_)));
            let _ = std::fs::remove_dir_all(&dir);
        }

        #[test]
        fn one_that_does_not_end_is_ended_with_all_it_started_and_the_run_fails_in_time() {
            let began = Instant::now();
            let said = run("sleep 30 & sleep 30", None, Duration::from_millis(400));
            assert!(matches!(said, Checked::Failed(_)), "{said:?}");
            assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "it was ended at its time: {:?}", began.elapsed());
        }

        #[test]
        fn what_is_left_running_does_not_hold_the_answer_and_a_lot_of_output_does_not_stop_it() {
            let began = Instant::now();
            assert_eq!(run("sleep 30 & echo hi", None, WITHIN), Checked::Said, "the program ends, and what it left goes with it");
            assert_eq!(run("yes | head -c 400000", None, WITHIN), Checked::Said);
            assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(30)), "{:?}", began.elapsed());
        }
    }
}
