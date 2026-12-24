//! The messages that waited in a session that the agent would not open, and the access that the Thread had there (`engine/refused.rs`, `engine/scope.rs`): what comes back in the new session, what the person does
//! with it, and what follows (the Thread closed and gone back to, let go of and woken again). Where the agent says no to the session that a Thread goes back to, the Thread goes on in a new one: the messages that
//! waited in the old one come back in it, shown waiting, and go by no hand but the person's. A return to an agent that was in the Thread (`Door::Held`) is the one that is given none: what waited was put back in
//! the field when the Thread was let go of. The agents here are stand-ins that say what Codex's adapter says; no agent runs, and nothing is kept outside the folders that each test makes.

use super::*;
use crate::scrollsave::read_queue_in;

/// The ways of going back that give back what waited in the session that was refused.
const GIVING: [Door; 2] = [Door::Unspoken, Door::CannotGoBack];

/// What the Thread told its window waits, in the order of the strip.
fn told_waiting(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued: true, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The words of the messages that are kept in the folder `state` for the session `session` of the project folder `folder`.
fn kept(state: &Scratch, folder: &Path, session: &str) -> Vec<String> {
    read_queue_in(state.path(), &[Engine::queue_key_for(folder, session, "codex", None)]).into_iter().map(|line| line.text).collect()
}

/// Whether nothing is kept for either of the two sessions.
fn nothing_kept(state: &Scratch, folder: &Path, sessions: [&str; 2]) -> bool {
    sessions.iter().all(|session| kept(state, folder, session).is_empty())
}

/// The Thread goes back to the session `s1` by `door`, with the folder `state` for what is kept, and the agent begins `session` in its place, in the access `now`.
fn given_a_session(state: &Scratch, door: Door, now: &str, session: &str) -> Talk {
    let mut talk = goes_back(state, door, codex_in(&std::env::temp_dir()));
    begins(&mut talk, as_session(said_in(now, &[]), session));
    talk
}

#[test]
fn what_waited_in_a_session_that_the_agent_would_not_open_comes_back_waiting_in_the_new_one_and_goes_by_no_hand_but_the_persons() {
    for door in GIVING {
        let state = Scratch::new("refused-waiting");
        let folder = std::env::temp_dir();
        closed(&state, codex_in(&folder), said_in("agent", &[]), &["first", "second"]);
        let mut talk = given_a_session(&state, door, "agent", "s2");
        let told = talk.heard();
        assert_eq!(told_waiting(&told), ["first", "second"], "{door:?}: each is shown waiting, once: {told:?}");
        assert_eq!(talk.engine.queued_words(), ["first", "second"], "{door:?}");
        // Time goes by, and a request to let the agent go is made: the messages wait for the person, and the Thread is not let go of while they do.
        talk.later(Duration::from_secs(120));
        talk.ev(Ev::Tick);
        talk.says(chat::Input::Sleep);
        assert!(prompts_sent(&talk).is_empty(), "{door:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(talk.sleeps, 0, "{door:?}");
        assert_eq!(talk.engine.queued_words(), ["first", "second"], "{door:?}");
        // They are the Thread's own list from now on, for the session that it is in, and for the one that was refused while they wait.
        assert_eq!(kept(&state, &folder, "s2"), ["first", "second"], "{door:?}");
        assert_eq!(kept(&state, &folder, "s1"), ["first", "second"], "{door:?}");
    }
}

#[test]
fn what_came_back_goes_once_when_the_person_presses_send_now_and_is_kept_for_no_session_when_it_has_gone() {
    for door in GIVING {
        // The new session comes up in the access that the Thread had, and then in a wider one, which holds what waits until the person says so.
        for (holds, had) in [(false, "agent"), (true, "read-only")] {
            let state = Scratch::new("refused-send");
            let folder = std::env::temp_dir();
            let at = format!("{door:?}, held: {holds}");
            closed(&state, codex_in(&folder), said_in(had, &[]), &["first", "second"]);
            let mut talk = given_a_session(&state, door, "agent", "s2");
            let told = talk.heard();
            assert_eq!(access_notes(&told).len(), usize::from(holds), "{at}: {told:?}");
            assert_eq!(told_waiting(&told), ["first", "second"], "{at}");
            assert!(prompts_sent(&talk).is_empty(), "{at}: {:?}", talk.sent_methods());
            talk.says(chat::Input::SendNow { at: 0, text: "first".into() });
            assert_eq!(prompts_sent(&talk), ["first"], "{at}: the one that the person pressed goes, once");
            assert_eq!(kept(&state, &folder, "s2"), ["second"], "{at}: what has gone is not kept to come again");
            assert_eq!(kept(&state, &folder, "s1"), ["second"], "{at}");
            ends_turn(&mut talk, "end_turn");
            assert_eq!(prompts_sent(&talk), ["first", "second"], "{at}: the one behind it follows the turn, once");
            ends_turn(&mut talk, "end_turn");
            assert_eq!(prompts_sent(&talk), ["first", "second"], "{at}");
            assert!(talk.engine.queued_words().is_empty(), "{at}");
            assert!(nothing_kept(&state, &folder, ["s1", "s2"]), "{at}: nothing is kept for either session");
            // A Thread that is asked to go back to the session again, and is turned down again, finds nothing to give twice.
            let mut again = given_a_session(&state, door, "agent", "s3");
            assert!(told_waiting(&again.heard()).is_empty(), "{at}");
            assert!(again.engine.queued_words().is_empty(), "{at}");
        }
    }
}

#[test]
fn what_came_back_and_is_taken_back_is_gone_for_good_and_the_thread_goes_on_as_one_with_nothing_waiting() {
    for door in GIVING {
        let state = Scratch::new("refused-take-back");
        let folder = std::env::temp_dir();
        closed(&state, codex_in(&folder), said_in("agent", &[]), &["first", "second"]);
        let mut talk = given_a_session(&state, door, "agent", "s2");
        talk.heard();
        talk.says(chat::Input::Unqueue { at: 0, text: "first".into() });
        assert_eq!(talk.engine.queued_words(), ["second"], "{door:?}");
        assert_eq!(kept(&state, &folder, "s2"), ["second"], "{door:?}");
        assert_eq!(kept(&state, &folder, "s1"), ["second"], "{door:?}");
        talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
        assert!(talk.engine.queued_words().is_empty(), "{door:?}");
        assert!(nothing_kept(&state, &folder, ["s1", "s2"]), "{door:?}");
        assert!(prompts_sent(&talk).is_empty(), "{door:?}: taking back sends nothing: {:?}", talk.sent_methods());
        // With nothing waiting the first words that the person says go at once, as they do in any Thread.
        say(&mut talk, "fresh");
        assert_eq!(prompts_sent(&talk), ["fresh"], "{door:?}");
        // A Thread that is asked to go back to the session again finds nothing to give twice.
        let mut again = given_a_session(&state, door, "agent", "s3");
        assert!(told_waiting(&again.heard()).is_empty(), "{door:?}");
        assert!(again.engine.queued_words().is_empty(), "{door:?}");
    }
}

#[test]
fn what_came_back_and_was_left_waiting_is_given_once_to_a_thread_that_goes_back_to_either_session() {
    let state = Scratch::new("refused-left");
    let folder = std::env::temp_dir();
    closed(&state, codex_in(&folder), said_in("agent", &[]), &["first", "second"]);
    let first = given_a_session(&state, Door::Unspoken, "agent", "s2");
    assert_eq!(first.engine.queued_words(), ["first", "second"]);
    // The Thread is closed with them waiting, and nothing of them was changed since they came back.
    drop(first);
    // It goes back to the session that took the place, which the window names once it is saved: the list was kept for it.
    let by_the_new_name = reopened_as(&state, codex_in(&folder), "s2", said_in("agent", &[]));
    assert_eq!(told_waiting(&by_the_new_name.chat), ["first", "second"], "each is shown waiting, once");
    assert_eq!(by_the_new_name.engine.queued_words(), ["first", "second"]);
    assert!(prompts_sent(&by_the_new_name).is_empty(), "{:?}", by_the_new_name.sent_methods());
    // A window that was not saved since still names the old session: it is turned down again, and finds them there, once.
    let mut by_the_old_name = given_a_session(&state, Door::CannotGoBack, "agent", "s3");
    assert_eq!(told_waiting(&by_the_old_name.heard()), ["first", "second"], "each is shown waiting, once");
    assert_eq!(by_the_old_name.engine.queued_words(), ["first", "second"]);
    assert!(prompts_sent(&by_the_old_name).is_empty(), "{:?}", by_the_old_name.sent_methods());
    assert_eq!(kept(&state, &folder, "s3"), ["first", "second"], "and they are kept for the session that it is in");
}

#[test]
fn a_thread_that_is_let_go_of_and_woken_again_after_it_was_given_its_messages_back_gives_nothing_twice() {
    // An agent that can neither load nor resume a session cannot be woken from one, and a return that the window holds the rows of is given nothing: the Thread here is one that nobody spoke in.
    // It comes up in the access that it had, and then in a wider one, which holds what waits until the person has said so.
    for (holds, had) in [(false, "agent"), (true, "read-only")] {
        let state = Scratch::new("refused-wake");
        let folder = std::env::temp_dir();
        let at = format!("held: {holds}");
        closed(&state, codex_in(&folder), said_in(had, &[]), &["first", "second"]);
        let mut talk = given_a_session(&state, Door::Unspoken, "agent", "s2");
        // One goes, and the other is taken back: nothing waits, and nothing is kept for either session.
        talk.says(chat::Input::SendNow { at: 0, text: "first".into() });
        talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
        ends_turn(&mut talk, "end_turn");
        assert_eq!(prompts_sent(&talk), ["first"], "{at}");
        assert!(nothing_kept(&state, &folder, ["s1", "s2"]), "{at}");
        talk.heard();
        for round in 1..=2usize {
            talk.says(chat::Input::Sleep);
            assert_eq!(talk.sleeps, round, "{at}, round {round}: it is let go of");
            let words = format!("again {round}");
            say(&mut talk, &words);
            assert_eq!(talk.wakes.len(), round, "{at}, round {round}: and woken by a message");
            answers_load(&mut talk, as_session(said_in("agent", &[]), "s2"));
            let told = talk.heard();
            assert_eq!(told_waiting(&told), [words.clone()], "{at}, round {round}: only what was said now waits, and what was sent or taken back does not come again");
            assert!(access_notes(&told).is_empty(), "{at}, round {round}: what the person went on in is not held again");
            let sent = prompts_sent(&talk);
            assert_eq!(sent.last(), Some(&words), "{at}, round {round}: and it goes, once");
            ends_turn(&mut talk, "end_turn");
            assert!(talk.engine.queued_words().is_empty(), "{at}, round {round}");
        }
        assert_eq!(prompts_sent(&talk), ["first", "again 1", "again 2"], "{at}");
        assert!(nothing_kept(&state, &folder, ["s1", "s2"]), "{at}");
    }
}

#[test]
fn what_waited_for_another_folder_or_another_session_is_not_brought_and_stays_where_it_is() {
    let folder = std::env::temp_dir();
    let state = Scratch::new("refused-others");
    let (one, two) = (Scratch::new("refused-others-one"), Scratch::new("refused-others-two"));
    closed(&state, codex_in(one.create()), said_in("agent", &[]), &["theirs"]);
    closed(&state, codex_in(&folder), as_session(said_in("agent", &[]), "s7"), &["another session's"]);
    for door in DOORS {
        // The same session name in another folder is another Thread's, and a list that was kept for another session of the folder is not the one that was asked for.
        for options in [codex_in(two.create()), codex_in(&folder)] {
            let mut talk = goes_back(&state, door, options);
            begins(&mut talk, as_session(said_in("agent", &[]), "s2"));
            let told = talk.heard();
            assert!(told_waiting(&told).is_empty(), "{door:?}: {told:?}");
            assert!(talk.engine.queued_words().is_empty(), "{door:?}");
            // Nothing waits, so nothing is held back: what the person says goes at once.
            say(&mut talk, "go");
            assert_eq!(prompts_sent(&talk), ["go"], "{door:?}");
        }
    }
    assert_eq!(kept(&state, one.path(), "s1"), ["theirs"], "what was kept for the other folder is as it was");
    assert_eq!(kept(&state, &folder, "s7"), ["another session's"], "and so is what was kept for the other session");
}

#[test]
fn the_access_a_thread_had_stays_what_it_had_through_a_hold_and_every_wake_until_the_person_says_so() {
    let folder = std::env::temp_dir();
    for how in ["opened again", "given a session in the place of a refused one"] {
        let state = Scratch::new("held-wake");
        closed(&state, codex_in(&folder), said_in("read-only", &[]), &[]);
        let (mut talk, session) = if how == "opened again" {
            (reopened_as(&state, codex_in(&folder), "s1", said_in("agent", &[])), "s1")
        } else {
            (given_a_session(&state, Door::Unspoken, "agent", "s2"), "s2")
        };
        let told = talk.heard();
        let said = access_notes(&told);
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains("Read-only"), "{how}: it is held to what it had: {told:?}");
        for round in 1..=2usize {
            // Let go of with nothing waiting, and woken by a message: the agent comes up in the wider access again, and the hold stands.
            talk.says(chat::Input::Sleep);
            assert_eq!(talk.sleeps, round, "{how}, round {round}: it is let go of");
            say(&mut talk, "again");
            assert_eq!(talk.wakes.len(), round, "{how}, round {round}: and woken by a message");
            answers_load(&mut talk, as_session(said_in("agent", &[]), session));
            assert!(access_notes(&talk.heard()).is_empty(), "{how}, round {round}: a hold that stands is not said again");
            assert!(prompts_sent(&talk).is_empty(), "{how}, round {round}: nothing goes in the access that the Thread did not have: {:?}", talk.sent_methods());
            assert_eq!(talk.engine.queued_words(), ["again"], "{how}, round {round}: it waits");
            talk.says(chat::Input::Unqueue { at: 0, text: "again".into() });
        }
        // Closed and opened again: what the Thread had is what was kept, and not the access that the agent woke in.
        let mut again = reopened_as(&state, codex_in(&folder), session, said_in("agent", &[]));
        let said = access_notes(&again.heard());
        assert!(said.len() == 1 && said[0].1 && said[0].0.contains("Read-only"), "{how}: {said:?}");
        // The person's word is what the Thread has from then on: the message that they press goes once, and a Thread opened again after it holds nothing.
        say(&mut talk, "go");
        talk.says(chat::Input::SendNow { at: 0, text: "go".into() });
        assert_eq!(prompts_sent(&talk), ["go"], "{how}");
        let mut accepted = reopened_as(&state, codex_in(&folder), session, said_in("agent", &[]));
        assert!(access_notes(&accepted.heard()).is_empty(), "{how}: what the person went on in is what the Thread had");
    }
}

#[test]
fn a_return_to_an_agent_that_was_in_the_thread_is_given_nothing_of_what_waited_and_the_list_stays_as_it_was() {
    let state = Scratch::new("refused-held");
    let folder = std::env::temp_dir();
    closed(&state, codex_in(&folder), said_in("agent", &[]), &["first", "second"]);
    let mut talk = given_a_session(&state, Door::Held, "agent", "s2");
    let told = talk.heard();
    assert!(told_waiting(&told).is_empty(), "what waited was put back in the field when the Thread was let go of: {told:?}");
    assert!(talk.engine.queued_words().is_empty());
    // What the window says first to the new session, to tell it what was said before, goes at once, and lets nothing else go with it.
    say(&mut talk, "what was said before");
    assert_eq!(prompts_sent(&talk), ["what was said before"]);
    // The list that the old agent kept is not touched, and none is kept for the new session where nothing waits.
    assert_eq!(kept(&state, &folder, "s1"), ["first", "second"]);
    assert!(kept(&state, &folder, "s2").is_empty());
}

#[test]
fn a_helper_that_reports_while_the_new_session_is_begun_does_not_keep_what_waited_in_the_old_one_from_coming_back() {
    for door in GIVING {
        let state = Scratch::new("refused-report");
        let folder = std::env::temp_dir();
        closed(&state, codex_in(&folder), said_in("agent", &[]), &["first", "second"]);
        let mut talk = goes_back(&state, door, codex_in(&folder));
        talk.says(helper_done());
        begins(&mut talk, as_session(said_in("agent", &[]), "s2"));
        let told = talk.heard();
        assert_eq!(told_waiting(&told), ["first", "second"], "{door:?}: each is shown waiting, once, though a report waited when the session came up: {told:?}");
        let words = talk.engine.queued_words();
        assert_eq!(words.len(), 3, "{door:?}: the report waits with them: {words:?}");
        assert_eq!(words[..2], ["first", "second"], "{door:?}: and behind them");
        assert!(prompts_sent(&talk).is_empty(), "{door:?}: nothing is sent on the person's behalf: {:?}", talk.sent_methods());
        assert_eq!(kept(&state, &folder, "s2"), ["first", "second"], "{door:?}: they are the Thread's own list from then on");
        assert_eq!(kept(&state, &folder, "s1"), ["first", "second"], "{door:?}: and the one of the session that was refused, while they wait");
    }
}
