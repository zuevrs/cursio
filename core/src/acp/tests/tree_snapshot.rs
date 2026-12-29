//! What runs under the agent, looked at when a turn begins and again after a Stop of it (`engine::tree`, build230 item 1): a process that ran before
//! the turn is not new, and a shell that the turn started and what that shell started are. Real processes (a shell and `sleep`s: no agent is run).

// Everything below runs a shell and its `sleep`s, so it is for a Unix only, and so is what it reads from the parent: on Windows nothing here uses it.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use engine::tree;

/// The shell, given `script`, run as an agent is, with its group of its own.
#[cfg(unix)]
fn stand_in(script: &str) -> (cli::Agent, mpsc::Receiver<Ev>) {
    let (tx, rx) = mpsc::channel();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let command = vec!["sh".to_string(), "-c".to_string(), script.to_string()];
    let agent = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog).expect("the stand-in starts");
    (agent, rx)
}

/// Waits for the stand-in to say that it is ready: what it began with is running.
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

/// Whether a look shows what the turn started, as the test asks of it: the shell that the agent started, and the `sleep` that the shell started, which has
/// run its program and so goes by the name of it. A count of two new processes is not that: a process that is forked and has not yet run its program goes
/// by the name of the one that forked it, so a look in that moment reads the shell's child as a second shell, and on a busy machine (or with a low priority)
/// the moment can last long enough for a poll to land in it.
#[cfg(unix)]
fn the_shell_and_its_sleep_are_new(new: &[tree::New], agent: i32) -> bool {
    new.iter().any(|shell| shell.shell && shell.parent == agent && new.iter().any(|sleep| !sleep.shell && sleep.parent == shell.proc.pid))
}

/// A helper that the agent had before the turn is not new. A shell that the turn started is, and so is the `sleep` that the shell started; the look
/// at the agent says each by its number, the one that began it and whether it is a shell, and never reads a command line.
#[cfg(unix)]
#[test]
fn a_process_that_ran_before_the_turn_is_not_new_and_a_shell_that_the_turn_started_with_what_it_started_is() {
    // The agent has a helper (`sleep 301`) from its start, and runs a shell that runs `sleep 302` when it is told to: `wait` keeps it from
    // starting anything of its own after that.
    let (agent, rx) = stand_in("sleep 301 & echo ready; IFS= read -r turn; sh -c 'sleep 302; true' & wait");
    wait_ready(&rx);
    let pid = agent.pid;
    let before = tree::snapshot(pid).expect("the agent is there");
    assert!(before.len() >= 1, "the helper is in the snapshot");
    assert!(tree::new_since(&before).is_empty(), "nothing is new before the turn has started anything");

    agent.to.send("go".to_string()).expect("the stand-in reads");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    let new = loop {
        let new = tree::new_since(&before);
        if the_shell_and_its_sleep_are_new(&new, pid) || Instant::now() > until {
            break new;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let cli::Agent { to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);

    let shell = new.iter().find(|new| new.shell).expect("the shell that the turn started is new");
    assert_eq!(shell.parent, pid, "it was started by the agent");
    let started_by_it: Vec<_> = new.iter().filter(|new| !new.shell && new.parent == shell.proc.pid).collect();
    assert_eq!(started_by_it.len(), 1, "the sleep that the shell started is new: {new:?}");
    assert!(new.iter().all(|new| new.shell || new.parent != pid), "the helper that ran before the turn is not new: {new:?}");
    assert_eq!(new.len(), 2, "{new:?}");
}

/// A number that no process has is no agent: there is nothing to look at, and nothing is said to be new.
#[cfg(unix)]
#[test]
fn a_number_that_is_no_process_has_no_snapshot() {
    for pid in [0, -1, i32::MAX] {
        assert!(tree::snapshot(pid).is_err(), "{pid}");
    }
}
