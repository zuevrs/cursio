//! What runs under the agent, and what a Stop of the person's ends of it, on Windows (`engine::tree`; `tree_snapshot.rs` and `stop_ends_commands.rs` are the same
//! two looks on a Unix). Real programs: a PowerShell program stands in for the agent, runs `ping` as a helper that it has from its start, and, when it is told to,
//! a shell (`cmd`) that runs `ping` for a command, as an agent's command is run; no agent is run. Every program that a test starts is ended before it returns.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use engine::tree;

/// What the stand-in does, in PowerShell (what follows the lines that every stand-in of an agent begins with): it starts a helper, says that it is ready, waits for
/// the line that says the turn has begun, runs a shell that runs a long `ping`, waits for that shell, and goes on for as long as its helper runs (as an agent
/// goes on after a Stop).
#[cfg(windows)]
const STAND_IN: &str = r#"$system = $env:SystemRoot
$helper = Start-Process -FilePath "$system\System32\PING.EXE" -ArgumentList '-n','301','127.0.0.1' -PassThru -WindowStyle Hidden
$writer.WriteLine('ready')
$turn = $reader.ReadLine()
$shell = Start-Process -FilePath "$system\System32\cmd.exe" -ArgumentList '/d','/c','ping -n 300 127.0.0.1 > nul' -PassThru -WindowStyle Hidden
$shell.WaitForExit()
$helper.WaitForExit()
"#;

/// The stand-in, run as an agent is, with its group of its own, and the hold on that group that ends all of it when it is dropped, so that a test that fails
/// leaves nothing running.
#[cfg(windows)]
fn stand_in(name: &str) -> (cli::Agent, mpsc::Receiver<Ev>, crate::os_process::GroupGuard) {
    let (tx, rx) = mpsc::channel();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let dir = crate::testkit::scratch::fresh(name);
    let command = crate::testkit::agent_program::staged_powershell(&dir, "agent", STAND_IN);
    let agent = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog).expect("the stand-in starts");
    let held = crate::os_process::guard_group(agent.pid).expect("the group of the stand-in is held");
    (agent, rx, held)
}

/// Waits for the stand-in to say that it is ready: what it began with is running.
#[cfg(windows)]
fn wait_ready(rx: &mpsc::Receiver<Ev>) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
    loop {
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Ev::Noise(line)) if line.trim() == "ready" => return,
            Ok(_) => {}
            Err(_) => panic!("the stand-in did not say that it was ready"),
        }
    }
}

/// What is new under the agent since `before`, once the command that the turn started (the `ping` under its shell) is among it.
#[cfg(windows)]
fn wait_for_the_command(before: &tree::Snapshot) -> Vec<tree::New> {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
    loop {
        let new = tree::new_since(before);
        if new.iter().any(|new| !new.shell && crate::procinfo::comm_of(new.proc.pid).as_deref() == Some("ping")) || Instant::now() > until {
            return new;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A program as it was seen: the one that `engine::tree` names (its number and the second it began) and the moment it began, to the tick, which tells it from another
/// program that was given the same number within the same second (a program that began and ended within the second can be followed by one that is given its number).
#[cfg(windows)]
#[derive(Debug)]
struct Seen {
    proc: tree::Proc,
    ticks: Option<u64>,
    /// What the program was called when it was seen (a program that has ended has no name to ask for).
    name: Option<String>,
}

#[cfg(windows)]
impl Seen {
    fn of(proc: tree::Proc) -> Seen {
        Seen { ticks: crate::procinfo::started_ticks(proc.pid), name: crate::procinfo::comm_of(proc.pid), proc }
    }

    /// Whether it is still the program that was seen and still runs.
    fn runs(&self) -> bool {
        self.ticks.is_some() && crate::procinfo::started_ticks(self.proc.pid) == self.ticks && !crate::procinfo::is_zombie(self.proc.pid)
    }

    /// Whether it is the host of a console, which the system makes for a shell and ends itself once no program is left on that console: the Stop asks it to end
    /// with the rest, and a test does not wait on it, since under a load it can be a moment later than the programs of its console.
    fn is_console_host(&self) -> bool {
        self.name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case("conhost") || name.eq_ignore_ascii_case("OpenConsole"))
    }

    /// Whether it is a program that the turn ran and that runs still.
    fn is_left(&self) -> bool {
        !self.is_console_host() && self.runs()
    }
}

/// A helper that the agent had before the turn is not new. A shell that the turn started is, and so is the `ping` that the shell started; the look at the agent says
/// each by its number, the one that began it and whether it is a shell, and never reads a command line.
#[cfg(windows)]
#[test]
fn a_program_that_ran_before_the_turn_is_not_new_and_a_shell_that_the_turn_started_with_what_it_started_is() {
    let (agent, rx, _held) = stand_in("tree-windows-snapshot");
    wait_ready(&rx);
    let pid = agent.pid;
    let before = tree::snapshot(pid).expect("the agent is there");
    assert!(before.len() >= 1, "the helper is in the snapshot");
    // The host of the helper's console can come a moment after the helper does, under a load: it is new, and it is under no shell.
    let early = tree::new_since(&before);
    assert!(
        early.iter().all(|new| !new.shell) && tree::to_end(&early).is_empty(),
        "no shell, and nothing under one, is new before the turn has started anything: {early:?}"
    );

    agent.to.send("go".to_string()).expect("the stand-in reads");
    let new = wait_for_the_command(&before);
    // The names are asked while the programs run: a program that has ended has none.
    let ping_under_the_shell = new.iter().any(|ping| {
        !ping.shell
            && crate::procinfo::comm_of(ping.proc.pid).as_deref() == Some("ping")
            && new.iter().any(|shell| shell.shell && shell.proc.pid == ping.parent)
    });
    let cli::Agent { to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);

    let shell = new.iter().find(|new| new.shell).expect("the shell that the turn started is new");
    assert_eq!(shell.parent, pid, "it was started by the agent");
    assert!(ping_under_the_shell, "the ping that the shell started is new: {new:?}");
    assert!(new.iter().all(|new| new.shell || new.parent != pid), "the helper that ran before the turn is not new: {new:?}");
    assert_eq!(new.iter().filter(|new| new.shell).count(), 1, "one shell: {new:?}");
}

/// A number that no process has is no agent: there is nothing to look at, and nothing is said to be new.
#[cfg(windows)]
#[test]
fn a_number_that_is_no_process_has_no_snapshot() {
    for pid in [0, -1, i32::MAX] {
        assert!(tree::snapshot(pid).is_err(), "{pid}");
    }
}

/// The agent had a helper before the turn, and the turn started a shell that runs a `ping`, and the agent went on after the Stop (a stand-in that does not end its
/// command, as Codex's adapter leaves its own): the end finds the shell and what runs under it, ends all within 6 s (the host of the shell's console, which the
/// system ends itself, is not waited for), and leaves the helper that ran before the turn, and the agent itself.
#[cfg(windows)]
#[test]
fn a_stop_ends_the_shell_that_the_turn_started_with_what_it_ran_and_leaves_what_ran_before_the_turn() {
    let (agent, rx, _held) = stand_in("tree-windows-stop");
    wait_ready(&rx);
    let pid = agent.pid;
    // The helper began a moment before the stand-in said that it was ready, and a look leaves out a program that began at or after the moment it asked (`descendants`: it may be one that
    // has the number of another), so the first look can miss it and the next finds it.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    let helper_pid = loop {
        let found = crate::procinfo::descendants(pid as u32).into_iter().map(|(number, _)| number as i32).find(|number| crate::procinfo::comm_of(*number).as_deref() == Some("ping"));
        match found {
            Some(found) => break found,
            None if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            None => panic!("the helper that the agent started is there"),
        }
    };
    let helper = Seen::of(tree::Proc { pid: helper_pid, began: crate::procinfo::started_secs(helper_pid).expect("the helper is there") });
    let before = tree::snapshot(pid).expect("the agent is there");

    agent.to.send("go".to_string()).expect("the stand-in reads");
    let started = wait_for_the_command(&before);
    let of_the_turn: Vec<Seen> = started.iter().map(|new| Seen::of(new.proc)).collect();
    assert!(of_the_turn.len() >= 2, "the shell and the ping under it: {started:?}");

    // The Stop: the end is made when its wait is over.
    let asked = tree::end_new_since(&before, tree::END_TIMES);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(6));
    while Instant::now() < until && of_the_turn.iter().any(Seen::is_left) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left: Vec<&Seen> = of_the_turn.iter().filter(|seen| seen.is_left()).collect();
    let (helper_runs, agent_runs) = (helper.runs(), crate::os_process::is_alive(pid));

    let cli::Agent { to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    assert!(asked >= 2, "the shell and what runs under it were asked to end: {asked}");
    assert!(left.is_empty(), "what the turn started is still there within 6 s: {left:?}");
    assert!(helper_runs, "the helper that ran before the turn was ended");
    assert!(agent_runs, "the agent itself was ended");
    assert!(!helper.runs(), "and the end of the agent's group took the helper with it");
}
