//! The one spoken order to press a button of a window that the Thread was lent (`Press button <name>`, `Нажми кнопку <name>`): where it goes to the host in place of the Thread and where it is the Thread's as
//! before, what the call says of what the host came to and that it listens again, and that a press which was given up, or which nothing tells of, is never told or sent in its place. The order of it is run
//! on the machine alone (`Bench`), and once through the driver (`Rig`). What the host does with a press is not here: it is the screen's, and a stand-in for it is in the window's tests.

use super::fixtures::*;
use super::super::*;
use crate::speech::{Heard, Trouble};
use std::sync::atomic::Ordering;

/// The mark of the yes that the window is lent to the Thread under, as the look of the Thread tells it.
const MARK: &str = "lease-1";

/// A Thread whose window is lent under the yes of `mark`, and the client of its agent has the tool.
fn lent(mark: &str) -> Look {
    look_with(Agent::Claude, Facts { lent_under: Some(mark.into()), ..Facts::open() })
}

/// A hands-free call that listens from 0, in a Thread that `look` says.
fn call_in(look: Look) -> Bench {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Look(look));
    b.at(0, Input::Listen);
    b
}

/// A hands-free call that listens from 0, in a Thread whose window is lent under `MARK`.
fn call() -> Bench {
    call_in(lent(MARK))
}

/// The person says `last` to a call that listens from 0, with the pause that ends it: what the last step asked for, which is what the call does with the words.
fn says(b: &mut Bench, last: &str) -> Vec<Effect> {
    let capture = b.id();
    b.at(500, words(capture, last.trim_end_matches('.')));
    b.at(1700, Input::Tick);
    b.at(3700, Input::Tick);
    b.at(3800, said(capture, last))
}

/// The one press that these effects hand to the host, with its turn.
fn the_press(fx: &[Effect]) -> (TurnId, Press) {
    let found: Vec<(TurnId, Press)> = fx
        .iter()
        .filter_map(|effect| match effect {
            Effect::Press { turn, press, .. } => Some((*turn, press.clone())),
            _ => None,
        })
        .collect();
    match &found[..] {
        [one] => one.clone(),
        _ => panic!("one press was to go to the host: {fx:?}"),
    }
}

/// Whether any of these effects hands words to the Thread, in any of the ways there are.
fn goes_to_the_thread(fx: &[Effect]) -> bool {
    fx.iter().any(|effect| matches!(effect, Effect::Submit { .. } | Effect::HandOver { .. }))
}

/// What these effects ask the voice to say.
fn voiced(fx: &[Effect]) -> Vec<String> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Speak { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_one_exact_order_to_press_a_button_goes_to_the_host_and_never_to_the_thread() {
    for (order, title) in [
        ("А теперь нажми кнопку Яблоко.", "Яблоко"),
        ("Теперь нажми кнопку Выбрать всё", "Выбрать всё"),
        ("Now press the button Continue", "Continue"),
        ("Press button Save.", "Save"),
        ("press button Save", "Save"),
        ("Press button Send message!", "Send message"),
        ("Нажми кнопку Сохранить.", "Сохранить"),
        ("нажми кнопку Отправить", "Отправить"),
    ] {
        let mut b = call();
        let fx = says(&mut b, order);
        let (_, press) = the_press(&fx);
        assert_eq!(press.title, title, "{order}");
        assert_eq!(press.mark, MARK, "{order}: the host is told the yes that the window was lent under");
        assert!(!press.cancelled.load(Ordering::SeqCst), "{order}: it is not given up");
        assert!(!goes_to_the_thread(&fx) && b.submitted().is_empty(), "{order}: nothing goes to the Thread: {fx:?}");
        assert_eq!(b.phase(), Phase::Waiting, "{order}: the call waits for what the host comes to, and listens to nothing");
    }
}

#[test]
fn an_order_that_is_not_exactly_that_goes_to_the_thread_as_it_always_did() {
    for order in [
        "Press button Save and then run the tests.",
        "Don't press button Save.",
        "Please press button Save.",
        "Press button Save twice.",
        "Press button Save, then close.",
        "Press the button Save.",
        "Press button.",
        "Click Save.",
        "Нажми кнопку Сохранить и закрой окно.",
        "Не нажимай кнопку Сохранить.",
    ] {
        let mut b = call();
        let fx = says(&mut b, order);
        assert!(fx.iter().any(|effect| matches!(effect, Effect::Submit { .. })), "{order}: it is a message of the person, with the whole conversation behind it: {fx:?}");
        assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })), "{order}: nothing is handed to the host");
    }
}

#[test]
fn the_order_goes_to_the_host_only_for_a_hands_free_talk_that_was_held_under_the_one_yes_of_a_lent_window() {
    // Pressing the key to talk is no hands-free talk.
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Look(lent(MARK)));
    b.at(0, down());
    let capture = b.id();
    b.at(200, words(capture, "Press button Save"));
    b.at(900, Input::KeyUp);
    let fx = b.at(1000, said(capture, "Press button Save."));
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Submit { .. })), "push to talk: {fx:?}");
    assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })), "push to talk: {:?}", b.log);

    // A window that is not lent has nothing to press.
    let mut b = call_in(open_look(Agent::Claude));
    let fx = says(&mut b, "Press button Save.");
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Submit { .. })), "not lent: {fx:?}");

    // A yes that changed while the person spoke, or that was taken back, cannot authorize a press or a Thread submission.
    for (why, then) in [("another yes", lent("lease-2")), ("no yes", open_look(Agent::Claude))] {
        let mut b = call();
        let capture = b.id();
        b.at(500, words(capture, "Press button Save"));
        b.at(900, Input::Look(then));
        b.at(1700, Input::Tick);
        b.at(3700, Input::Tick);
        let fx = b.at(3800, said(capture, "Press button Save."));
        assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })), "{why}: {fx:?}");
    }
}

#[test]
fn what_the_host_comes_to_is_said_once_as_the_answer_and_the_call_listens_again() {
    let mut b = call();
    let (turn, _) = the_press(&says(&mut b, "Press button Save."));
    let fx = b.at(4100, Input::Pressed { turn, said: Some("Clicked Save".into()) });
    assert_eq!(voiced(&fx), ["Clicked Save"], "{fx:?}");
    let id = fx.iter().find_map(|effect| if let Effect::Speak { id, .. } = effect { Some(*id) } else { None }).expect("it is said");
    assert_eq!(b.phase(), Phase::Speaking);
    assert_eq!(b.snap(4100).saying.as_deref(), Some("Clicked Save"), "the strip shows what was said");

    // The same news again, or news for a turn that is not the one waited for, says nothing.
    assert!(voiced(&b.at(4200, Input::Pressed { turn, said: Some("Clicked Save".into()) })).is_empty());

    // The microphone stays shut over the voice and opens again after it, as after any answer.
    assert!(!b.snap(5000).listening);
    assert!(b.at(6000, Input::Spoke { speech: id, how: Spoke::Finished }).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    // A spoken press result uses the same 150 ms delay as ordinary playback.
    assert!(b.at(6149, Input::Tick).is_empty(), "the room still rings with the voice");
    assert!(matches!(&b.at(6150, Input::Tick)[..], [Effect::Open { .. }]));
    assert!(b.submitted().is_empty() && !goes_to_the_thread(&b.log), "nothing went to the Thread, before or after");
}

#[test]
fn a_press_that_could_not_be_made_is_told_as_the_window_words_it_and_is_never_sent_again() {
    for told in ["Not clicked: Save", "Not confirmed: Save"] {
        let mut b = call();
        let (turn, press) = the_press(&says(&mut b, "Press button Save."));
        let fx = b.at(4100, Input::Pressed { turn, said: Some(told.into()) });
        assert_eq!(voiced(&fx), [told], "what the window says is what is said, all of it");
        assert!(!press.cancelled.load(Ordering::SeqCst));
        // Whatever the host said, and however long it goes on, nothing is handed over again, to the host or to the Thread.
        let before = b.log.len();
        for ms in (5000..60_000).step_by(1000) {
            b.at(ms, Input::Tick);
        }
        assert!(!b.log[before..].iter().any(|effect| matches!(effect, Effect::Press { .. }) || goes_to_the_thread(std::slice::from_ref(effect))), "{told}: {:?}", &b.log[before..]);
    }
}

#[test]
fn a_host_that_tells_nothing_says_nothing_and_the_call_listens_again() {
    let mut b = call();
    let (turn, _) = the_press(&says(&mut b, "Press button Save."));
    let fx = b.at(4100, Input::Pressed { turn, said: None });
    assert!(voiced(&fx).is_empty(), "{fx:?}");
    b.at(4200, Input::Tick);
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 2, "the microphone was opened again: {:?}", b.log);
}

#[test]
fn a_press_that_is_given_up_is_given_up_to_the_host_and_what_comes_of_it_is_told_by_nobody() {
    let ends: [(&str, fn(&mut Bench)); 8] = [
        ("the voice is stopped", |b| {
            b.at(4000, Input::Interrupt);
        }),
        ("the key is pressed", |b| {
            b.at(4000, Input::Cancel);
        }),
        ("the person pauses", |b| {
            b.at(4000, Input::Pause);
        }),
        ("the window is left", |b| {
            b.at(4000, Input::Focus(false));
        }),
        ("the call ends", |b| {
            b.at(4000, Input::End);
        }),
        ("the window shows another Thread", |b| {
            let other = Binding { thread: 8, ..binding(Agent::Claude) };
            b.at(4000, Input::Look(Look { binding: Some(other), facts: Facts { lent_under: Some(MARK.into()), ..Facts::open() } }));
        }),
        ("the window is lent under another yes", |b| {
            b.at(4000, Input::Look(lent("lease-2")));
        }),
        ("the window is taken back", |b| {
            b.at(4000, Input::Look(open_look(Agent::Claude)));
        }),
    ];
    for (why, end) in ends {
        let mut b = call();
        let (turn, press) = the_press(&says(&mut b, "Press button Save."));
        end(&mut b);
        assert!(press.cancelled.load(Ordering::SeqCst), "{why}: the host is told that the press is given up");
        let fx = b.at(4500, Input::Pressed { turn, said: Some("Clicked Save".into()) });
        assert!(voiced(&fx).is_empty(), "{why}: what comes of it is told by nobody: {fx:?}");
        assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Speak { .. }) || goes_to_the_thread(std::slice::from_ref(effect))), "{why}: nothing was said or sent in its place: {:?}", b.log);
    }
}

#[test]
fn a_press_that_nothing_tells_of_is_given_up_in_the_end_without_a_word_and_the_call_listens_again() {
    let mut b = call();
    let (turn, press) = the_press(&says(&mut b, "Press button Save."));
    for ms in (5000..=30_000).step_by(5000) {
        let fx = b.at(ms, Input::Tick);
        assert!(voiced(&fx).is_empty() && !press.cancelled.load(Ordering::SeqCst), "{ms}: it is waited for, and nothing is claimed of it: {fx:?}");
    }
    assert_eq!(b.phase(), Phase::Waiting);
    b.at(34_000, Input::Tick);
    assert!(press.cancelled.load(Ordering::SeqCst), "it is given up");
    assert_ne!(b.phase(), Phase::Waiting, "the call does not wait for ever");
    let fx = b.at(34_100, Input::Pressed { turn, said: Some("Clicked Save".into()) });
    assert!(voiced(&fx).is_empty(), "what comes after that is let go of: {fx:?}");
    assert!(!goes_to_the_thread(&b.log));
}

// ---- the driver ---------------------------------------------------------------------------------------------------------------------------

/// A phrase said to a call that listens, from the moment `from` that its microphone was opened: the words as they come, the pause that ends it, and the last words of the recognizer, which are what goes.
fn phrase(rig: &mut Rig, from: u64, words: &str, last: &str) -> Submission {
    assert!(rig.hear(from + 500, Heard::Words(words.into())).is_none());
    assert!(rig.turns.tick(rig.at(from + 1700)).is_none(), "the pause that ends it has begun, and nothing has gone");
    assert!(rig.turns.tick(rig.at(from + 3700)).is_none(), "its grace has run out, and nothing goes before the last words come");
    rig.hear(from + 3800, Heard::Said(last.into())).expect("the order goes after its pause")
}

#[test]
fn the_driver_hands_the_order_over_as_a_press_and_says_what_the_host_came_to() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    rig.facts.lent_under = Some(MARK.into());
    assert!(rig.turns.observe(rig.look(), rig.at(0)).is_none());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1);

    let order = phrase(&mut rig, 0, "press button save", "Press button Save.");
    let press = order.press.clone().expect("the order is for the host and not for the Thread");
    assert_eq!((press.title.as_str(), press.mark.as_str()), ("Save", MARK));
    assert_eq!(order.delivery, Delivery::Turn);
    assert_eq!(rig.snap(3800).phase, Phase::Waiting);
    assert!(rig.voice.borrow().said.is_empty(), "nothing is said before the host has come to something");

    // What the host comes to is said once, and the call listens again after it.
    assert!(rig.turns.pressed(order.turn, Some("Clicked Save".into()), rig.at(4000)).is_none());
    let said: Vec<String> = rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect();
    assert_eq!(said, ["Clicked Save"]);
    assert!(rig.turns.pressed(order.turn, Some("Clicked Save".into()), rig.at(4100)).is_none());
    assert_eq!(rig.voice.borrow().said.len(), 1, "it is said once");
    rig.voice_done(6000, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(6800)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 2);
    assert_eq!(rig.snap(6800).phase, Phase::Listening);
}

#[test]
fn the_driver_hands_over_what_is_no_press_to_the_thread_as_before() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    rig.facts.lent_under = Some(MARK.into());
    assert!(rig.turns.observe(rig.look(), rig.at(0)).is_none());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    let message = phrase(&mut rig, 0, "press button save and close it", "Press button Save and close it.");
    assert!(message.press.is_none(), "a compound order is the Thread's");
    assert_eq!(message.text, "Press button Save and close it.");
}

#[test]
fn the_short_host_result_is_not_a_new_request_and_the_next_press_still_goes() {
    for result in ["Clicked Save", "Not clicked: Save", "Not confirmed: Save", "Нажата Сохранить"] {
        let mut rig = Rig::new(Agent::Claude, hands_free_config());
        rig.facts.lent_under = Some(MARK.into());
        assert!(rig.turns.observe(rig.look(), rig.at(0)).is_none());
        assert!(rig.turns.listen(rig.at(0)).is_none());
        let first = phrase(&mut rig, 0, "press button save", "Press button Save.");
        assert!(first.press.is_some());
        assert!(rig.turns.pressed(first.turn, Some(result.into()), rig.at(4000)).is_none());
        rig.voice_done(6000, Spoke::Finished);
        assert!(rig.turns.tick(rig.at(6800)).is_none());

        let echo = result.to_lowercase().replace(':', "");
        assert!(rig.hear(7300, Heard::Words(echo.clone())).is_none());
        assert!(rig.turns.tick(rig.at(8500)).is_none());
        assert!(rig.turns.tick(rig.at(10500)).is_none());
        assert!(rig.hear(10600, Heard::Said(format!("{echo}."))).is_none(), "{result}");
        assert_eq!(rig.snap(10600).notice, Some(Notice::Echo), "{result}");
        assert!(rig.turns.tick(rig.at(10800)).is_none());
        assert_eq!(rig.snap(10800).phase, Phase::Listening);
        let next = phrase(&mut rig, 10800, "press button save", "Press button Save.");
        assert_ne!(first.turn, next.turn);
        assert_eq!(next.press.expect("a new order for the same button").title, "Save");
    }
}

#[test]
fn an_empty_final_during_the_countdown_keeps_the_qualifier_and_never_presses_the_button() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Look(lent(MARK)));
    b.at(0, Input::Listen);
    let first = b.id();
    b.at(500, words(first, "press button save"));
    b.at(1500, said(first, "Press button Save."));
    let next = b.id();
    assert_ne!(first, next);
    b.at(1800, words(next, "only after review"));
    b.at(3000, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    b.at(3100, said(next, ""));
    b.at(4200, Input::Tick);
    assert_eq!(b.snap(4200).kept, Some(Kept { text: "Press button Save. only after review".into(), why: KeptWhy::Partial }));
    assert_eq!(b.phase(), Phase::Listening);
    assert!(!goes_to_the_thread(&b.log));
    assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })));
}

#[test]
fn changing_the_window_grant_before_the_recognizer_restarts_cannot_redirect_a_press() {
    for restore in [false, true] {
        let mut b = call();
        let first = b.id();
        b.at(500, words(first, "press button save"));
        b.at(700, Input::Look(lent("lease-2")));
        if restore {
            b.at(900, Input::Look(lent(MARK)));
        }
        b.at(1500, said(first, "Press button Save."));
        assert_ne!(first, b.id());
        b.at(4000, Input::Tick);
        assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })));
        // A changed grant no longer converts window speech into an ordinary Thread prompt.
        assert!(b.submitted().is_empty());
    }
}

#[test]
fn an_empty_capture_before_switch_to_gives_the_first_new_order_to_the_host() {
    for no_speech in [false, true] {
        let mut b = call_in(open_look(Agent::Claude));
        let old = b.id();
        b.at(10_000, level(old, 0.0));
        b.at(20_000, Input::Look(lent(MARK)));
        b.at(21_000, Input::Tick);
        assert_eq!(b.phase(), Phase::Listening, "a grant alone does not restart the microphone");
        b.at(25_000, Input::Attend(true));
        assert_eq!(b.at(25_010, Input::Tick), vec![Effect::Stop(old)]);
        let last = if no_speech {
            Input::Heard { capture: old, heard: Heard::Failed(Trouble::NoSpeech.words().unwrap()) }
        } else {
            said(old, "")
        };
        b.at(25_500, last);
        b.at(25_510, Input::Tick);
        let fresh = b.id();
        assert_ne!(fresh, old);
        b.at(25_600, said(old, "Press button Save."));
        b.at(26_000, words(fresh, "Нажми кнопку Настройки"));
        b.at(27_200, Input::Tick);
        b.at(29_200, Input::Tick);
        b.at(29_300, said(fresh, "Нажми кнопку Настройки."));
        let (_, press) = the_press(&b.log);
        assert_eq!(press.title, "Настройки");
        assert_eq!(press.mark, MARK);
        assert!(!goes_to_the_thread(&b.log));
    }
}

#[test]
fn switching_windows_mid_speech_keeps_the_order_for_the_person() {
    let mut b = call();
    let first = b.id();
    b.at(500, words(first, "Press button"));
    b.at(700, Input::Attend(true));
    b.at(750, Input::Look(lent("lease-2")));
    b.at(800, Input::Tick);
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(first, b.id());
    b.at(1000, words(first, "Press button Save"));
    b.at(1500, said(first, "Press button Save."));
    b.at(4000, Input::Tick);
    assert_eq!(b.snap(4000).kept.unwrap().text, "Press button Save.");
    assert!(!goes_to_the_thread(&b.log));
    assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })));
}

#[test]
fn words_arriving_as_the_old_recognizer_closes_never_reach_the_new_window() {
    let mut b = call_in(open_look(Agent::Claude));
    let old = b.id();
    b.at(2000, Input::Look(lent(MARK)));
    b.at(2500, Input::Attend(true));
    assert_eq!(b.at(2600, Input::Tick), vec![Effect::Stop(old)]);
    b.at(2700, said(old, "Press button Save."));
    b.at(3000, Input::Tick);
    assert_eq!(b.snap(3000).kept.unwrap().text, "Press button Save.");
    assert!(!goes_to_the_thread(&b.log));
    assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })));
}

#[test]
fn switch_to_neither_cuts_speech_before_the_first_words_nor_resumes_a_pause() {
    let mut b = call_in(open_look(Agent::Claude));
    let old = b.id();
    b.at(1000, Input::Look(lent(MARK)));
    b.at(1500, Input::Attend(true));
    // The driver polls the microphone after learning about the hand-over and before Tick.
    b.at(1500, level(old, 0.6));
    b.at(1500, level(old, 0.7));
    b.at(1500, Input::Tick);
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(b.id(), old);
    b.at(1600, Input::Pause);
    b.at(1700, Input::Attend(false));
    b.at(1800, Input::Attend(true));
    b.at(2000, Input::Tick);
    assert_eq!(b.phase(), Phase::Paused(Pause::Person));
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 1);
}

#[test]
fn an_earlier_cut_phrase_does_not_bind_the_next_order_to_the_view_only_capture() {
    for case in ["complete", "empty final", "another grant", "another thread", "pause"] {
        let mut b = call_in(open_look(Agent::Claude));
        let initial = b.id();
        let partial = "Нажми кнопку Удалить";
        b.at(3000, words(initial, partial));
        b.at(4200, Input::Tick);
        b.at(9000, Input::Look(lent("view")));
        b.at(9900, Input::Tick);
        b.at(10_000, said(initial, ""));
        b.at(10_010, Input::Tick);
        let view = b.id();
        assert_ne!(view, initial);
        assert_eq!(b.snap(10_010).kept, Some(Kept { text: partial.into(), why: KeptWhy::Partial }));
        b.at(14_900, level(view, 0.0));
        b.at(15_000, Input::Look(lent(MARK)));
        b.at(15_010, Input::Attend(true));
        assert_eq!(b.at(15_020, Input::Tick), vec![Effect::Stop(view)]);
        b.at(15_500, said(view, ""));
        b.at(15_510, Input::Tick);
        let fresh = b.id();
        assert_ne!(fresh, view);
        assert_eq!(b.snap(15_510).kept.unwrap().text, partial, "the old words remain editable");
        b.at(16_000, said(view, partial));
        let phrase = "Нажми кнопку настройки";
        b.at(22_000, words(fresh, phrase));
        match case {
            "another grant" => { b.at(22_100, Input::Look(lent("replacement"))); }
            "another thread" => {
                let other = Binding { thread: 8, ..binding(Agent::Claude) };
                b.at(22_100, Input::Look(Look { binding: Some(other), facts: Facts { lent_under: Some(MARK.into()), ..Facts::open() } }));
            }
            "pause" => { b.at(22_100, Input::Pause); }
            _ => {}
        }
        b.at(23_200, Input::Tick);
        b.at(25_200, Input::Tick);
        b.at(25_300, said(fresh, if case == "empty final" { "" } else { phrase }));
        assert!(!goes_to_the_thread(&b.log), "{case}");
        if case == "complete" {
            let (_, press) = the_press(&b.log);
            assert_eq!(press.title, "настройки");
            assert_eq!(press.mark, MARK);
        } else {
            assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })), "{case}");
        }
    }
}

#[test]
fn quiet_in_shared_window_keeps_listening_after_the_spoken_result() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    rig.facts.lent_under = Some(MARK.into());
    rig.turns.observe(rig.look(), rig.at(0));
    rig.turns.listen(rig.at(0));
    rig.turns.attend(true, rig.at(0));
    let first = phrase(&mut rig, 0, "press button save", "Press button Save.");
    assert!(first.press.is_some());
    rig.turns.pressed(first.turn, Some("Clicked Save".into()), rig.at(4000));
    rig.voice_done(6000, Spoke::Finished);
    rig.turns.tick(rig.at(6800));
    let open = rig.mic.borrow().last();
    for at in (6900..=39_000).step_by(100) {
        let quiet = if at % 200 == 0 { 0.001 } else { 0.002 };
        assert!(rig.hear(at, Heard::Level(quiet)).is_none());
    }
    assert_eq!(rig.mic.borrow().last(), open, "no microphone gap at thirty seconds");
    assert_eq!(rig.snap(39_000).notice, None);
    assert_eq!(rig.snap(39_000).phase, Phase::Listening);
    let next = phrase(&mut rig, 39_000, "press button settings", "Press button Settings.");
    assert_eq!(next.press.unwrap().title, "Settings");
}

#[test]
fn quiet_in_shared_window_drains_at_the_normal_recognizer_limit() {
    for no_speech in [true, false] {
        let mut b = call();
        b.at(0, Input::Attend(true));
        let old = b.id();
        b.at(29_900, level(old, 0.01));
        assert!(b.at(30_000, Input::Tick).is_empty());
        b.at(54_900, level(old, 0.01));
        assert_eq!(b.at(55_000, Input::Tick), vec![Effect::Stop(old)]);
        let last = if no_speech {
            Input::Heard { capture: old, heard: Heard::Failed(Trouble::NoSpeech.words().unwrap()) }
        } else {
            said(old, "")
        };
        b.at(55_400, last);
        b.at(55_500, Input::Tick);
        assert_ne!(b.id(), old);
        assert_eq!(b.snap(55_500).notice, None);
        b.at(55_600, said(old, "Press button Save."));
        assert!(!goes_to_the_thread(&b.log));
        assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Press { .. })));
    }
}

#[test]
fn quiet_in_shared_window_never_loops_on_early_recognizer_failures() {
    let mut b = call();
    b.at(0, Input::Attend(true));
    let first = b.id();
    let no_speech = |capture| Input::Heard { capture, heard: Heard::Failed(Trouble::NoSpeech.words().unwrap()) };
    b.at(29_800, level(first, 0.01));
    b.at(29_900, no_speech(first));
    b.at(29_900, Input::Tick);
    let retry = b.id();
    assert_ne!(retry, first);
    b.at(30_000, level(retry, 0.01));
    b.at(30_000, Input::Tick);
    assert_eq!(b.phase(), Phase::Listening);
    b.at(34_000, no_speech(retry));
    b.at(34_100, Input::Tick);
    assert!(!b.snap(34_100).armed);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 2);
}

#[test]
fn quiet_in_shared_window_requires_live_sound_and_the_same_active_handoff() {
    for case in ["zero input", "stale input", "frozen input", "handed back", "pause", "focus lost", "mute", "end", "fault"] {
        let mut b = call();
        b.at(0, Input::Attend(true));
        let id = b.id();
        if case == "frozen input" {
            for at in (20_000..=29_800).step_by(100) {
                b.at(at, level(id, 0.01));
            }
        } else {
            b.at(if case == "stale input" { 100 } else { 29_800 }, level(id, if case == "zero input" { 0.0 } else { 0.01 }));
        }
        let stop = match case {
            "handed back" => Input::Attend(false),
            "pause" => Input::Pause,
            "focus lost" => Input::Focus(false),
            "mute" => Input::Mute(true),
            "end" => Input::End,
            "fault" => Input::Heard { capture: id, heard: Heard::Failed("Recognizer unavailable".into()) },
            _ => Input::Tick,
        };
        b.at(29_900, stop);
        b.at(30_000, Input::Tick);
        b.at(60_000, Input::Tick);
        assert!(b.m.open_capture().is_none(), "{case}");
        assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 1, "{case}");
        assert!(!goes_to_the_thread(&b.log));
    }
}

#[test]
fn a_complete_lookup_uses_the_same_guarded_press_without_an_agent_round_trip() {
    for (text, title) in [("Найди кнопку Контакты и нажми её.", "Контакты"),
        ("Найди кнопку контакты нажми её", "контакты"), ("Find the Dark Mode button and click it", "Dark Mode")] {
        let mut b = call();
        b.m.conversation(0, "");
        let fx = says(&mut b, text);
        let (_, press) = the_press(&fx);
        assert_eq!(press.title, title);
        assert_eq!(press.mark, MARK);
        assert!(b.submitted().is_empty());
    }
    for text in ["Найди кнопку Удалить нажми её", "Найди кнопку контакты не нажми её", "Найди кнопку Удалить и нажми её", "Найди кнопку Контакты и нажми её?", "Find the Send button and click it",
        "Find the Contacts button and click it twice", "Найди кнопку Не туда и нажми её"] {
        let mut b = call();
        b.m.conversation(0, "");
        let fx = says(&mut b, text);
        assert!(!fx.iter().any(|e| matches!(e, Effect::Press { .. })), "{text}: {fx:?}");
    }
}
