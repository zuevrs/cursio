//! The adapter's group is held to the program that started it on Windows too (b2484; `adapter_group.rs` is the same on a Unix, where the holder is a shell): a `cursio acp` that is
//! killed outright (`TerminateProcess`, which nothing of it answers) left its agent and what the agent had started running for ever, where a command of the client's terminal is held by
//! a job and goes with the program (`os_process::guard_group`). The adapter is held by that same job (`os_process::guard_group_gently`).
//!
//! The program that is killed is this test binary again, for ONE test (`the_program_that_is_killed`), as in `adapter_group.rs`. Its agent is `cmd`, which runs a `ping` of five minutes
//! under it as the shell of an agent's command is run: programs of the system and no real agent. Whatever happens to a test, what it made is ended (`Victim`), so that one that fails
//! leaves nothing running.

use super::*;
use crate::os_process::{self, Pid};
use crate::testkit::scratch::Scratch;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

/// Set in the process that the test below starts, and the folder that it works in.
const KILLED: &str = "CURSIO_TEST_ADAPTER_JOB_KILLED";
/// The whole path of the test that is the program that is killed, as the test binary is asked for it.
const THE_PROGRAM: &str = "acp::tests::adapter_job::the_program_that_is_killed";

fn slack() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(30))
}

/// Waits until `ready` says so, looking every 20 ms; a test that waits for what never comes fails with `what`.
fn within(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + slack();
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A file in `folder`, written whole by a rename so that nothing reads half of it.
fn put(folder: &Path, name: &str, text: &str) {
    let part = folder.join(format!("{name}.part"));
    std::fs::write(&part, text).expect("the file is written");
    std::fs::rename(&part, folder.join(name)).expect("and put in its place");
}

/// The number that the program that is killed said in `name`.
fn number_in(folder: &Path, name: &str) -> Pid {
    std::fs::read_to_string(folder.join(name)).expect("the program said it").trim().parse().expect("a number")
}

/// The number of the `ping` that runs under the adapter `adapter`, once there is one.
fn helper_of(adapter: Pid) -> Option<Pid> {
    crate::procinfo::descendants(adapter as u32).into_iter().map(|(pid, _)| pid as Pid).find(|pid| crate::procinfo::comm_of(*pid).as_deref() == Some("ping"))
}

/// The program that is killed and what it leaves, ended whatever happens to the test.
struct Victim {
    program: Child,
    /// The number of the adapter and of the helper it started, and 0 once they are gone: their numbers are nobody's then, and what ends them again would end whoever is given them next.
    adapter: Pid,
    helper: Pid,
    folder: Scratch,
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
        if self.adapter > 0 {
            let _ = os_process::kill_hard_group(self.adapter);
        }
    }
}

/// This test binary started again for `the_program_that_is_killed`, waited for until it has said that its adapter and the helper of the adapter are up.
fn victim() -> Victim {
    let folder = Scratch::new("adapter-job");
    folder.create();
    let said = std::fs::File::create(folder.path().join("said")).expect("a file for what it says");
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", THE_PROGRAM, "--nocapture", "--test-threads=1"])
        .env(KILLED, folder.path())
        .stdin(Stdio::null())
        .stdout(said.try_clone().expect("the file is shared"))
        .stderr(said);
    let program = crate::catalogue::spawn_until(&mut command, Instant::now() + slack()).expect("this test binary starts again");
    let mut victim = Victim { program, adapter: 0, helper: 0, folder };
    let last = victim.folder.path().join("helper");
    let deadline = Instant::now() + slack();
    while !last.exists() {
        if let Ok(Some(ended)) = victim.program.try_wait() {
            let said = std::fs::read_to_string(victim.folder.path().join("said")).unwrap_or_default();
            panic!("the program that is to be killed ended by itself ({ended:?}): {said}");
        }
        assert!(Instant::now() < deadline, "the program that is to be killed has not started its adapter and the helper of it");
        std::thread::sleep(Duration::from_millis(20));
    }
    victim.adapter = number_in(victim.folder.path(), "adapter");
    victim.helper = number_in(victim.folder.path(), "helper");
    victim
}

/// How long after `began` the group is gone, looking every 20 ms: none where it is there when `limit` is over.
fn gone_after(group: Pid, began: Instant, limit: Duration) -> Option<Duration> {
    let until = began + limit;
    loop {
        if !os_process::is_group_alive(group) {
            return Some(began.elapsed());
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The program that is killed. Run as a test of its own it does nothing; the test below starts this binary again for it, with `KILLED` set. It starts an adapter as a Thread does
/// (`cli::start_agent`), says the number of it and then of the `ping` that it started in files, the helper last, and waits for as long as the test that started it takes to kill it.
/// What it holds is kept to the end of the function, so that nothing is let go of before it is killed.
#[test]
fn the_program_that_is_killed() {
    let Some(folder) = std::env::var_os(KILLED).map(PathBuf::from) else {
        return;
    };
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let command = ["cmd.exe", "/d", "/c", "ping -n 301 127.0.0.1 > nul"].map(String::from).to_vec();
    let agent = cli::start_agent(&command, &folder, &tx, &backlog).expect("the adapter starts");
    put(&folder, "adapter", &agent.pid.to_string());
    within("the adapter has started its helper", || helper_of(agent.pid).is_some());
    put(&folder, "helper", &helper_of(agent.pid).expect("it was there a moment ago").to_string());
    std::thread::sleep(Duration::from_secs(120));
    drop((agent, rx));
}

/// Nothing of an adapter is left after the program that started it is killed outright: the adapter and the helper that it started are in the job that the program holds, and the system
/// ends every program of a job when the last handle of it is closed, which is when the program that has it is gone, however it went.
#[test]
fn nothing_of_an_adapter_is_left_after_the_program_that_started_it_is_killed_outright() {
    let mut victim = victim();
    let (adapter, helper) = (victim.adapter, victim.helper);
    assert!(os_process::is_group_alive(adapter), "the adapter runs");
    assert!(os_process::exists(helper), "and so does the helper that it started");

    // Killed outright: nothing of it runs after this, so what ends the adapter is not in it.
    let began = Instant::now();
    victim.program.kill().expect("it is killed");
    let ended = victim.program.wait().expect("and waited for");
    assert_eq!(ended.code(), Some(1), "it was ended by `TerminateProcess` and did not end by itself: {ended:?}");

    let took = gone_after(adapter, began, crate::testkit::slack_for(Duration::from_secs(5)))
        .unwrap_or_else(|| panic!("the adapter's group was still running 5 s after the program that started it was killed outright"));
    assert!(!os_process::exists(helper), "the helper of the adapter was still running when its adapter was gone");
    println!("the adapter and its helper were gone {took:?} after the program that started them was killed outright");
    // They are gone, and their numbers are nobody's.
    victim.adapter = 0;
    victim.helper = 0;
}
