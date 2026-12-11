//! The order of what a hook says (b458, the stale status of a terminal agent: bb, MonoCode and Synara all mended one).
//!
//! The worry was that a hook report has no stamp, so a report that is late, a tool report that comes after the Stop of its turn, would leave
//! the pane Working for good. What the code does is this: `hooks::tell` returns only when the server has answered `Ok`, and the server answers
//! after `set_status` has applied the report under the pane's lock (`server.rs`, `set_status` and `tell_within`). An agent that runs its hooks one
//! after the other and waits for each, as every agent that Cursio installs hooks into does, can therefore not have two reports in flight. The
//! tests here go the real way: a real socket, one thread for each connection as the server has, and `server::tell_within` as the hook calls it.
//! No program is started and no pane has a terminal, so no pseudo-terminal is opened and no agent runs.
//!
//! The measure that was asked for, two stand-in processes started 20 ms apart and how often the second one reaches the server first, was run
//! with a stand-in that connects and waits for its answer as the hook does (300 pairs at 20 ms, 100 at 10 ms and 100 at 5 ms): none came
//! first (0 of 500). A process of a program starts in the same time as the next one of the same program, give or take 1 or 2 ms, and the
//! agents' hooks are further apart than that. That is why no stamp is added: it would be a field on the wire for a case that is not seen.
//! A report that does come after the Stop of its turn is taken as the agent going on, on purpose (`server_held_tests.rs`, `an_agent_that_goes_on_after_the_stop_...`).

use super::*;
use crate::os_socket::Listener as UnixListener;
use crate::testkit::ports::through_the_pool;
use crate::testkit::slack_for;

/// A pane's number is the key of stores that every test of the binary shares, so it is an unusual one.
const PANE: u32 = 4320;

/// How many times the same two reports are told, one after the other.
const ROUNDS: usize = 300;

/// The most that a hook of the test waits for the server, all of it: the hook's own wait is a second, and here it only ends a hang.
fn hook_waits() -> Duration {
    slack_for(Duration::from_secs(10))
}

/// A hook's report as `hooks::tell` sends it: a state and the step that goes with it.
fn report(state: AgentState, step: Option<&str>) -> Request {
    Request::Status {
        background: None,
        pane: PANE,
        state: Some(state),
        message: None,
        task: None,
        activity: step.map(str::to_string),
        agent: Some("Claude Code".to_string()),
        subagent: None,
        session: Some("s-order".to_string()),
        act: None,
    }
}

/// A server on a real socket of this test's own folder, with one agent pane that has no terminal. `None` where the place the tests run in
/// does not let a program listen on a socket (said as `SKIPPED`, as the other socket tests of this file's neighbours do).
fn serve(name: &str) -> Option<(PathBuf, Arc<Server>, PathBuf)> {
    let dir = std::env::temp_dir().join(format!("cursio-hook-order-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cursio.sock");
    let listener = match UnixListener::bind(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let test = std::thread::current();
            println!("SKIPPED: {}: this place does not let a program listen on a socket ({error})", test.name().unwrap_or("a test"));
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        }
        other => other.unwrap(),
    };
    let server = Server::new_test_server();
    // The pane's input has nowhere to go that a test reads; the receiver is kept so that a send is not an error.
    let typed = server.add_test_pane(PANE, None, "claude", None);
    std::mem::forget(typed);
    let serving = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let server = serving.clone();
            std::thread::spawn(move || server.serve(stream));
        }
    });
    Some((path, server, dir))
}

fn state(server: &Server) -> Option<AgentState> {
    lock(&server.pane(PANE).expect("the pane").inner).status.as_ref().map(|status| status.state)
}

#[test]
fn a_hook_the_agent_waits_for_is_applied_before_its_next_one_starts() {
    let Some((socket, server, dir)) = serve("waited") else { return };
    for round in 0..ROUNDS {
        // The tool report, then the Stop of the turn: the agent starts the second hook when the first has ended.
        through_the_pool(|| tell_within(&socket, &report(AgentState::Working, Some("Read src/a.rs")), hook_waits())).expect("the tool report is answered");
        assert_eq!(state(&server), Some(AgentState::Working), "round {round}: when `tell` has returned the report is applied");
        through_the_pool(|| tell_within(&socket, &report(AgentState::Done, None), hook_waits())).expect("the Stop is answered");
        assert_eq!(state(&server), Some(AgentState::Done), "round {round}: when `tell` has returned the Stop is applied");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hooks_told_from_many_threads_are_all_applied_and_the_last_stop_is_the_end() {
    // The tools of one turn that run side by side each have their own hook process: they may come together, in any order among themselves.
    // None is lost, and a Stop that is told after they have all returned is what the pane ends with.
    let Some((socket, server, dir)) = serve("many") else { return };
    for round in 0..20 {
        let hooks: Vec<_> = (0..8)
            .map(|n| {
                let socket = socket.clone();
                std::thread::spawn(move || through_the_pool(|| tell_within(&socket, &report(AgentState::Working, Some(&format!("Read src/{n}.rs"))), hook_waits())))
            })
            .collect();
        for hook in hooks {
            hook.join().expect("the hook did not panic").expect("the report is answered");
        }
        assert_eq!(state(&server), Some(AgentState::Working), "round {round}");
        through_the_pool(|| tell_within(&socket, &report(AgentState::Done, None), hook_waits())).expect("the Stop is answered");
        assert_eq!(state(&server), Some(AgentState::Done), "round {round}: the Stop after the tools is the end");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
