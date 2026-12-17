//! What a start says: which cards are covered here, the roads that each is reached by, and what the engine tells a window of each recorded answer to `initialize` and of the answers that
//! Cursio's two bridges give in an agent's place. The answers that are missing, or that say a word the wrong way, are made here and read by the same door (`negotiated`).

use super::*;
use crate::acp::negotiated::of_initialize;
use crate::vendors::session_actions::{Fork, Route};

/// What an answer to `initialize` says of its sessions, read from its words alone, so that the engine's reading is held to another one.
struct Words {
    load: bool,
    resume: bool,
    fork: bool,
    image: bool,
    audio: bool,
    embedded: bool,
    steering: bool,
}

fn words_of(answer: &Value) -> Words {
    let can = &answer["agentCapabilities"];
    let sessions = &can["sessionCapabilities"];
    let yes = |value: &Value| value.as_bool() == Some(true);
    Words {
        load: yes(&can["loadSession"]),
        resume: !sessions["resume"].is_null(),
        fork: sessions["fork"].is_object(),
        image: yes(&can["promptCapabilities"]["image"]),
        audio: yes(&can["promptCapabilities"]["audio"]),
        embedded: yes(&can["promptCapabilities"]["embeddedContext"]),
        steering: yes(&answer["_meta"]["steering"]["supported"]),
    }
}

/// The last single fact of a kind that the window was told.
fn last_fact(told: &[chat::Event], pick: impl Fn(&chat::Event) -> Option<bool>) -> Option<bool> {
    told.iter().rev().find_map(pick)
}

/// The view that an answer makes, for a session that is up and idle, of the agent of `card`.
fn view_of(card: VendorId, answer: Value) -> (Said, SessionActions) {
    let said = of_initialize(1, &answer, Some(card.spec()), Route::Acp, false);
    let view = SessionActions::of(Target::default(), &said, &Live::idle());
    (said, view)
}

#[test]
fn the_ten_are_the_registry_less_the_three_that_have_tests_of_their_own() {
    let ten = [
        VendorId::Pi,
        VendorId::Cursor,
        VendorId::OpenCode,
        VendorId::Gemini,
        VendorId::Grok,
        VendorId::Dsh,
        VendorId::Droid,
        VendorId::Hermes,
        VendorId::Antigravity,
        VendorId::Devin,
    ];
    assert_eq!(others(), ten, "a card that is added to the registry or taken out of it is looked at here, with its start");
    // No card is left out on purpose: the registry lists every product that Settings offers, and none of them carries a switch that turns its card off.
    assert_eq!(crate::vendors::all().len(), PRIMARY.len() + ten.len());
}

#[test]
fn every_one_of_the_ten_has_a_recorded_start_and_every_recorded_start_is_of_one_of_them() {
    for card in others() {
        assert!(RECORDED.iter().any(|start| start.card == card), "{card:?} has a recorded start here");
    }
    for start in &RECORDED {
        assert!(others().contains(&start.card), "{}: its card is one of the ten", start.label);
    }
    let bridged: Vec<VendorId> = BRIDGED.iter().map(|(card, _, _)| *card).collect();
    assert_eq!(bridged, [VendorId::Pi, VendorId::Dsh], "the two cards that have a bridge of Cursio's are the two that are read from its answer");
}

#[test]
fn the_nine_that_have_a_program_of_their_own_are_reached_by_it_and_pi_by_its_adapter_or_by_the_bridge_of_cursio() {
    for card in others() {
        let line = line_of(card);
        let want = if card == VendorId::Pi { Road::Adapter } else { Road::OwnProgram };
        assert_eq!(road_of(&line), want, "{card:?}: {line:?}");
    }
    assert_eq!(road_of(&pi_rpc_line()), Road::Bridge);
    assert_eq!(road_of(&dsh_sdk_line()), Road::Bridge);
    // Pi begins on the bridge unless a word picks the adapter, and dsh on its ACP profile unless a person turns the SDK route on: both roads are looked at, each by what it answers.
    assert_eq!(crate::vendors::pi::DEFAULT_ROUTE, crate::vendors::pi::Route::Rpc);
    assert_eq!(road_of(&line_of(VendorId::Dsh)), Road::OwnProgram);
}

#[test]
fn the_engine_tells_one_said_for_each_recorded_start_and_it_is_what_the_words_of_the_answer_say() {
    for start in &RECORDED {
        let answer = recorded_answer(start.file);
        let words = words_of(&answer);
        let started = begin(&line_of(start.card), &answer);
        let (said, what) = (&started.said, start.label);
        assert!(said.spoke, "{what}: the agent has spoken");
        assert_eq!(said.agent, start.card.spec().key, "{what}: the card is the one that the line begins");
        assert_eq!(said.route, Route::Acp, "{what}: the program or its adapter speaks the protocol itself");
        assert_eq!((said.load, said.resume, said.image, said.audio, said.embedded, said.steering), (words.load, words.resume, words.image, words.audio, words.embedded, words.steering), "{what}");
        assert_eq!(said.fork != Fork::None, words.fork, "{what}: fork");
        assert!(said.fork != Fork::Unstable, "{what}: none of the ten words its fork as omp does");
        // The facts that a window was always told one at a time are what the same words make, so a reader of either gets the same answer.
        let image = last_fact(&started.told, |event| match event {
            chat::Event::Takes { image } => Some(*image),
            _ => None,
        });
        assert_eq!(image, Some(said.image), "{what}: pictures");
        let forks = last_fact(&started.told, |event| match event {
            chat::Event::Forkable { can } => Some(*can),
            _ => None,
        });
        assert_eq!(forks, Some(said.fork != Fork::None), "{what}: fork");
        let in_turn = last_fact(&started.told, |event| match event {
            chat::Event::TakesInTurn { can } => Some(*can),
            _ => None,
        });
        assert_eq!(in_turn.unwrap_or(false), said.whole_in_turn, "{what}: the whole message into a turn");
        // The agent told nothing of an account here: no profile is in use and none is looked at.
        assert!(said.account.is_empty() && !said.account_watched, "{what}: {said:?}");
    }
}

#[test]
fn the_window_is_told_each_start_when_the_program_begins_and_nothing_of_the_agent_before_it_speaks() {
    for start in &RECORDED {
        let mut talk = Talk::new(Options { command: line_of(start.card), ..chatty() });
        talk.ev(Ev::Start);
        let told = declared(&talk.heard());
        assert!(!told.is_empty(), "{}: the window is told that a start begins", start.label);
        for said in &told {
            assert!(!said.spoke && said.agent == start.card.spec().key && said.route == Route::Acp, "{}: {said:?}", start.label);
            assert!(!said.load && !said.resume && !said.image && !said.steering && !said.whole_in_turn && said.fork == Fork::None, "{}: nothing of the agent's own is said", start.label);
        }
    }
}

#[test]
fn the_two_bridges_answer_in_the_place_of_the_agent_and_the_view_calls_what_they_say_recorded_and_never_said() {
    for (card, label, at_rest) in BRIDGED {
        let line = if card == VendorId::Pi { pi_rpc_line() } else { dsh_sdk_line() };
        let started = begin(&line, &bridge_answer(card));
        let said = &started.said;
        assert!(said.spoke && said.route == Route::Bridge && said.agent == card.spec().key, "{label}: {said:?}");
        assert!(!said.declared_by_agent(), "{label}: a bridge's answer is Cursio's audit of the agent's surface and not the agent's word");
        let view = started.at_rest();
        assert_row(label, &view, at_rest);
        for (action, ability) in view.all() {
            assert!(!matches!(ability.evidence(), Some(Evidence::Said | Evidence::Seen)), "{label}: {action:?} is {ability:?}, and no word of the agent's own was heard");
        }
    }
}

#[test]
fn the_bridge_of_pi_takes_a_whole_message_into_a_turn_and_the_adapter_in_front_of_pi_does_not() {
    let rpc = begin(&pi_rpc_line(), &bridge_answer(VendorId::Pi));
    let old = RECORDED.iter().find(|start| start.label == "pi-acp 0.0.34").expect("the adapter's first start is recorded");
    let adapter = begin(&line_of(VendorId::Pi), &recorded_answer(old.file));
    assert!(rpc.said.whole_in_turn && !adapter.said.whole_in_turn);
    assert_eq!((rpc.at_rest().steer, rpc.at_rest().steer_files), (Ability::Confirmed(Evidence::Recorded), Ability::Confirmed(Evidence::Recorded)));
    assert_eq!((adapter.at_rest().steer, adapter.at_rest().steer_files), (Ability::Unsupported(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded)));
    // The adapter forks nothing and the bridge forks with pi's own clone: the same card is read from the road that spoke.
    assert!(rpc.at_rest().fork.is_confirmed() && adapter.at_rest().fork.is_unsupported());
}

#[test]
fn a_card_whose_program_changed_between_versions_is_read_from_the_version_that_spoke() {
    let row = |label: &str| {
        let start = RECORDED.iter().find(|start| start.label == label).unwrap_or_else(|| panic!("{label} is recorded"));
        begin(&line_of(start.card), &recorded_answer(start.file)).at_rest()
    };
    // OpenCode 2 forks and takes a message into a turn; its 1.19 line forks and says nothing of taking it, which after it has spoken is its answer; 1.2 does neither.
    let (two, nineteen, one) = (row("OpenCode 2.4.5"), row("OpenCode 1.19.5"), row("opencode 1.2.15"));
    assert!(two.fork.is_confirmed() && two.steer.is_confirmed() && two.steer_files.is_confirmed());
    assert!(nineteen.fork.is_confirmed() && nineteen.steer == Ability::Unsupported(Evidence::Said));
    assert!(one.fork == Ability::Unsupported(Evidence::Said) && one.steer == Ability::Unsupported(Evidence::Said));
    // pi-acp 0.0.34 goes back to a session; 0.73.1 says it does not, and what an agent says in this run wins over what its card records.
    let (old, new) = (row("pi-acp 0.0.34"), row("pi-acp 0.73.1"));
    assert_eq!((old.resume, new.resume), (Ability::Confirmed(Evidence::Said), Ability::Unsupported(Evidence::Said)));
    // Gemini says `close` from 0.73.0 and nothing else changes of what a Thread can do; the view of the two is the same.
    assert_eq!(row_of(&row("gemini-cli 0.68.0")), row_of(&row("gemini-cli 0.73.0")));
}

#[test]
fn an_answer_that_says_nothing_of_sessions_is_an_agent_that_has_none_whatever_its_card_records() {
    for card in others() {
        for answer in [
            json!({"protocolVersion": 1}),
            json!({"protocolVersion": 1, "agentCapabilities": null}),
            json!({"protocolVersion": 1, "agentCapabilities": {}}),
            json!({"protocolVersion": 1, "agentCapabilities": "all"}),
            json!({"protocolVersion": 1, "agentCapabilities": [1, 2]}),
        ] {
            let (said, view) = view_of(card, answer.clone());
            assert!(said.spoke, "{card:?}: {answer}");
            assert!(!said.load && !said.resume && !said.image && !said.audio && !said.embedded && !said.steering && !said.prompt_in_turn && !said.whole_in_turn, "{card:?}: {answer}");
            assert_eq!(said.fork, Fork::None, "{card:?}: {answer}");
            // The protocol's own default for a capability is that the agent has none, so what its card records yields to an answer that says nothing.
            assert_eq!(view.resume, Ability::Unsupported(Evidence::Said), "{card:?}: {answer}");
            assert_eq!(view.pictures, Ability::Unsupported(Evidence::Said), "{card:?}: {answer}");
            assert_eq!(view.fork, Ability::Unsupported(Evidence::Said), "{card:?}: {answer}");
            assert!(!view.fork_at_message.confirmed_in_principle(), "{card:?}: {answer}");
            assert!(!view.steer.confirmed_in_principle() && !view.steer_files.confirmed_in_principle(), "{card:?}: {answer}");
        }
    }
}

#[test]
fn a_word_that_is_not_the_boolean_or_the_object_that_the_protocol_asks_for_says_nothing() {
    for card in others() {
        let (said, _) = view_of(
            card,
            json!({
                "protocolVersion": 1,
                "agentCapabilities": {
                    "loadSession": "true",
                    "sessionCapabilities": {"resume": null, "fork": false},
                    "promptCapabilities": {"image": 1, "audio": "yes", "embeddedContext": null},
                },
                "_meta": {"steering": {"supported": "true"}},
            }),
        );
        assert!(!said.load && !said.resume && !said.image && !said.audio && !said.embedded && !said.steering, "{card:?}: {said:?}");
        assert_eq!(said.fork, Fork::None, "{card:?}");
        // Steering is said where the protocol puts the agent's own metadata, at the top of the answer, and not inside the capabilities.
        let (said, _) = view_of(card, json!({"protocolVersion": 1, "agentCapabilities": {"_meta": {"steering": {"supported": true}}}}));
        assert!(!said.steering && !said.whole_in_turn, "{card:?}: a word in the wrong place");
    }
}

#[test]
fn a_fork_is_said_in_the_words_that_each_version_of_the_protocol_has_for_it_and_in_no_other() {
    for card in others() {
        for (sessions, want) in [
            (json!({"fork": {}}), Fork::Session),
            (json!({"fork": {"anything": 1}}), Fork::Session),
            (json!({"fork": null}), Fork::None),
            (json!({"fork": false}), Fork::None),
            (json!({"forkSession": true}), Fork::Unstable),
            (json!({"unstable_forkSession": {}}), Fork::Unstable),
            (json!({"list": {}, "close": {}}), Fork::None),
        ] {
            let (said, view) = view_of(card, json!({"protocolVersion": 1, "agentCapabilities": {"sessionCapabilities": sessions.clone()}}));
            assert_eq!(said.fork, want, "{card:?}: {sessions}");
            assert_eq!(view.fork.confirmed_in_principle(), want != Fork::None, "{card:?}: {sessions}");
        }
    }
}
