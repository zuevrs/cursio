//! A command of the client's terminal does not outlive a `cursio acp` that is killed outright (b798, `fix195` t4). The commands end with the Thread when the
//! program ends by itself (`Terminals::drop`) and when a signal that it can handle ends it (`end_all_from_signal`), but nothing runs in a program after
//! SIGKILL, and each command, a group of its own, was left running for ever. Each is now held by a program of its own that ends the group when the program
//! that started it is gone, however it went (`os_process::guard_group`): this is what the engine does with it.
//!
//! The program that is killed is this test binary again, for ONE test (`the_program_that_is_killed`), which holds a Thread with a command of its own: a loop of
//! `sh` that adds a line to a file every second. No agent runs: the agent's side is the lines that the test hears, as in `client_terminal.rs`. Whatever
//! happens to the test, a guard's `Drop` ends the program and the command, so a test that fails leaves nothing running.

#[cfg(unix)]
use super::client_terminal::Run;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::os_process;
#[cfg(unix)]
use crate::os_process::Pid;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::process::Child;
#[cfg(unix)]
use std::process::{Command, Stdio};

/// Set in the process that the test below starts, and the folder that it works in.
#[cfg(unix)]
const KILLED: &str = "CURSIO_TEST_TERMINAL_KILLED";
/// The whole path of the test that is the program that is killed, as the test binary is asked for it.
#[cfg(unix)]
const THE_PROGRAM: &str = "acp::tests::client_terminal_orphan::the_program_that_is_killed";

#[cfg(unix)]
fn slack() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(10))
}

/// Waits until `ready` says so, looking every 20 ms; a test that waits for what never comes fails with `what`.
#[cfg(unix)]
fn within(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + slack();
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The program that is killed and the group of its command, ended whatever happens to the test.
#[cfg(unix)]
struct Held {
    program: Child,
    group: Option<Pid>,
}

#[cfg(unix)]
impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
        if let Some(group) = self.group {
            let _ = os_process::kill_hard_group(group);
        }
    }
}

/// The command: a loop that adds a line to `file` once a second, for as long as it runs.
#[cfg(unix)]
fn loop_into(file: &Path) -> String {
    format!("while :; do echo tick >> '{}'; sleep 1; done", file.display())
}

/// The program that is killed. Run as a test of its own it does nothing; the test below starts this binary again for it, with `KILLED` set: it makes a Thread
/// that runs the loop through the terminal of the client, says the number of the loop's group in a file (by a rename, so that it is never read half
/// written) and then waits, for as long as the test that started it takes to kill it.
#[cfg(unix)]
#[test]
fn the_program_that_is_killed() {
    let Some(folder) = std::env::var_os(KILLED).map(PathBuf::from) else {
        return;
    };
    let mut run = Run::new();
    let script = loop_into(&folder.join("ticks"));
    run.make("sh", &["-c", script.as_str()]);
    let group = run.talk.engine.terminal_groups()[0];
    std::fs::write(folder.join("group.part"), group.to_string()).expect("the number of the group is written");
    std::fs::rename(folder.join("group.part"), folder.join("group")).expect("and put in its place");
    std::thread::sleep(Duration::from_secs(120));
}

#[cfg(unix)]
#[test]
fn a_command_of_the_client_terminal_does_not_outlive_the_program_that_was_killed_outright_and_the_file_stops_growing() {
    let folder = Scratch::new("client-terminal-killed");
    folder.create();
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", THE_PROGRAM, "--nocapture", "--test-threads=1"])
        .env(KILLED, folder.path())
        .env("TMPDIR", folder.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let program = crate::catalogue::spawn_until(&mut command, Instant::now() + slack()).expect("this test binary starts again");
    let mut held = Held { program, group: None };
    let (group_file, ticks) = (folder.path().join("group"), folder.path().join("ticks"));
    within("the program that is to be killed has made its command", || group_file.exists());
    let group: Pid = std::fs::read_to_string(&group_file).expect("the number of the group").trim().parse().expect("a number");
    held.group = Some(group);
    let lines = || std::fs::read_to_string(&ticks).map_or(0, |text| text.lines().count());
    within("the command writes its lines", || lines() >= 2);
    assert!(os_process::is_group_alive(group), "the command runs");

    // Killed outright: nothing of it runs after this, so what ends the command is not in it.
    held.program.kill().expect("it is killed");
    let ended = held.program.wait().expect("and waited for");
    assert_eq!(os_process::signal_of(&ended), Some(libc::SIGKILL), "{ended:?}");

    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    while Instant::now() < by && os_process::is_group_alive(group) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!os_process::is_group_alive(group), "the command was still running 3 s after the program was killed");
    let then = lines();
    std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(1500)));
    assert_eq!(lines(), then, "the file went on growing: the command is not ended");
    // It is gone, and its number is nobody's: a guard that signals it again would signal whoever is given it next.
    held.group = None;
}

#[cfg(unix)]
#[test]
fn a_command_that_ends_by_itself_leaves_no_guard_in_its_group_and_one_that_is_asked_to_end_ends_with_it() {
    let mut run = Run::new();
    let short = run.make("sh", &["-c", "sleep 1"]);
    let groups = run.talk.engine.terminal_groups();
    assert_eq!(groups.len(), 1, "{groups:?}");
    run.call("terminal/wait_for_exit", json!({"terminalId": short}));
    // The leader is over and its number is nobody's: the guard that held it is let go of, so no program of that group is left.
    within("nobody is left in the group of a command that ended", || !os_process::is_group_alive(groups[0]));
    let running = run.make("sh", &["-c", "sleep 30"]);
    let group = run.talk.engine.terminal_groups()[0];
    assert!(os_process::is_group_alive(group));
    run.call("terminal/release", json!({"terminalId": running}));
    within("a command that is released ends, and its guard with it", || !os_process::is_group_alive(group));
}
