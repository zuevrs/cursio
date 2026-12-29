//! The check of a turn at its end, on the server (b1508, his A828: «проверка после хода»): the Done that an agent says is kept for the plugins that check
//! turns, and is said as it was, or held with a plugin's reason, or let go by the person's own `Done anyway`.
//!
//! The words are the ones a hook or a Thread's own engine tells the server's door (`Request::Status`, given to `Server::handle`). The panes are the server's test
//! panes (no program, no terminal) and the plugin host is a stand-in handle that records what it was asked (`plugin_host::StandIn`), so no process is started and
//! no agent runs. What the person is told is what a window attached to the pane hears: the window says `Finished` once for each Done that it is told of, so the
//! Dones heard are counted.

use super::*;
use crate::activity::Now;
use crate::plugin_host::StandIn;
use crate::plugin_proto::TurnCheckParams;
use crate::turn_check::{Outcome, Verdict};

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const PANE: u32 = 4410;
const HELPER: u32 = 4411;

type Frame = Arc<Vec<u8>>;

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    heard: mpsc::Receiver<Frame>,
    asked: StandIn,
    /// What would be typed into the pane: kept so that the pane's input has somewhere to go.
    _typed: mpsc::Receiver<Vec<u8>>,
    /// The far end of the window's socket, kept open.
    _far_end: UnixStream,
}

/// What a window attached to the pane was told since it last looked.
struct Told(Vec<Reply>);

impl Told {
    /// How many different Dones: each is a `Finished` for the person.
    fn dones(&self) -> usize {
        let mut serials = Vec::new();
        for reply in &self.0 {
            if let Reply::Info { pane, status: Some(status), .. } = reply
                && *pane == PANE
                && status.state == AgentState::Done
                && !serials.contains(&status.serial)
            {
                serials.push(status.serial);
            }
        }
        serials.len()
    }

    /// The holds that were told for the pane, in order (`None` is a hold that is gone).
    fn holds(&self) -> Vec<Option<wire::TurnHold>> {
        self.0
            .iter()
            .filter_map(|reply| match reply {
                Reply::TurnHold { pane, hold } if *pane == PANE => Some(hold.clone()),
                _ => None,
            })
            .collect()
    }
}

/// A server with one agent's pane that a window is attached to, and a plugin host that says `checkers` plugins check turns (none at all where it is none).
fn seat_of(checkers: Option<usize>, chat: bool) -> Seat {
    let server = Server::new_test_server();
    let typed = server.add_test_pane(PANE, None, "claude", chat.then_some("a thread"));
    // A window of the person: it looks at the pane (it hears the pane's status) and it is one of the windows that a hold is told to (`outside`).
    let (out, heard) = mpsc::sync_channel::<Frame>(1024);
    let (stream, far_end) = UnixStream::pair().expect("a pair of sockets");
    let window = Arc::new(Client { id: 1, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: true, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    lock(&server.clients).push(window.clone());
    lock(&server.pane(PANE).expect("the pane").inner).subscribers.push(window.clone());
    let (handle, asked) = StandIn::new(checkers.unwrap_or(0));
    if checkers.is_some() {
        *lock(&server.plugins) = Some(handle);
    }
    Seat { server, window, heard, asked, _typed: typed, _far_end: far_end }
}

fn seat(checkers: usize) -> Seat {
    seat_of(Some(checkers), false)
}

/// What an agent says of itself, as the door of the server is given it.
fn word(state: AgentState, message: Option<&str>) -> Request {
    Request::Status {
        background: None,
        pane: PANE,
        state: Some(state),
        message: message.map(str::to_string),
        task: None,
        activity: None,
        agent: Some("Claude Code".to_string()),
        subagent: None,
        session: None,
        act: None,
    }
}

fn holds(plugin: &str, reason: &str) -> Outcome {
    Outcome { verdict: Verdict::Hold, plugin: plugin.to_string(), reason: reason.to_string() }
}

fn asks(plugin: &str, reason: &str) -> Outcome {
    Outcome { verdict: Verdict::Ask, ..holds(plugin, reason) }
}

impl Seat {
    fn say(&self, request: Request) {
        assert!(self.server.handle(&self.window, request), "the connection goes on");
    }

    fn told(&self) -> Told {
        let mut replies = Vec::new();
        for frame in self.heard.try_iter() {
            let mut bytes = &frame[..];
            if let Some(wire::Outgoing::Reply(reply)) = wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()) {
                replies.push(reply);
            }
        }
        Told(replies)
    }

    fn status(&self) -> Option<wire::PaneStatus> {
        lock(&self.server.pane(PANE).expect("the pane").inner).status.clone()
    }

    fn state(&self) -> Option<AgentState> {
        self.status().map(|status| status.state)
    }

    /// The asks that the host was given: the check is asked from a thread of its own (the files of the turn are read first), so it is waited for.
    fn asked_of(&self, count: usize) -> Vec<(u64, TurnCheckParams)> {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let mut got = Vec::new();
        while got.len() < count && Instant::now() < until {
            got.extend(self.asked.asked());
            if got.len() < count {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        got
    }

    fn the_ask(&self) -> (u64, TurnCheckParams) {
        let mut got = self.asked_of(1);
        assert_eq!(got.len(), 1, "the host was asked once");
        got.remove(0)
    }

    /// Nothing is asked of the host, though a moment is given for an ask to come.
    fn nothing_asked(&self) {
        std::thread::sleep(Duration::from_millis(120));
        assert!(self.asked.asked().is_empty(), "the host was not asked");
    }

    /// A pane at work whose Done is then said and kept for the plugins: the window has been told of the work, and of nothing else.
    fn works_and_stops(&self, said: &str) -> (u64, TurnCheckParams) {
        self.say(word(AgentState::Working, None));
        let _ = self.told();
        self.say(word(AgentState::Done, Some(said)));
        self.the_ask()
    }
}

#[test]
fn with_no_plugin_that_checks_turns_the_stop_is_done_at_once_as_it_always_was() {
    for seat in [seat_of(None, false), seat(0)] {
        seat.say(word(AgentState::Working, None));
        let _ = seat.told();
        seat.say(word(AgentState::Done, Some("All green")));
        assert_eq!(seat.state(), Some(AgentState::Done), "not kept for a moment");
        assert_eq!(seat.told().dones(), 1);
        seat.nothing_asked();
    }
}

#[test]
fn a_stop_is_kept_while_the_plugins_are_asked_and_a_pass_says_it_once_as_it_was() {
    let seat = seat(1);
    let (token, params) = seat.works_and_stops("All green");
    // Kept: the pane is at work still, and nobody is told of a Done (never Finished and then Held).
    assert_eq!(seat.state(), Some(AgentState::Working));
    let told = seat.told();
    assert_eq!(told.dones(), 0);
    assert!(told.holds().is_empty());
    // The plugins are told the turn: which pane, what the agent said, which agent.
    assert_eq!((params.pane, params.summary.as_str(), params.agent.as_str()), (PANE, "All green", "Claude Code"));
    assert!(params.ts > 0 && params.changed.is_empty(), "no checkpoint is kept for a pane with no folder, and none is made for it");

    seat.server.turn_check_done(token, Outcome::pass());
    let status = seat.status().expect("a status");
    assert_eq!(status.state, AgentState::Done);
    assert_eq!(status.message.as_deref(), Some("All green"), "the Done as it was said");
    assert_eq!(seat.told().dones(), 1, "Finished once");

    // The same answer again, or one for a turn that is not waiting, changes nothing.
    seat.server.turn_check_done(token, holds("Tests", "late"));
    assert_eq!(seat.state(), Some(AgentState::Done));
    assert_eq!(seat.told().dones(), 0);
}

#[test]
fn a_hold_makes_the_pane_need_the_person_in_the_words_of_the_hold_and_finished_never_comes() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    seat.server.turn_check_done(token, holds("Tests", "the suite is red"));

    let status = seat.status().expect("a status");
    assert_eq!(status.state, AgentState::Waiting, "the waiting state that every wait has: no new state");
    assert_eq!(status.message.as_deref(), Some("Held by Tests: the suite is red"));
    let doing = status.doing.expect("typed words");
    assert_eq!(doing.now, Some(Now::Asks("Held by Tests: the suite is red".to_string())), "the rail says it as it says a question");
    let told = seat.told();
    assert_eq!(told.dones(), 0, "no Finished, now or later, for a turn that is held");
    assert_eq!(told.holds(), vec![Some(wire::TurnHold { plugin: "Tests".into(), reason: "the suite is red".into(), ask: false })]);
    // And a window that joins later is told the hold that stands.
    assert!(matches!(seat.server.turn_holds().as_slice(), [Reply::TurnHold { pane: PANE, hold: Some(hold) }] if hold.reason == "the suite is red"));
}

#[test]
fn an_ask_is_a_hold_that_asks_done_and_the_windows_are_told_so() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    seat.server.turn_check_done(token, asks("Tests", "Is 3 red tests fine?"));
    assert_eq!(seat.state(), Some(AgentState::Waiting));
    assert_eq!(seat.told().holds(), vec![Some(wire::TurnHold { plugin: "Tests".into(), reason: "Is 3 red tests fine?".into(), ask: true })]);
}

#[test]
fn done_anyway_says_the_kept_done_once_and_the_notice_of_a_finished_turn_comes_then() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    seat.server.turn_check_done(token, asks("Tests", "Is 3 red tests fine?"));
    let _ = seat.told();

    seat.say(Request::TurnRelease { pane: PANE });
    let status = seat.status().expect("a status");
    assert_eq!(status.state, AgentState::Done, "the turn counts done");
    assert_eq!(status.message.as_deref(), Some("All green"), "as the agent said it, and not as the plugin held it");
    let told = seat.told();
    assert_eq!(told.dones(), 1, "Finished, once, now");
    assert_eq!(told.holds(), vec![None], "the hold is gone from every window");
    assert!(seat.server.turn_holds().is_empty());

    // Nothing is held now: the person's button is no door for anything else.
    assert!(seat.server.turn_release(PANE).is_err());
    assert!(seat.server.turn_release(PANE + 777).is_err(), "and a pane that is not there says so");
    assert_eq!(seat.told().dones(), 0);
}

#[test]
fn the_agent_going_on_ends_the_hold_and_the_held_turn_is_never_counted_done() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    seat.server.turn_check_done(token, holds("Tests", "the suite is red"));
    let _ = seat.told();

    // The person told the agent, and it goes on: the hold is over, and no Done was said for the turn that it held.
    seat.say(word(AgentState::Working, Some("fix it")));
    assert_eq!(seat.state(), Some(AgentState::Working));
    let told = seat.told();
    assert_eq!(told.holds(), vec![None]);
    assert_eq!(told.dones(), 0);
    assert!(seat.server.turn_holds().is_empty());

    // The next turn's end is checked afresh.
    seat.say(word(AgentState::Done, Some("Fixed")));
    let (second, params) = seat.the_ask();
    assert_ne!(second, token, "its own ask");
    assert_eq!(params.summary, "Fixed");
    seat.server.turn_check_done(second, Outcome::pass());
    assert_eq!(seat.told().dones(), 1);
}

#[test]
fn the_same_stop_told_twice_and_the_notice_that_follows_a_stop_add_nothing_while_it_is_checked_or_held() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    // A second reporter says the same Stop while the plugins are asked: no second ask, no second Done.
    seat.say(word(AgentState::Done, Some("All green")));
    seat.nothing_asked();
    seat.server.turn_check_done(token, holds("Tests", "the suite is red"));
    let held = seat.status().expect("a status");
    let _ = seat.told();

    // The Stop again, and the notice that the agent waits for the person (Claude Code says it a minute after a Stop): the hold stands as it was.
    seat.say(word(AgentState::Done, Some("All green")));
    seat.say(word(AgentState::Waiting, Some("Claude is waiting for your input")));
    let now = seat.status().expect("a status");
    assert_eq!((now.state, now.message.clone(), now.serial), (AgentState::Waiting, held.message.clone(), held.serial));
    assert_eq!(seat.told().dones(), 0);
    seat.nothing_asked();
}

#[test]
fn an_answer_that_comes_after_the_agent_spoke_for_itself_is_for_nobody() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    // The person typed to the agent before the plugins answered: the Done that was kept is not what the pane says now.
    seat.say(word(AgentState::Working, Some("one more thing")));
    let _ = seat.told();
    seat.server.turn_check_done(token, holds("Tests", "the suite is red"));
    assert_eq!(seat.state(), Some(AgentState::Working), "no hold on a turn that is not the one that was checked");
    let told = seat.told();
    assert!(told.holds().is_empty() && told.dones() == 0);
    assert!(seat.server.turn_holds().is_empty());
}

#[test]
fn a_host_that_never_answers_is_a_pass_when_the_server_looks_again_and_not_before() {
    let seat = seat(1);
    let _ = seat.works_and_stops("All green");
    let pane = seat.server.pane(PANE).expect("the pane");
    seat.server.watch_turn_check(&pane);
    assert_eq!(seat.state(), Some(AgentState::Working), "a host that is slow is waited for");

    // The ask is old enough that the host cannot be answering any more.
    if let turn_gate::Phase::Checking { since, .. } = &mut lock(&pane.inner).turn_check {
        *since = Instant::now().checked_sub(Duration::from_secs(60)).expect("a clock that has run for a minute");
    }
    seat.server.watch_turn_check(&pane);
    assert_eq!(seat.state(), Some(AgentState::Done), "the check fails open: the Done as it was said");
    assert_eq!(seat.status().and_then(|status| status.message).as_deref(), Some("All green"));
    assert_eq!(seat.told().dones(), 1);
}

#[test]
fn a_pane_that_ended_while_its_turn_was_checked_is_not_held() {
    let seat = seat(1);
    let (token, _) = seat.works_and_stops("All green");
    lock(&seat.server.pane(PANE).expect("the pane").inner).exited = Some(0);
    let _ = seat.told();
    seat.server.turn_check_done(token, holds("Tests", "the suite is red"));
    assert_ne!(seat.state(), Some(AgentState::Waiting));
    assert!(seat.told().holds().is_empty());
    assert!(seat.server.turn_holds().is_empty());
}

#[test]
fn a_thread_that_tells_its_turn_end_to_the_server_is_checked_as_a_terminal_is() {
    let seat = seat_of(Some(1), true);
    let (token, _) = seat.works_and_stops("Here is the plan");
    assert_eq!(seat.state(), Some(AgentState::Working));
    seat.server.turn_check_done(token, asks("Plan check", "Two steps have no test. Done?"));
    let status = seat.status().expect("a status");
    assert_eq!(status.state, AgentState::Waiting);
    assert_eq!(status.message.as_deref(), Some("Held by Plan check: Two steps have no test. Done?"));
    assert!(matches!(seat.told().holds().as_slice(), [Some(hold)] if hold.ask));
    seat.say(Request::TurnRelease { pane: PANE });
    assert_eq!(seat.state(), Some(AgentState::Done));
}

#[test]
fn a_helper_that_is_held_reaches_its_manager_as_an_ordinary_wait() {
    let seat = seat(1);
    let _helper_typed = seat.server.add_test_pane(HELPER, Some(PANE), "claude", None);
    let helper = seat.server.pane(HELPER).expect("the helper");
    seat.say(Request::Status {
        background: None,
        pane: HELPER,
        state: Some(AgentState::Working),
        message: None,
        task: None,
        activity: None,
        agent: Some("Claude Code".to_string()),
        subagent: None,
        session: None,
        act: None,
    });
    seat.say(Request::Status {
        background: None,
        pane: HELPER,
        state: Some(AgentState::Done),
        message: Some("Done 1".to_string()),
        task: None,
        activity: None,
        agent: Some("Claude Code".to_string()),
        subagent: None,
        session: None,
        act: None,
    });
    let mut got = seat.asked_of(1);
    assert_eq!(got.len(), 1, "the helper's turn end is checked too");
    let (token, params) = got.remove(0);
    assert_eq!(params.pane, HELPER);
    seat.server.turn_check_done(token, holds("Tests", "the suite is red"));
    assert_eq!(lock(&helper.inner).status.as_ref().map(|status| status.state), Some(AgentState::Waiting));
    // The Manager is told what it is told of any helper that waits: no new word, and never a Done for a turn that a plugin holds.
    let manager = seat.status();
    assert!(manager.is_none_or(|status| status.state != AgentState::Done), "the Manager is not told that the helper is done");
}
