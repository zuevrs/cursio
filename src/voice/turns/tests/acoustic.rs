//! A synthetic room for the microphone that is open while a reply is said, and a conversation that listens to it: the voice of the reply, a person who speaks over it, a little of the
//! voice that comes back into the microphone, the noise of a room, and what a headset or a loudspeaker does to it. Everything is made from numbers, for a few seconds, the same every run:
//! no device, no recording, no file, no network. What is made is no real room and no real person: the fixture says what the guard does with sound of this shape, not that a real
//! headset, a real voice or a real recognizer behave like it. Each scene is read the way the Mac's meter reads a microphone (a level from the root mean square of a buffer), which is the
//! one thing of the real world that it takes over.

use super::barge::{asked, on, speaking_with};
use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;
use std::f32::consts::{PI, TAU};
use std::time::Duration;

/// The sound is made at this rate: a level looks at how loud, which a low rate holds as well as a high one.
const RATE: f32 = 16_000.0;
/// One buffer as the Mac's meter reads it: 1024 samples at 48 kHz, in samples of this rate.
const BUFFER: usize = 341;
/// The meter gives a level for one buffer in three, about fifteen times a second.
const EVERY: usize = 3;
/// A scene is cut at this length, so that a scene is a bounded check and no run.
const MOST_MS: u64 = 16_000;
/// Where in the conversation the reply begins to be said.
const BEGAN: u64 = 5000;

/// The level of one buffer, on the Mac's scale: the root mean square times six, in which ordinary speech is about half.
fn level_of(buffer: &[f32]) -> f32 {
    let mean = buffer.iter().map(|sample| sample * sample).sum::<f32>() / buffer.len() as f32;
    (mean.sqrt() * 6.0).min(1.0)
}

/// What a voice sounds like to a level: a few harmonics under a syllable envelope that never quite closes.
fn voiced(t: f32, pitch: f32, syllables: f32, loudness: f32) -> f32 {
    let carrier: f32 = (1..=4).map(|k| (TAU * k as f32 * pitch * t).sin() / k as f32).sum();
    carrier * (0.2 + 0.8 * (PI * syllables * t).sin().powi(2)) * loudness
}

/// The same noise every time.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }
}

/// When the voice of the reply is on, in milliseconds from when it began: sentences with a short gap between them and a longer one between two paragraphs.
const SENTENCES: [(u64, u64); 4] = [(0, 2400), (2800, 5400), (5800, 8000), (9000, 11_500)];

fn voice_on(ms: i64) -> bool {
    ms >= 0 && SENTENCES.iter().any(|(from, to)| (*from as i64..*to as i64).contains(&ms))
}

/// What else is in the room.
#[derive(Clone, Copy)]
pub(super) enum Din {
    /// Keys pressed five times a second.
    Typing { from: u64, to: u64 },
    /// A slammed door: loud, and over in a moment.
    Door { at: u64 },
    /// A fan that is switched on and stays on.
    Fan { from: u64 },
    /// A cough: a little speech-like, and short.
    Cough { at: u64 },
}

/// A scene: where the voice goes, how much of it comes back into the microphone, who speaks and what else is there, and what the system says about the route and when.
pub(super) struct Scene {
    /// What the system says the route is, from the first moment, and its changes (milliseconds from when the reply began).
    pub(super) told: Vec<(u64, Route)>,
    /// How much of the voice is in the microphone, as a share of it, from each moment on.
    pub(super) leak: Vec<(u64, f32)>,
    /// A person who speaks over the voice: when it begins and ends, and how loudly.
    pub(super) person: Option<(u64, u64, f32)>,
    pub(super) din: Vec<Din>,
    /// What the recognizer will give for a talk that was begun from the watch, once it has heard what it was given.
    pub(super) recognized: Option<&'static str>,
}

impl Scene {
    pub(super) fn through(route: Route, leak: f32) -> Scene {
        Scene { told: vec![(0, route)], leak: vec![(0, leak)], person: None, din: Vec::new(), recognized: None }
    }

    /// A person who says something over the voice: the recognizer is given what they say.
    pub(super) fn person(mut self, from: u64, to: u64, loudness: f32) -> Scene {
        self.person = Some((from, to, loudness));
        self.recognized = Some(THEIR_WORDS);
        self
    }

    pub(super) fn with(mut self, din: Din) -> Scene {
        self.din.push(din);
        self
    }

    fn leak_at(&self, ms: u64) -> f32 {
        self.leak.iter().rev().find(|(from, _)| *from <= ms).map_or(0.0, |(_, gain)| *gain)
    }

    /// The sound in the microphone at `ms` from when the reply began, for `voice_until` (the voice stops when it is silenced).
    fn heard_at(&self, ms: f32, noise: &mut Noise, voice_until: f32) -> f32 {
        let t = ms / 1000.0;
        let mut sample = noise.next() * 0.003;
        // The voice that comes back: a little after it left, and again a little after that, as a room gives it back.
        for (delay, share) in [(0.04, 1.0), (0.14, 0.35)] {
            let said = t - delay;
            if said * 1000.0 < voice_until && voice_on((said * 1000.0) as i64) {
                sample += voiced(said, 190.0, 3.6, 0.12) * self.leak_at(ms as u64) * share;
            }
        }
        if let Some((from, to, loudness)) = self.person
            && (from as f32..to as f32).contains(&ms)
        {
            sample += voiced(t, 110.0, 4.2, loudness);
        }
        for din in &self.din {
            sample += match *din {
                Din::Typing { from, to } if (from as f32..to as f32).contains(&ms) && (ms as u64 % 200) < 8 => noise.next() * 0.25,
                Din::Door { at } if ms >= at as f32 => noise.next() * 0.5 * (-(ms - at as f32) / 60.0).exp(),
                Din::Fan { from } if ms >= from as f32 => noise.next() * 0.05,
                Din::Cough { at } if (at as f32..at as f32 + 250.0).contains(&ms) => voiced(t, 140.0, 8.0, 0.12) * 0.8,
                _ => 0.0,
            };
        }
        sample
    }
}

/// What came of a scene.
#[derive(Debug, Default)]
pub(super) struct Outcome {
    /// When the voice was cut short (milliseconds from when the reply began), and how much of the sound before was asked for.
    pub(super) cut: Option<(u64, Duration)>,
    /// How many times the voice was cut, said, and the microphone handed on.
    pub(super) silenced: usize,
    pub(super) spoken: usize,
    pub(super) adopted: usize,
    /// What the Thread was handed over the whole scene (the turn before the reply counts).
    pub(super) sent: Vec<String>,
    /// How long the microphone was open for its level, and whether it was open when the scene ended.
    pub(super) watched_ms: u64,
    pub(super) watching_at_end: bool,
    pub(super) cut_in: Option<CutIn>,
    pub(super) notice: Option<Notice>,
    /// Everything the conversation asked for, and when (milliseconds from when the reply began).
    pub(super) timeline: Vec<(u64, Effect)>,
}

/// Runs a scene: the reply is said, the room is heard a frame at a time as the Mac's meter reads it, and the conversation is told everything that it would be told.
fn run(scene: &Scene) -> Outcome {
    run_with(scene, asked())
}

/// The same, for a conversation that is set as `config` says.
pub(super) fn run_with(scene: &Scene, config: Config) -> Outcome {
    let mut b = Bench::new(config);
    let reply = "The build is green. Two tests were slow, so I moved them to the end of the run. Nothing else changed, and the checks that guard the release all passed on the first try.";
    let (_, fx) = speaking_with(&mut b, on(scene.told[0].1), reply);
    let mut out = Outcome::default();
    let mut watch = watch_in_fx(&fx);
    let mut voice_until = f32::MAX;
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let mut told = scene.told.iter().skip(1).peekable();
    let mut ended = false;
    let frame_ms = (EVERY * BUFFER) as f32 / RATE * 1000.0;
    let mut frame = 0u32;
    loop {
        let ms = (frame as f32 * frame_ms) as u64;
        if ms > MOST_MS {
            break;
        }
        frame += 1;
        let now = BEGAN + ms;
        let mut fx = Vec::new();
        while let Some((_, route)) = told.next_if(|(at, _)| *at <= ms) {
            fx.extend(b.at(now, Input::Sound(on(*route))));
        }
        // The voice ends of itself when its last sentence is over, if nobody cut it short.
        if !ended && voice_until == f32::MAX && ms as i64 > SENTENCES[3].1 as i64 + 200 {
            ended = true;
            if let Some(speech) = b.log.iter().rev().find_map(|effect| match effect {
                Effect::Speak { id, .. } => Some(*id),
                _ => None,
            }) {
                fx.extend(b.at(now, Input::Spoke { speech, how: Spoke::Finished }));
            }
        }
        if let Some(id) = watch {
            let buffer: Vec<f32> = (0..BUFFER)
                .map(|i| scene.heard_at(ms as f32 + i as f32 / RATE * 1000.0, &mut noise, voice_until))
                .collect();
            fx.extend(b.at(now, Input::Heard { capture: id, heard: Heard::Level(level_of(&buffer)) }));
            out.watched_ms += frame_ms as u64;
        }
        fx.extend(b.at(now, Input::Tick));
        out.timeline.extend(fx.iter().cloned().map(|effect| (ms, effect)));
        for effect in &fx {
            match effect {
                Effect::Watch { id } => watch = Some(*id),
                Effect::Unwatch(id) if watch == Some(*id) => watch = None,
                Effect::Silence(_) => {
                    out.silenced += 1;
                    voice_until = ms as f32 + 100.0;
                }
                Effect::Adopt { id, preroll, .. } => {
                    out.adopted += 1;
                    out.cut.get_or_insert((ms, *preroll));
                    watch = None;
                    // What the recognizer makes of what it was given comes at once, as a stand-in would say it.
                    if let Some(words) = scene.recognized {
                        b.at(now + 40, Input::Heard { capture: *id, heard: Heard::Words(words.into()) });
                    }
                }
                // Asked for its last words, the recognizer says them.
                Effect::Stop(id) => {
                    if let Some(words) = scene.recognized {
                        b.at(now + 50, said(*id, words));
                    }
                }
                _ => {}
            }
        }
        if let Some(notice) = b.snap(now).notice {
            out.notice.get_or_insert(notice);
        }
    }
    out.spoken = b.log.iter().filter(|effect| matches!(effect, Effect::Speak { .. })).count();
    out.sent = b.submitted().into_iter().map(|(_, text)| text).collect();
    out.watching_at_end = b.m.watching().is_some();
    out.cut_in = Some(b.snap(BEGAN + MOST_MS + 100).cut_in);
    out
}

fn watch_in_fx(fx: &[Effect]) -> Option<CaptureId> {
    fx.iter().find_map(|effect| match effect {
        Effect::Watch { id } => Some(*id),
        _ => None,
    })
}

/// A leak through a headset that keeps the voice well out of the microphone.
pub(super) const TIGHT: f32 = 0.003;

/// What the person says, as the recognizer has it.
pub(super) const THEIR_WORDS: &str = "Stop, run the tests first.";

#[test]
fn a_person_over_a_headset_is_told_at_once_and_the_first_word_is_inside_what_is_handed_on() {
    let begins = 6500;
    let out = run(&Scene::through(Route::Headset, TIGHT).person(begins, begins + 2500, 0.12));
    let (cut, preroll) = out.cut.expect("the voice was cut");
    assert!(cut >= begins + 250, "not before it was a stretch of speech and no click: {cut} for {begins}");
    assert!(cut <= begins + 1000, "within a second of the first sound: {cut} for {begins}");
    // The handed-on sound reaches back to before the person began: from the cut, the span back is the time since the first sound and the lead before it.
    assert!(preroll >= Duration::from_millis(cut - begins) + Duration::from_millis(200), "{preroll:?}: the first word is inside");
    assert_eq!((out.silenced, out.adopted), (1, 1));
    // What they said is a turn like any other that hands-free hears, once, and the voice is not said again.
    assert_eq!(out.sent, vec!["How did the build go.".to_string(), THEIR_WORDS.to_string()]);
    assert_eq!(out.spoken, 1);
    // Mended to the new fact: a device that is both the output and the input is a way of its own (`Way::Headset`).
    assert_eq!(out.cut_in, Some(CutIn::On(Way::Headset)), "words followed the cut: it was a person");
}

#[test]
fn the_voice_alone_through_a_headset_is_never_taken_for_a_person_however_long_it_goes_on() {
    let out = run(&Scene::through(Route::Headset, TIGHT));
    assert_eq!((out.silenced, out.adopted), (0, 0), "{out:?}");
    assert_eq!(out.cut, None);
    assert_eq!(out.cut_in, Some(CutIn::On(Way::Headset)), "and it is not shut either: a little of the voice in the microphone is not a leak");
    assert_eq!(out.spoken, 1, "the voice was said once and never again");
    assert_eq!(out.sent.len(), 1, "nothing went to the Thread but the turn before the reply");
}

#[test]
fn a_little_of_the_voice_in_the_microphone_neither_hides_a_person_nor_makes_one() {
    let scene = Scene::through(Route::Headset, 0.03);
    let alone = run(&scene);
    assert_eq!((alone.silenced, alone.adopted), (0, 0), "{alone:?}");
    let with_person = run(&Scene::through(Route::Headset, 0.03).person(6500, 9000, 0.12));
    assert_eq!((with_person.adopted, with_person.sent.len()), (1, 2), "{with_person:?}");
    assert!(with_person.cut.is_some_and(|(cut, _)| cut <= 6500 + 1000));
}

#[test]
fn a_voice_that_is_loud_in_a_microphone_that_was_told_to_be_isolated_shuts_it_and_nothing_is_said_or_sent_again() {
    // The system says a headset, and the headphones lie on the desk: the voice is as loud in the microphone as the person would be.
    for leak in [0.5, 0.8, 1.0] {
        let out = run(&Scene::through(Route::Headset, leak));
        assert_eq!(out.adopted, 0, "leak {leak}: a voice is not told for a person when it is in the microphone from the start: {out:?}");
        assert_eq!(out.cut_in, Some(CutIn::Held(Limit::Leaks)), "leak {leak}");
        assert!(!out.watching_at_end, "leak {leak}: the microphone is shut");
        assert_eq!((out.spoken, out.sent.len()), (1, 1), "leak {leak}");
    }
}

#[test]
fn a_voice_that_comes_back_in_pulses_and_is_told_for_a_person_is_known_by_its_words_and_shuts_cutting_in() {
    // The leak is faint through the first sentences and as loud as speech through the last, after a gap long enough for the room to be quiet again: a person is told where there is none.
    let mut scene = Scene::through(Route::Headset, 0.01);
    scene.leak.push((8500, 0.9));
    // What the recognizer makes of it is the reply's own words, which is what it is.
    scene.recognized = Some("The build is green. Two tests were slow, so I moved them to the end of the run.");
    let out = run(&scene);
    assert_eq!(out.adopted, 1, "the guard is wrong once, which is what this scene is for: {out:?}");
    assert_eq!(out.sent.len(), 1, "the reply's own words are not sent as a person's: {out:?}");
    assert_eq!(out.spoken, 1, "and the voice is not said again");
    assert_eq!(out.cut_in, Some(CutIn::Held(Limit::Leaks)), "and it is not trusted a second time");
    assert_eq!(out.notice, Some(Notice::Echo));
}

#[test]
fn loudspeakers_open_no_microphone_at_all_whatever_the_room_and_the_person() {
    let out = run(&Scene::through(Route::Speakers, 0.4).person(6500, 9000, 0.12).with(Din::Typing { from: 1000, to: 3000 }));
    assert_eq!((out.silenced, out.adopted, out.watched_ms), (0, 0, 0), "{out:?}");
    assert_eq!(out.cut_in, Some(CutIn::Held(Limit::Speakers)));
}

#[test]
fn typing_a_slammed_door_and_a_cough_are_no_person() {
    for (name, din) in [
        ("typing", Din::Typing { from: 1500, to: 6000 }),
        ("a door", Din::Door { at: 3000 }),
        ("a cough", Din::Cough { at: 4000 }),
    ] {
        let out = run(&Scene::through(Route::Headset, TIGHT).with(din));
        assert_eq!((out.silenced, out.adopted), (0, 0), "{name}: {out:?}");
        assert_eq!(out.sent.len(), 1, "{name}");
    }
}

#[test]
fn a_fan_that_is_switched_on_is_no_person_and_a_room_that_loud_shuts_the_microphone() {
    let out = run(&Scene::through(Route::Headset, TIGHT).with(Din::Fan { from: 3000 }));
    assert_eq!((out.silenced, out.adopted), (0, 0), "{out:?}");
    assert_eq!(out.cut_in, Some(CutIn::Held(Limit::Leaks)));
}

#[test]
fn a_headset_that_goes_away_and_comes_back_shuts_the_microphone_and_opens_it_again_with_the_route() {
    let mut scene = Scene::through(Route::Headset, TIGHT).person(4000, 6500, 0.12);
    // Unplugged at three seconds: loudspeakers, and a person who speaks while they are the way out; plugged in again at eight, and a person who speaks after that.
    scene.told.extend([(3000, Route::Speakers), (8000, Route::Headset)]);
    scene.leak.extend([(3000, 0.4), (8000, TIGHT)]);
    let first = run(&scene);
    assert_eq!((first.silenced, first.adopted), (0, 0), "no one is heard while the voice is on loudspeakers: {first:?}");
    assert!(first.watched_ms < 7500, "the microphone was open for the first three seconds and again from the eighth, and not between: {}", first.watched_ms);
    let mut scene = Scene::through(Route::Headset, TIGHT).person(9200, 11_500, 0.12);
    scene.told.extend([(3000, Route::Speakers), (8000, Route::Headset)]);
    scene.leak.extend([(3000, 0.4), (8000, TIGHT)]);
    let again = run(&scene);
    assert_eq!((again.adopted, again.sent.len()), (1, 2), "a new watch, with its own settling, hears the person after the headset is back: {again:?}");
    assert!(again.cut.is_some_and(|(cut, _)| cut > 9200));
}

#[test]
fn nothing_listens_while_the_voice_is_said_unless_a_way_was_tried_on_real_equipment() {
    // What ships: asked for, hands-free, and every system and route there is. Nothing was tried, so nothing is open and nothing is cut, in any scene.
    for platform in [Platform::Mac, Platform::Windows, Platform::Other] {
        for route in [Route::Unknown, Route::Speakers, Route::Headphones, Route::Headset, Route::Other] {
            let config = Config { hands_free: true, interrupt_by_voice: true, platform, ..Config::default() };
            let mut b = Bench::new(config);
            let (_, fx) = speaking_with(&mut b, on(route), "The build is green.");
            assert_eq!(watch_in_fx(&fx), None, "{platform:?} {route:?}");
            let shown = b.snap(BEGAN + 100).cut_in;
            assert!(matches!(shown, CutIn::Held(_)), "{platform:?} {route:?}: {shown:?}");
        }
    }
    // Only the native, on-device hands-free call has a measured speaker path.
    let native = |platform, on_device| Config { hands_free: true, platform, on_device, ..Config::default() }.for_system_call();
    assert!(native(Platform::Mac, true).interrupt_by_voice);
    assert!(!native(Platform::Mac, false).interrupt_by_voice);
    assert!(!native(Platform::Windows, true).interrupt_by_voice);
    assert!(PROVEN.is_empty(), "a generic capture has no measured path");
}

#[test]
fn a_scene_is_bounded_and_reads_only_what_the_meter_would() {
    let scene = Scene::through(Route::Headset, TIGHT).person(6500, 9000, 0.12);
    let out = run(&scene);
    // Fifteen frames a second for the length of a scene, and no more: the fixture is a check and no run.
    assert!(out.watched_ms <= MOST_MS + 100);
    let mut noise = Noise(1);
    let buffer: Vec<f32> = (0..BUFFER).map(|_| scene.heard_at(0.0, &mut noise, f32::MAX)).collect();
    assert!(level_of(&buffer) < 0.05, "a quiet room reads as quiet: {}", level_of(&buffer));
    let speech: Vec<f32> = (0..BUFFER).map(|i| voiced(i as f32 / RATE + 0.1, 110.0, 4.2, 0.12)).collect();
    assert!(level_of(&speech) > 0.1 && level_of(&speech) <= 1.0);
}
