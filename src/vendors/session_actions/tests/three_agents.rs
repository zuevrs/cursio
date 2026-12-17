//! Codex, Claude Code and omp over its RPC, asked the same things of the one resolver, agent by agent: going back to a session, steering, Stop, a permission that waits, files and pictures,
//! a spoken turn. What each answers stands on what that agent said in this run, on what its card records, or on what Cursio does itself, and a control that acts asks again at the press: the
//! answer of the draw is never the one that is acted on. Nothing here reads a card's wording. The one answer that asks for the name of the system (the native call, `native_live`) is the same on every
//! system, since nothing was shown on any, so these hold on the Mac and on a Windows laptop alike.

use super::*;

/// The three agents, each as its start is said in the fixtures of this folder.
fn three() -> [(&'static str, Said); 3] {
    [("Codex", codex_said()), ("Claude Code", claude_said()), ("omp", omp_said())]
}

/// Whose word the facts that a start declared are: the agent's own where it speaks the protocol itself, Cursio's record of its surface where a bridge answered in its place.
fn declared_by(said: &Said) -> Evidence {
    if said.declared_by_agent() { Evidence::Said } else { Evidence::Recorded }
}

#[test]
fn going_back_to_a_session_is_confirmed_where_the_run_allows_it_and_unsupported_where_it_spoke_without_it() {
    for (name, said) in three() {
        let word = declared_by(&said);
        let idle = Live::idle();
        assert_eq!(view_of(&said, &idle).resume, Ability::Confirmed(word), "{name}: the agent says that it goes back");
        let missing = Said { load: false, resume: false, ..said.clone() };
        assert_eq!(view_of(&missing, &idle).resume, Ability::Unsupported(word), "{name}: it answered `initialize` and left both words out");
        let unspoken = Said::starting(1, &said.agent, said.route);
        assert_eq!(view_of(&unspoken, &idle).resume, Ability::Confirmed(Evidence::Recorded), "{name}: it has not answered, so its card stands and nothing is its word");
        let refused = Said { refused: vec![Action::Resume], ..said.clone() };
        assert_eq!(view_of(&refused, &idle).resume, Ability::Unsupported(Evidence::Seen), "{name}: a refusal in this run wins over its word");
        let moved = Live { account_moved: true, ..idle };
        assert_eq!(view_of(&said, &moved).resume, Ability::Blocked(Block::AccountMoved, word), "{name}: the session that is left is not gone back to");
        assert_eq!(view_of(&missing, &moved).resume, Ability::Unsupported(word), "{name}: what is not there is not made a block");
    }
}

#[test]
fn what_an_agent_calls_itself_never_picks_its_card_and_the_key_of_the_card_does() {
    for (name, said) in three() {
        for (other, dressed_as) in three() {
            if other == name {
                continue;
            }
            // The name and the version of another agent: every answer is still the card of the KEY, to the last of the nineteen.
            let dressed = Said { name: dressed_as.name.clone(), version: dressed_as.version.clone(), ..said.clone() };
            assert_eq!(view_of(&dressed, &Live::idle()).all(), view_of(&said, &Live::idle()).all(), "{name} calling itself {other}");
        }
    }
}

#[test]
fn steering_is_words_for_codex_and_omp_and_the_whole_message_for_claude_code_and_a_refusal_in_the_run_ends_it_for_each() {
    let plain = Message::default();
    let with_files = Message { files: true, ..Message::default() };
    let command = Message { slash: true, ..Message::default() };
    for (name, said) in three() {
        let view = view_of(&said, &Live::at_work());
        let whole = said.agent == "claude";
        let (words, files) = if whole {
            (Ability::Confirmed(Evidence::Said), Ability::Confirmed(Evidence::Said))
        } else {
            (Ability::Confirmed(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded))
        };
        assert_eq!((view.steer, view.steer_files), (words, files), "{name}");
        assert_eq!(view.way(Want::Steer(plain)), Way::IntoTurn, "{name}: words go into the turn");
        assert_eq!(view.way(Want::Steer(with_files)), if whole { Way::IntoTurn } else { Way::AfterTurn }, "{name}: files go in only where the agent takes the whole message");
        assert_eq!(view.way(Want::Steer(command)), Way::AfterTurn, "{name}: a command of the agent's own screen is never put into a turn as words");
        assert_eq!(view.way(Want::Send), Way::AfterTurn, "{name}: Return waits for the turn");

        let refused = Said { refused: vec![Action::Steer], ..said.clone() };
        let after = view_of(&refused, &Live::at_work());
        assert_eq!([after.steer, after.steer_files], [Ability::Unsupported(Evidence::Seen); 2], "{name}");
        assert_eq!(after.way(Want::Steer(plain)), Way::AfterTurn, "{name}: what the agent refused to take into a turn waits for the turn");

        // A stop on its way, and a question that waits, each give the turn no room: the message goes after it.
        let stopping = view_of(&said, &Live { stopping: true, ..Live::at_work() });
        assert_eq!(stopping.steer.blocked_by(), Some(Block::Stopping), "{name}");
        assert_eq!(stopping.way(Want::Steer(plain)), Way::AfterTurn, "{name}");
        let asked = view_of(&said, &Live { pending: Pending::Question, ..Live::at_work() });
        assert_eq!(asked.steer.blocked_by(), Some(Block::Asked), "{name}");
        assert_eq!(asked.way(Want::Steer(plain)), Way::AfterTurn, "{name}");
    }
}

#[test]
fn stop_reaches_claude_code_and_codex_by_their_cards_and_nothing_says_that_it_cannot_for_omp() {
    for (name, said) in three() {
        let view = view_of(&said, &Live::at_work());
        if said.agent == "omp" {
            // The card of omp records no cell for Stop: the agent said nothing of it in this run, and nothing says that it cannot.
            assert!(view.cancel.draws() && !view.cancel.from_this_run(), "{name}: {:?}", view.cancel);
        } else {
            assert_eq!(view.cancel, Ability::Confirmed(Evidence::Recorded), "{name}");
            assert_eq!(view.stop_and_send, Ability::Confirmed(Evidence::Ours), "{name}");
            assert_eq!(view.way(Want::SendNow(Message::default())), Way::IntoTurn, "{name}: where the agent takes words into the turn they go in, and no turn is stopped for them");
            assert_eq!(view.way(Want::SendNow(Message { files: true, ..Message::default() })), if said.agent == "claude" { Way::IntoTurn } else { Way::StopsThenSends }, "{name}");
        }
        // What stops a stop now, which is the same for the agents whose Stop is confirmed.
        for (what, live, block) in [
            ("the line is down", Live { line: false, ..Live::at_work() }, Block::Line),
            ("the account moved", Live { account_moved: true, ..Live::at_work() }, Block::AccountMoved),
            ("a stop is on its way", Live { stopping: true, ..Live::at_work() }, Block::Stopping),
            ("the program ended", Live { over: true, ..Live::at_work() }, Block::Over),
        ] {
            let stopped = view_of(&said, &live);
            if said.agent == "omp" {
                assert!(!stopped.cancel.is_confirmed(), "{name}: {what}");
            } else {
                assert_eq!(stopped.cancel.blocked_by(), Some(block), "{name}: {what}");
                assert_eq!(stopped.stop_and_send.blocked_by(), Some(block), "{name}: {what}");
            }
        }
        let refused = Said { refused: vec![Action::Cancel], ..said.clone() };
        assert_eq!(view_of(&refused, &Live::at_work()).cancel, Ability::Unsupported(Evidence::Seen), "{name}: a refusal in this run wins");
    }
}

#[test]
fn a_permission_that_waits_is_answered_as_that_request_offers_and_no_answer_is_confirmed_once_it_is_gone() {
    let every_way = Offers { allow_once: true, allow_always: true, reject: true };
    let reduced = Offers { allow_always: false, ..every_way };
    for (name, said) in three() {
        let waiting = |pending: Pending| view_of(&said, &Live { working: true, pending, ..Live::idle() });
        // What waits is answered by the request's own words, whoever the agent is and however it was reached.
        let asked = waiting(Pending::Permission(every_way));
        assert_eq!([asked.allow_once, asked.allow_always, asked.deny], [Ability::Confirmed(Evidence::Said); 3], "{name}");
        // The next request offers no `Always allow`: the answer at the press is of THAT request and not of the one before it.
        let next = waiting(Pending::Permission(reduced));
        assert_eq!(
            [next.allow_once, next.allow_always, next.deny],
            [Ability::Confirmed(Evidence::Said), Ability::Unsupported(Evidence::Said), Ability::Confirmed(Evidence::Said)],
            "{name}"
        );
        // It was answered elsewhere, or a question or a plan stands where it stood: no answer to a permission is confirmed, and Claude Code, whose card has the three, says why.
        for gone in [Pending::Nothing, Pending::Question, Pending::Plan] {
            let late = waiting(gone);
            let expected = if said.agent == "claude" { Ability::Blocked(Block::NoPermissionAsked, Evidence::Recorded) } else { Ability::Unknown };
            assert_eq!([late.allow_once, late.allow_always, late.deny], [expected; 3], "{name}: {gone:?}");
            assert!(![late.allow_once, late.allow_always, late.deny].iter().any(|answer| answer.is_confirmed()), "{name}: {gone:?}");
        }
        // The agent's own question reaches the Thread as a card for each of the three.
        assert_eq!(asked.questions, Ability::Confirmed(Evidence::Recorded), "{name}");
    }
}

#[test]
fn files_go_as_the_agent_takes_them_and_a_picture_only_where_the_run_said_that_it_takes_one() {
    for (name, said) in three() {
        let word = declared_by(&said);
        let view = view_of(&said, &Live::idle());
        assert_eq!(view.files, Ability::Confirmed(Evidence::Ours), "{name}: a file always goes, as a link, as its text or as its path in words");
        assert_eq!(view.pictures, Ability::Confirmed(word), "{name}");
        assert_eq!(view.file_ways, FileWays { embeds_text: true, link_loses_address: said.agent == "omp" }, "{name}: only omp's handler of a link loses the address");
        let text_only = Said { image: false, ..said.clone() };
        assert_eq!(view_of(&text_only, &Live::idle()).pictures, Ability::Unsupported(word), "{name}");
        // The line down stops both, and what the agent is does not change that.
        let down = view_of(&said, &Live { line: false, ..Live::idle() });
        assert_eq!((down.files, down.pictures), (Ability::Blocked(Block::Line, Evidence::Ours), Ability::Blocked(Block::Line, word)), "{name}");
        assert_eq!(view.way(Want::Send), Way::NewTurn, "{name}");
        assert_eq!(down.way(Want::Send), Way::Refused(Block::Line), "{name}: nothing is sent and nothing is kept to be sent later");
    }
}

#[test]
fn a_spoken_turn_is_a_typed_one_and_never_goes_into_another_session_for_each_agent() {
    for (name, said) in three() {
        let idle = view_of(&said, &Live::idle());
        assert_eq!([idle.dictation, idle.conversation], [Ability::Confirmed(Evidence::Ours); 2], "{name}");
        assert!(!idle.native_call.is_confirmed() && !idle.native_call.confirmed_in_principle(), "{name}: no call is placed on a record that allows none");
        // The account moved: the next message would begin the agent again in a NEW session, which words meant for this one must not do.
        assert_eq!(view_of(&said, &Live { account_moved: true, ..Live::idle() }).way(Want::Send), Way::InNewSession, "{name}");
        assert_eq!(view_of(&said, &Live { line: false, ..Live::idle() }).way(Want::Send), Way::Refused(Block::Line), "{name}");
        // An agent that is not up keeps the words for when it is: the engine holds them, and a spoken turn is not one of those.
        assert_eq!(view_of(&said, &Live { ready: false, ..Live::idle() }).way(Want::Send), Way::WhenUp, "{name}");
        assert_eq!(view_of(&said, &Live { over: true, ..Live::idle() }).way(Want::Send), Way::Refused(Block::Over), "{name}");
    }
}

#[test]
fn a_view_is_made_again_at_the_press_and_what_moved_since_the_draw_is_what_decides() {
    // The folder is spelled as a Windows laptop spells it. It is text here and no place is made or asked of it, and every system reads that the same way.
    let target = |said: &Said, restarts: u32, session: &str| Target {
        project: r"C:\Users\Анна Петрова\проект x".into(),
        agent: said.agent.clone(),
        account: said.account.clone(),
        session: Some(session.into()),
        generation: Target::generation_of(restarts, Some(session)),
        ..Target::default()
    };
    for (name, said) in three() {
        let at_work = Live::at_work();
        let draw = SessionActions::of(target(&said, 1, "s1"), &said, &at_work);
        assert_eq!(draw, SessionActions::of(target(&said, 1, "s1"), &said, &at_work), "{name}: nothing moved, so the press finds what the draw found");
        let steered_by = if said.agent == "claude" { Evidence::Said } else { Evidence::Recorded };
        assert_eq!((draw.steer, draw.fork), (Ability::Confirmed(steered_by), Ability::Confirmed(declared_by(&said))), "{name}");
        // Each of these moves between the draw and the press: what a control acts on is the answer at the press.
        for (what, live, block) in [
            ("the line went down", Live { line: false, ..at_work }, Block::Line),
            ("the account moved", Live { account_moved: true, ..at_work }, Block::AccountMoved),
            ("a stop is on its way", Live { stopping: true, ..at_work }, Block::Stopping),
            ("the program ended", Live { over: true, ..at_work }, Block::Over),
            ("a question was asked", Live { pending: Pending::Question, ..at_work }, Block::Asked),
        ] {
            let press = SessionActions::of(target(&said, 1, "s1"), &said, &live);
            assert_eq!(press.steer.blocked_by(), Some(block), "{name}: {what}");
            assert_ne!(press, draw, "{name}: {what}");
        }
        // The program began again: it is another target though the session has the same name, and what the start before it said is not known of this one until it says it.
        let began_again = Said::starting(2, &said.agent, said.route);
        let press = SessionActions::of(target(&said, 2, "s1"), &began_again, &at_work);
        assert_ne!(press.target, draw.target, "{name}");
        assert_eq!(press.fork, Ability::Unknown, "{name}");
        assert_eq!(press.said.run, 2, "{name}");
        // The agent named another conversation: another target, again.
        assert_ne!(target(&said, 1, "s2"), draw.target, "{name}");
    }
}

/// What a bridge answers in the place of the agent is Cursio's record and never the agent's word, for every cell that it fills, and its route is what says so.
#[test]
fn omp_over_its_rpc_is_recorded_everywhere_and_the_same_facts_over_the_protocol_are_its_own_word() {
    let rpc = view_of(&omp_said(), &Live::idle());
    let acp = view_of(&Said { route: Route::Acp, ..omp_said() }, &Live::idle());
    for ((action, over_rpc), (_, over_acp)) in rpc.all().into_iter().zip(acp.all()) {
        assert_ne!(over_rpc.evidence(), Some(Evidence::Said), "{action:?}: a bridge's answer is not the agent's word");
        // The same cell of the same card: what changes is whose word it is, and nothing else.
        let same_kind = std::mem::discriminant(&over_rpc) == std::mem::discriminant(&over_acp);
        assert!(same_kind, "{action:?}: {over_rpc:?} over rpc, {over_acp:?} over the protocol");
    }
    assert_eq!((rpc.resume, acp.resume), (Ability::Confirmed(Evidence::Recorded), Ability::Confirmed(Evidence::Said)));
    // No live call: omp's `live_*` commands are not spoken by the bridge, and no route makes one.
    for route in [Route::OmpRpc, Route::Acp, Route::Bridge] {
        let call = view_of(&Said { route, audio: true, ..omp_said() }, &Live::idle()).native_call;
        assert_eq!(call, Ability::Unsupported(Evidence::Recorded), "{route:?}");
    }
}
