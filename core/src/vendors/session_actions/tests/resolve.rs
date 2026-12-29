//! The resolver: what an agent said, what its card records, what Cursio does itself and what stops it now, kept apart in the answer.

use super::*;

#[test]
fn an_agent_that_said_it_is_confirmed_by_its_own_word_and_what_it_did_not_say_stands_on_the_card() {
    let view = view_of(&claude_said(), &Live::idle());
    for said_so in [view.resume, view.fork, view.pictures, view.steer, view.steer_files] {
        assert_eq!(said_so, Ability::Confirmed(Evidence::Said));
        assert!(said_so.from_this_run());
    }
    // Stop reaches the agent by the card's record: the agent said nothing of it in `initialize`.
    assert_eq!(view.cancel, Ability::Confirmed(Evidence::Recorded));
    assert!(!view.cancel.from_this_run());
    assert_eq!(view.file_ways, FileWays { embeds_text: true, link_loses_address: false });
}

#[test]
fn an_agent_that_has_not_spoken_is_unknown_where_only_it_can_say_and_its_card_stands_where_it_records() {
    let view = view_of(&Said::starting(1, "claude", Route::Acp), &Live::idle());
    assert_eq!(view.fork, Ability::Unknown);
    assert_eq!(view.fork_at_message, Ability::Unknown);
    // Claude's card steers only where the agent says it can, and it has not said.
    assert_eq!(view.steer, Ability::Unknown);
    assert_eq!(view.steer_files, Ability::Unknown);
    assert!(view.steer.is_unknown() && !view.steer.is_confirmed());
    assert_eq!(view.resume, Ability::Confirmed(Evidence::Recorded));
    assert_eq!(view.pictures, Ability::Confirmed(Evidence::Recorded));
    // Cursio's own do not wait for the agent.
    for ours in [view.text, view.queue, view.files, view.brief, view.dictation] {
        assert_eq!(ours, Ability::Confirmed(Evidence::Ours));
    }
}

#[test]
fn an_agent_that_spoke_and_left_a_thing_out_has_said_no_to_it() {
    let view = view_of(&silent("claude"), &Live::idle());
    assert_eq!(view.resume, Ability::Unsupported(Evidence::Said));
    assert_eq!(view.fork, Ability::Unsupported(Evidence::Said));
    assert_eq!(view.pictures, Ability::Unsupported(Evidence::Said));
    // Its card steers where the agent says so, and it spoke without saying it.
    assert_eq!(view.steer, Ability::Unsupported(Evidence::Said));
    assert!(!view.steer.confirmed_in_principle());
    assert!(!view.steer.draws());
}

#[test]
fn a_program_that_no_card_names_is_unknown_everywhere_the_agent_alone_decides() {
    let nobody = Said { run: 1, ..Said::default() };
    let view = view_of(&nobody, &Live::idle());
    for unknown in [view.resume, view.fork, view.fork_at_message, view.pictures, view.steer, view.steer_files, view.cancel, view.questions] {
        assert_eq!(unknown, Ability::Unknown);
        // A control that only tries is drawn for what is unknown, as every card-less program has always had it.
        assert!(unknown.draws() && !unknown.is_confirmed());
    }
    assert_eq!(view.native_call, Ability::Unknown);
    assert_eq!(view.conversation, Ability::Unknown);
    assert!(view.text.is_confirmed() && view.queue.is_confirmed());
}

#[test]
fn a_refusal_in_this_run_wins_over_the_word_of_the_agent_and_the_record_of_the_card() {
    let said = Said { refused: vec![Action::Cancel, Action::Fork, Action::Steer], ..claude_said() };
    let view = view_of(&said, &Live::idle());
    assert_eq!(view.cancel, Ability::Unsupported(Evidence::Seen));
    assert_eq!(view.fork, Ability::Unsupported(Evidence::Seen));
    assert_eq!(view.fork_at_message, Ability::Unsupported(Evidence::Seen));
    assert_eq!(view.steer, Ability::Unsupported(Evidence::Seen));
    assert_eq!(view.steer_files, Ability::Unsupported(Evidence::Seen));
    // Stop and send needs the Stop: without one it is no more.
    assert!(!view.stop_and_send.confirmed_in_principle());
    // What it did not refuse stands.
    assert_eq!(view.resume, Ability::Confirmed(Evidence::Said));
}

#[test]
fn a_bridge_that_answered_in_the_place_of_the_agent_is_recorded_and_never_the_agents_word() {
    let view = view_of(&omp_said(), &Live::idle());
    assert_eq!(view.resume, Ability::Confirmed(Evidence::Recorded));
    assert_eq!(view.fork, Ability::Confirmed(Evidence::Recorded));
    assert_eq!(view.pictures, Ability::Confirmed(Evidence::Recorded));
    for ability in view.all().map(|(_, ability)| ability) {
        assert_ne!(ability.evidence(), Some(Evidence::Said), "a bridge's answer is not the agent's word: {ability:?}");
    }
    // omp's follow-up takes words into the turn, and files go after it.
    assert!(view.steer.confirmed_in_principle());
    assert!(!view.steer_files.confirmed_in_principle());
    assert!(view.file_ways.link_loses_address);
}

#[test]
fn what_stops_an_action_now_is_kept_apart_from_whether_it_is_there() {
    let down = Live { line: false, ..Live::idle() };
    let view = view_of(&claude_said(), &down);
    assert_eq!(view.text, Ability::Blocked(Block::Line, Evidence::Ours));
    assert_eq!(view.pictures, Ability::Blocked(Block::Line, Evidence::Said));
    assert_eq!(view.steer, Ability::Blocked(Block::Line, Evidence::Said));
    for blocked in [view.text, view.pictures, view.steer, view.cancel] {
        assert!(blocked.confirmed_in_principle() && !blocked.is_confirmed() && !blocked.is_unsupported());
        assert_eq!(blocked.blocked_by(), Some(Block::Line));
    }
    // What the agent did not say stays unknown behind a block: a block gives it no standing.
    let unspoken = view_of(&Said::starting(1, "claude", Route::Acp), &down);
    assert_eq!(unspoken.fork, Ability::Unknown);
}

#[test]
fn an_agent_that_is_starting_takes_words_that_wait_for_it_and_nothing_that_needs_it() {
    let starting = Live { ready: false, ..Live::idle() };
    let view = view_of(&claude_said(), &starting);
    assert_eq!(view.text, Ability::Confirmed(Evidence::Ours));
    assert_eq!(view.cancel.blocked_by(), Some(Block::Starting));
    assert_eq!(view.steer.blocked_by(), Some(Block::Starting));
    assert_eq!(view.native_call.blocked_by(), None, "what is not there is not made a block");
}

#[test]
fn a_program_that_ended_or_a_thread_with_no_agent_takes_nothing() {
    for (live, block) in [(Live { over: true, ..Live::idle() }, Block::Over), (Live { agentless: true, ..Live::idle() }, Block::NoAgent)] {
        let view = view_of(&claude_said(), &live);
        for action in [Action::Text, Action::Queue, Action::Files, Action::Pictures, Action::Steer, Action::Cancel, Action::Dictation, Action::Fork, Action::ForkAtMessage] {
            assert_eq!(view.get(action).blocked_by(), Some(block), "{action:?}");
        }
    }
    // A program that ended is how a session is gone back to: that is not held back by its end.
    let over = view_of(&claude_said(), &Live { over: true, ..Live::idle() });
    assert!(over.resume.is_confirmed(), "{:?}", over.resume);
}

#[test]
fn a_fork_waits_for_an_agent_that_is_up_and_a_line_that_takes_it() {
    for (live, block) in [
        (Live { ready: false, ..Live::idle() }, Block::Starting),
        (Live { line: false, ..Live::idle() }, Block::Line),
    ] {
        let view = view_of(&claude_said(), &live);
        assert_eq!(view.fork, Ability::Blocked(block, Evidence::Said), "{live:?}");
        assert!(view.fork.confirmed_in_principle() && !view.fork.is_confirmed());
    }
    // What the agent never said stays what it was: a reason is not made up for it.
    let unspoken = view_of(&Said::starting(1, "claude", Route::Acp), &Live { ready: false, ..Live::idle() });
    assert_eq!(unspoken.fork, Ability::Unknown);
}

#[test]
fn a_switch_of_account_blocks_what_would_run_in_the_session_that_is_left() {
    let moved = Live { account_moved: true, working: true, ..Live::idle() };
    let view = view_of(&codex_said(), &moved);
    let reason = Block::AccountMoved;
    for action in [Action::Resume, Action::Fork, Action::ForkAtMessage, Action::Steer, Action::Cancel, Action::StopAndSend, Action::NativeCall] {
        let ability = view.get(action);
        assert!(!ability.is_confirmed(), "{action:?} is still confirmed with the account moved: {ability:?}");
        if ability.confirmed_in_principle() {
            assert_eq!(ability.blocked_by(), Some(reason), "{action:?}");
        }
    }
    // Words are not refused: they go in a new session (`Way::InNewSession`).
    assert!(view.text.is_confirmed());
    assert_eq!(view.way(Want::Send), Way::InNewSession);
}

#[test]
fn a_permission_that_offers_no_always_allow_has_none_whatever_the_card_says() {
    let ask = Live { working: true, pending: Pending::Permission(Offers { allow_once: true, allow_always: false, reject: true }), ..Live::idle() };
    let view = view_of(&claude_said(), &ask);
    assert_eq!(view.allow_once, Ability::Confirmed(Evidence::Said));
    assert_eq!(view.allow_always, Ability::Unsupported(Evidence::Said));
    assert_eq!(view.deny, Ability::Confirmed(Evidence::Said));
    // The same request for an agent whose card lists no cell of these three still has the answers that the request offers.
    let codex = view_of(&codex_said(), &ask);
    assert_eq!((codex.allow_once, codex.allow_always, codex.deny), (view.allow_once, view.allow_always, view.deny));
}

#[test]
fn with_nothing_asked_the_answers_to_a_permission_are_blocked_where_the_card_has_them_and_unknown_where_it_has_none() {
    let idle = view_of(&claude_said(), &Live::idle());
    for answer in [idle.allow_once, idle.allow_always, idle.deny] {
        assert_eq!(answer, Ability::Blocked(Block::NoPermissionAsked, Evidence::Recorded));
    }
    let omp = view_of(&omp_said(), &Live::idle());
    assert_eq!(omp.allow_once, Ability::Unknown);
}

#[test]
fn a_question_or_a_plan_that_waits_stops_a_message_going_into_the_turn_and_not_the_message_itself() {
    for pending in [Pending::Question, Pending::Plan] {
        let live = Live { working: true, pending, ..Live::idle() };
        let view = view_of(&claude_said(), &live);
        assert_eq!(view.steer.blocked_by(), Some(Block::Asked));
        assert!(view.text.is_confirmed());
        assert_eq!(view.way(Want::Steer(Message::default())), Way::AfterTurn);
    }
}

#[test]
fn a_stop_that_is_on_its_way_is_not_stopped_twice() {
    let live = Live { working: true, stopping: true, ..Live::idle() };
    let view = view_of(&claude_said(), &live);
    assert_eq!(view.cancel.blocked_by(), Some(Block::Stopping));
    assert_eq!(view.stop_and_send.blocked_by(), Some(Block::Stopping));
    assert_eq!(view.way(Want::SendNow(Message::default())), Way::AfterTurn);
}

#[test]
fn codex_is_steered_where_its_card_records_it_and_an_adapter_that_refuses_the_request_is_not() {
    // Whether the relay of a session that was gone back to stands in front of the adapter is decided by a program that starts after the engine and tells it nothing, so the card's
    // record is what stands, and it is not the agent's word.
    let standing = view_of(&codex_said(), &Live::idle());
    assert_eq!(standing.steer, Ability::Confirmed(Evidence::Recorded));
    assert!(!standing.steer.from_this_run());
    // The request carries words and no more.
    assert_eq!(standing.steer_files, Ability::Unsupported(Evidence::Recorded));
    // An adapter that has no carrier for `turn/steer` answers that it has no such method; from then on, in that run, nothing is promised and nothing is tried again.
    let refused = view_of(&Said { refused: vec![Action::Steer], ..codex_said() }, &Live::idle());
    assert_eq!((refused.steer, refused.steer_files), (Ability::Unsupported(Evidence::Seen), Ability::Unsupported(Evidence::Seen)));
    assert_eq!(refused.way(Want::Steer(Message::default())), Way::NewTurn);
    let at_work = view_of(&Said { refused: vec![Action::Steer], ..codex_said() }, &Live::at_work());
    assert_eq!(at_work.way(Want::Steer(Message::default())), Way::AfterTurn);
    assert_eq!(view_of(&codex_said(), &Live::at_work()).way(Want::Steer(Message::default())), Way::IntoTurn);
}

#[test]
fn codex_has_no_native_call_by_what_its_server_answers_to_the_realtime_methods() {
    // An adapter that ignores the realtime methods of its server (as 2.13.0 and 2.16.0 did) is recorded: no call is placed, and the audio block of a message is not one.
    for said in [codex_said(), Said { audio: true, ..codex_said() }] {
        let view = view_of(&said, &Live::idle());
        assert_eq!(view.native_call, Ability::Unsupported(Evidence::Recorded));
        // Typed conversation is Cursio's own and is there all the same.
        assert_eq!(view.conversation, Ability::Confirmed(Evidence::Ours));
    }
}

#[test]
fn the_view_is_the_same_for_the_same_data_and_asks_nobody_anything() {
    let live = Live { working: true, ..Live::idle() };
    assert_eq!(SessionActions::of(here("claude", "s1"), &claude_said(), &live), SessionActions::of(here("claude", "s1"), &claude_said(), &live));
    // `all` lists the actions once each, in the order of `Action::ALL`, and `get` agrees with it.
    let view = view_of(&claude_said(), &live);
    let all = view.all();
    assert_eq!(all.map(|(action, _)| action), Action::ALL);
    for (action, ability) in all {
        assert_eq!(view.get(action), ability);
    }
}

#[test]
fn every_card_answers_every_action_in_every_state_and_what_is_ours_never_depends_on_the_card() {
    let lives = [
        Live::idle(),
        Live::at_work(),
        Live { ready: false, ..Live::idle() },
        Live { asleep: true, line: false, ..Live::idle() },
        Live { over: true, ..Live::idle() },
        Live { working: true, pending: Pending::Question, ..Live::idle() },
        Live { working: true, pending: Pending::Permission(Offers::UNSAID), ..Live::idle() },
    ];
    for id in VendorId::ALL {
        let key = id.spec().key;
        let starts = [Said::starting(1, key, Route::Acp), silent(key), Said { image: true, load: true, ..silent(key) }];
        for said in &starts {
            for live in &lives {
                let view = view_of(said, live);
                assert!(view.brief.is_confirmed(), "{key}: a brief is Cursio's own");
                assert_eq!(view.all().len(), Action::ALL.len());
                assert!(!view.native_call.is_confirmed(), "{key}: nothing confirms a native call");
            }
        }
    }
}

#[test]
fn the_card_less_view_of_an_agent_that_is_named_but_unknown_to_this_build_is_unknown_not_unsupported() {
    // A key written by a newer program, for a card that this one does not have.
    let said = Said { run: 1, spoke: false, agent: "an-agent-of-a-later-version".into(), ..Said::default() };
    let view = view_of(&said, &Live::idle());
    assert_eq!(view.resume, Ability::Unknown);
    assert_eq!(view.fork, Ability::Unknown);
    assert_eq!(view.steer, Ability::Unknown);
}
