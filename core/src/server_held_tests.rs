//! A Stop that an agent says while a helper of its own is still at work (b226: MonoCode, Synara and T3 Code mended the same, T3 Code's issue
//! 15099): the turn is not over, so the pane is not Done and the person is not told it finished, until the last helper ends.
//!
//! The words are the hook lines of Claude Code as `cursio hook claude` reads them (`hooks::hook_command`: the report, `with_session`, the
//! typed note, then the `Request::Status` that `hooks::tell` sends), given to the server's own door, `Server::handle`. The panes are the
//! server's test panes (no program, no terminal), so no pseudo-terminal is opened and no agent is started. What the person is told is what a
//! window attached to the pane hears: the window says `Finished` once for each Done that it is told of, so the Dones heard are counted.

use super::*;
use serde_json::{Value, json};

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const PANE: u32 = 4310;
const CHILD: u32 = 4311;

type Frame = Arc<Vec<u8>>;

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    heard: mpsc::Receiver<Frame>,
    /// What would be typed into the pane: kept so that the pane's input has somewhere to go.
    _typed: mpsc::Receiver<Vec<u8>>,
}

/// A server with one agent's pane that a window is attached to. `chat` makes it the pane of a Thread.
fn seat(chat: bool) -> Seat {
    let server = Server::new_test_server();
    let typed = server.add_test_pane(PANE, None, "claude", chat.then_some("a thread"));
    let (window, heard) = light_tests::window(1);
    lock(&server.pane(PANE).expect("the pane").inner).subscribers.push(window.clone());
    Seat { server, window, heard, _typed: typed }
}

/// What a hook of Claude Code says to the server, as `cursio hook claude` makes of the line it is given (`hooks::hook_command`).
fn request_of(report: &Value) -> Option<Request> {
    let hooks = crate::vendors::by_key("claude").and_then(|vendor| vendor.spec().hooks).expect("the hooks of Claude Code");
    let verdict = hooks::with_session(hooks.parse_hook_stdin(report), report);
    let told = match verdict {
        Verdict::Say(mut told) => {
            if told.subagent.is_none() {
                told.act = hooks::note_of(report);
                if told.agent.is_none() {
                    told.agent = Some("Claude Code".to_string());
                }
            }
            told
        }
        Verdict::Clear => hooks::Told::default(),
        Verdict::Nothing => return None,
    };
    Some(Request::Status {
        background: None,
        pane: PANE,
        state: told.state,
        message: told.message.as_deref().and_then(wire::tidy_message),
        task: told.task,
        activity: told.activity,
        agent: told.agent,
        subagent: told.subagent,
        session: told.session,
        act: told.act,
    })
}

impl Seat {
    /// A hook line comes in.
    fn hook(&self, report: Value) {
        if let Some(request) = request_of(&report) {
            assert!(self.server.handle(&self.window, request), "the connection goes on");
        }
    }

    fn status(&self) -> Option<wire::PaneStatus> {
        lock(&self.server.pane(PANE).expect("the pane").inner).status.clone()
    }

    fn state(&self) -> Option<AgentState> {
        self.status().map(|status| status.state)
    }

    /// How many different Dones the attached window has been told of since it was last asked: each is a `Finished` for the person.
    fn dones(&self) -> usize {
        let mut serials = Vec::new();
        for frame in self.heard.try_iter() {
            let mut bytes = &frame[..];
            let Some(wire::Outgoing::Reply(Reply::Info { pane: PANE, status: Some(status), .. })) =
                wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok())
            else {
                continue;
            };
            if status.state == AgentState::Done && !serials.contains(&status.serial) {
                serials.push(status.serial);
            }
        }
        serials.len()
    }
}

fn prompt(words: &str) -> Value {
    json!({"hook_event_name": "UserPromptSubmit", "prompt": words, "session_id": "s-held"})
}

fn helper_starts(id: &str) -> Value {
    json!({"hook_event_name": "SubagentStart", "agent_id": id, "agent_type": "Explore", "session_id": "s-held"})
}

fn helper_ends(id: &str, found: &str) -> Value {
    json!({"hook_event_name": "SubagentStop", "agent_id": id, "agent_type": "Explore", "last_assistant_message": found, "session_id": "s-held"})
}

fn helper_reads(id: &str) -> Value {
    json!({"hook_event_name": "PostToolUse", "agent_id": id, "tool_name": "Read", "tool_input": {"file_path": "/work/a.rs"}, "session_id": "s-held"})
}

fn stop(said: &str) -> Value {
    json!({"hook_event_name": "Stop", "last_assistant_message": said, "session_id": "s-held"})
}

#[test]
fn a_stop_while_a_helper_is_at_work_is_not_the_end_of_the_turn_and_the_helpers_end_is() {
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    assert_eq!(seat.state(), Some(AgentState::Working));
    let _ = seat.dones();

    // The agent has done answering, and the helper that it started to run alongside has not: the pane is not Done, and nobody is told so.
    seat.hook(stop("Started the review"));
    assert_eq!(seat.state(), Some(AgentState::Working), "a helper of the turn still works");
    assert_eq!(seat.dones(), 0, "no Finished while it works");
    assert!(seat.status().unwrap().subagents.iter().any(|sub| !sub.done), "and the helper is still shown at work");

    // The helper ends: the Stop that was said takes effect, as it was said, and once.
    seat.hook(helper_ends("a1", "Found it"));
    let status = seat.status().expect("a status");
    assert_eq!(status.state, AgentState::Done);
    assert_eq!(status.message.as_deref(), Some("Started the review"), "the words of the Stop, not of the helper");
    assert!(status.subagents.iter().all(|sub| sub.done));
    assert_eq!(seat.dones(), 1, "Finished once");
}

#[test]
fn a_stop_after_the_helper_ended_is_the_end_at_once_as_before() {
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    seat.hook(helper_reads("a1"));
    seat.hook(helper_ends("a1", "Found it"));
    let _ = seat.dones();
    seat.hook(stop("All reviewed"));
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.dones(), 1);

    // And a turn that never had a helper.
    seat.hook(prompt("again"));
    seat.hook(stop("Done again"));
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.dones(), 1, "the second turn's end is news too, as it was (the count is of what was told since the last one)");
}

#[test]
fn the_end_waits_for_the_last_helper_and_not_for_the_first() {
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    seat.hook(helper_starts("a2"));
    seat.hook(stop("Started two"));
    let _ = seat.dones();
    seat.hook(helper_ends("a1", "One found"));
    assert_eq!(seat.state(), Some(AgentState::Working), "a2 still works");
    assert_eq!(seat.dones(), 0);
    // A helper that nobody knew of ending is nothing.
    seat.hook(helper_ends("ghost", "?"));
    assert_eq!(seat.state(), Some(AgentState::Working));
    seat.hook(helper_ends("a2", "Two found"));
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.dones(), 1);
}

#[test]
fn a_step_of_the_helper_while_the_stop_is_kept_does_not_end_it() {
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    seat.hook(stop("Started the review"));
    let _ = seat.dones();
    // The helper's own tool calls say the agent is at work (its hooks carry `agent_id`): the Stop stays kept through them.
    seat.hook(helper_reads("a1"));
    seat.hook(helper_reads("a1"));
    assert_eq!(seat.state(), Some(AgentState::Working));
    assert_eq!(seat.dones(), 0);
    seat.hook(helper_ends("a1", "Found it"));
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.dones(), 1);
}

#[test]
fn an_agent_that_goes_on_after_the_stop_does_not_end_with_the_helper() {
    // What the Stop said is not so any more once the agent speaks for itself again: a new prompt, a tool call of its own, or the
    // hand-back of a helper's report (which Claude Code puts to the agent as a prompt).
    let goes_on = [
        prompt("and now the docs"),
        json!({"hook_event_name": "PostToolUse", "tool_name": "Read", "tool_input": {"file_path": "/work/b.rs"}, "session_id": "s-held"}),
        json!({"hook_event_name": "UserPromptSubmit", "session_id": "s-held",
               "prompt": "<agent-message from=\"a1\">\n[Subagent hand-back] It is done. The report follows:\n  Found it\n</agent-message>"}),
    ];
    for next in goes_on {
        let seat = seat(false);
        seat.hook(prompt("review it"));
        seat.hook(helper_starts("a1"));
        seat.hook(helper_starts("a2"));
        seat.hook(stop("Started the review"));
        let _ = seat.dones();
        seat.hook(next.clone());
        assert_eq!(seat.state(), Some(AgentState::Working), "{next}");
        // A helper that ends later does not make the agent Done in the middle of its work.
        seat.hook(helper_ends("a2", "Found it"));
        seat.hook(helper_ends("a1", "Found it"));
        assert_eq!(seat.state(), Some(AgentState::Working), "{next}");
        assert_eq!(seat.dones(), 0, "{next}");
        // Its own next Stop is the end.
        seat.hook(stop("That is all"));
        assert_eq!(seat.state(), Some(AgentState::Done), "{next}");
        assert_eq!(seat.dones(), 1, "{next}");
    }
}

#[test]
fn what_is_not_the_end_of_a_turn_is_not_kept() {
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    let _ = seat.dones();
    // A failure is told at once, helper or not.
    seat.hook(json!({"hook_event_name": "StopFailure", "message": "rate limit", "session_id": "s-held"}));
    assert_eq!(seat.state(), Some(AgentState::Error));

    // What Cursio sees of the screen (the agent was interrupted: it says no Stop) is the pane's own word and is not kept for a helper.
    let seat = seat_with_helper_at_work();
    {
        let pane = seat.server.pane(PANE).unwrap();
        let mut inner = lock(&pane.inner);
        seat.server.apply_said(&pane, &mut inner, Said::of(AgentState::Done, Some("Interrupted")));
    }
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert!(seat.status().unwrap().subagents.iter().all(|sub| sub.done), "and its helpers went with it");
}

fn seat_with_helper_at_work() -> Seat {
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    seat
}

#[test]
fn the_panes_a_manager_began_are_not_helpers_that_its_stop_waits_for() {
    // A Manager that ends its turn while the helpers it started in panes work is Done: their reports are typed into it when it is idle, and
    // that is how it is woken. Those helpers are told as `pane-N` notes, which are the server's own and not an agent's.
    let seat = seat(false);
    let _child = seat.server.add_test_pane(CHILD, Some(PANE), "claude", None);
    seat.hook(prompt("run the helpers"));
    seat.server.say_test_pane(CHILD, AgentState::Working, Some("claude"), None);
    let working = seat.status().expect("a status");
    assert!(working.subagents.iter().any(|sub| sub.id == format!("pane-{CHILD}") && !sub.done), "the child is a note of the Manager");
    let _ = seat.dones();
    seat.hook(stop("The helpers are started"));
    assert_eq!(seat.state(), Some(AgentState::Done), "the Manager is Done while its panes work");
    assert_eq!(seat.dones(), 1);
}

#[test]
fn a_thread_is_told_of_its_end_by_its_own_protocol_and_is_never_kept() {
    // A Thread's turn ends by what the agent's protocol says (`stopReason`), which the engine says in the same words; there is no
    // helper's end to wait for, and one that never says it would keep the Thread at work for good.
    let seat = seat(true);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    let _ = seat.dones();
    seat.hook(stop("Started the review"));
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.dones(), 1);
}

#[test]
fn a_stop_kept_goes_with_what_the_agent_said_when_the_session_ends() {
    // A session that ends says the agent is no longer anything in particular: the Stop that was kept goes with it, and a helper that
    // begins and ends after that does not bring it back.
    let seat = seat(false);
    seat.hook(prompt("review it"));
    seat.hook(helper_starts("a1"));
    seat.hook(stop("Started the review"));
    seat.hook(json!({"hook_event_name": "SessionEnd", "session_id": "s-held"}));
    assert_eq!(seat.status(), None, "what it said is gone");
    let _ = seat.dones();
    seat.hook(helper_starts("b1"));
    seat.hook(helper_ends("b1", "Found it"));
    assert_ne!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.dones(), 0);
}
