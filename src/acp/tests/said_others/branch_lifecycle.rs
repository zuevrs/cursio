//! What a Thread offers from a reply along the way that its session goes (`chat_branch`): at rest, let go of and woken, begun again, over, on an account that moved, and taken to another agent. The door that
//! the strip, the menu and the arrow ask, the one view of what the session can do (`vendors::session_actions`) and the log read the same facts, and where the view says that a fork cannot be made now the
//! door never offers it. The starts are the recorded ones of the registry and the wires that were approved for Claude Code, Codex and omp. Recordings and stand-ins only; no agent is started.

use super::super::cassette::Cassette;
use super::*;
use crate::chat::{Event, How, Item};
use crate::chat_branch::{At, Refusal, Session, Way, WindowFacts};
use crate::chat_ui::ChatView;
use crate::handoff::HandoffMode;

/// The wires of the three agents that have tests of their own (`PRIMARY`), and omp over its own protocol, which is the agent that takes its session back.
const WIRES: [(&str, &str); 4] = [
    ("Claude Code 0.99.0", "claude-0.99.0-handshake"),
    ("Codex 2.3.0", "codex-2.3.0-handshake"),
    ("omp 18.13.3", "omp-18.13.3-acp-handshake"),
    ("omp 18.13.3 over its own protocol", "omp-18.13.3-rpc-pong"),
];

/// The place that a fork or a way back is asked at when it is not from the last answer.
const EARLIER: At = At { last: false, whole: true, named_point: true };

/// What a window is told of every start: the recorded ones of the registry and the approved wires, each under its own name (a start does not say which agent it is, and a Thread that went on with another
/// agent is told by the name that the new one comes up under).
fn every_told() -> Vec<(String, Vec<Event>)> {
    let mut all: Vec<(String, Vec<Event>)> = every_start().into_iter().map(|(label, card, started)| (label, named(&started.told, card.spec().display_name))).collect();
    all.extend(WIRES.iter().map(|(label, wire)| {
        // A wire may hold a whole turn (omp's own protocol does). What the agent said in it is left out: a start tells no rows, and the rows of the Thread are the test's own.
        let heard = Cassette::load(wire).heard();
        let before_the_turn = heard.iter().position(|event| matches!(event, Event::User { .. })).unwrap_or(heard.len());
        (label.to_string(), named(&heard[..before_the_turn], label))
    }));
    all
}

/// What the program told, with the agent that came up under `name`.
fn named(told: &[Event], name: &str) -> Vec<Event> {
    told.iter()
        // A telling that begins again (`Reset`) makes the rows of the Thread again: what a start tells of itself is what the Thread goes on with.
        .filter(|event| !matches!(event, Event::Reset))
        .map(|event| match event {
            Event::Hello { cwd, ready, session, .. } => Event::Hello { who: name.to_string(), cwd: cwd.clone(), ready: *ready, session: session.clone() },
            other => other.clone(),
        })
        .collect()
}

fn log_of(told: &[Event]) -> ChatLog {
    let mut log = ChatLog::default();
    for event in told {
        log.apply(event.clone());
    }
    log
}

/// A turn that ended well: the message, the answer and the line under it.
fn turn(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: format!("ask {text}"), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: text.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What a window with a program to start the agent again says of the Thread: the card says whether the agent forks at a message, and the account is the one that the run began on unless `moved`.
fn door_of(log: &ChatLog, moved: bool) -> Session {
    let view = log.session_actions(Target::default(), log.live(true, false, moved));
    Session::of(log).with(WindowFacts { at_a_message: view.fork_at_message.confirmed_in_principle(), starts: true, default_mode: HandoffMode::Full, account_moved: moved, fork_refused: false })
}

/// The two places that the strip under the last answer of the Thread asks the door about: the fork from it, and the way back to before the message above it.
fn ats_of_the_last_answer(log: &ChatLog) -> (At, At) {
    let at = log.items.iter().rposition(|item| matches!(item, Item::Said(_))).expect("an answer");
    ChatView::ats(log, at, true)
}

#[test]
fn the_door_never_offers_a_fork_that_the_view_of_the_session_blocks_in_any_state_of_it() {
    for (label, told) in every_told() {
        let hello = log_of(&told);
        let (who, session) = (hello.who.clone(), hello.session.clone());
        let again = |ready: bool| Event::Hello { who: who.clone(), cwd: "/w".into(), ready, session: session.clone() };
        // Each state is what the log is told next, over a Thread that had a turn: its name, what the window was told, and whether the account moved.
        let states: [(&str, Vec<Event>, bool); 7] = [
            ("at rest", vec![], false),
            ("let go of", vec![Event::Asleep { on: true }], false),
            ("waking", vec![Event::Asleep { on: true }, Event::Asleep { on: false }, again(false)], false),
            ("begun again", vec![Event::Reset, again(false)], false),
            ("over", vec![Event::Over], false),
            ("account moved", vec![], true),
            ("woken and up", vec![Event::Asleep { on: true }, Event::Asleep { on: false }, again(false), again(true)], false),
        ];
        let mut at_rest = None;
        for (state, then, moved) in states {
            let mut events = told.clone();
            events.extend(turn("one"));
            events.extend(then);
            let log = log_of(&events);
            let view = log.session_actions(Target::default(), log.live(true, false, moved));
            let door = door_of(&log, moved);
            let way = door.fork(At::END);
            match view.fork.blocked_by() {
                Some(Block::Starting | Block::Over) => assert_eq!(way, Err(Refusal::NotUp), "{label}, {state}: the view says the session is not up: {:?}", view.fork),
                Some(Block::AccountMoved) => assert_eq!(way, Ok(Way::Summary), "{label}, {state}: the view says the account moved, and what is left is a summary"),
                Some(other) => panic!("{label}, {state}: a block that a Thread at this point has no word for: {other:?}"),
                None => {}
            }
            if way == Ok(Way::Itself) {
                assert!(view.fork.is_confirmed(), "{label}, {state}: the door offers the agent's own fork, and the view says {:?}", view.fork);
            }
            // A fork from an earlier reply is never the session's own: the session holds the whole of the Thread.
            assert_ne!(door.fork(EARLIER), Ok(Way::Itself), "{label}, {state}: a fork of the whole session is a fork from the end");
            match state {
                "at rest" => at_rest = Some(way),
                // The agent was let go of and woken: what it said is the same, and so is what the door offers.
                "woken and up" => assert_eq!(at_rest, Some(way), "{label}: what is offered is the same after a sleep and a wake"),
                _ => {}
            }
        }
    }
}

#[test]
fn a_thread_that_goes_on_with_another_agent_is_offered_a_summary_under_the_answer_it_did_not_say_and_the_agents_own_ways_under_its_own() {
    let starts = every_told();
    for (from_label, from) in &starts {
        for (to_label, to) in &starts {
            let label = format!("{from_label} -> {to_label}");
            let same = log_of(from).who == log_of(to).who;
            // The Thread had a turn with the first agent, and goes on with the second: a new program over the same rows, which says what it can do.
            let mut events = from.clone();
            events.extend(turn("one"));
            events.extend(to.clone());
            let log = log_of(&events);
            let door = door_of(&log, false);
            // What the second agent can do in its own session is what it said, as it says it of a Thread that has only its own words.
            let own = door_of(&log_of(to), false);
            assert_eq!(door.rewinds, own.rewinds && same, "{label}: the agent takes its session back only where it was told every row of the Thread");
            if same {
                assert_eq!(door, own, "{label}: the same agent, begun again over its own rows: nothing is different");
            }
            // Under the last answer, which the first agent said.
            let (fork_at, _) = ats_of_the_last_answer(&log);
            let way = door.fork(fork_at);
            if same {
                assert_eq!(way, own.fork(At::END), "{label}");
            } else {
                assert_eq!(way, if door.open { Ok(Way::Summary) } else { Err(Refusal::NotUp) }, "{label}: the session of the second agent was told that answer in a brief");
            }
            // Under an earlier message: never the session's own way back where the agent was not told the rows.
            let first_user = log.items.iter().position(|item| matches!(item, Item::User { .. })).expect("a message");
            let (_, back_at) = ChatView::ats(&log, first_user, true);
            if !same {
                assert_ne!(door.back(back_at), Ok(Way::Itself), "{label}: the rows are the first agent's");
            }
            // The second agent answers a turn of its own: the last answer is its own, and the Thread offers what the agent alone offers from a turn of its own.
            let mut then = events.clone();
            then.extend(turn("two"));
            let gone_on = log_of(&then);
            let mut by_itself = to.clone();
            by_itself.extend(turn("two"));
            let (fork_at, _) = ats_of_the_last_answer(&gone_on);
            assert_eq!(door_of(&gone_on, false).fork(fork_at), door_of(&log_of(&by_itself), false).fork(At::END), "{label}: the last answer is its own now");
        }
    }
}

#[test]
fn what_the_door_offers_after_a_refusal_is_asked_again_from_the_session_as_it_is_then() {
    for (label, told) in every_told() {
        let hello = log_of(&told);
        let (who, session) = (hello.who.clone(), hello.session.clone());
        let hello_with = |ready: bool| Event::Hello { who: who.clone(), cwd: "/w".into(), ready, session: session.clone() };
        let mut events = told.clone();
        events.extend(turn("one"));
        let mut log = log_of(&events);
        let (fork_at, _) = ats_of_the_last_answer(&log);
        let offered = door_of(&log, false).fork(fork_at);
        // The program is begun again (an account moved, a sign-in was done): it replays the Thread while it starts, and a press is refused with nothing changed.
        log.apply(Event::Reset);
        log.apply(hello_with(false));
        for event in turn("one") {
            log.apply(event);
        }
        let (fork_at, _) = ats_of_the_last_answer(&log);
        assert_eq!(door_of(&log, false).fork(fork_at), Err(Refusal::NotUp), "{label}: the press is refused while the program starts");
        assert_eq!(door_of(&log, false).back(EARLIER), Err(Refusal::NotUp), "{label}");
        // The person presses again once it is up and has said what it can do: what is offered is read then, and is what the same start offered at first.
        for event in told.iter().filter(|event| !matches!(event, Event::Hello { .. } | Event::Reset)) {
            log.apply(event.clone());
        }
        log.apply(hello_with(true));
        let (fork_at, _) = ats_of_the_last_answer(&log);
        assert_eq!(door_of(&log, false).fork(fork_at), offered, "{label}: the explicit second press is answered by the session that is up");
    }
}
