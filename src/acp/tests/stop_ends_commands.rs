//! A Stop that ends the commands that the turn started (`build230`, item 2). Codex's own Stop ends the turn and leaves the shell command to go on as a
//! background terminal, and Claude Code's leaves one that a Send now moved to the background. A card that says so (`stop_ends_commands`) is looked at
//! when each turn begins (`Out::TurnBegins`: what runs under the agent now), and a moment after a Stop of the person's the program of the pane is told to
//! end what is new since (`Out::EndCommands`): the shells that the turn started and what they started, and nothing else. Real processes for the end (a
//! shell and `sleep`s: no agent is run), and the engine's own clock for the wait.

use super::*;
use crate::vendors::VendorId;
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

/// Whether the process is still the one that was seen and still runs.
#[cfg(unix)]
fn runs(proc: &tree::Proc) -> bool {
    crate::procinfo::started_secs(proc.pid) == Some(proc.began) && !crate::procinfo::is_zombie(proc.pid)
}

/// The agent had a helper before the turn, and the turn started a shell that runs a `sleep`, and the agent went on after the Stop (a stand-in that
/// ignores `session/cancel`, as Codex's adapter leaves its command): the end finds the shell and the `sleep` that is under it, ends both within 6 s, and
/// leaves the helper that ran before the turn, and the agent itself.
#[cfg(unix)]
#[test]
fn a_stop_ends_the_shell_that_the_turn_started_with_what_it_ran_and_leaves_what_ran_before_the_turn() {
    // `sleep 301` is the agent's own helper from its start; told to, it runs a shell that runs `sleep 300` (`; true` keeps the shell from becoming
    // the `sleep` itself), and `wait` keeps it from doing anything else.
    let (agent, rx) = stand_in("sleep 301 & echo ready; IFS= read -r turn; sh -c 'sleep 300; true' & wait");
    wait_ready(&rx);
    let pid = agent.pid;
    let helpers = crate::procinfo::children_of(pid);
    assert_eq!(helpers.len(), 1, "the helper is the one thing that the agent started: {helpers:?}");
    let helper = tree::Proc { pid: helpers[0], began: crate::procinfo::started_secs(helpers[0]).expect("the helper is there") };
    let before = tree::snapshot(pid).expect("the agent is there");

    agent.to.send("go".to_string()).expect("the stand-in reads");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    let started = loop {
        let new = tree::new_since(&before);
        if new.len() >= 2 || Instant::now() > until {
            break new;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let of_the_turn: Vec<tree::Proc> = started.iter().map(|new| new.proc).collect();
    assert_eq!(of_the_turn.len(), 2, "the shell and its sleep: {started:?}");

    // The Stop: the end is made when its wait is over.
    let asked = tree::end_new_since(&before, tree::END_TIMES);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(6));
    while Instant::now() < until && of_the_turn.iter().any(runs) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left: Vec<&tree::Proc> = of_the_turn.iter().filter(|proc| runs(proc)).collect();
    let (helper_runs, agent_runs) = (runs(&helper), crate::os_process::is_alive(pid));

    let cli::Agent { to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    assert_eq!(asked, 2, "both were asked to end");
    assert!(left.is_empty(), "what the turn started is still there within 6 s: {left:?}");
    assert!(helper_runs, "the helper that ran before the turn was ended");
    assert!(agent_runs, "the agent itself was ended");
}

/// A shell that ignores the request is killed when the time given is over, and what it started with it: only the kill ends these.
#[cfg(unix)]
#[test]
fn a_shell_that_ignores_the_request_is_killed_after_the_time_given_and_never_before() {
    let (agent, rx) = stand_in("echo ready; IFS= read -r turn; sh -c 'trap \"\" TERM; sleep 300; true' & wait");
    wait_ready(&rx);
    let pid = agent.pid;
    let before = tree::snapshot(pid).expect("the agent is there");
    agent.to.send("go".to_string()).expect("the stand-in reads");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    let started = loop {
        let new = tree::new_since(&before);
        // A shell that traps TERM keeps its `sleep` (a program inherits what is ignored): both ignore the request.
        if new.len() >= 2 || Instant::now() > until {
            break new;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let of_the_turn: Vec<tree::Proc> = started.iter().map(|new| new.proc).collect();
    assert_eq!(of_the_turn.len(), 2, "{started:?}");

    let times = tree::Times { kill_after: Duration::from_millis(600) };
    let began = Instant::now();
    let asked = tree::end_new_since(&before, times);
    let took = began.elapsed();
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(6));
    while Instant::now() < until && of_the_turn.iter().any(runs) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left: Vec<&tree::Proc> = of_the_turn.iter().filter(|proc| runs(proc)).collect();

    let cli::Agent { to, .. } = agent;
    drop(to);
    cli::end_group(pid, &rx);
    assert_eq!(asked, 2);
    assert!(took >= times.kill_after, "it was killed before the time was given: {took:?}");
    assert!(left.is_empty(), "the kill did not end them: {left:?}");
}

/// The program of an agent as a Thread starts it (what its card says, split into words).
fn command_of(id: VendorId) -> Vec<String> {
    id.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

/// A Thread of `id` in its first turn: the agent has said its session, and the prompt has gone.
fn at_work(id: VendorId) -> Talk {
    let mut talk = Talk::new(Options { command: command_of(id), prompt: Some("wait for it".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The person presses Stop and the agent ends the turn as cancelled (the first turn of a Thread is the agent's request 3).
fn stopped(talk: &mut Talk, turn: u64) {
    talk.says(chat::Input::Cancel);
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "cancelled"}}));
    talk.heard();
}

/// The clock goes on by `by`, and the engine is ticked.
fn after(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

#[test]
fn a_record_is_asked_for_as_each_turn_begins_and_the_end_is_told_once_one_and_a_half_seconds_after_a_stop() {
    for id in [VendorId::Codex, VendorId::Claude] {
        let mut talk = at_work(id);
        assert_eq!(talk.tree_acts, ["look"], "{}: the first turn asks for what runs under the agent", id.spec().key);
        stopped(&mut talk, 3);
        assert_eq!(talk.tree_acts, ["look"], "{}: the Stop itself ends nothing", id.spec().key);
        after(&mut talk, Duration::from_millis(1000));
        assert_eq!(talk.tree_acts, ["look"], "{}: the agent is given its time", id.spec().key);
        after(&mut talk, Duration::from_millis(600));
        assert_eq!(talk.tree_acts, ["look", "end"], "{}: the wait is over", id.spec().key);
        after(&mut talk, Duration::from_secs(5));
        assert_eq!(talk.tree_acts, ["look", "end"], "{}: told once for a Stop", id.spec().key);
    }
}

#[test]
fn a_stop_that_has_not_ended_its_commands_yet_does_it_before_the_next_turn_takes_its_record() {
    let mut talk = at_work(VendorId::Codex);
    stopped(&mut talk, 3);
    // The person writes again at once: the commands of the turn that was stopped are ended first, and then the new turn is looked at.
    talk.says(chat::Input::Say { text: "and now this".into(), files: Vec::new() });
    talk.heard();
    assert_eq!(talk.tree_acts, ["look", "end", "look"], "the end comes before the new record, never after it");
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look", "end", "look"], "and is not told a second time");
}

#[test]
fn only_a_stop_of_the_persons_ends_anything_a_turn_that_ended_by_itself_or_failed_does_not() {
    // The agent finished in the moment between the Stop and its word: the turn is done, whatever the Stop was.
    let mut talk = at_work(VendorId::Codex);
    talk.says(chat::Input::Cancel);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look"], "a turn that ended by itself");
    // A turn that the agent refused, with no Stop (a failure that is never tried again by itself).
    let mut talk = at_work(VendorId::Claude);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "refusal"}}));
    talk.heard();
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look"], "a turn that was refused");
    // An agent that ended the turn as cancelled with no Stop of ours (it cancelled itself): nothing of ours is meant to end.
    let mut talk = at_work(VendorId::Codex);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    talk.heard();
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look"], "a cancel that the person did not press");
}

#[test]
fn only_codex_and_claude_code_end_the_commands_of_a_stopped_turn_and_no_other_card_is_looked_at() {
    let saying: Vec<&str> = crate::vendors::all().iter().filter(|id| id.spec().acp_quirks.stop_ends_commands()).map(|id| id.spec().key).collect();
    assert_eq!(saying, ["claude", "codex"], "the two whose Stop was seen to leave a command (rows 2 and 20 of the real sweeps); the others end it themselves");
    for id in crate::vendors::all().iter().copied().filter(|id| !id.spec().acp_quirks.stop_ends_commands() && id.spec().default_acp_command.is_some()) {
        let mut talk = at_work(id);
        stopped(&mut talk, 3);
        after(&mut talk, Duration::from_secs(5));
        assert!(talk.tree_acts.is_empty(), "{}: nothing is looked at and nothing is ended: {:?}", id.spec().key, talk.tree_acts);
    }
}
