//! A helper whose agent ended before it ever spoke is not at work (`fix94`, t1, backlog b283). The cap on a Manager's helpers (`check_orchestration_caps`)
//! reads an agent that has said nothing as one that is still starting, and so it counted a helper that crashed at once, before its first word, until a
//! person or the Manager closed the pane: the program in the pane ended, but the pane did not (its shell is in front again, `exited` stays `None`), and
//! there was no word whose time could tell the end of a program from the start of one (`PaneInner::agent_state`).
//!
//! These panes are real: the server opens a pseudo-terminal for each and types the line of the helper into its shell, the stand-ins are `sh -c ...`,
//! and the loop that looks at the panes (`watch_panes`) runs, since it is what finds the shell idle at its prompt. The last test, which opens them,
//! needs a real pseudo-terminal, which a Mac that cannot open one in a test skips; the other two seat panes by hand and run everywhere.
//! Since `fix96` (p1) a shell that is only in front is not enough, it must be found IDLE (its echo off) to count as a program that ended, so that a
//! shell that is slow to start is not taken for one: what `seated` stamps says so, and `slow_shell_tests` has the shells that are only in front.

use super::*;

/// Managers that no pane stands for (the caps read the family that the server holds, and a parent that is not there only has children), and
/// unusual numbers, since a pane's number is the key of stores that every test of the binary shares.
const QUITTERS_MANAGER: u32 = 4600;
#[cfg(unix)]
const SLEEPERS_MANAGER: u32 = 4601;

/// How many looks `waited_for` takes, 50 ms apart: a count and not a stretch of the clock, so that a process that is not run for seconds (a Mac mini
/// under its load) does not run it out before the thread that is waited for has had its turn. About 20 seconds when nothing is slow.
#[cfg(unix)]
const LOOKS: u32 = 400;

#[cfg(unix)]
fn waited_for(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..LOOKS {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

#[cfg(unix)]
fn orch(max_children: u32) -> config::OrchestrationConfig {
    config::OrchestrationConfig { enabled: true, max_depth: 1, max_children, max_tab_panes: 8, ..Default::default() }
}

/// A helper of `manager` that is started with the line `line`, as `cursio agent start` does.
#[cfg(unix)]
fn start(name: &str, manager: u32, line: &str) -> Launch {
    Launch { cwd: None, name: Some(name.into()), input: Some(line.into()), parent_pane: Some(manager), idem: None, tab: false }
}

/// Whether the pane takes a place of `max_children` as the cap counts it.
#[cfg(unix)]
fn at_work(server: &Server, pane: u32) -> bool {
    server.relations(&config::Config::default()).iter().find(|rel| rel.id == pane).is_some_and(Relation::at_work)
}

/// What a start under `manager` is told, with room for one helper at a time (`max_children` of 1).
#[cfg(unix)]
fn judged(server: &Server, manager: u32) -> Result<(), String> {
    check_orchestration_caps(&orch(1), &server.relations(&config::Config::default()), Some(manager))
}

/// A helper that was started with a line, seated by hand with the times that `agent_state` reads (the pane has no program and no terminal, so
/// what `watch_panes` and the input thread would have stamped is stamped here). `seen` is a look that found the shell at its prompt, in front and
/// idle: mended in `fix96` (p1), when a shell that is only in front stopped being enough. The keyboard is kept so that nothing the server types
/// into the pane goes nowhere.
fn seated(server: &Server, id: u32, typed: Option<Instant>, seen: Option<Instant>) -> mpsc::Receiver<Vec<u8>> {
    let keyboard = server.add_test_pane(id, Some(QUITTERS_MANAGER), "zsh", None);
    let pane = server.pane(id).expect("the helper that was just seated");
    let mut inner = lock(&pane.inner);
    inner.start_typed_at = typed;
    inner.shell_in_front_at = seen;
    inner.shell_idle_at = seen;
    keyboard
}

fn state_of(server: &Server, id: u32) -> Option<AgentState> {
    lock(&server.pane(id).expect("the pane").inner).agent_state()
}

#[test]
fn an_agent_that_never_spoke_is_done_once_its_shell_was_found_idle_a_grace_after_its_line() {
    let server = Server::new_test_server();
    let typed = Instant::now();
    let _keyboards = [
        // The shell was found idle at its prompt exactly the grace after the line: the program of the line is over.
        seated(&server, 4610, Some(typed), Some(typed + START_GRACE)),
        // A look a hair sooner proves nothing: the shell is idle for the moment before the program starts.
        seated(&server, 4611, Some(typed), Some(typed + START_GRACE - Duration::from_millis(1))),
        // The last look found a program in front, or there was no look yet.
        seated(&server, 4612, Some(typed), None),
        // No line was typed: a pane that was not started with one, or whose line is still to be typed.
        seated(&server, 4613, None, Some(typed + START_GRACE)),
        seated(&server, 4614, None, None),
    ];
    let judged: Vec<Option<AgentState>> = (4610..=4614).map(|id| state_of(&server, id)).collect();
    assert_eq!(judged, vec![Some(AgentState::Done), None, None, None, None]);
    let relations = server.relations(&config::Config::default());
    let at_work: Vec<bool> = (4610..=4614).map(|id| relations.iter().find(|rel| rel.id == id).is_some_and(Relation::at_work)).collect();
    assert_eq!(at_work, vec![false, true, true, true, true], "only the one whose program is over takes no place");
    // Its pane is still open, and the second ceiling counts it: nothing here ends a pane.
    assert_eq!(live_children_of(&relations, QUITTERS_MANAGER), vec![4610, 4611, 4612, 4613, 4614]);
}

#[test]
fn what_an_agent_said_is_what_it_is_whatever_the_shell_was_found_to_do_after_the_line() {
    let server = Server::new_test_server();
    let typed = Instant::now();
    let _keyboards = [seated(&server, 4620, Some(typed), Some(typed + START_GRACE)), seated(&server, 4621, Some(typed), Some(typed + START_GRACE))];
    // A word that was said is kept as it was said: the look at the shell does not turn a helper that works into one that is done.
    server.say_test_pane(4620, AgentState::Working, Some("claude"), None);
    assert_eq!(state_of(&server, 4620), Some(AgentState::Working));
    // And one that spoke and has left is Done by the time of its last word, as it was before the line was looked at. Mended in fix96 (p2): it
    // is the shell in front that says it has left, so the shell is still found in front here (and no longer idle, which is what the other rule
    // reads, so that this is the word's rule alone); before, the word alone was enough, though a program was in front again.
    server.say_test_pane(4621, AgentState::Waiting, Some("claude"), None);
    {
        let pane = server.pane(4621).expect("the pane");
        let mut inner = lock(&pane.inner);
        inner.status = None;
        inner.shell_in_front_at = Some(typed + START_GRACE);
        inner.shell_idle_at = None;
    }
    assert_eq!(state_of(&server, 4621), Some(AgentState::Done));
    // With a program in front instead, it is the next agent of a pane that is used again, which has not spoken: at work (`reused_pane_tests`).
    lock(&server.pane(4621).expect("the pane").inner).shell_in_front_at = None;
    assert_eq!(state_of(&server, 4621), None);
}

#[cfg(unix)]
#[test]
fn a_helper_whose_program_ended_before_it_said_a_word_takes_no_place_and_one_that_still_runs_does() {
    // A start is judged by the caps of this computer first; that they are the usual ones is what the numbers below count on.
    if config::Config::load().0.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return;
    }
    let server = Server::new_test_server();
    start_watching(&server);
    // One program that ends at once, and one that is still there, and neither of them says a word (no `cursio status`, no hook).
    let ended = server.launch(start("ended", QUITTERS_MANAGER, "sh -c 'echo ended-$((6*7)); exit 1'\r")).expect("the helper that ends is started");
    let running = server.launch(start("running", SLEEPERS_MANAGER, "sh -c 'echo running-$((6*7)); sleep 30'\r")).expect("the helper that stays is started");
    // Before its line has run, a pane is an agent that is still starting, which takes the one place there is.
    assert!(judged(&server, QUITTERS_MANAGER).is_err(), "a helper that has just been started is at work");

    // Both lines ran: what each printed is on its screen.
    for (pane, said) in [(ended, "ended-42"), (running, "running-42")] {
        assert!(waited_for(|| server.read(pane, 0, false).is_ok_and(|text| text.contains(said))), "the line of pane {pane} ran");
    }
    // The first program is over and the pane is not: its shell is in front again, so `exited` has nothing to say and never did.
    assert!(lock(&server.pane(ended).expect("the pane").inner).exited.is_none(), "the program ended, and not the pane");

    assert!(waited_for(|| !at_work(&server, ended)), "a helper whose program ended before it ever spoke takes no place of `max_children`");
    assert_eq!(judged(&server, QUITTERS_MANAGER), Ok(()), "so the next start under its Manager is not refused for its sake");
    // The pane stays open, and the second ceiling, which counts every pane that is kept open, still counts it.
    assert_eq!(live_children_of(&server.relations(&config::Config::default()), QUITTERS_MANAGER), vec![ended]);

    // A program that is still running and has said nothing is still starting: it takes its place, however long it takes.
    assert!(at_work(&server, running), "a helper whose program still runs is still at work");
    assert!(judged(&server, SLEEPERS_MANAGER).is_err(), "and its Manager has no room for another");

    for pane in [ended, running] {
        server.close_subtree(pane);
    }
}
