//! What a run of an agent says of itself, told to a window as ONE `Said` (`vendors::session_actions`): from the recorded starts of Claude Code, Codex and omp, from a start that is begun
//! again, and from an agent that refuses the way a message is taken into a turn. Recordings and stand-in agents, never a real one.

use super::cassette::Cassette;
use super::*;
use crate::accounts;
use crate::chat::ChatLog;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use crate::vendors::session_actions::ways::{Message, Want, Way};
use crate::vendors::session_actions::{Ability, Action, Block, Evidence, Fork, Live, Route, Said, SessionActions, Target};

/// A time to give the store of accounts: it keeps names, and no test here reads it back.
const NOW: i64 = 1_760_000_000;

const CLAUDE: &str = "claude-0.99.0-handshake";
const CODEX: &str = "codex-2.3.0-handshake";
const OMP_ACP: &str = "omp-18.13.3-acp-handshake";
const OMP_RPC: &str = "omp-18.13.3-rpc-pong";

/// Every `Said` that the window was told, in order.
fn declared(told: &[chat::Event]) -> Vec<Said> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Declared { said } => Some(said.clone()),
            _ => None,
        })
        .collect()
}

/// The last single fact of a kind that the window was told.
fn last_fact(told: &[chat::Event], pick: impl Fn(&chat::Event) -> Option<bool>) -> Option<bool> {
    told.iter().rev().find_map(pick)
}

/// The log of a window that was told all of `told`.
fn window_told(told: &[chat::Event]) -> ChatLog {
    let mut log = ChatLog::default();
    for event in told {
        log.apply(event.clone());
    }
    log
}

fn view_of(log: &ChatLog, live: Live) -> SessionActions {
    log.session_actions(Target::default(), live)
}

#[test]
fn every_recorded_start_is_told_as_one_said_that_says_what_the_single_facts_say() {
    for (wire, key, route) in [(CLAUDE, "claude", Route::Acp), (CODEX, "codex", Route::Acp), (OMP_ACP, "omp", Route::Acp), (OMP_RPC, "omp", Route::OmpRpc)] {
        let told = Cassette::load(wire).heard();
        let all = declared(&told);
        assert!(all.len() >= 2, "{wire}: a start, and what the agent answered: {all:?}");
        // The start says nothing of the agent's own, so that what the connection before it said is not the window's view of this one.
        let (first, said) = (&all[0], all.last().unwrap());
        assert!(!first.spoke && first.agent == key && first.route == route, "{wire}: {first:?}");
        assert!(said.spoke && said.agent == key && said.route == route && said.run == first.run, "{wire}: {said:?}");
        // The single facts that were always told are what the same words make.
        let image = last_fact(&told, |event| match event {
            chat::Event::Takes { image } => Some(*image),
            _ => None,
        });
        assert_eq!(image, Some(said.image), "{wire}: pictures");
        let forks = last_fact(&told, |event| match event {
            chat::Event::Forkable { can } => Some(*can),
            _ => None,
        });
        assert_eq!(forks, Some(said.fork != Fork::None), "{wire}: fork");
        let in_turn = last_fact(&told, |event| match event {
            chat::Event::TakesInTurn { can } => Some(*can),
            _ => None,
        });
        assert_eq!(in_turn.unwrap_or(false), said.whole_in_turn, "{wire}: the whole message into a turn");
        // Nothing of an account was said: no profile was in use, and none is looked at.
        assert!(said.account.is_empty() && !said.account_watched, "{wire}: {said:?}");
    }
}

#[test]
fn the_words_of_each_agent_are_the_ones_it_recorded() {
    let claude = declared(&Cassette::load(CLAUDE).heard()).pop().unwrap();
    assert_eq!((claude.name.as_str(), claude.version.as_str()), ("Claude Agent", "0.99.0"));
    assert!(claude.load && claude.resume && claude.image && claude.embedded && claude.steering && claude.whole_in_turn);
    assert_eq!(claude.fork, Fork::Session);
    // Codex says the same word of steering, and the Thread has no request for it in this adapter: the message does not go into the turn whole.
    let codex = declared(&Cassette::load(CODEX).heard()).pop().unwrap();
    assert_eq!(codex.version, "2.3.0");
    assert!(codex.load && codex.resume && codex.image && codex.steering && !codex.whole_in_turn);
    assert_eq!(codex.fork, Fork::Session);
    // The audio block that an agent takes in a message is not asked of any of the three, and nothing here reads it as a call.
    assert!(!claude.audio && !codex.audio);
    // omp over RPC is answered in its place by the bridge: the route says so, and the version is the bridge's word.
    let omp = declared(&Cassette::load(OMP_RPC).heard()).pop().unwrap();
    assert_eq!(omp.route, Route::OmpRpc);
    assert_eq!(omp.version, "rpc");
    assert!(!omp.whole_in_turn, "omp's follow-up carries words and nothing else");
}

#[test]
fn the_view_that_a_window_makes_of_each_recorded_start_keeps_the_agent_and_the_card_apart() {
    let idle = || Live::idle();
    let claude = view_of(&window_told(&Cassette::load(CLAUDE).heard()), idle());
    assert_eq!((claude.steer, claude.steer_files), (Ability::Confirmed(Evidence::Said), Ability::Confirmed(Evidence::Said)));
    assert_eq!(claude.fork, Ability::Confirmed(Evidence::Said));
    assert_eq!(claude.native_call, Ability::Unsupported(Evidence::Recorded));
    // Codex: the card records the request, and the agent said nothing against it; the request carries words only.
    let codex = view_of(&window_told(&Cassette::load(CODEX).heard()), idle());
    assert_eq!((codex.steer, codex.steer_files), (Ability::Confirmed(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded)));
    assert_eq!(codex.fork, Ability::Confirmed(Evidence::Said));
    assert_eq!(codex.native_call, Ability::Unsupported(Evidence::Recorded));
    // omp over RPC: not one answer in the view is the agent's own word.
    let omp = view_of(&window_told(&Cassette::load(OMP_RPC).heard()), idle());
    for (action, ability) in omp.all() {
        assert_ne!(ability.evidence(), Some(Evidence::Said), "{action:?}: a bridge's answer is not the agent's word");
    }
    assert!(omp.steer.confirmed_in_principle() && !omp.steer_files.confirmed_in_principle());
}

/// A Thread of Codex that is at work on `first`, with this message waiting behind it: a stand-in agent.
fn codex_with_a_message_waiting(words: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    talk
}

fn steers_sent(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == "turn/steer").cloned().collect()
}

#[test]
fn an_adapter_that_has_no_such_method_is_told_once_and_not_asked_again_in_that_run() {
    let mut talk = codex_with_a_message_waiting("read these notes");
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    let steer = steers_sent(&talk).pop().expect("the card's request is the way that Codex takes a message into a turn");
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "error": {"code": crate::acp::wire::NO_SUCH_METHOD, "message": "Method not found"}}));
    let told = talk.heard();
    let said = declared(&told).pop().expect("the refusal is told");
    assert_eq!(said.refused, [Action::Steer]);
    assert!(said.spoke, "what it said before is kept: {said:?}");
    // The window that was told makes the view of it: no way of taking a message into a turn, and the key that steers queues instead.
    let log = window_told(&told);
    let view = view_of(&log, Live::at_work());
    assert_eq!((view.steer, view.steer_files), (Ability::Unsupported(Evidence::Seen), Ability::Unsupported(Evidence::Seen)));
    assert_eq!(view.way(Want::Steer(Message::default())), Way::AfterTurn);
    assert!(log.send_now_tip().is_some(), "the tip of Send now says that it starts a new turn");
    // A second message: the engine does not ask for the same method again. The turn is stopped for it, as it is for an agent that has no other way.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "again".into() });
    assert_eq!(steers_sent(&talk).len(), 1, "{:?}", talk.sent_methods());
    assert!(talk.sent_methods().iter().any(|method| method == "session/cancel"), "{:?}", talk.sent_methods());
}

#[test]
fn a_relay_that_takes_the_steer_leaves_the_view_as_the_card_records_it_and_is_asked_again() {
    // The relay of a session that was gone back to answers `turn/steer` itself, so for the same stand-in nothing is refused: what the card records stands, and the next steer is sent too.
    let mut talk = codex_with_a_message_waiting("read these notes");
    let mut all = talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    let steer = steers_sent(&talk).pop().expect("a steer");
    all.extend(talk.heard());
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "result": {"turnId": "turn-1"}}));
    let told = talk.heard();
    assert!(declared(&told).is_empty(), "a request that was taken refuses nothing: {told:?}");
    all.extend(told);
    talk.says(chat::Input::Say { text: "and this".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "and this".into() });
    assert_eq!(steers_sent(&talk).len(), 2, "{:?}", talk.sent_methods());
    all.extend(talk.heard());
    let view = view_of(&window_told(&all), Live::at_work());
    assert_eq!((view.steer, view.steer_files), (Ability::Confirmed(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded)));
    assert_eq!(view.way(Want::Steer(Message::default())), Way::IntoTurn);
    assert_eq!(view.way(Want::Steer(Message { files: true, slash: false })), Way::AfterTurn, "its request carries words and nothing else");
}

#[test]
fn another_failure_of_a_steer_is_not_a_refusal_of_the_method() {
    let mut talk = codex_with_a_message_waiting("read these notes");
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    let steer = steers_sent(&talk).pop().expect("a steer");
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "error": {"code": -32000, "message": "The turn is over"}}));
    let told = talk.heard();
    assert!(declared(&told).is_empty(), "nothing is said of a method that may be there: {told:?}");
    // And it is asked again for the next message: what may pass is not decided.
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    assert_eq!(steers_sent(&talk).len(), 2, "{:?}", talk.sent_methods());
}

#[test]
fn a_start_that_is_begun_again_says_nothing_of_the_agent_until_it_speaks_and_forgets_what_was_refused() {
    let mut talk = codex_with_a_message_waiting("read these notes");
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    let steer = steers_sent(&talk).pop().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "error": {"code": crate::acp::wire::NO_SUCH_METHOD, "message": "Method not found"}}));
    let before = talk.heard();
    let refused = declared(&before);
    assert!(refused.last().unwrap().refuses(Action::Steer));
    // The program is begun again: a new connection, and the window is told it at once, before the agent says anything.
    for out in talk.engine.restart_start() {
        match out {
            Out::Agent(line) => talk.sent.push(serde_json::from_str(&line).expect("a line of JSON")),
            Out::Chat(event) => talk.chat.push(event),
            _ => {}
        }
    }
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize");
    let starting = declared(&talk.heard());
    let start = starting.last().expect("the new start is told");
    assert!(!start.spoke && start.refused.is_empty() && start.agent == "codex", "{start:?}");
    assert!(start.run > refused.last().unwrap().run, "a start of its own: {start:?}");
    // What it says of itself replaces that, and the refusal of the connection before is not in it.
    let id = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake", "version": "1"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}}));
    let said = declared(&talk.heard()).pop().expect("what it said");
    assert!(said.spoke && said.load && said.refused.is_empty() && said.run == start.run, "{said:?}");
}

#[test]
fn nothing_more_is_told_while_a_run_goes_on_with_its_turns() {
    // The piece is told when a connection begins, when the agent answers it, and when a request is refused for good: a run that only works tells no more of it, and nothing is asked of
    // the agent to find out what it can do.
    let mut talk = thread();
    let first = last_prompt(&talk);
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "done"}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "end_turn"}}));
    talk.says(chat::Input::Say { text: "and now this".into(), files: vec![] });
    let second = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": second, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert!(!dones(&told).is_empty(), "the turns were told: {told:?}");
    assert!(declared(&told).is_empty(), "no piece of what the agent can do is told again: {told:?}");
    let methods = talk.sent_methods();
    assert_eq!(methods.iter().filter(|method| *method == "initialize").count(), 1, "the agent was asked what it is once: {methods:?}");
}

#[test]
fn a_run_on_an_account_names_it_and_the_window_sees_the_store_move_before_the_agent_begins_again() {
    let scratch = Scratch::new("said-stale-account");
    let base = scratch.create().join("accounts");
    for name in ["alpha", "work"] {
        accounts::add_in(&base, Product::Codex, name, NOW).unwrap();
    }
    let command = ["npx", "-y", "@agentclientprotocol/codex-acp"].map(String::from).to_vec();
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.engine.watch_account(base.clone(), Product::Codex, Some(accounts::profile_dir_in(&base, Product::Codex, "alpha")));
    talk.up();
    let told = talk.heard();
    let said = declared(&told).pop().expect("what the agent said");
    assert_eq!((said.account.as_str(), said.account_watched), ("alpha", true), "{said:?}");
    // The window asks the store at the moment of sending and compares names: the same account is no move, another one is, and nothing was sent to the agent to find out.
    let log = window_told(&told);
    assert!(!log.account_moved_by(Some("alpha")));
    assert!(log.account_moved_by(Some("work")));
    let stale = log.session_actions(Target::default(), log.live(true, false, true));
    assert_eq!(stale.way(Want::Send), Way::InNewSession, "the message would begin the agent again, in a session of its own");
    // What reaches the session that the account would replace is held back by it: Stop, and a message into a turn. (This stand-in said nothing of going back to a session, so that is no more
    // there than it was.)
    assert_eq!((stale.cancel.blocked_by(), stale.steer.blocked_by()), (Some(Block::AccountMoved), Some(Block::AccountMoved)));
    assert_eq!(stale.resume, Ability::Unsupported(Evidence::Said));
    assert_eq!(stale.native_call, Ability::Unsupported(Evidence::Recorded), "no account makes a call of what is not one");
    // The person moves the store and the next turn is about to begin: the engine asks for the program to be run again, and the new start says the account it will be run on.
    accounts::use_profile_in(&base, Product::Codex, "work", NOW).unwrap();
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    assert_eq!(talk.restarts, 1);
    talk.ev(Ev::Restarted(Ok(Some(accounts::profile_dir_in(&base, Product::Codex, "work")))));
    let start = declared(&talk.heard()).into_iter().next().expect("the new start is told");
    assert!(!start.spoke && start.account == "work" && start.account_watched, "nothing of the old answer is in it: {start:?}");
}

#[test]
fn a_window_that_comes_late_is_told_what_the_run_said_again() {
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.up();
    let early = declared(&talk.heard());
    assert!(early.last().unwrap().spoke);
    // A window that asks for the Thread after it began is told it all from the start, and the piece is in it as the last thing the run said.
    talk.says(chat::Input::Resend);
    let resent = declared(&talk.heard());
    assert_eq!(resent.last(), early.last());
}

#[test]
fn a_log_of_a_program_that_tells_no_said_stands_on_its_single_facts_and_its_card() {
    // What a program of an older build tells: single facts, and no piece.
    let mut old = ChatLog::default();
    old.who = "Codex".into();
    assert_eq!(old.steering(), (Ability::Confirmed(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded)));
    assert!(old.send_now_tip().is_none());
    old.apply(chat::Event::TakesInTurn { can: true });
    assert_eq!(old.steering().1, Ability::Confirmed(Evidence::Said), "the one fact that was told of the answer");
    // An agent that no card names is steered by no one.
    let mut nameless = ChatLog::default();
    nameless.who = "an agent that is nobody's".into();
    assert!(nameless.send_now_tip().is_some());
    assert_eq!(nameless.steering(), (Ability::Unknown, Ability::Unknown));
}
