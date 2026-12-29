//! A name that an agent gives its session in the middle of a turn (`session_info_update` with a title: b637, `fix179_switch_followups` t9).
//!
//! The Thread's engine told that name to the server as the pane's task, in a word that carried the turn's state again. The server reads a task as the
//! beginning of a turn: it forgot the steps of the turn, the helpers that were at work and the clock (a word with a task and `Working` starts the clock
//! again), and a word with no state at all is "nothing is going on" and cleared the pane. So a Thread whose agent named itself in the middle of a turn
//! lost its helpers and said it had worked for a few seconds. The name is now told alone (no state, no words, no step, no helper), and here is the half
//! of the pin that the server owns: it changes the pane's task and touches nothing else. The engine's half is in `acp/tests/titles.rs`.
//!
//! The words are the requests that the engine's thread sends (`hooks::tell`), given to the server's own door, `Server::handle`, on a test pane with no
//! program: no pseudo-terminal is opened and no agent is started.

use super::*;

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const PANE: u32 = 4320;

type Frame = Arc<Vec<u8>>;

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    heard: mpsc::Receiver<Frame>,
    /// What would be typed into the pane: kept so that the pane's input has somewhere to go.
    _typed: mpsc::Receiver<Vec<u8>>,
}

/// A server with the pane of a Thread that a window is attached to.
fn seat() -> Seat {
    let server = Server::new_test_server();
    let typed = server.add_test_pane(PANE, None, "omp", Some("a thread"));
    let (window, heard) = light_tests::window(1);
    lock(&server.pane(PANE).expect("the pane").inner).subscribers.push(window.clone());
    Seat { server, window, heard, _typed: typed }
}

/// What the engine tells of a turn: a state, with the words of the turn or of a step.
fn word(state: AgentState, task: Option<&str>, message: Option<&str>, activity: Option<&str>) -> Request {
    Request::Status {
        background: None,
        pane: PANE,
        state: Some(state),
        message: message.map(str::to_string),
        task: task.map(str::to_string),
        activity: activity.map(str::to_string),
        agent: Some("omp".to_string()),
        subagent: None,
        session: Some("title-session".to_string()),
        act: None,
    }
}

/// What the engine tells of one helper of the agent.
fn helper(id: &str, task: &str) -> Request {
    Request::Status {
        background: None,
        pane: PANE,
        state: None,
        message: None,
        task: None,
        activity: None,
        agent: Some("omp".to_string()),
        subagent: Some(SubagentNote { id: id.to_string(), name: Some("Explore".to_string()), task: Some(task.to_string()), activity: None, done: false }),
        session: None,
        act: None,
    }
}

/// What the engine tells when the agent names the session in the middle of a turn: the name, and nothing else.
fn name(title: &str) -> Request {
    Request::Status {
        background: None,
        pane: PANE,
        state: None,
        message: None,
        task: Some(title.to_string()),
        activity: None,
        agent: Some("omp".to_string()),
        subagent: None,
        session: Some("title-session".to_string()),
        act: None,
    }
}

/// What the engine tells when it has nothing to tell and what was is gone.
fn nothing() -> Request {
    Request::Status { pane: PANE, state: None, message: None, task: None, activity: None, agent: None, subagent: None, session: None, act: None, background: None }
}

impl Seat {
    fn say(&self, request: Request) {
        assert!(self.server.handle(&self.window, request), "the connection goes on");
    }

    fn status(&self) -> Option<wire::PaneStatus> {
        lock(&self.server.pane(PANE).expect("the pane").inner).status.clone()
    }

    fn turn_began(&self) -> Instant {
        lock(&self.server.pane(PANE).expect("the pane").inner).turn_started_at
    }

    /// Puts the beginning of the turn back, as if the turn had been at work for `secs` already.
    fn began_ago(&self, secs: u64) -> Instant {
        let began = crate::testkit::past::ago(Duration::from_secs(secs));
        lock(&self.server.pane(PANE).expect("the pane").inner).turn_started_at = began;
        began
    }

    /// The last status that the attached window was told of the pane since it was last asked.
    fn told_last(&self) -> Option<wire::PaneStatus> {
        let mut last = None;
        for frame in self.heard.try_iter() {
            let mut bytes = &frame[..];
            if let Some(wire::Outgoing::Reply(Reply::Info { pane: PANE, status: Some(status), .. })) =
                wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok())
            {
                last = Some(status);
            }
        }
        last
    }
}

#[test]
fn a_name_told_alone_in_the_middle_of_a_turn_leaves_the_helpers_the_steps_and_the_clock_of_the_turn() {
    let seat = seat();
    seat.say(word(AgentState::Working, Some("review it"), None, None));
    seat.say(word(AgentState::Working, None, None, Some("Reading a.rs")));
    seat.say(helper("a1", "Read the parser"));
    seat.say(helper("a2", "Read the lexer"));
    let before = seat.status().expect("the pane is at work");
    assert_eq!((before.state, before.subagents.len(), before.activity.as_deref()), (AgentState::Working, 2, Some("Reading a.rs")), "{before:?}");
    // The turn began a minute and a half ago, and the window has been told all of it.
    let began = seat.began_ago(90);
    let _ = seat.told_last();

    seat.say(name("Review the parser"));

    let after = seat.status().expect("a name does not end what the pane was at: it is still at work");
    assert_eq!(after.task.as_deref(), Some("Review the parser"), "the name is the pane's task now");
    assert_eq!(
        (after.state, after.serial, after.message.as_deref(), after.activity.as_deref()),
        (before.state, before.serial, before.message.as_deref(), before.activity.as_deref()),
        "a name is no new word of the turn: the same state, the same number, the same step"
    );
    assert_eq!(after.subagents, before.subagents, "the two helpers are still at work");
    assert!(after.subagents.len() == 2 && after.subagents.iter().all(|sub| !sub.done), "{:?}", after.subagents);
    assert_eq!(after.doing, before.doing, "what the pane does is what it did");
    assert_eq!(seat.turn_began(), began, "the clock of the turn goes on and does not begin again");
    // And the window is told the name with the rest as it was.
    let told = seat.told_last().expect("the window is told the new name");
    assert_eq!((told.task.as_deref(), told.subagents.len(), told.state), (Some("Review the parser"), 2, AgentState::Working), "{told:?}");
}

#[test]
fn a_name_told_alone_while_a_question_is_open_keeps_the_question_and_its_number() {
    let seat = seat();
    seat.say(word(AgentState::Working, Some("run the tests"), None, None));
    seat.say(word(AgentState::Waiting, None, Some("Permission: cargo test"), None));
    let before = seat.status().expect("the pane waits");
    assert_eq!(before.state, AgentState::Waiting, "{before:?}");
    let _ = seat.told_last();

    seat.say(name("Run the tests"));

    let after = seat.status().expect("the pane still waits");
    assert_eq!((after.state, after.serial, after.message.as_deref()), (AgentState::Waiting, before.serial, Some("Permission: cargo test")), "{after:?}");
    assert_eq!(after.task.as_deref(), Some("Run the tests"));
}

#[test]
fn a_name_told_alone_to_a_pane_that_is_done_or_has_said_nothing_changes_nothing() {
    let seat = seat();
    // A Thread that has had no turn: a name is only a name, and the pane has no word of work to put it on.
    seat.say(name("Fresh Thread"));
    assert_eq!(seat.status(), None, "a name is no news of a turn: it does not give a pane a status");
    assert_eq!(seat.told_last(), None, "and the window is told nothing");
    // A turn that ended keeps what it said until the next turn (b586: the same end told again rings nothing); the name is shown in the Thread and on
    // the tab, and the rail's task line keeps the person's words.
    seat.say(word(AgentState::Working, Some("fix it"), None, None));
    seat.say(word(AgentState::Done, None, Some("Fixed it."), None));
    let ended = seat.status().expect("the turn ended");
    assert_eq!(ended.state, AgentState::Done);
    let _ = seat.told_last();
    seat.say(name("Fix the parser"));
    assert_eq!(seat.status().as_ref(), Some(&ended), "the end of the turn is as it was said");
    assert_eq!(seat.told_last(), None, "and nothing is told again of it");
}

#[test]
fn a_word_with_nothing_in_it_still_clears_the_pane_and_a_word_with_a_task_still_begins_a_turn() {
    let seat = seat();
    seat.say(word(AgentState::Working, Some("review it"), None, Some("Reading a.rs")));
    seat.say(helper("a1", "Read the parser"));
    assert_eq!(seat.status().map(|status| status.subagents.len()), Some(1));
    // A word that has a task AND a state is the beginning of a turn: the helpers of the last one are not this one's, and the clock begins again.
    seat.began_ago(90);
    seat.say(word(AgentState::Working, Some("now the lexer"), None, None));
    let status = seat.status().expect("at work");
    assert_eq!((status.task.as_deref(), status.subagents.len(), status.activity.as_deref()), (Some("now the lexer"), 0, None), "{status:?}");
    assert!(seat.turn_began().elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "a new turn begins its clock again");
    // And a word with nothing in it is what an agent says when nothing is going on: the pane is cleared.
    seat.say(nothing());
    assert_eq!(seat.status(), None);
}

#[test]
fn a_new_owner_cannot_inherit_the_previous_session_even_on_an_identical_end() {
    let seat = seat();
    seat.say(word(AgentState::Working, None, None, None));
    let replace = |mut request: Request| {
        if let Request::Status { agent, session, .. } = &mut request {
            *agent = Some("another".into());
            *session = None;
        }
        request
    };
    seat.say(replace(name("next")));
    assert_eq!(seat.status().unwrap().session, None);
    seat.say(word(AgentState::Done, None, None, None));
    assert!(seat.status().unwrap().session.is_some());
    seat.say(replace(word(AgentState::Done, None, None, None)));
    let status = seat.status().unwrap();
    assert_eq!(status.agent.as_deref(), Some("another"));
    assert_eq!(status.session, None);
}
