//! A Stop that ends the commands that the turn started (`build230`, item 2). Codex's own Stop ends the turn and leaves the shell command to go on as a
//! background terminal, Claude Code's leaves one that a Send now moved to the background, and dsh's leaves a job that its model ran in the background
//! (`stop_dsh_jobs.rs`). A card that says so (`stop_ends_commands`) is looked at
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
    for id in [VendorId::Codex, VendorId::Claude, VendorId::Droid] {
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
fn only_claude_code_codex_dsh_and_droid_end_the_commands_of_a_stopped_turn_and_no_other_card_is_looked_at() {
    let saying: Vec<&str> = crate::vendors::all().iter().filter(|id| id.spec().acp_quirks.stop_ends_commands()).map(|id| id.spec().key).collect();
    // dsh joined the two on 2026-11-11: its Stop leaves a job that the model ran in the background, as seen on the real wire (`stop_dsh_jobs.rs`).
    // Mended to the new fact (b3433, 2026-11-22): Droid joined them. A real run of November 2026 saw its Stop end the turn as `cancelled` and keep the process that the
    // turn had started, so the pin that listed three cards lists four, in the order of the registry.
    assert_eq!(saying, ["claude", "codex", "dsh", "droid"], "the four whose Stop was seen to leave a command (rows 2 and 20 of the real sweeps, dsh's job, and Droid's process); the others end it themselves");
    for id in crate::vendors::all().iter().copied().filter(|id| !id.spec().acp_quirks.stop_ends_commands() && id.spec().default_acp_command.is_some()) {
        let mut talk = at_work(id);
        stopped(&mut talk, 3);
        after(&mut talk, Duration::from_secs(5));
        assert!(talk.tree_acts.is_empty(), "{}: nothing is looked at and nothing is ended: {:?}", id.spec().key, talk.tree_acts);
    }
}

// ---- what the Thread says under the Stop (item 3)

/// The plain notes among what the window was told.
fn notes_of(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A Thread of Codex with a command that runs as the Stop is pressed, the agent has ended the turn as cancelled, and the window has been told all of it
/// so far: what was told at the Stop is `at_the_stop`, and what the turn's end told is `at_the_end`.
fn stopped_at_a_command() -> (Talk, Vec<chat::Event>, Vec<chat::Event>) {
    let mut talk = at_work(VendorId::Codex);
    talk.update(call("c1", "sleep 90", "execute", "in_progress"));
    talk.heard();
    talk.says(chat::Input::Cancel);
    let at_the_stop = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let at_the_end = talk.heard();
    (talk, at_the_stop, at_the_end)
}

/// The words that Codex's card says under a Stop that left a command.
fn codex_words() -> &'static str {
    VendorId::Codex.spec().acp_quirks.stop_leaves_commands_note(&crate::vendors::StoppedTurn { command_ran: true, command_results: Vec::new() }).expect("Codex's card says it")
}

#[test]
fn the_note_under_a_stop_waits_for_the_end_and_says_that_the_command_was_ended_when_the_end_found_one() {
    let (mut talk, at_the_stop, at_the_end) = stopped_at_a_command();
    // The card's note (`The command goes on...`) is not said as the Stop is pressed, nor when the turn ends: the end that follows may take the command away.
    assert!(notes_of(&at_the_stop).is_empty(), "said at the Stop: {at_the_stop:?}");
    assert!(notes_of(&at_the_end).is_empty(), "said when the turn ended: {at_the_end:?}");
    after(&mut talk, Duration::from_millis(1600));
    assert_eq!(talk.tree_acts, ["look", "end"], "the end is asked for");
    assert!(notes_of(&talk.heard()).is_empty(), "nothing is said while the end is at work");
    // The program asked two to end (the shell and its `sleep`): the Thread says that, and never that the command goes on.
    talk.ev(Ev::CommandsEnded { found: 2 });
    assert_eq!(notes_of(&talk.heard()), [chat::COMMAND_ENDED.to_string()]);
    assert_eq!(chat::COMMAND_ENDED, "Stopped. The command it started was ended.");
    let screen = talk.plain();
    assert!(screen.contains(chat::COMMAND_ENDED) && !screen.contains("The command goes on"), "the screen says it as the Thread does: {screen}");
    after(&mut talk, Duration::from_secs(5));
    assert!(notes_of(&talk.heard()).is_empty(), "said once");
}

#[test]
fn an_end_that_found_nothing_leaves_the_note_of_the_card_and_says_it_once() {
    let (mut talk, ..) = stopped_at_a_command();
    after(&mut talk, Duration::from_millis(1600));
    talk.ev(Ev::CommandsEnded { found: 0 });
    assert_eq!(notes_of(&talk.heard()), [codex_words().to_string()], "the command is where it was, and the card says what to do about it");
    // An answer that nobody asked for says nothing.
    talk.ev(Ev::CommandsEnded { found: 3 });
    assert!(notes_of(&talk.heard()).is_empty());
}

#[test]
fn a_stop_that_no_end_follows_says_the_note_of_the_card_when_its_turn_ends() {
    // The agent finished in the moment between the Stop and its word: the turn ended well, nothing is ended, and the card's note is said all the same.
    let mut talk = at_work(VendorId::Codex);
    talk.update(call("c1", "sleep 90", "execute", "in_progress"));
    talk.heard();
    talk.says(chat::Input::Cancel);
    assert!(notes_of(&talk.heard()).is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(notes_of(&talk.heard()), [codex_words().to_string()]);
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look"], "and nothing is asked to end");
    assert!(notes_of(&talk.heard()).is_empty());
}

#[test]
fn a_stop_that_met_no_command_says_that_one_was_ended_only_if_the_end_ended_something() {
    for (found, said) in [(0, Vec::new()), (1, vec![chat::COMMAND_ENDED.to_string()])] {
        let mut talk = at_work(VendorId::Claude);
        stopped(&mut talk, 3);
        after(&mut talk, Duration::from_millis(1600));
        talk.ev(Ev::CommandsEnded { found });
        assert_eq!(notes_of(&talk.heard()), said, "found {found}");
    }
}

#[test]
fn an_end_that_is_answered_after_the_next_turn_began_still_says_its_note_for_the_stop_that_asked() {
    let (mut talk, ..) = stopped_at_a_command();
    // The person writes again at once: the end of the Stop is asked first, and the answer comes while the next turn is at work.
    talk.says(chat::Input::Say { text: "and now this".into(), files: Vec::new() });
    talk.heard();
    assert_eq!(talk.tree_acts, ["look", "end", "look"]);
    talk.ev(Ev::CommandsEnded { found: 0 });
    assert_eq!(notes_of(&talk.heard()), [codex_words().to_string()], "it is the note of the Stop that asked, said when the answer came");
}

// ---- Droid (b3433)

/// What Droid's card says under a Stop that came while a command ran and that the end did not take away (none where the card says nothing).
fn droid_words(command_ran: bool) -> Option<&'static str> {
    VendorId::Droid.spec().acp_quirks.stop_leaves_commands_note(&crate::vendors::StoppedTurn { command_ran, command_results: Vec::new() })
}

/// A Thread of Droid with a command that runs as the Stop is pressed, and the agent has ended the turn as cancelled, as a real run of November 2026 saw it do while
/// the process that the command started stayed: the window has been told all of it so far.
fn droid_stopped_at_a_command() -> Talk {
    let mut talk = at_work(VendorId::Droid);
    talk.update(call("c1", "sleep 90", "execute", "in_progress"));
    talk.heard();
    stopped(&mut talk, 3);
    talk
}

#[test]
fn a_stop_of_droid_asks_for_the_end_of_what_the_turn_started_and_says_that_it_was_ended_when_the_end_found_something() {
    let mut talk = droid_stopped_at_a_command();
    assert_eq!(talk.tree_acts, ["look"], "the Stop itself ends nothing");
    after(&mut talk, Duration::from_millis(1600));
    assert_eq!(talk.tree_acts, ["look", "end"], "the end is asked for once, a moment after the Stop");
    assert!(notes_of(&talk.heard()).is_empty(), "nothing is said while the end is at work");
    talk.ev(Ev::CommandsEnded { found: 2 });
    assert_eq!(notes_of(&talk.heard()), [chat::COMMAND_ENDED.to_string()], "the Thread says what the program did, and never that the command goes on");
    assert!(!talk.plain().contains(droid_words(true).expect("Droid's card has a note")), "the note of the card is for an end that found nothing");
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look", "end"], "told once for a Stop");
}

#[test]
fn a_stop_of_droid_whose_end_found_nothing_says_that_the_command_goes_on_and_says_it_once() {
    let mut talk = droid_stopped_at_a_command();
    after(&mut talk, Duration::from_millis(1600));
    talk.ev(Ev::CommandsEnded { found: 0 });
    let words = droid_words(true).expect("Droid's card says that the command it started may go on");
    assert_eq!(notes_of(&talk.heard()), [words.to_string()], "the command is where it was, and the card says so");
    // An answer that nobody asked for says nothing.
    talk.ev(Ev::CommandsEnded { found: 3 });
    assert!(notes_of(&talk.heard()).is_empty());
}

#[test]
fn a_stop_of_droid_that_met_no_command_says_nothing_of_one() {
    assert_eq!(droid_words(false), None, "no command ran as the Stop came: nothing goes on");
    let mut talk = at_work(VendorId::Droid);
    stopped(&mut talk, 3);
    after(&mut talk, Duration::from_millis(1600));
    assert_eq!(talk.tree_acts, ["look", "end"], "what the turn started is looked for all the same");
    talk.ev(Ev::CommandsEnded { found: 0 });
    assert!(notes_of(&talk.heard()).is_empty(), "an end that found nothing, for a turn with no command, says nothing");
}
