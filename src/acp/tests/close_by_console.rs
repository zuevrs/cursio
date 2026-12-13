//! What a close of a Thread says to its agent where there is no signal to say it from (`acp/close_cancel.rs`; `close_says_stop.rs` is the same for a Unix's hang-up). A pane of Windows is a pseudo-console, and the way to hang
//! it up is to close that console (`WinPtyHandle::close`), which tells the programs on it that their window is gone (`CTRL_CLOSE_EVENT`) and gives them a few seconds. A program that holds a Thread with a turn at work, for
//! an agent whose own Stop is what ends its commands, says the line of a Stop to it first and gives it the moment (`closing::WAIT`) before the program ends and the agent with it. What is proved, with stand-ins
//! and no real agent: the end of the loop says the Stop to the agent and waits a bounded moment, and for a Thread with nothing to say waits for nothing (on every system), and, on Windows, a console that is closed under a
//! program with a turn at work makes it say the Stop at once and wait the moment, and one with no turn at work ends as it always did. The program that is closed is THIS test binary started again on a console of its own, as
//! `os_conpty`'s tests start theirs, and the agent is this test binary started again too, a program that writes each line it is told to `frames`. Each is told what it is by a file in the folder it is started in, so that nothing
//! of the process that starts it has to be changed.

use super::*;
use crate::acp::close_cancel as closing;
use crate::os_process::{self, Pid};
use crate::testkit::scratch::Scratch;
use std::io::{BufRead as _, Write as _};
use std::sync::Arc;

/// What a close says first: the line of a Stop, as the engine writes it for the session `s1` of these Threads.
const CANCEL: &str = r#"{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"s1"}}"#;
/// The file whose being in the folder of this test binary makes it the stand-in agent.
const AGENT_MARK: &str = "stand-in-agent";
/// The file whose being in the folder of this test binary makes it the program that is closed; what it says is `turn` for a Thread with a turn at work whose agent is told the Stop first, `quiet` for one with none.
#[cfg(windows)]
const PROGRAM_MARK: &str = "program-to-close";
/// The whole path of the test that is the program that is closed, and of the one that is the agent, as the test binary is asked for them.
#[cfg(windows)]
const THE_PROGRAM: &str = "acp::tests::close_by_console::the_program_whose_console_is_closed";
const THE_STAND_IN: &str = "acp::tests::close_by_console::the_stand_in_agent";

fn slack() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(10))
}

/// Waits until `ready` says so, looking every 10 ms; a test that waits for what never comes fails with `what`.
fn within(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + slack();
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A file in `folder`, written whole by a rename so that nothing reads half of it.
fn put(folder: &Path, name: &str, text: &str) {
    let part = folder.join(format!("{name}.part"));
    std::fs::write(&part, text).expect("the file is written");
    std::fs::rename(&part, folder.join(name)).expect("and put in its place");
}

/// What the stand-in has written to `frames` so far, a line each, in the order that each came.
fn frames(folder: &Path) -> Vec<String> {
    std::fs::read_to_string(folder.join("frames")).unwrap_or_default().lines().map(str::to_string).collect()
}

/// The folder that this test binary was started in where the file `mark` is in it: the one that makes it a program that a test started again, and none where it is not (an ordinary run of the tests).
fn started_for(mark: &str) -> Option<PathBuf> {
    std::env::current_dir().ok().filter(|folder| folder.join(mark).exists())
}

/// Not a test of its own: where this test binary is started again as the agent (its folder has `AGENT_MARK`) it says its number, writes every line it is told to `frames` as it comes, and, when its input is over, goes on
/// until it is ended, as an agent does that does not end with its input. Everywhere else it has nothing to do.
#[test]
fn the_stand_in_agent() {
    let Some(folder) = started_for(AGENT_MARK) else {
        return;
    };
    put(&folder, "adapter.pid", &format!("{}\n", std::process::id()));
    let mut told = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("frames")).expect("the file for what it is told");
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        writeln!(told, "{line}").expect("a line is kept");
        told.flush().expect("and flushed");
    }
    std::thread::sleep(Duration::from_secs(120));
}

/// The stand-in agent in `folder`, started as the Thread's agent is.
fn start_the_stand_in(folder: &Path) -> (cli::Agent, mpsc::Receiver<Ev>) {
    std::fs::write(folder.join(AGENT_MARK), "").expect("the mark of the agent");
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let exe = std::env::current_exe().expect("the test binary");
    let command = vec![exe.display().to_string(), "--exact".to_string(), THE_STAND_IN.to_string(), "--nocapture".to_string(), "--test-threads=1".to_string()];
    let agent = cli::start_agent(&command, folder, &tx, &backlog).expect("the stand-in starts");
    (agent, rx)
}

/// Ends the group of the stand-in, if it is still there, whatever happens to the test: the stand-in goes on until it is ended, and does not end with its input.
struct EndsGroup(Pid);

impl Drop for EndsGroup {
    fn drop(&mut self) {
        if os_process::is_group_alive(self.0) {
            let _ = os_process::kill_hard_group(self.0);
        }
    }
}

/// The end of the loop with a turn at work says the Stop to the agent and gives it the moment before it is let go of, and with nothing to say it waits for nothing: what `cursio acp` does when the keyboard goes away or a second
/// Ctrl-C leaves.
#[test]
fn the_end_of_the_loop_says_the_stop_to_the_agent_and_waits_a_moment_and_with_nothing_to_say_waits_for_nothing() {
    let folder = Scratch::new("close-cancel-loop");
    folder.create();
    let (agent, _rx) = start_the_stand_in(folder.path());
    let _ends = EndsGroup(agent.pid);
    within("the stand-in is up", || folder.path().join("adapter.pid").exists());
    let began = Instant::now();
    closing::say_at_end(&agent.to, None);
    assert!(began.elapsed() < crate::testkit::slack_below(closing::WAIT / 2, closing::WAIT), "a Thread with nothing to say waited {:?}", began.elapsed());
    assert!(frames(folder.path()).is_empty(), "{:?}", frames(folder.path()));
    let began = Instant::now();
    closing::say_at_end(&agent.to, Some(CANCEL.to_string()));
    assert!(began.elapsed() >= closing::WAIT, "the agent was given {:?} to end its commands", began.elapsed());
    within("the stand-in has been told to stop", || frames(folder.path()).first().map(String::as_str) == Some(CANCEL));
    assert_eq!(frames(folder.path()), [CANCEL], "the first thing it was told is the Stop, and it was told nothing else");
    agent.retire();
}

/// Not a test of its own: where this test binary is started again as the program that is closed (its folder has `PROGRAM_MARK`) it starts the stand-in agent, keeps for the handler what the loop of `cursio acp` keeps after
/// a step of the engine (`close_cancel::keep`: the line of a Stop for `turn`, nothing for `quiet`), says that it is ready, last, and waits for as long as the test that started it takes to close its console. Everywhere else it
/// has nothing to do.
#[cfg(windows)]
#[test]
fn the_program_whose_console_is_closed() {
    let Some(folder) = started_for(PROGRAM_MARK) else {
        return;
    };
    let state = std::fs::read_to_string(folder.join(PROGRAM_MARK)).unwrap_or_default();
    let (agent, _rx) = start_the_stand_in(&folder);
    within("the stand-in is up", || folder.join("adapter.pid").exists());
    cli::AGENT.store(agent.pid, std::sync::atomic::Ordering::Relaxed);
    let line = (state.trim() == "turn").then(|| CANCEL.to_string());
    closing::keep(Some(&agent), line);
    put(&folder, "ready", "1\n");
    std::thread::sleep(Duration::from_secs(120));
    drop(agent);
}

#[cfg(windows)]
mod console {
    use super::*;
    use crate::os_conpty::{Process, WinPtyHandle, spawn};

    /// The program that is closed, its console, and the folder that they worked in, whatever happens to the test: the console's job ends what the program started (the stand-in agent) when the console is let go of.
    pub(super) struct Victim {
        pub(super) process: Process,
        pub(super) console: WinPtyHandle,
        pub(super) folder: Scratch,
    }

    impl Drop for Victim {
        fn drop(&mut self) {
            self.console.kill();
        }
    }

    /// What the program has printed on its console so far, for the words of a failure.
    fn printed(console: &WinPtyHandle) -> String {
        let mut text = Vec::new();
        let mut buffer = [0_u8; 4096];
        while let Some(read) = console.read_timeout(&mut buffer, 20).filter(|read| *read > 0) {
            text.extend_from_slice(&buffer[..read]);
        }
        String::from_utf8_lossy(&text).into_owned()
    }

    /// This test binary started again for `the_program_whose_console_is_closed` in `state`, on a console of its own, and waited for until it is ready.
    pub(super) fn victim(state: &str) -> Victim {
        let folder = Scratch::new("close-console");
        folder.create();
        std::fs::write(folder.path().join(PROGRAM_MARK), state).expect("the mark of the program");
        let environment: Vec<_> = std::env::vars_os().collect();
        let exe = std::env::current_exe().expect("the test binary");
        let arguments: Vec<String> = ["--exact", THE_PROGRAM, "--nocapture", "--test-threads=1"].iter().map(|word| (*word).to_string()).collect();
        let (process, console) = spawn(&exe.display().to_string(), &arguments, Some(folder.path()), &environment, 100, 30).expect("a console and this test binary on it");
        let mut victim = Victim { process, console, folder };
        let deadline = Instant::now() + slack();
        while !victim.folder.path().join("ready").exists() {
            if let Ok(Some(ended)) = victim.process.try_wait() {
                panic!("{state}: the program whose console is to be closed ended by itself ({ended:?}): {}", printed(&victim.console));
            }
            assert!(Instant::now() < deadline, "{state}: the program whose console is to be closed has not made what it holds: {}", printed(&victim.console));
            std::thread::sleep(Duration::from_millis(20));
        }
        victim
    }

    /// Closes the console of the program, as the server does for a pane that is closed, and says when each thing came, looking every 5 ms until the program has ended: the time since the close of the line of a Stop, none
    /// where it did not come, and of the end of the program.
    pub(super) fn closed(victim: &mut Victim) -> (Option<Duration>, Duration) {
        let folder = victim.folder.path().to_path_buf();
        let began = Instant::now();
        victim.console.close();
        let (mut said, mut over) = (None, None);
        let deadline = began + slack();
        while over.is_none() {
            assert!(Instant::now() < deadline, "the program whose console was closed was still running {:?} after it: {:?} {}", slack(), frames(&folder), printed(&victim.console));
            if said.is_none() && frames(&folder).iter().any(|frame| frame == CANCEL) {
                said = Some(began.elapsed());
            }
            if victim.process.try_wait().expect("it can be waited for").is_some() {
                over = Some(began.elapsed());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (said, over.expect("it ended"))
    }
}

/// A Thread that is closed with a turn at work, for an agent that is told the Stop first: the program says the Stop to the agent at once, gives it the moment (`closing::WAIT`) before it ends, and the agent is told nothing else.
#[cfg(windows)]
#[test]
fn a_closed_console_with_a_turn_at_work_says_the_stop_first_and_gives_the_agent_a_moment_before_the_program_ends() {
    let mut victim = console::victim("turn");
    let (said, over) = console::closed(&mut victim);
    let said = said.expect("the Stop was said to the agent");
    assert_eq!(frames(victim.folder.path()), [CANCEL], "the Stop, and nothing else");
    assert!(said < crate::testkit::slack_for(Duration::from_secs(2)), "the Stop was said at once, not at the end of the moment: {said:?}");
    assert!(over >= said + closing::WAIT - Duration::from_millis(300), "the program ended {over:?} after the close, and the Stop was said {said:?} after it: the agent is given {:?}", closing::WAIT);
    assert!(over <= crate::testkit::slack_for(closing::WAIT + Duration::from_secs(4)), "the program took {over:?} to end");
}

/// A Thread with no turn at work is closed as it always was: nothing is said, and nothing is waited for.
#[cfg(windows)]
#[test]
fn a_closed_console_with_no_turn_at_work_says_nothing_and_waits_for_nothing() {
    let mut victim = console::victim("quiet");
    let (said, over) = console::closed(&mut victim);
    assert_eq!(said, None, "{:?}", frames(victim.folder.path()));
    assert!(over < crate::testkit::slack_below(closing::WAIT, closing::WAIT * 2), "the program took {over:?} to end: a quiet Thread waited for what it had no word to say");
    assert!(frames(victim.folder.path()).is_empty(), "{:?}", frames(victim.folder.path()));
}
