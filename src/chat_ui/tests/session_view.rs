//! The keys of the field and the view of the session say one thing (`vendors::session_actions`): where Command and Return may take a message into the turn, the way of that message is into the
//! turn, for every card, whatever its program told or did not tell, and what the window counts as a spoken conversation is what the view counts as one.

use super::*;
use crate::chat::{AskKind, ChatLog, Event};
use crate::chat_ui::send_ways::{Choice, SendFacts};
use crate::testkit::vendors::session_actions::{Message, tells_its_reply_apart};
use crate::vendors::session_actions::ways::{Want, Way};
use crate::vendors::session_actions::{Action, Route, Said};
use crate::vendors::VendorId;

/// A Thread whose agent is up and has a turn at work, as it is told: with no piece (a program of an older build, which says whether it takes a message into the turn and no more) or with
/// the piece of `said`, and with a permission that waits where `asked`.
fn at_work(who: &str, takes_in_turn: bool, said: Option<Said>, asked: bool) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    if takes_in_turn {
        log.apply(Event::TakesInTurn { can: true });
    }
    if let Some(said) = said {
        log.apply(Event::Declared { said });
    }
    log.apply(Event::Started);
    log.apply(Event::Working { doing: Some("thinking".into()), secs: 0 });
    if asked {
        log.apply(Event::Ask { id: 3, what: AskKind::Permission, title: "Run it".into(), details: Vec::new(), offers: vec!["Allow".into(), "Reject".into()], shape: Default::default() });
    }
    log
}

/// Both readings of one Thread, for one kind of message and one state of the stop: what the keys of the field would do, and the way of the message by the view.
fn both(log: &ChatLog, files: bool, slash: bool, stopping: bool) -> (bool, Way) {
    let facts = SendFacts { slash, ..SendFacts::of(log, files, stopping, Choice::default()) };
    let view = log.session_actions(log.target("", 1), log.live(true, stopping, false));
    (facts.may_steer(), view.way(Want::Steer(Message { files, slash })))
}

#[test]
fn where_command_and_return_may_steer_the_view_says_into_the_turn_for_every_card_and_every_telling() {
    let mut cases = 0;
    for id in VendorId::ALL {
        let spec = id.spec();
        let mut tellings: Vec<(String, bool, Option<Said>)> = Vec::new();
        // A program of an older build: it told whether the agent takes a message into the turn, and no piece.
        for takes_in_turn in [false, true] {
            tellings.push((format!("older, takes_in_turn {takes_in_turn}"), takes_in_turn, None));
        }
        // A program that tells the piece: before the agent has answered, after it did and said it takes the whole message in, and after it refused a steer.
        for (spoke, whole_in_turn, refused) in [(false, false, false), (true, false, false), (true, true, false), (true, true, true), (true, false, true)] {
            let mut said = Said { spoke, whole_in_turn, ..Said::starting(1, spec.key, Route::Acp) };
            if refused {
                assert!(said.refuse(Action::Steer));
            }
            tellings.push((format!("told, spoke {spoke}, whole {whole_in_turn}, refused {refused}"), false, Some(said)));
        }
        for (telling, takes_in_turn, said) in tellings {
            for asked in [false, true] {
                let log = at_work(spec.display_name, takes_in_turn, said.clone(), asked);
                for (files, slash, stopping) in [(false, false, false), (true, false, false), (false, true, false), (false, false, true), (true, true, true)] {
                    let (may_steer, way) = both(&log, files, slash, stopping);
                    assert_eq!(may_steer, way == Way::IntoTurn, "{}: {telling}, asked {asked}, files {files}, slash {slash}, stopping {stopping}: the key says {may_steer} and the view says {way:?}", spec.key);
                    cases += 1;
                }
            }
        }
    }
    assert!(cases > 400, "every card was asked in every way: {cases}");
}

#[test]
fn a_steer_that_the_agent_refused_in_this_run_is_a_key_that_queues() {
    let mut said = Said { spoke: true, whole_in_turn: true, ..Said::starting(1, "claude", Route::Acp) };
    let log = at_work("Claude Code", false, Some(said.clone()), false);
    assert_eq!(both(&log, false, false, false), (true, Way::IntoTurn));
    assert!(said.refuse(Action::Steer));
    let log = at_work("Claude Code", false, Some(said), false);
    assert_eq!(both(&log, false, false, false), (false, Way::AfterTurn), "the key does what Return does, and the view says the message waits");
}

#[test]
fn the_conversations_that_the_window_holds_are_the_ones_that_the_view_calls_a_conversation() {
    for id in VendorId::ALL {
        let spec = id.spec();
        let in_the_window = crate::chat_ui::voice_agent_of(spec.display_name).is_some();
        let said = Said::starting(1, spec.key, Route::Acp);
        let view = crate::vendors::session_actions::SessionActions::of(Default::default(), &said, &crate::vendors::session_actions::Live::idle());
        assert_eq!(in_the_window, view.conversation.is_confirmed(), "{}: the window and the view hold the same agents to a conversation", spec.key);
        assert_eq!(in_the_window, tells_its_reply_apart(id), "{}", spec.key);
        assert!(!view.native_call.is_confirmed(), "{}: a conversation is typed text, and no card says that its agent takes a call", spec.key);
    }
}

#[test]
fn the_number_that_names_a_start_is_one_number_in_the_window_and_in_the_view() {
    for restarts in [0, 1, 7] {
        for session in [None, Some("s1"), Some("another one")] {
            assert_eq!(crate::voice::call::generation_of(restarts, session), crate::vendors::session_actions::Target::generation_of(restarts, session));
        }
    }
}

#[test]
fn the_name_of_an_account_is_cut_as_the_conversation_cuts_it_where_the_two_meet() {
    // A name that fits is what both say; a longer one is cut by the view (it is the name of a folder and is kept in an event), which the conversation never needs.
    for folder in ["/accounts/work", "/home/someone/.cursio/accounts/personal", "work"] {
        let path = std::path::Path::new(folder);
        assert_eq!(Said::account_name(path), crate::voice::call::account_of(Some(path)), "{folder}");
    }
    assert_eq!(crate::voice::call::account_of(None), "");
}
