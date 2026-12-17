//! What a Thread does to the view when it changes under it: another agent in the same Thread, the program begun again, an account that moved, another computer, a program that no card names, and
//! the states that a Thread passes through. The view is made again each time and is never carried from the one before: what it says is read from the start that is up now. Recordings and
//! stand-ins only; no agent is started.

use super::files_voice::live_states;
use super::turns::{begin_again, speaks_again};
use super::*;
use crate::acp::cli;
use crate::chat_branch::Session;
use crate::vendors::session_actions::ways::{Want, Way as Travel};
use std::path::PathBuf;

#[test]
fn a_message_goes_the_way_the_state_of_the_thread_names_and_a_spoken_one_only_where_it_is_not_kept_for_later() {
    for (label, _, started) in every_start() {
        for (state, live) in live_states() {
            let sent = started.view(live).way(Want::Send);
            let expected = match state {
                "at rest" => Travel::NewTurn,
                "at work" | "at work and stopping" => Travel::AfterTurn,
                // The engine keeps the words and sends them when the agent is up.
                "starting" | "let go of" | "waking" => Travel::WhenUp,
                // The next message begins the agent again, in a session of its own.
                "account moved" => Travel::InNewSession,
                "line down" => Travel::Refused(Block::Line),
                "program ended" => Travel::Refused(Block::Over),
                "no agent" => Travel::Refused(Block::NoAgent),
                other => panic!("a state of the table that this test has no word for: {other}"),
            };
            assert_eq!(sent, expected, "{label}, {state}");
            // A spoken turn asks the plain send. Words that were meant for the session that the person was talking in are not kept to be sent into another, and where nothing can be sent nothing is.
            let spoken = matches!(sent, Travel::NewTurn | Travel::AfterTurn);
            assert_eq!(spoken, matches!(state, "at rest" | "at work" | "at work and stopping"), "{label}, {state}: {sent:?}");
        }
    }
}

#[test]
fn a_stop_is_held_back_by_what_the_agent_needs_and_by_a_stop_that_is_on_its_way_and_by_nothing_else() {
    for (label, _, started) in every_start() {
        for (state, live) in live_states() {
            let view = started.view(live);
            let held = match state {
                "starting" | "let go of" | "waking" => Some(Block::Starting),
                "line down" => Some(Block::Line),
                "account moved" => Some(Block::AccountMoved),
                "program ended" => Some(Block::Over),
                "no agent" => Some(Block::NoAgent),
                "at work and stopping" => Some(Block::Stopping),
                _ => None,
            };
            assert_eq!(view.cancel.blocked_by(), held, "{label}, {state}");
            assert_eq!(view.stop_and_send.blocked_by(), held, "{label}, {state}: it is Cursio's own way on top of the Stop, and waits for the same things");
        }
    }
}

#[test]
fn a_thread_taken_to_another_agent_has_the_view_of_the_one_it_went_to_and_nothing_of_the_one_it_left() {
    let starts = every_start();
    for (from_label, _, from) in &starts {
        for (to_label, _, to) in &starts {
            let mut log = ChatLog::default();
            for event in &from.told {
                log.apply(event.clone());
            }
            // What the agent can do is not said again with the Thread's rows (`Event::Reset`), so it is the new program's own telling that must take the old one's place.
            log.apply(chat::Event::Reset);
            for event in &to.told {
                log.apply(event.clone());
            }
            let view = log.session_actions(Target::default(), Live::idle());
            assert_eq!(view, to.at_rest(), "{from_label} -> {to_label}: nothing of the first agent is left in what the second is said to do");
            assert_eq!(Session::of(&log), Session::of(&to.log), "{from_label} -> {to_label}: nor in what the door of the Thread reads");
        }
    }
}

#[test]
fn a_program_begun_again_says_nothing_until_it_speaks_and_what_it_then_says_is_the_only_word() {
    let silent = json!({"protocolVersion": 1, "agentCapabilities": {}});
    for (label, _, line, answer) in every_answer() {
        let mut talk = open(&line, &answer, None);
        let mut log = ChatLog::default();
        for event in talk.heard() {
            log.apply(event);
        }
        let before = log.said_now().into_owned();
        assert!(before.spoke, "{label}");
        // The program is begun again: the window is told at once that nothing of the agent's own is said yet.
        for event in begin_again(&mut talk) {
            log.apply(event);
        }
        let start = log.said_now().into_owned();
        assert!(!start.spoke && start.run > before.run && start.agent == before.agent, "{label}: {start:?}");
        let between = log.session_actions(Target::default(), Live::idle());
        for (action, ability) in between.all() {
            assert!(!ability.from_this_run(), "{label}: {action:?} is not the word of a program that has said nothing yet: {ability:?}");
        }
        // It speaks, and says nothing of sessions, pictures, forks or steering: that is its answer, and what the program before it said is gone.
        for event in speaks_again(&mut talk, &silent) {
            log.apply(event);
        }
        let now = log.session_actions(Target::default(), Live::idle());
        assert!(now.said.spoke && now.said.run == start.run, "{label}: {:?}", now.said);
        assert_eq!(now.resume, Ability::Unsupported(Evidence::Said), "{label}");
        assert_eq!(now.fork, Ability::Unsupported(Evidence::Said), "{label}");
        assert_eq!(now.pictures, Ability::Unsupported(Evidence::Said), "{label}");
        assert!(!now.steer.confirmed_in_principle() && !now.steer_files.confirmed_in_principle(), "{label}: {:?}", (now.steer, now.steer_files));
        assert!(!Session::of(&log).forks, "{label}: the door of the Thread does not fork a session that its agent now says it cannot");
    }
}

#[test]
fn an_account_is_watched_only_for_the_agents_that_have_accounts_and_only_there_can_it_move_under_a_thread() {
    let none = |_: &str| false;
    let mut with_accounts = Vec::new();
    for (label, card, line, answer) in every_answer() {
        let product = cli::account_product(&line, &none);
        let has = card.spec().config_env_var.is_some();
        assert_eq!(product.is_some(), has, "{label}: the engine looks at the store of accounts for an agent that has a folder for one, and for no other");
        if has && !with_accounts.contains(&card) {
            with_accounts.push(card);
        }
        let mut talk = Talk::new(Options { command: line.clone(), ..chatty() });
        if let Some(product) = product {
            talk.engine.watch_account(PathBuf::from("/accounts"), product, Some(PathBuf::from("/accounts/work")));
        }
        talk.ev(Ev::Start);
        let id = talk.sent[0]["id"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer}));
        let said = declared(&talk.heard()).pop().unwrap_or_else(|| panic!("{label}: the window was told what the agent said"));
        assert_eq!((said.account_watched, said.account.as_str()), if has { (true, "work") } else { (false, "") }, "{label}");
        assert_eq!(said.account_moved_by(Some("home")), has, "{label}: another account in use moves the run only where the store is looked at");
        assert!(!said.account_moved_by(Some("work")) && !said.account_moved_by(None), "{label}: the same account, or none in use, moves nothing");
        // And the view follows: the next message of a run that moved begins the agent again in a new session, and for an agent with no accounts it goes as it always did.
        let live = Live { account_moved: said.account_moved_by(Some("home")), ..Live::idle() };
        let view = SessionActions::of(Target::default(), &said, &live);
        assert_eq!(view.way(Want::Send), if has { Travel::InNewSession } else { Travel::NewTurn }, "{label}");
    }
    assert_eq!(with_accounts, [VendorId::Pi, VendorId::Cursor, VendorId::OpenCode, VendorId::Gemini, VendorId::Grok, VendorId::Hermes], "the six that have a folder for an account");
}

/// The card that an answer to `initialize` names by what the agent calls itself, as the engine reads it: its `title`, else its `name`, and the registry's lookup of a name.
fn named_by_answer(answer: &Value) -> Option<VendorId> {
    let info = answer.get("agentInfo")?;
    let name = info.get("title").and_then(Value::as_str).or_else(|| info.get("name").and_then(Value::as_str))?;
    crate::vendors::by_name(name)
}

#[test]
fn a_program_that_no_command_names_has_the_card_that_its_own_name_says_and_none_where_it_says_none() {
    let wrapped: Vec<String> = ["/opt/tools/agent-wrapper", "--acp"].map(str::to_string).to_vec();
    let (mut with_card, mut without_card) = (0, 0);
    for (label, _, line, answer) in every_answer() {
        if road_of(&line) == Road::Bridge {
            continue;
        }
        let named = begin(&line, &answer).at_rest();
        let unnamed = begin(&wrapped, &answer);
        let view = unnamed.at_rest();
        // The line names no card, so the card is the one that the program's own name makes (`vendors::acp_vendor`), where it makes one.
        let by_name = named_by_answer(&answer);
        assert_eq!(unnamed.said.agent, by_name.map_or("", |card| card.spec().key), "{label}: {:?}", unnamed.said);
        // What the answer said is read the same, and so is what the card says where there is one.
        assert_eq!((view.resume, view.fork, view.pictures), (named.resume, named.fork, named.pictures), "{label}");
        if by_name.is_some() {
            with_card += 1;
            assert_eq!((view.fork_at_message, view.steer, view.steer_files, view.cancel), (named.fork_at_message, named.steer, named.steer_files, named.cancel), "{label}");
            continue;
        }
        without_card += 1;
        for (action, ability) in view.all() {
            assert_ne!(ability.evidence(), Some(Evidence::Recorded), "{label}: {action:?} is a card's record, and no card is named");
        }
        // What only a card could say is not known.
        for (name, ability) in [("cancel", view.cancel), ("allow once", view.allow_once), ("allow always", view.allow_always), ("deny", view.deny), ("questions", view.questions)] {
            assert_eq!(ability, Ability::Unknown, "{label}: {name}");
        }
        assert_eq!((view.native_call, view.conversation), (Ability::Unknown, Ability::Unknown), "{label}");
        assert!(!view.fork_at_message.confirmed_in_principle(), "{label}: a card says where a bridge reads a message, and none is named");
    }
    assert!(with_card > 0 && without_card > 0, "both kinds of answer are in the recordings: {with_card} name a card, {without_card} do not");
}

#[test]
fn another_computer_changes_whom_the_view_is_for_and_nothing_that_it_says() {
    for (label, _, started) in every_start() {
        let here = started.at_rest();
        let there = started.log.session_actions(started.log.target("build-box", 0), Live::idle());
        assert_ne!(there.target, here.target, "{label}");
        assert_eq!(there.target.host, "build-box", "{label}");
        let mut same = there.clone();
        same.target = here.target.clone();
        assert_eq!(same, here, "{label}: where the agent runs is no word of the agent's, and a link that is down is a state of the Thread (`line down`)");
    }
}
