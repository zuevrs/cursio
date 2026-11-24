//! A gentler end of an agent (`build137_agents_end_run_reset` t1, I02 of `research31c`): the agent's input is closed and it is given time to end
//! alone, then the agent alone is asked to end, and only then what it started. MonoCode found that a signal to the whole group at once signed its
//! Claude Code out: the agent saves its login or its state when its input ends, and the signal stops the child that does the saving.

use super::*;
#[cfg(unix)]
use crate::os_process;
#[cfg(unix)]
use std::path::{Path, PathBuf};

/// A file of this test's own in the temporary folder, gone if an earlier run left it.
#[cfg(unix)]
fn scratch(test: &str, name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-gentle-end-{}-{test}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

/// The shell, given `script`, run as an agent is, with its group of its own.
#[cfg(unix)]
fn stand_in(script: &str) -> (cli::Agent, mpsc::Receiver<Ev>) {
    let (tx, rx) = mpsc::channel();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let command = vec!["sh".to_string(), "-c".to_string(), script.to_string()];
    let agent = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog).expect("the stand-in starts");
    (agent, rx)
}

/// Waits for the stand-in to say that it is ready: its traps are in place, so that a signal is not what it meets before them.
#[cfg(unix)]
fn wait_ready(rx: &mpsc::Receiver<Ev>) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    loop {
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Ev::Noise(line)) if line.trim() == "ready" => return,
            Ok(_) => {}
            Err(_) => panic!("the stand-in did not say that it was ready"),
        }
    }
}

/// What a file says, or nothing where there is none.
#[cfg(unix)]
fn said_in(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// An agent that saves what it holds when its input ends, and that dies of the first request it gets, has saved when `end_group` is over: its input
/// is closed first and it is given the time. Before, the whole group was asked at once and the file was never written.
#[cfg(unix)]
#[test]
fn an_agent_that_saves_when_its_input_ends_has_saved_when_it_is_ended() {
    let saved = scratch("saves", "saved");
    let script = format!("echo ready; while IFS= read -r line; do :; done; sleep 0.2; echo saved > '{}'", saved.display());
    let (agent, rx) = stand_in(&script);
    wait_ready(&rx);
    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    let said = said_in(&saved);
    let _ = std::fs::remove_file(&saved);
    assert_eq!(said, "saved\n", "the agent was ended before its input could end it");
}

/// An agent that ends when its input ends is never asked to: the request is a way to end one that does not, and the stand-in writes a file if it
/// ever meets one.
#[cfg(unix)]
#[test]
fn an_agent_that_ends_when_its_input_ends_is_not_asked_to_end() {
    let asked = scratch("not-asked", "asked");
    let script = format!("trap 'echo asked > \"{}\"' TERM; echo ready; while IFS= read -r line; do :; done", asked.display());
    let (agent, rx) = stand_in(&script);
    wait_ready(&rx);
    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    let said = said_in(&asked);
    let _ = std::fs::remove_file(&asked);
    assert_eq!(said, "", "an agent that had ended at the end of its input was asked to end");
}

/// The agent alone is asked first, and what it started is asked only when the agent is gone: a child that dies of the request is not told while its
/// agent still needs it. The stand-in ignores its input; its child is told by the file it writes, and the agent says, a moment after it was asked,
/// whether the child had been asked before it.
#[cfg(unix)]
#[test]
fn the_agent_alone_is_asked_to_end_before_what_it_started() {
    let (up, child_asked, verdict) = (scratch("order", "up"), scratch("order", "child"), scratch("order", "verdict"));
    let script = format!(
        "( trap 'echo asked > \"{child}\"; exit 0' TERM; echo up > \"{up}\"; while :; do sleep 0.05; done ) & \
         while [ ! -e \"{up}\" ]; do sleep 0.02; done; \
         trap 'sleep 0.3; if [ -e \"{child}\" ]; then echo child_first > \"{verdict}\"; else echo leader_first > \"{verdict}\"; fi; exit 0' TERM; \
         echo ready; while :; do sleep 0.05; done",
        child = child_asked.display(),
        up = up.display(),
        verdict = verdict.display(),
    );
    let (agent, rx) = stand_in(&script);
    wait_ready(&rx);
    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    // What is held is the ORDER of the requests, not how long each step is given: the agent answers its request after a pause and a few programs of a shell, which a machine that is busy
    // makes longer than the two seconds that an agent is given, and the group was then asked while the agent was still looking whether it had been (`child_first`). The steps that wait for
    // a state are given deadlines that are a hang and not a stall, and the end is over when the group is gone, as soon as that is so. The stand-in ignores its input, so the first has nothing to wait for.
    let times = cli::EndTimes { alone: Duration::from_millis(300), leader: crate::testkit::slack_for(Duration::from_secs(20)), group: crate::testkit::slack_for(Duration::from_secs(20)) };
    cli::end_group_within(pid, &rx, times);
    let (verdict_said, child_said) = (said_in(&verdict), said_in(&child_asked));
    for path in [&up, &child_asked, &verdict] {
        let _ = std::fs::remove_file(path);
    }
    assert_eq!(verdict_said, "leader_first\n", "the group was asked with the agent, or before it");
    assert_eq!(child_said, "asked\n", "what the agent started was asked when the agent was gone");
}

/// What an agent that will not end is given, step by step, and what the end takes at the most: 1.5 s for its input to end it, 2 s for the request to
/// the agent alone, 1 s for the request to its group, and then it is killed. A window that ends a Thread may wait 4.5 s for an agent that hangs,
/// where it waited 1 s before.
#[test]
fn an_agent_that_will_not_end_is_given_four_and_a_half_seconds_at_the_most() {
    assert_eq!(cli::END_TIMES.alone, Duration::from_millis(1500));
    assert_eq!(cli::END_TIMES.leader, Duration::from_secs(2));
    assert_eq!(cli::END_TIMES.group, Duration::from_secs(1));
    assert_eq!(cli::END_TIMES.total(), Duration::from_millis(4500));
}

/// An agent that ignores its input and every request is given each of the three times in turn and is killed at the end of the last: the group is gone
/// then, whatever it ignored, and the end took what the three come to and no more. Shorter times than the real ones, which a test of the order of the
/// steps does not need to wait for.
#[cfg(unix)]
#[test]
fn an_agent_that_ignores_everything_is_given_each_time_in_turn_and_is_gone_after_the_last() {
    let times = cli::EndTimes { alone: Duration::from_millis(300), leader: Duration::from_millis(400), group: Duration::from_millis(300) };
    // The shell ignores the request, and so does what it starts (a program inherits what is ignored): only the kill ends this.
    let (agent, rx) = stand_in("trap '' TERM HUP INT; echo ready; while :; do sleep 0.05; done");
    wait_ready(&rx);
    let cli::Agent { pid, to, .. } = agent;
    drop(to);
    let began = Instant::now();
    cli::end_group_within(pid, &rx, times);
    let took = began.elapsed();
    // A kill is a signal that is delivered a moment after it is sent: the group is looked at until it is gone.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until && os_process::is_group_alive(pid) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = os_process::is_group_alive(pid);
    if left {
        let _ = os_process::kill_hard_group(pid);
    }
    assert!(took >= times.total(), "it was ended before every time was given: {took:?}");
    assert!(took < times.total() + crate::testkit::slack_for(Duration::from_secs(5)), "the end took longer than the times it was given: {took:?}");
    assert!(!left, "something of the group is left after the end");
}
