//! When a scene's sound plays, as logic with no window: what is new in a Thread's items is what is sounded (and a history, a shorter list or a flood is not), what the voice asks of the speaker for a frame
//! (cues spaced, a tap where it landed, the ambience started, faded for a question and ended for a speaker turned off, events at random and never closer than the least), and what the stage does with it
//! against a recorder: one ambience for the whole program, a fade that ends, a Thread that stops being drawn and is let go of. Nothing here is a loudness.

use super::*;
use crate::chat::{Ask, AskKind, Failure, Shape, Tool, ToolState};
use crate::config::SoundVolume;
use kit::Event;
use speaker::{Played, Recorder};
use synth::Moment::{Ask as Asks, Click, Done, Error, Send, Tool as ToolCall};

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn tool() -> Item {
    Item::Tool(Tool { id: "t".into(), title: "step".into(), kind: "execute".into(), state: ToolState::Running, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 3 }
}

fn ask(answered: bool) -> Item {
    let answer = answered.then(|| crate::chat::Answer { label: Some("Yes".into()), ok: true });
    Item::Ask(Box::new(Ask { id: 1, what: AskKind::Question, title: "Which?".into(), details: Vec::new(), offers: Vec::new(), shape: Shape::default(), answer }))
}

fn failure(error: bool) -> Item {
    Item::Failure(Failure { id: "f".into(), revision: 1, kind: Default::default(), error, title: "No".into(), details: String::new(), actions: Vec::new() })
}

fn told(items: &[Item], before: usize) -> Vec<Moment> {
    let mut seen = Some(Seen { len: before });
    moments(&mut seen, items)
}

// ---- what is new ---------------------------------------------------------------------------------------------------

#[test]
fn the_first_look_at_a_thread_has_nothing_new_and_neither_has_a_history_that_came_at_once_or_a_cut_one() {
    let mut seen = None;
    assert!(moments(&mut seen, &[user(), footer(How::Fine)]).is_empty(), "a Thread that is opened is silent");
    assert_eq!(seen, Some(Seen { len: 2 }));
    assert_eq!(moments(&mut seen, &[user(), footer(How::Fine), user()]), vec![Send], "what comes after is told");
    let flood: Vec<Item> = (0..3 + MOST_NEW + 1).map(|_| user()).collect();
    assert!(moments(&mut seen, &flood).is_empty(), "a history that is loaded in one frame is not a conversation");
    assert_eq!(seen, Some(Seen { len: flood.len() }), "and it is what the next frame is counted from");
    assert!(moments(&mut seen, &flood[..3]).is_empty(), "a list that is shorter than it was (a history that was cut) has nothing new");
    assert_eq!(moments(&mut seen, &[user(), user(), user(), user()]), vec![Send]);
}

#[test]
fn each_kind_of_moment_is_told_once_for_a_frame_and_a_tool_call_is_a_grain_each_up_to_three() {
    let items = [user(), user(), tool(), tool(), tool(), tool(), tool(), ask(false), footer(How::Fine), footer(How::Failed), failure(true)];
    assert_eq!(told(&items, 0), vec![Send, ToolCall, ToolCall, ToolCall, Asks, Done, Error], "one of each, three grains of five calls, and a failure that follows a failed turn is not another error");
}

#[test]
fn the_agents_words_a_question_that_was_answered_a_stopped_turn_and_a_warning_are_no_moments() {
    let items = [Item::Said("hello".into()), Item::Thought("hm".into()), Item::Note { text: "x".into(), bad: true }, ask(true), footer(How::Stopped), failure(false)];
    assert!(told(&items, 0).is_empty());
    assert_eq!(told(&[failure(true)], 0), vec![Error], "a failure that is an error is");
}

// ---- the voice -------------------------------------------------------------------------------------------------------

fn heard<'a>(items: &'a [Item], now: f64) -> Heard<'a> {
    Heard { program: Some("koi-pond"), here: true, waiting: false, items, taps: &[], playing: false, events: &[], prefs: Prefs { on: true, ambience: false, ..Prefs::default() }, now }
}

#[test]
fn a_speaker_that_is_off_or_a_person_who_is_elsewhere_hears_nothing_and_what_they_missed_is_not_told_late() {
    let mut voice = Voice::default();
    let first = [user()];
    assert!(voice.step(&heard(&first, 1.0)).is_empty());
    let more = [user(), user()];
    let off = Heard { prefs: Prefs { on: false, ..Prefs::default() }, ..heard(&more, 2.0) };
    assert!(voice.step(&off).is_empty(), "a speaker that is off makes no cue");
    let still = [user(), user()];
    assert!(voice.step(&heard(&still, 3.0)).is_empty(), "and the message that came while it was off is not sounded when it is turned on");
    let away = [user(), user(), user()];
    let elsewhere = Heard { here: false, ..heard(&away, 4.0) };
    assert!(voice.step(&elsewhere).is_empty());
    assert!(voice.step(&heard(&away, 5.0)).is_empty(), "nor is one that came while the window was behind");
    let next = [user(), user(), user(), user()];
    assert_eq!(voice.step(&heard(&next, 6.0)), vec![Action::Cue { moment: Send, at: 0.5 }], "the next one is");
    let none = Heard { program: None, ..heard(&next, 7.0) };
    assert!(voice.step(&none).is_empty(), "a scene with no sound has none");
}

#[test]
fn cues_are_asked_for_what_is_new_and_the_same_cue_in_a_rush_is_a_few_sounds() {
    let mut voice = Voice::default();
    let mut items = vec![user()];
    voice.step(&heard(&items, 10.0));
    items.push(user());
    assert_eq!(voice.step(&heard(&items, 10.0)), vec![Action::Cue { moment: Send, at: 0.5 }]);
    items.push(user());
    assert!(voice.step(&heard(&items, 10.1)).is_empty(), "a second message a tenth of a second after is too close");
    items.push(user());
    assert_eq!(voice.step(&heard(&items, 10.4)).len(), 1, "and one that comes after the least time is not");
    items.extend([tool(), tool()]);
    assert_eq!(voice.step(&heard(&items, 11.0)), vec![Action::Cue { moment: ToolCall, at: 0.5 }], "two calls in one frame are one grain asked for, which the spacing does");
    items.push(tool());
    assert!(voice.step(&heard(&items, 11.05)).is_empty());
    items.push(tool());
    assert_eq!(voice.step(&heard(&items, 11.2)).len(), 1);
}

#[test]
fn a_tap_sounds_where_it_landed_and_taps_in_a_rush_are_spaced() {
    let mut voice = Voice::default();
    let items = [user()];
    voice.step(&heard(&items, 1.0));
    let two = [0.1, 0.9];
    let rush = Heard { taps: &two, ..heard(&items, 2.0) };
    assert_eq!(voice.step(&rush), vec![Action::Cue { moment: Click, at: 0.1 }], "two in one frame are the first, and where it landed is its pitch");
    let later = [0.9];
    assert_eq!(voice.step(&Heard { taps: &later, ..heard(&items, 2.2) }), vec![Action::Cue { moment: Click, at: 0.9 }]);
    let off = Heard { prefs: Prefs { on: false, ..Prefs::default() }, taps: &later, ..heard(&items, 3.0) };
    assert!(voice.step(&off).is_empty(), "a tap makes no sound where the speaker is off");
}

fn ambient<'a>(items: &'a [Item], now: f64) -> Heard<'a> {
    Heard { prefs: Prefs { on: true, ..Prefs::default() }, ..heard(items, now) }
}

fn playing<'a>(items: &'a [Item], now: f64) -> Heard<'a> {
    Heard { playing: true, ..ambient(items, now) }
}

#[test]
fn the_ambience_is_started_while_it_is_wanted_and_not_playing_and_ended_the_way_the_reason_asks() {
    let items = [user()];
    let mut voice = Voice::default();
    assert_eq!(voice.step(&ambient(&items, 1.0)), vec![Action::StartLoop], "asked for as long as it is wanted and not playing, which is how a sound that is still being made is waited for");
    assert_eq!(voice.step(&ambient(&items, 1.1)), vec![Action::StartLoop]);
    assert!(voice.step(&playing(&items, 2.0)).is_empty(), "and left alone once it plays");
    assert_eq!(voice.step(&Heard { waiting: true, ..playing(&items, 3.0) }), vec![Action::StopLoop { fade: true }], "a question that waits for the person stops it, with a fade");
    assert_eq!(voice.step(&Heard { waiting: true, ..ambient(&items, 3.1) }), Vec::<Action>::new(), "and it is not started again while the question waits");
    let no_ambience = Prefs { on: true, ambience: false, ..Prefs::default() };
    assert_eq!(voice.step(&Heard { prefs: no_ambience, ..playing(&items, 4.0) }), vec![Action::StopLoop { fade: true }], "the ambience turned off in the menu: with a fade, and the cues stay");
    assert_eq!(voice.step(&Heard { here: false, ..playing(&items, 5.0) }), vec![Action::StopLoop { fade: true }], "a person who has gone to another pane or a window behind: with a fade");
    assert_eq!(voice.step(&Heard { prefs: Prefs { on: false, ..Prefs::default() }, ..playing(&items, 6.0) }), vec![Action::StopLoop { fade: false }], "a speaker that is turned off is silent at once");
    assert_eq!(voice.step(&Heard { program: None, ..playing(&items, 7.0) }), vec![Action::StopLoop { fade: false }], "so is a scene that was changed for one with no sound");
}

fn eventful<'a>(items: &'a [Item], chances: &'a [Chance], now: f64) -> Heard<'a> {
    Heard { events: chances, ..playing(items, now) }
}

#[test]
fn events_come_at_random_about_as_often_as_the_sound_says_never_closer_than_the_least_and_none_at_once() {
    let items = [user()];
    let chances = [Chance { layer: 2, per_second: 0.12, takes: 6 }, Chance { layer: 3, per_second: 0.0, takes: 3 }, Chance { layer: 4, per_second: 0.5, takes: 0 }];
    let mut voice = Voice::default();
    assert!(voice.step(&eventful(&items, &chances, 100.0)).is_empty(), "the first look schedules the first event and sounds none");
    let (mut times, mut takes) = (Vec::new(), [false; 6]);
    let mut now = 100.0;
    while now < 1300.0 {
        now += 0.5;
        for action in voice.step(&eventful(&items, &chances, now)) {
            let Action::Event { layer, take } = action else { panic!("{action:?}") };
            assert_eq!(layer, 2, "a layer that has no rate or no takes makes no event");
            takes[take] = true;
            times.push(now);
        }
    }
    assert!((90..200).contains(&times.len()), "about one in eight seconds for twenty minutes: {}", times.len());
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] >= LEAST_BETWEEN), "never on the heels of another");
    assert!(takes.iter().all(|taken| *taken), "every take is used: {takes:?}");
    assert!(voice.between(0.000_001) <= MOST_BETWEEN && voice.between(1000.0) >= LEAST_BETWEEN, "and none is far away or on top of another, whatever the rate");
}

// ---- the stage -------------------------------------------------------------------------------------------------------

fn wav(mark: u8) -> Arc<Vec<u8>> {
    Arc::new(vec![mark; 48])
}

/// A kit made by hand, with no samples worth the name.
fn kit() -> Kit {
    Kit {
        looped: wav(1),
        events: vec![Event { layer: 0, per_second: 0.1, takes: vec![wav(10), wav(11)] }],
        cues: vec![(Send, vec![wav(20)]), (Click, vec![wav(30), wav(31), wav(32)])],
    }
}

fn staged() -> Recorder {
    let recorder = Recorder::default();
    let mut stage = Stage::new(Box::new(recorder.clone()));
    stage.hold("koi-pond", kit());
    install(stage);
    recorder
}

fn played(recorder: &Recorder) -> Vec<String> {
    recorder
        .played
        .borrow()
        .iter()
        .map(|what| match what {
            Played::Once { wav, volume } => format!("once {} {volume:.2}", wav[0]),
            Played::Begun { handle, wav, volume } => format!("begun {handle} {} {volume:.2}", wav[0]),
            Played::Volume { handle, volume } => format!("volume {handle} {volume:.2}"),
            Played::Ended { handle } => format!("ended {handle}"),
        })
        .collect()
}

#[test]
fn a_cue_an_event_and_a_press_are_played_from_their_takes_at_the_volume_asked() {
    let recorder = staged();
    on_stage(|stage| {
        stage.apply(7, Some("koi-pond"), &[Action::Cue { moment: Send, at: 0.5 }, Action::Cue { moment: Click, at: 0.9 }, Action::Event { layer: 0, take: 1 }], 0.5, 1.0);
        stage.apply(7, Some("koi-pond"), &[Action::Cue { moment: Done, at: 0.5 }, Action::Event { layer: 9, take: 0 }, Action::Event { layer: 0, take: 7 }], 0.5, 1.1);
        stage.apply(7, None, &[Action::Cue { moment: Send, at: 0.5 }], 0.5, 1.2);
    });
    assert_eq!(played(&recorder), vec!["once 20 0.50", "once 32 0.50", "once 11 0.50"], "a moment that the sound does not mark, an event that is none and a take that is none play nothing, and neither does a Thread with no scene");
}

#[test]
fn the_ambience_comes_up_fades_out_and_is_one_for_the_whole_program() {
    let recorder = staged();
    on_stage(|stage| {
        stage.apply(1, Some("koi-pond"), &[Action::StartLoop], 0.5, 10.0);
        assert!(stage.plays(1, "koi-pond") && stage.holds(1) && !stage.plays(2, "koi-pond"));
        stage.apply(1, Some("koi-pond"), &[], 0.5, 10.2);
        stage.apply(1, Some("koi-pond"), &[], 0.5, 10.4);
        stage.apply(2, Some("koi-pond"), &[Action::StartLoop], 0.5, 10.5);
        assert!(stage.plays(2, "koi-pond") && !stage.holds(1), "the one that played before is ended and this one comes up from nothing");
    });
    assert_eq!(played(&recorder), vec!["begun 1 1 0.00", "volume 1 0.50", "ended 1", "begun 2 1 0.00", "volume 2 0.25"], "it comes up over the fade, and the second one that asks takes the speaker from the first");
}

#[test]
fn an_ambience_that_is_faded_out_goes_down_over_the_fade_and_ends_and_one_that_is_cut_ends_at_once() {
    let recorder = staged();
    on_stage(|stage| {
        stage.apply(1, Some("koi-pond"), &[Action::StartLoop], 0.8, 0.0);
        stage.apply(1, Some("koi-pond"), &[], 0.8, 0.2);
        stage.apply(1, Some("koi-pond"), &[], 0.8, 0.4);
        stage.apply(1, Some("koi-pond"), &[Action::StopLoop { fade: true }], 0.8, 0.4);
        assert!(stage.holds(1) && !stage.plays(1, "koi-pond"), "going down it is still in the speaker but is not what plays");
        stage.apply(1, Some("koi-pond"), &[], 0.8, 0.6);
        assert!(stage.holds(1), "part of the way down");
        stage.apply(1, Some("koi-pond"), &[], 0.8, 0.8);
        assert!(!stage.holds(1), "at the bottom it ends");
        stage.apply(3, Some("koi-pond"), &[Action::StartLoop], 0.5, 1.0);
        stage.apply(3, Some("koi-pond"), &[Action::StopLoop { fade: false }], 0.5, 1.1);
        assert!(!stage.holds(3));
        stage.apply(4, Some("koi-pond"), &[Action::StopLoop { fade: true }], 0.5, 2.0);
    });
    assert_eq!(
        played(&recorder),
        vec!["begun 1 1 0.00", "volume 1 0.50", "volume 1 0.80", "volume 1 0.30", "volume 1 0.00", "ended 1", "begun 2 1 0.00", "volume 2 0.50", "ended 2"],
        "up and down by the whole range in the fade, ended when it is nothing; a cut is the end at once; and an end that is asked for where nothing plays is nothing"
    );
}

#[test]
fn a_sound_that_is_not_made_yet_is_waited_for_and_one_that_is_made_begins() {
    let recorder = Recorder::default();
    install(Stage::new(Box::new(recorder.clone())));
    on_stage(|stage| {
        assert!(stage.chances("koi-pond").is_empty(), "no kit, no events");
        stage.apply(1, Some("koi-pond"), &[Action::StartLoop, Action::Cue { moment: Send, at: 0.5 }], 0.5, 1.0);
        assert!(!stage.holds(1), "nothing begins from a sound that is not there, and the voice asks again in the next frame");
    });
    assert!(recorder.played.borrow().is_empty());
    on_stage(|stage| {
        stage.hold("koi-pond", kit());
        assert_eq!(stage.chances("koi-pond"), vec![Chance { layer: 0, per_second: 0.1, takes: 2 }]);
        stage.apply(1, Some("koi-pond"), &[Action::StartLoop], 0.5, 1.1);
        assert!(stage.plays(1, "koi-pond"));
    });
    assert_eq!(played(&recorder), vec!["begun 1 1 0.00", "volume 1 0.25"], "it comes up from nothing, as far as the time since the last frame allows");
}

#[test]
fn an_ambience_whose_thread_stops_being_drawn_is_ended_and_one_that_is_drawn_is_kept() {
    let recorder = staged();
    on_stage(|stage| {
        stage.apply(5, Some("koi-pond"), &[Action::StartLoop], 0.5, 100.0);
        assert!(stage.alive(5, 101.0));
        stage.apply(5, Some("koi-pond"), &[], 0.5, 102.0);
        assert!(stage.alive(5, 104.0), "a frame since refreshed it");
        assert!(!stage.alive(6, 104.0), "and an ambience that is another Thread's is not this one's");
        assert!(!stage.alive(5, 104.6), "{STALE} seconds with no frame is a Thread that is no longer drawn");
        assert!(!stage.holds(5));
    });
    assert!(played(&recorder).contains(&"ended 1".to_string()));
}

#[test]
fn a_voice_that_goes_away_ends_what_it_had_playing() {
    let recorder = staged();
    {
        let voice = Voice::default();
        let id = voice.id();
        on_stage(|stage| stage.apply(id, Some("koi-pond"), &[Action::StartLoop], 0.5, 1.0));
        assert!(on_stage(|stage| stage.holds(id)).unwrap());
    }
    assert!(played(&recorder).contains(&"ended 1".to_string()), "a Thread that is closed stops its own sound");
    let mut voice = Voice::default();
    let items = [user()];
    voice.step(&heard(&items, 1.0));
    voice.forget();
    let more = [user(), user()];
    assert!(voice.step(&heard(&more, 2.0)).is_empty(), "a Thread that stopped wearing a scene with a sound starts counting again from nothing, so what came while it wore another is not told");
    let after = [user(), user(), user()];
    assert_eq!(voice.step(&heard(&after, 3.0)), vec![Action::Cue { moment: Send, at: 0.5 }]);
}

// ---- the speaker and the program ---------------------------------------------------------------------------------------

fn scene(shader: Option<&str>) -> crate::plugin_scenes::SceneData {
    use crate::plugin_scenes::{Answers, Follow, ReducedMotion};
    crate::plugin_scenes::SceneData {
        plugin: "p".into(),
        id: "s".into(),
        name: "S".into(),
        layers: Vec::new(),
        parallax: (0.0, 0.0),
        reduced_motion: ReducedMotion::default(),
        follow: Follow::default(),
        follow_setting: None,
        answers: Answers::default(),
        pointer: None,
        canvas: None,
        shader: shader.map(Into::into),
        dark: None,
        twin: None,
    }
}

#[test]
fn a_scene_has_the_speaker_only_where_its_program_has_a_sound_and_pressing_it_turns_the_sound_on_and_off_for_good() {
    prefs::use_folder(None);
    assert_eq!(program_of(&scene(Some("koi-pond"))), Some("koi-pond"));
    assert_eq!(program_of(&scene(Some("falling-sand"))), Some("falling-sand"));
    assert_eq!(program_of(&scene(Some("duck-pond"))), None);
    assert_eq!(program_of(&scene(None)), None, "a layered scene has no program, and so no sound");
    assert_eq!(speaker_for(&scene(Some("koi-pond"))), Some(Speaker { on: false }), "off until it is pressed");
    assert_eq!(speaker_for(&scene(Some("duck-pond"))), None, "a scene with no sound has no speaker to press");
    assert!(toggle().on);
    assert_eq!(speaker_for(&scene(Some("falling-sand"))), Some(Speaker { on: true }));
    assert!(!toggle().on);
    prefs::use_folder(None);
}

#[test]
fn the_volume_of_the_menu_goes_round_and_sets_the_level_of_the_speaker() {
    assert_eq!(next_volume(SoundVolume::Quiet), SoundVolume::Normal);
    assert_eq!(next_volume(SoundVolume::Normal), SoundVolume::Loud);
    assert_eq!(next_volume(SoundVolume::Loud), SoundVolume::Quiet);
    let level = |volume| level_of(Prefs { volume, ..Prefs::default() });
    assert!(level(SoundVolume::Quiet) < level(SoundVolume::Normal) && level(SoundVolume::Normal) < level(SoundVolume::Loud), "each is louder than the one before");
    assert!((0.0..=1.0).contains(&level(SoundVolume::Loud)), "and none is past what the speaker takes");
}
