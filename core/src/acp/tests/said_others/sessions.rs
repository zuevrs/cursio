//! Going back to a session, branching from it, and carrying it on where the agent cannot, for each of the ten: what the view says, what the engine asks of the agent for it, what the branch
//! door of a Thread (`chat_branch`) says of the same session, and what is left to a brief of the Thread, which Cursio writes whatever the agent is. A start that cannot do what was asked
//! is never gone on from in silence: the Thread says that it began a new session.

use super::*;
use crate::chat_branch::{At, Refusal, Session, Way, WindowFacts};
use crate::handoff::HandoffMode;
use crate::vendors::session_actions::ways::{Message, Want, Way as Travel};

/// The branch door of a Thread: what its log says the agent can do, with the window's facts put to it, which are the card's word that the agent forks at a message and a program to
/// start the agent again with.
fn door_of(started: &Started, view: &SessionActions) -> Session {
    Session::of(&started.log).with(WindowFacts { at_a_message: view.fork_at_message.confirmed_in_principle(), starts: true, default_mode: HandoffMode::Full, account_moved: false, fork_refused: false })
}

/// A message that is not the last of the Thread, and can be named for a fork.
const EARLIER: At = At { last: false, whole: true, named_point: true };

#[test]
fn the_branch_door_forks_where_the_view_says_the_agent_forks_and_branches_by_a_brief_where_it_does_not() {
    for (label, _, started) in every_start() {
        let view = started.at_rest();
        let door = door_of(&started, &view);
        assert!(door.open && door.named && !door.busy, "{label}: a session that is up, has its id and is quiet: {door:?}");
        assert_eq!(door.forks, view.fork.confirmed_in_principle(), "{label}: the door and the view read one answer");
        assert!(!door.rewinds, "{label}: none of the ten takes its own session back to an earlier message");
        // From here at the end of the Thread: the agent's own fork where it has one, and a summary of the Thread in a new session of the agent where it has none.
        let end = if view.fork.confirmed_in_principle() { Ok(Way::Itself) } else { Ok(Way::Summary) };
        assert_eq!(door.fork(At::END), end, "{label}: fork at the end");
        // From an earlier message: the agent's own fork at that message only where its card says that the bridge reads the message, and the summary otherwise.
        let earlier = if view.fork_at_message.confirmed_in_principle() { Ok(Way::AtAMessage) } else { Ok(Way::Summary) };
        assert_eq!(door.fork(EARLIER), earlier, "{label}: fork from an earlier message");
        assert_eq!(door.back(EARLIER), earlier, "{label}: go back to an earlier message");
    }
}

#[test]
fn only_pi_over_its_own_protocol_branches_at_a_message_and_what_the_ten_cannot_do_is_a_summary_that_says_so() {
    let mut at_a_message = Vec::new();
    for (label, card, started) in every_start() {
        let view = started.at_rest();
        if view.fork_at_message.confirmed_in_principle() {
            at_a_message.push((card, label));
        }
        // A summary is another thing than the agent's own session and is worded as another where the way is shown, before the press that takes it.
        if let Ok(way @ Way::Summary) = door_of(&started, &view).fork(EARLIER) {
            assert!(way.fork_note().is_some() && way.back_note().is_some(), "{card:?}: a summary says that the agent does not remember the Thread word for word");
        }
    }
    assert_eq!(at_a_message, [(VendorId::Pi, "pi --mode rpc".to_string())], "the card of Pi is the one of the ten that says its bridge forks at a message, and only its bridge has the way");
}

#[test]
fn a_session_that_is_not_up_or_is_at_work_is_neither_forked_nor_gone_back_in_for_any_of_the_ten() {
    for (label, _, started) in every_start() {
        let view = started.at_rest();
        let door = door_of(&started, &view);
        // The program is starting, or it ended: the door refuses before it offers anything.
        let down = Session { open: false, ..door };
        assert_eq!((down.fork(At::END), down.back(EARLIER)), (Err(Refusal::NotUp), Err(Refusal::NotUp)), "{label}");
        // A turn at work, or a question that waits: nothing is branched from while a turn goes on.
        let busy = Session { busy: true, ..door };
        assert_eq!((busy.fork(At::END), busy.back(EARLIER)), (Err(Refusal::AtWork), Err(Refusal::AtWork)), "{label}");
        // Without a program to begin the agent again a summary has nowhere to go: the refusal is said, and nothing is begun.
        let alone = Session { starts: false, forks: false, ..door };
        assert_eq!(alone.fork(At::END), Err(Refusal::NoProgram), "{label}");
    }
}

#[test]
fn a_thread_whose_program_ended_goes_back_to_its_session_where_the_agent_said_it_can_and_the_rest_needs_the_agent_up() {
    for (label, _, started) in every_start() {
        let rest = started.at_rest();
        let ended = started.view(Live { over: true, ready: false, ..Live::idle() });
        // Going back to the session is what an ended program leaves to be done: nothing stops it, and what the agent said of it stands.
        assert_eq!(ended.resume, rest.resume, "{label}: resume");
        // What needs the agent to be up is stopped by the end, with what confirmed it kept, and what is not there stays not there.
        for (name, before, after) in [("fork", rest.fork, ended.fork), ("fork at a message", rest.fork_at_message, ended.fork_at_message), ("steer", rest.steer, ended.steer), ("stop", rest.cancel, ended.cancel)] {
            let want = match before {
                Ability::Confirmed(evidence) => Ability::Blocked(Block::Over, evidence),
                other => other,
            };
            assert_eq!(after, want, "{label}: {name}");
        }
        assert_eq!(ended.text, Ability::Blocked(Block::Over, Evidence::Ours), "{label}: no words go to a program that ended");
        assert_eq!(ended.way(Want::Send), Travel::Refused(Block::Over), "{label}");
    }
}

#[test]
fn a_brief_of_the_thread_is_the_way_on_for_every_agent_in_every_state_of_its_thread() {
    let states = [
        ("idle", Live::idle()),
        ("at work", Live::at_work()),
        ("starting", Live { ready: false, ..Live::idle() }),
        ("let go of", Live { asleep: true, ready: false, ..Live::idle() }),
        ("stopping", Live { stopping: true, ..Live::at_work() }),
        ("over", Live { over: true, ready: false, ..Live::idle() }),
        ("line down", Live { line: false, ..Live::idle() }),
        ("account moved", Live { account_moved: true, ..Live::idle() }),
        ("no agent", Live { agentless: true, ready: false, ..Live::idle() }),
    ];
    for (label, _, started) in every_start() {
        for (state, live) in states {
            assert_eq!(started.view(live).brief, Ability::Confirmed(Evidence::Ours), "{label} ({state}): a brief is written by Cursio, whatever the agent is and whatever it is doing");
        }
    }
}

#[test]
fn an_account_that_moved_blocks_going_back_and_the_next_message_is_said_to_begin_a_new_session() {
    for (label, _, started) in every_start() {
        let rest = started.at_rest();
        let moved = started.view(Live { account_moved: true, ..Live::idle() });
        for (action, before, after) in [
            ("resume", rest.resume, moved.resume),
            ("fork", rest.fork, moved.fork),
            ("fork at a message", rest.fork_at_message, moved.fork_at_message),
            ("steer", rest.steer, moved.steer),
            ("steer with files", rest.steer_files, moved.steer_files),
            ("stop", rest.cancel, moved.cancel),
        ] {
            let want = match before {
                Ability::Confirmed(evidence) => Ability::Blocked(Block::AccountMoved, evidence),
                other => other,
            };
            assert_eq!(after, want, "{label}: {action}");
        }
        // Context is not discarded in silence: the message that is sent goes in a new session and the way says so, and the brief that carries the Thread over is still there.
        assert_eq!(moved.way(Want::Send), Travel::InNewSession, "{label}");
        assert_eq!(moved.way(Want::Steer(Message::default())), Travel::InNewSession, "{label}");
        assert_eq!(moved.brief, Ability::Confirmed(Evidence::Ours), "{label}");
    }
}

#[test]
fn a_thread_is_let_go_of_only_where_its_session_can_be_gone_back_to() {
    for (label, _, started) in every_start() {
        let wakes = last_fact(&started.told, |event| match event {
            chat::Event::Wakeable { can } => Some(*can),
            _ => None,
        });
        assert!(wakes.is_some(), "{label}: the window is told whether the agent can be let go of");
        if wakes == Some(true) {
            assert!(started.at_rest().resume.confirmed_in_principle(), "{label}: a Thread that sleeps is brought back from its session, so the agent said it goes back to one");
        }
    }
}

#[test]
fn what_a_view_is_made_for_changes_with_the_computer_the_folder_the_session_and_each_start_of_the_ten() {
    for (label, card, started) in every_start() {
        let here = started.log.target("", 0);
        assert_eq!(here.agent, card.spec().key, "{label}: the target names the agent that spoke");
        assert_eq!(here, started.log.target("", 0), "{label}: asked again it is the same");
        assert_ne!(started.log.target("another-computer", 0), here, "{label}: another computer");
        assert_ne!(started.log.target("", 1), here, "{label}: the program was begun again");
        // The same Thread, taken to another folder or onto another session, is not what a view that was made before was made for.
        let mut elsewhere = ChatLog::default();
        for event in &started.told {
            elsewhere.apply(event.clone());
        }
        let who = elsewhere.who.clone();
        elsewhere.apply(chat::Event::Hello { who: who.clone(), cwd: "/another/folder".into(), ready: true, session: Some("s1".into()) });
        assert_ne!(elsewhere.target("", 0), here, "{label}: another folder");
        elsewhere.apply(chat::Event::Hello { who, cwd: "/work/project".into(), ready: true, session: Some("s2".into()) });
        assert_ne!(elsewhere.target("", 0), here, "{label}: another session");
    }
}

/// A Thread begun with `change` made to its options, and the first request about a session that the engine makes once the agent has answered `initialize`.
fn first_session_request(line: &[String], answer: &Value, change: impl FnOnce(&mut Options)) -> (Talk, Value) {
    let mut options = Options { command: line.to_vec(), ..chatty() };
    change(&mut options);
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize", "{line:?}");
    let id = talk.sent[0]["id"].clone();
    let before = talk.sent.len();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer}));
    let asked = talk.sent[before..]
        .iter()
        .find(|sent| matches!(sent["method"].as_str(), Some("session/new" | "session/load" | "session/resume" | "session/fork" | "unstable_forkSession")))
        .cloned()
        .unwrap_or_else(|| panic!("{line:?}: no request about a session followed `initialize`: {:?}", talk.sent_methods()));
    (talk, asked)
}

/// The notes that a window was told, in order.
fn notes_told(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn going_back_to_a_session_is_asked_the_way_the_agent_said_and_a_start_that_cannot_says_that_it_began_a_new_one() {
    let mut began_new = Vec::new();
    for (label, _, line, answer) in every_answer() {
        let words = words_of(&answer);
        let view = begin(&line, &answer).at_rest();
        let (mut talk, asked) = first_session_request(&line, &answer, |options| options.resume = Some("old".into()));
        let want = if words.load {
            "session/load"
        } else if words.resume {
            "session/resume"
        } else {
            "session/new"
        };
        assert_eq!(asked["method"], want, "{label}");
        assert_eq!(view.resume.confirmed_in_principle(), want != "session/new", "{label}: the view and the engine go back to a session under the same words");
        if want != "session/new" {
            assert_eq!(asked["params"]["sessionId"], "old", "{label}: the session that was asked for");
            continue;
        }
        // The agent cannot go back to a session: a new one is begun and the Thread says so, and it does not say that it went back.
        began_new.push(label.clone());
        talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"sessionId": "s2"}}));
        let told = talk.heard();
        assert!(notes_told(&told).iter().any(|note| note.starts_with("Started a new session")), "{label}: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Resumed { .. })), "{label}: it did not go back, and says nothing of having gone");
    }
    assert_eq!(began_new, ["pi-acp 0.73.1"], "of the starts that were recorded, only the newer adapter of Pi says that it cannot go back to a session");
}

#[test]
fn an_agent_that_says_nothing_of_sessions_is_never_gone_back_to_or_forked_in_silence() {
    for card in others() {
        let line = line_of(card);
        let silent = json!({"protocolVersion": 1, "agentCapabilities": {}});
        let (mut talk, asked) = first_session_request(&line, &silent, |options| options.resume = Some("old".into()));
        assert_eq!(asked["method"], "session/new", "{card:?}: it said nothing of going back to a session");
        talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"sessionId": "s2"}}));
        let told = talk.heard();
        assert!(notes_told(&told).iter().any(|note| note.starts_with("Started a new session")), "{card:?}: {told:?}");
        // A fork of it is the same: a Thread that has words to send goes on in a new session with a note, and the words go in it.
        let (mut talk, asked) = first_session_request(&line, &silent, |options| {
            options.fork = Some("source".into());
            options.prompt = Some("the brief and the message".into());
        });
        assert_eq!(asked["method"], "session/new", "{card:?}: it said nothing of forking");
        talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"sessionId": "s2"}}));
        let told = talk.heard();
        assert!(notes_told(&told).iter().any(|note| note.contains("cannot fork a session")), "{card:?}: {told:?}");
        assert_eq!(prompts_sent(&talk), ["the brief and the message"], "{card:?}: what the Thread carried over is the first words of the new session");
    }
}

#[test]
fn a_fork_is_asked_where_the_agent_said_it_forks_and_the_rest_go_on_from_a_brief_with_a_note() {
    let mut forked = Vec::new();
    for (label, _, line, answer) in every_answer() {
        let view = begin(&line, &answer).at_rest();
        let (mut talk, asked) = first_session_request(&line, &answer, |options| {
            options.fork = Some("source".into());
            options.prompt = Some("the brief and the message".into());
        });
        let forks = words_of(&answer).fork;
        assert_eq!(view.fork.confirmed_in_principle(), forks, "{label}: the view and the oracle");
        if forks {
            forked.push(label.clone());
            assert_eq!(asked["method"], "session/fork", "{label}");
            assert_eq!(asked["params"]["sessionId"], "source", "{label}");
            continue;
        }
        assert_eq!(asked["method"], "session/new", "{label}: no fork, so a session of its own");
        talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"sessionId": "s2"}}));
        let told = talk.heard();
        assert!(notes_told(&told).iter().any(|note| note.contains("cannot fork a session")), "{label}: {told:?}");
        assert_eq!(prompts_sent(&talk), ["the brief and the message"], "{label}: the brief is the first thing the new session is told");
    }
    assert_eq!(forked, ["OpenCode 2.4.5", "OpenCode 1.19.5", "@factory/cli 1.25.0", "hermes-agent 0.23.2", "hermes-agent 1.0.0", "pi --mode rpc"]);
}
