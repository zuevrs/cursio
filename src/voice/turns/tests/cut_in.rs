//! What the microphone that is open while the voice is said makes of the sound it gives, run against levels made by hand: a person who begins to speak is told apart, and what cannot be
//! told from the voice (a leak, a loud room, a dead microphone) shuts the watch. A level made by hand is no room and no headset: nothing here says that the numbers hold for a real one.

use super::barge::{Stage, asked, on, speaking, stage, watch_in};
use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;
use std::time::Duration;

/// About fifteen frames a second, as a microphone gives its level.
pub(super) const FRAME: u64 = 66;

/// What speech does to a level: bursts of a syllable with a dip between them.
pub(super) const SPEECH: [f32; 12] = [0.40, 0.55, 0.50, 0.15, 0.45, 0.60, 0.20, 0.50, 0.55, 0.12, 0.45, 0.50];

/// Faint room sound, far below speech.
const ROOM: f32 = 0.02;

/// The watch of a reply that is being said through headphones, and the time at which it opened.
pub(super) fn watching(b: &mut Bench) -> (CaptureId, u64) {
    let (_, fx) = speaking(b, on(Route::Headphones));
    (watch_in(&fx).expect("a watch"), 5000)
}

/// Gives the watch `levels`, a frame apart from `from` on: what the machine did, and when the last level came.
pub(super) fn feed(b: &mut Bench, id: CaptureId, from: u64, levels: &[f32]) -> (Vec<Effect>, u64) {
    let mut all = Vec::new();
    let mut at = from;
    for level in levels {
        at += FRAME;
        all.extend(b.at(at, Input::Heard { capture: id, heard: Heard::Level(*level) }));
    }
    (all, at)
}

/// A quiet room for `ms` milliseconds.
pub(super) fn quiet(ms: u64) -> Vec<f32> {
    vec![ROOM; (ms / FRAME) as usize]
}

#[test]
fn a_person_who_begins_to_speak_over_the_voice_is_told_apart_from_a_room_that_was_quiet() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1000));
    assert_eq!(b.m.onsets(), 0, "a quiet room is no one");
    feed(&mut b, id, at, &SPEECH);
    assert_eq!(b.m.onsets(), 1);
}

// Changed on purpose, with the cut: a person who is told apart is told once, because the watch is the talk from then on, and what it says after is let go of (it was counted twice
// while a person was only counted).
#[test]
fn one_stretch_of_speech_is_told_once_and_what_the_watch_says_after_is_let_go_of() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1000));
    let (fx, at) = feed(&mut b, id, at, &SPEECH.repeat(2));
    assert_eq!(fx.iter().filter(|effect| matches!(effect, Effect::Adopt { .. })).count(), 1, "{fx:?}");
    assert_eq!(b.m.onsets(), 1, "the same stretch, frame after frame");
    let before = b.m.ignored();
    let (fx, at) = feed(&mut b, id, at, &quiet(1500));
    let (more, _) = feed(&mut b, id, at, &SPEECH);
    assert!(fx.is_empty() && more.is_empty(), "{fx:?} {more:?}");
    assert_eq!(b.m.onsets(), 1);
    assert!(b.m.ignored() > before);
}

#[test]
fn a_click_a_knock_and_a_cough_that_is_over_too_soon_are_not_a_person() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1000));
    let (_, at) = feed(&mut b, id, at, &[0.9]);
    let (_, at) = feed(&mut b, id, at, &quiet(500));
    let (_, at) = feed(&mut b, id, at, &[0.9, 0.8]);
    let (_, at) = feed(&mut b, id, at, &quiet(500));
    // The third varying frame now confirms speech.
    let (_, at) = feed(&mut b, id, at, &SPEECH[..2]);
    feed(&mut b, id, at, &quiet(1000));
    assert_eq!(b.m.onsets(), 0);
    assert_eq!(b.m.watching(), Some(id), "none of it is a reason to shut the microphone");
}

#[test]
fn a_fan_that_is_switched_on_is_no_person_and_a_room_that_loud_shuts_the_watch() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1000));
    let (fx, _) = feed(&mut b, id, at, &[0.30; 60]);
    assert_eq!(b.m.onsets(), 0, "loud and flat is not speech");
    assert!(fx.contains(&Effect::Unwatch(id)), "a room that loud cannot tell a person from the voice: {fx:?}");
    assert_eq!(b.snap(9000).cut_in, CutIn::Held(Limit::Leaks));
}

#[test]
fn a_voice_that_is_in_the_microphone_from_the_start_shuts_the_watch_for_the_route_and_the_voice_goes_on() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    // The reply, as loud as a person would be, from the moment the microphone opened.
    let (fx, at) = feed(&mut b, id, opened, &SPEECH.repeat(2));
    assert_eq!(fx, vec![Effect::Unwatch(id)]);
    assert_eq!(b.m.onsets(), 0, "it is not told for a person, not even when it swings like one");
    assert_eq!(b.m.watching(), None);
    assert_eq!(b.phase(), Phase::Speaking, "the voice is not touched: only the microphone is shut");
    assert_eq!(b.snap(at).cut_in, CutIn::Held(Limit::Leaks));
    // The same route said again does not give it another chance.
    assert!(b.at(at + 100, Input::Sound(on(Route::Headphones))).is_empty());
    // Another route does, with a watch of its own.
    let fx = b.at(at + 200, Input::Sound(on(Route::Headset)));
    let again = watch_in(&fx).expect("a new watch");
    assert_ne!(again, id);
    // Mended to the new fact: a device that is both the output and the input is a way of its own, and the test's list holds it.
    assert_eq!(b.snap(at + 200).cut_in, CutIn::On(Way::Headset));
}

#[test]
fn what_a_watch_says_after_it_is_shut_is_let_go_of_and_counted_and_is_no_person() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &SPEECH.repeat(2));
    assert_eq!(b.m.watching(), None);
    let before = b.m.ignored();
    let (fx, _) = feed(&mut b, id, at, &SPEECH);
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.m.ignored(), before + SPEECH.len() as u32);
    assert_eq!(b.m.onsets(), 0);
}

#[test]
fn a_microphone_that_gives_no_level_is_dead_and_is_shut_with_what_it_said() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    assert!(b.at(opened + 1000, Input::Tick).is_empty(), "a microphone is not dead for a short silence");
    assert_eq!(b.at(opened + 1600, Input::Tick), vec![Effect::Unwatch(id)]);
    assert_eq!(b.snap(opened + 1600).cut_in, CutIn::Held(Limit::Mic(String::new())));
    assert_eq!(b.phase(), Phase::Speaking, "the voice goes on");
}

#[test]
fn a_microphone_that_gives_levels_is_alive_however_quiet_the_room() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1200));
    assert!(b.at(at + 100, Input::Tick).is_empty());
    let (_, at) = feed(&mut b, id, at + 100, &quiet(1200));
    assert!(b.at(at + 100, Input::Tick).is_empty());
    assert_eq!(b.m.watching(), Some(id));
}

#[test]
fn a_level_that_is_not_a_number_is_no_person_and_does_not_break_the_watch() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1000));
    feed(&mut b, id, at, &[f32::NAN, f32::INFINITY, -3.0, f32::NEG_INFINITY]);
    assert_eq!(b.m.onsets(), 0);
    assert_eq!(b.m.watching(), Some(id));
}

#[test]
fn a_watch_only_watches_whatever_the_room_does_nothing_is_recognized_sent_or_asked_of_the_person() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let mut room = quiet(1000);
    room.extend([0.9]);
    room.extend(quiet(300));
    room.extend(SPEECH[..2].iter());
    room.extend(quiet(600));
    let (fx, at) = feed(&mut b, id, opened, &room);
    assert!(fx.is_empty(), "levels that are no person and no leak change nothing: {fx:?}");
    let shown = b.snap(at);
    assert!(!shown.listening, "no talk was begun for it");
    assert_eq!(shown.words, "", "nothing was heard, because nothing is recognized");
    assert_eq!(b.submitted().len(), 1, "nothing was sent but the words that began the reply that is being said");
}

#[test]
fn the_numbers_of_the_guard_are_the_conversations_own_and_a_stricter_one_tells_fewer_people() {
    let strict = Tuning { frames: 40, ..Tuning::default() };
    let mut b = Bench::new(Config { tuning: strict, ..asked() });
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(1000));
    feed(&mut b, id, at, &SPEECH);
    assert_eq!(b.m.onsets(), 0, "twelve frames are not forty");
}

/// The talk that a step began from the watch, and how much of the sound before it was asked for.
pub(super) fn adopt_in(fx: &[Effect]) -> Option<(CaptureId, Duration)> {
    fx.iter().find_map(|effect| match effect {
        Effect::Adopt { id, preroll, .. } => Some((*id, *preroll)),
        _ => None,
    })
}

/// A reply is said over a quiet room and a person speaks over it: the voice, the watch, the steps' effects and when the person was told apart.
pub(super) fn spoken_over(b: &mut Bench) -> (SpeechId, CaptureId, Vec<Effect>, u64) {
    let (voice, fx) = speaking(b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let (_, at) = feed(b, watch, 5000, &quiet(1000));
    let (fx, at) = feed(b, watch, at, &SPEECH);
    (voice, watch, fx, at)
}

#[test]
fn a_person_who_speaks_over_the_voice_cuts_it_short_and_their_talk_goes_on_from_the_same_microphone() {
    let mut b = Bench::new(asked());
    let (voice, watch, fx, _) = spoken_over(&mut b);
    let [Effect::Silence(silenced), Effect::Adopt { watch: from, id: talk, preroll }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!((*silenced, *from), (voice, watch), "the voice is stopped and the watch is the one that was open");
    assert_ne!(*talk, watch, "the talk has a number of its own");
    assert!(*preroll > Duration::ZERO);
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(b.m.open_capture(), Some(*talk));
    assert_eq!(b.m.watching(), None, "the watch is the talk now: it is not shut and opened again");
    assert_eq!(b.m.onsets(), 1);
    let shown = b.snap(7000);
    assert!(shown.listening);
    assert_eq!(shown.saying, None, "nothing of the reply is said any more");
    assert_eq!(shown.cut_in, CutIn::On(Way::Isolated), "cutting in goes on being on");
}

#[test]
fn the_task_is_not_touched_by_a_cut_and_nothing_goes_to_the_thread() {
    let mut b = Bench::new(asked());
    let (_, _, fx, _) = spoken_over(&mut b);
    for effect in &fx {
        assert!(matches!(effect, Effect::Silence(_) | Effect::Adopt { .. }), "a cut is the voice stopped and the microphone handed on, and nothing else: {effect:?}");
    }
    assert_eq!(b.submitted().len(), 1, "only the turn that was said before the reply");
}

#[test]
fn the_sound_from_before_the_first_word_is_asked_for_and_the_words_that_come_are_the_talks_from_the_first() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, preroll) = adopt_in(&fx).expect("a talk");
    let tuning = Tuning::default();
    // From a little before the first frame above the room to the moment that the person was told apart, which is at least the time that a stretch must last.
    assert!(preroll >= tuning.confirm + tuning.preroll, "{preroll:?}");
    assert!(preroll <= tuning.most_preroll, "never more than the most that is kept");
    b.at(at + 100, Input::Heard { capture: talk, heard: Heard::Words("wait".into()) });
    assert_eq!(b.snap(at + 100).words, "wait", "the first word shows at once");
}

#[test]
fn what_a_person_says_over_the_voice_waits_out_its_grace_like_any_phrase_and_goes_once() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut b = Bench::new(Config { timing: long_grace_config().timing, ..asked() });
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the tests first"));
    b.at(at + 1400, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.submitted().len(), 1, "nothing goes while the phrase waits");
    assert_eq!(b.at(at + 3500, Input::Tick), vec![Effect::Stop(talk)]);
    let fx = b.at(at + 3600, said(talk, "Wait, run the tests first."));
    let [Effect::Submit { text, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(text, "Wait, run the tests first.");
    assert_eq!(b.submitted().len(), 2);
}

#[test]
fn a_phrase_that_is_cancelled_while_it_waits_is_not_sent() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut b = Bench::new(Config { timing: long_grace_config().timing, ..asked() });
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the tests first"));
    b.at(at + 1400, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.at(at + 1600, Input::Cancel), vec![Effect::Cancel(talk)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(at + 1700, said(talk, "Wait, run the tests first.")).is_empty(), "what the recognizer says late is let go of");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_question_of_the_agent_that_comes_after_the_cut_keeps_what_was_said_and_sends_nothing() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "yes do it"));
    b.at(at + 200, Input::Look(look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() })));
    b.at(at + 1400, Input::Tick);
    b.at(at + 3500, Input::Tick);
    let fx = b.at(at + 3600, said(talk, "Yes, do it."));
    assert!(fx.iter().all(|effect| !matches!(effect, Effect::Submit { .. })), "no yes is taken for an answer to the question: {fx:?}");
    let shown = b.snap(at + 3600);
    assert!(shown.ask_waits);
    assert_eq!(shown.kept.map(|kept| kept.why), Some(KeptWhy::NotSent(Refusal::AskWaits)));
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn the_replys_own_words_heard_after_a_cut_are_the_voice_and_not_a_person_and_are_not_sent_and_shut_cutting_in() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "the build is green all of it"));
    b.at(at + 1400, Input::Tick);
    b.at(at + 3500, Input::Tick);
    let fx = b.at(at + 3600, said(talk, "The build is green. All of it."));
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.snap(at + 3600).notice, Some(Notice::Echo));
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(b.snap(at + 3600).cut_in, CutIn::Held(Limit::Leaks), "the voice was in the microphone: what was told for a person was it, and cutting in is shut");
}

#[test]
fn what_the_voice_and_the_watch_say_late_after_a_cut_are_let_go_of_and_counted() {
    let mut b = Bench::new(asked());
    let (voice, watch, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    let before = b.m.ignored();
    assert!(b.at(at + 50, Input::Spoke { speech: voice, how: Spoke::Cut }).is_empty());
    assert!(b.at(at + 60, Input::Spoke { speech: voice, how: Spoke::Finished }).is_empty());
    assert!(b.at(at + 70, Input::Heard { capture: watch, heard: Heard::Level(0.9) }).is_empty());
    assert!(b.at(at + 80, Input::MicLost { capture: watch, why: "gone".into() }).is_empty());
    assert_eq!(b.m.ignored(), before + 4);
    assert_eq!(b.phase(), Phase::Listening, "the talk is not touched by what is late");
    assert_eq!(b.m.open_capture(), Some(talk));
}

#[test]
fn a_cut_that_no_words_follow_was_for_nothing_and_shuts_cutting_in_for_the_route() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 2000, Input::Tick);
    assert_eq!(b.snap(at + 2000).cut_in, CutIn::On(Way::Isolated), "the words are given time");
    b.at(at + 3100, Input::Tick);
    assert_eq!(b.snap(at + 3100).cut_in, CutIn::Held(Limit::Mistook));
    assert_eq!(b.m.open_capture(), Some(talk), "whoever is there can still talk: it listens as hands-free always does");
    // The same route does not open it again, and another one is another chance.
    assert!(b.at(at + 3200, Input::Sound(on(Route::Headphones))).is_empty());
    b.at(at + 3300, Input::Sound(on(Route::Headset)));
    // Mended to the new fact: a device that is both the output and the input is a way of its own.
    assert_eq!(b.snap(at + 3300).cut_in, CutIn::On(Way::Headset));
}

#[test]
fn a_cut_that_words_follow_was_a_person_and_cutting_in_stays_on() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 600, words(talk, "wait"));
    b.at(at + 4000, Input::Tick);
    assert_eq!(b.snap(at + 4000).cut_in, CutIn::On(Way::Isolated));
}

#[test]
fn a_talk_begun_by_a_cut_whose_recognizer_fails_before_any_word_shuts_cutting_in_with_the_reason() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    let fx = b.at(at + 400, Input::Heard { capture: talk, heard: Heard::Failed("no speech detected".into()) });
    assert_eq!(fx, vec![Effect::Cancel(talk)]);
    let shown = b.snap(at + 400);
    assert_eq!(shown.cut_in, CutIn::Held(Limit::Mic("no speech detected".into())));
    assert_eq!(shown.notice, Some(Notice::Failed("no speech detected".into())));
}

#[test]
fn a_port_that_cannot_hand_the_microphone_on_tells_the_person_and_shuts_cutting_in_and_the_voice_stays_cut() {
    let mut s = stage(asked(), Route::Headset);
    s.watches.borrow_mut().refuse_adopt = Some("the headset went away".into());
    s.speaking();
    let watch = *s.watches.borrow().opened.last().expect("a watch");
    let at = s.person_speaks(watch);
    let shown = s.rig.snap(at + 100);
    assert_eq!(shown.cut_in, CutIn::Held(Limit::Mic("the headset went away".into())));
    assert_eq!(shown.notice, Some(Notice::Failed("the headset went away".into())));
    assert_eq!(shown.phase, Phase::Idle);
    assert!(s.watches.borrow().adopted.is_empty());
    assert_eq!(s.rig.voice.borrow().stopped.len(), 1, "the voice was cut and is not said again: the reply is on the screen");
}

#[test]
fn through_the_devices_a_person_speaking_over_the_voice_stops_it_and_the_watch_becomes_their_talk() {
    let mut s = stage(asked(), Route::Headset);
    s.speaking();
    let watch = *s.watches.borrow().opened.last().expect("a watch");
    let at = s.person_speaks(watch);
    assert_eq!(s.rig.voice.borrow().stopped.len(), 1, "the voice is stopped");
    let adopted = s.watches.borrow().adopted.clone();
    let [(from, talk, preroll)] = &adopted[..] else { panic!("{adopted:?}") };
    assert_eq!(*from, watch);
    assert!(*preroll > Duration::ZERO);
    assert!(!s.watches.borrow().shut.contains(&watch), "the watch was handed on and not shut");
    // The words come from the same microphone, by the number of the talk.
    s.rig.mic.borrow_mut().events.push(MicEvent::Heard(*talk, Heard::Words("wait".into())));
    s.rig.turns.tick(s.rig.at(at + 100));
    assert_eq!(s.rig.snap(at + 100).words, "wait");
    assert_eq!(s.rig.snap(at + 100).phase, Phase::Listening);
}

impl Stage {
    /// The microphone gives the levels of a quiet room and then of a person who speaks, as it would, while the reply is said (it was begun at four seconds): when the last came.
    fn person_speaks(&mut self, watch: CaptureId) -> u64 {
        let mut at = 4000;
        for level in quiet(1000).into_iter().chain(SPEECH) {
            at += FRAME;
            self.rig.mic.borrow_mut().events.push(MicEvent::Heard(watch, Heard::Level(level)));
            self.rig.turns.tick(self.rig.at(at));
        }
        at
    }
}

#[test]
fn an_independent_phrase_can_cut_in_before_the_level_meter_has_settled() {
    let mut b = Bench::new(Config { proven: &[(Platform::Mac, Way::Cancelled)], ..asked() });
    b.m.conversation(0, "");
    let sound = Sound { processing: Processing::On, ..on(Route::Speakers) };
    let (_, fx) = speaking(&mut b, sound);
    let watch = watch_in(&fx).unwrap();
    let cut = b.at(5320, Input::Interruption(watch));
    assert!(matches!(cut.as_slice(), [Effect::Silence(_), Effect::Adopt { .. }]));
    assert!(b.at(5330, Input::Interruption(watch)).is_empty());
    assert_eq!(b.submitted().len(), 1);
}
