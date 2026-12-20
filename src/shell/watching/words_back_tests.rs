//! Words that were sent from the card of an agent of a computer that is not open, and did not get there (`Shell::sent_far`): the card says why in its note, and what the person wrote is their
//! reply again, kept for the agent they were written for whatever card is open when the news comes, and in its field when its card shows one. The computer's answer is told by the test and
//! nothing is run over ssh.

use super::super::rail_reply_trip_tests::{FIRST, Opened, begin, card_of, far_agent_says, field_has_words, fresh, kept_at, opened, press, refresh, show_key, told};
use super::*;
use crate::wire::AgentState;
use gpui_kit::TestAppContext;

/// The words are on their way, as `reply_far` leaves them: the card says so, and the computer has not answered. The number that tells this send from another is what comes back.
fn on_their_way(cx: &mut TestAppContext, o: &Opened, key: &rail::Key, words: &str) -> u64 {
    let (key, label) = (key.clone(), words.to_string());
    let serial = o.shell.update(cx, |shell, _| {
        shell.rail_answers += 1;
        let serial = shell.rail_answers;
        shell.rail_pending = Some(rail::Pending { key, title: "Claude Code".into(), option: 0, label, hold: 0.0, serial, stage: rail::Stage::Sending });
        serial
    });
    refresh(cx, o);
    serial
}

/// The computer is not reached: nothing arrived there, and what ssh said is `why`.
fn not_reached(cx: &mut TestAppContext, o: &Opened, key: &rail::Key, serial: u64, words: &str, why: &str) {
    let (key, words, why) = (key.clone(), words.to_string(), why.to_string());
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| shell.sent_far(&key, serial, true, Origin::default(), Some(words), Err(NotSent { why, away: true }), window, cx))
        })
        .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn words_that_did_not_get_to_another_computer_are_kept_for_their_agent_when_the_card_has_gone_to_another_agent(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    let far = far_agent_says(cx, &o, AgentState::Error, "rate limited");
    refresh(cx, &o);
    show_key(cx, &o, &far);
    let serial = on_their_way(cx, &o, &far, "try the other host");

    // The person goes on to the card of an agent of this computer while the words are on their way.
    show_key(cx, &o, &(None, FIRST));
    not_reached(cx, &o, &far, serial, "try the other host", "Connection refused");

    let open = card_of(cx, &o).expect("the card the person is on stays open");
    assert_eq!(open.agent.key, (None, FIRST), "the news does not take the card away from where the person is");
    assert!(matches!(&open.pending, Some(note) if note.key == far && note.stage == rail::Stage::Failed("Connection refused".into())), "the note says that it did not go: {:?}", open.pending);
    assert_eq!(kept_at(cx, &o, &far).as_deref(), Some("try the other host"), "what was written is the reply of the agent it was written for");
    assert_eq!(kept_at(cx, &o, &(None, FIRST)), None, "and no word of it is the reply of the agent whose card is open");
    assert!(!field_has_words(cx, &o), "the field in front of the person has nothing of what was written to the other");

    // The note is put away and the person comes back to the agent: its field has the words.
    press(cx, &o, RailEvent::Undo);
    show_key(cx, &o, &far);
    assert!(field_has_words(cx, &o), "the words are in the field of the agent they were written for");
}

#[gpui_kit::test]
fn words_that_did_not_get_to_another_computer_are_kept_for_their_agent_when_no_card_is_open(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 2.0);
    let far = far_agent_says(cx, &o, AgentState::Error, "rate limited");
    refresh(cx, &o);
    let serial = on_their_way(cx, &o, &far, "try the other host");

    // The card was shut while they were on their way.
    assert!(card_of(cx, &o).is_none(), "no card is open");
    not_reached(cx, &o, &far, serial, "try the other host", "Connection refused");
    assert_eq!(kept_at(cx, &o, &far).as_deref(), Some("try the other host"), "the words are kept for the agent all the same");

    press(cx, &o, RailEvent::Undo);
    show_key(cx, &o, &far);
    assert!(field_has_words(cx, &o), "its card has them in the field when it is open");
}

#[gpui_kit::test]
fn words_that_did_not_get_to_another_computer_are_in_the_field_of_the_card_that_says_so_once_the_note_is_put_away(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 2.0);
    let far = far_agent_says(cx, &o, AgentState::Error, "rate limited");
    refresh(cx, &o);
    show_key(cx, &o, &far);
    let serial = on_their_way(cx, &o, &far, "try the other host");

    // The card of the agent they were written for is the one that is open when the news comes.
    not_reached(cx, &o, &far, serial, "try the other host", "Connection refused");
    let open = card_of(cx, &o).expect("the card the person is on stays open");
    assert_eq!(open.agent.key, far);
    assert!(matches!(&open.pending, Some(note) if note.key == far && note.stage == rail::Stage::Failed("Connection refused".into())), "the note says that it did not go: {:?}", open.pending);
    assert_eq!(kept_at(cx, &o, &far).as_deref(), Some("try the other host"), "what was written is kept for the agent it was written for");

    press(cx, &o, RailEvent::Undo);
    assert!(field_has_words(cx, &o), "the card of the agent has the words in its field once the note is put away");
}
