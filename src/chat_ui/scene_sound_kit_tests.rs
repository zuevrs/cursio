//! What a sound is made into: a take for each note a press can pick and the place picks it, the level set once across the whole sound, and the two real sounds of the tables made whole (every moment they
//! mark has its cue, no part is silent or past the edge, the swells of the drones come round in the loop). Nothing here is a loudness that a person would call too much or too little.

use super::super::tables;
use super::*;
use synth::{Layer, Wave};

fn samples(wav: &[u8]) -> Vec<i16> {
    wav[44..].as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect()
}

fn loudest(wav: &[u8]) -> f32 {
    samples(wav).iter().map(|sample| f32::from(sample.unsigned_abs()) / 32_767.0).fold(0.0, f32::max)
}

fn a_cue(layers: Vec<Layer>) -> Cue {
    Cue { reverb: 0.0, layers }
}

/// A sound small enough to make in an instant: an event with two notes, an event of noise, and a press with three notes.
fn tiny() -> Sound {
    let blip = |gain: f32| Layer::of(Wave::Sine, gain).attack(0.001).release(0.05);
    Sound {
        ambience: a_cue(vec![blip(0.5).notes(&["A5", "C6"]).scatter(0.2), Layer::of(Wave::Pink, 0.5).attack(0.001).release(0.05).scatter(0.1), Layer::of(Wave::Pink, 0.5).drone()]),
        cues: vec![(Moment::Click, a_cue(vec![blip(1.0).notes(&["C5", "E5", "G5"]).pick()])), (Moment::Done, a_cue(vec![blip(0.25).notes(&["C5"])]))],
    }
}

#[test]
fn a_press_has_a_take_for_each_note_it_can_pick_and_the_place_it_lands_picks_one() {
    let kit = Kit::build(&Sound { ambience: a_cue(Vec::new()), ..tiny() });
    let takes = &kit.cues.iter().find(|(moment, _)| *moment == Moment::Click).unwrap().1;
    assert_eq!(takes.len(), 3);
    assert!(takes[0] != takes[1] && takes[1] != takes[2], "each take is its own pitch");
    let picked = |at: f32| kit.cue(Moment::Click, at).unwrap().clone();
    assert!(Arc::ptr_eq(&picked(0.0), &takes[0]));
    assert!(Arc::ptr_eq(&picked(0.5), &takes[1]));
    assert!(Arc::ptr_eq(&picked(0.99), &takes[2]));
    assert!(Arc::ptr_eq(&picked(1.0), &takes[2]), "the right edge is the last take, not past it");
    assert!(Arc::ptr_eq(&picked(f32::NAN), &takes[1]), "a place that is none is the middle");
    assert!(Arc::ptr_eq(&picked(-3.0), &takes[0]) && Arc::ptr_eq(&picked(8.0), &takes[2]));
    assert_eq!(kit.cue(Moment::Done, 0.9).map(|take| take.len() > 44), Some(true), "a cue with no notes to pick has the one take, wherever it is asked");
    assert!(kit.cue(Moment::Error, 0.5).is_none(), "a sound has only the moments it marks");
}

#[test]
fn the_events_of_the_ambience_have_a_take_for_each_note_or_a_few_of_noise_and_the_drones_are_none() {
    let kit = Kit::build(&tiny());
    assert_eq!(kit.events.len(), 2, "the drone is in the loop and is no event");
    assert_eq!((kit.events[0].layer, kit.events[0].takes.len()), (0, 2), "a take for each of its two notes");
    assert_eq!((kit.events[1].layer, kit.events[1].takes.len()), (1, 3), "noise has a few takes, so that two in a row are not alike");
    assert!((kit.events[0].per_second - 0.2).abs() < 1e-6 && (kit.events[1].per_second - 0.1).abs() < 1e-6);
    assert_ne!(kit.events[0].takes[0], kit.events[0].takes[1]);
    assert_ne!(kit.events[1].takes[0], kit.events[1].takes[1]);
    assert_eq!(kit.looped.len(), 44 + 2 * (synth::LOOP_SECONDS * synth::RATE as f32) as usize, "the loop is a whole loop of 16-bit samples");
}

#[test]
fn the_level_is_set_once_so_that_the_loudest_cue_peaks_at_its_level_and_the_rest_stand_as_far_under_it() {
    let kit = Kit::build(&tiny());
    let click = loudest(&kit.cues[0].1[0]);
    let done = loudest(&kit.cues[1].1[0]);
    assert!((click - LOUDEST).abs() < 0.02, "the loudest cue peaks at {LOUDEST}: {click}");
    assert!((done / click - 0.25).abs() < 0.03, "a cue a quarter as strong in its numbers stays a quarter as strong: {done} against {click}");
    let drip = loudest(&kit.events[0].takes[0]);
    assert!((drip / click - 0.5).abs() < 0.06, "so does an event of the ambience, with the same level set across it: {drip} against {click}");
    let silent = Kit::build(&Sound { ambience: a_cue(Vec::new()), cues: vec![(Moment::Send, a_cue(vec![Layer::of(Wave::Sine, 0.0)]))] });
    assert_eq!(loudest(&silent.cues[0].1[0]), 0.0, "a sound that is nothing is made as nothing, and not raised to a roar");
    let empty = Kit::build(&Sound { ambience: a_cue(Vec::new()), cues: Vec::new() });
    assert!(empty.cue(Moment::Click, 0.5).is_none() && empty.events.is_empty());
}

#[test]
fn every_program_of_the_tables_is_found_by_its_name_and_is_in_the_plugin() {
    let manifest = crate::testkit::tree::read("plugins/open-scenes/plugin.toml");
    for name in tables::PROGRAMS {
        assert_eq!(tables::program_named(name), Some(name));
        assert!(tables::of_program(name).is_some(), "{name} has a sound");
        assert!(manifest.matches(&format!("shader = \"{name}\"")).count() >= 2, "{name} is in the plugin for a light window and a dark one");
    }
    assert_eq!(tables::program_named("duck-pond"), None, "a program with no sound has none");
    assert!(tables::of_program("duck-pond").is_none());
}

#[test]
fn the_swells_of_every_drone_come_round_in_exactly_the_loop_so_that_its_end_joins_its_beginning() {
    for name in tables::PROGRAMS {
        let sound = tables::of_program(name).unwrap();
        let drones: Vec<_> = sound.ambience.layers.iter().filter(|layer| layer.drone).collect();
        assert!(!drones.is_empty(), "{name} has a steady sound");
        for layer in drones {
            if let Some(tremolo) = layer.tremolo {
                let rounds = tremolo.hz * synth::LOOP_SECONDS;
                assert!((rounds - rounds.round()).abs() < 1e-3 && rounds >= 1.0, "{name}: {} swells a second are {rounds} in a loop, which is not a whole number", tremolo.hz);
            }
        }
    }
}

#[test]
fn both_real_sounds_are_made_whole_and_no_part_of_them_is_silent_or_past_the_edge() {
    for name in tables::PROGRAMS {
        let sound = tables::of_program(name).unwrap();
        let kit = Kit::build(sound);
        for (moment, _) in &sound.cues {
            assert!(kit.cue(*moment, 0.5).is_some(), "{name}: the moment {moment:?} has its cue");
        }
        assert!(sound.cues.iter().any(|(moment, _)| *moment == Moment::Click), "{name}: a press on the backdrop has a sound of its own");
        for (moment, takes) in &kit.cues {
            for (index, take) in takes.iter().enumerate() {
                let peak = loudest(take);
                assert!(peak > 0.02 && peak <= LOUDEST + 0.02, "{name} {moment:?} take {index} peaks at {peak}");
                assert_eq!(*samples(take).last().unwrap(), 0, "{name} {moment:?} take {index} ends in nothing, not in a click");
            }
        }
        for event in &kit.events {
            for take in &event.takes {
                let peak = loudest(take);
                assert!(peak > 0.005 && peak <= LOUDEST + 0.02, "{name}: an event of layer {} peaks at {peak}", event.layer);
            }
        }
        let steady = samples(&kit.looped);
        let rms = (steady.iter().map(|sample| (f32::from(*sample) / 32_767.0).powi(2)).sum::<f32>() / steady.len() as f32).sqrt();
        assert!(rms > 0.001 && loudest(&kit.looped) < 0.9, "{name}: the steady sound is there and is not at the edge: {rms}");
    }
    let koi = Kit::build(tables::of_program("koi-pond").unwrap());
    assert_eq!(koi.cue(Moment::Tool, 0.5).map(|_| ()), None, "the pond marks no tool call, the sand does");
    assert_eq!(koi.cues.iter().find(|(moment, _)| *moment == Moment::Click).unwrap().1.len(), 5, "a plop for each of the five notes of the pond's scale");
    assert_eq!(koi.events.iter().map(|event| (event.layer, event.takes.len())).collect::<Vec<_>>(), vec![(2, 6), (3, 3)]);
    let sand = Kit::build(tables::of_program("falling-sand").unwrap());
    assert!(sand.cue(Moment::Tool, 0.5).is_some(), "a tool call is one grain in the sand");
    assert_eq!(sand.cues.iter().find(|(moment, _)| *moment == Moment::Click).unwrap().1.len(), 6, "a tick of the first grain for each of its six places");
    assert_eq!(sand.events.iter().map(|event| (event.layer, event.takes.len())).collect::<Vec<_>>(), vec![(3, 3), (4, 3)]);
}

#[test]
fn a_press_in_the_sand_is_higher_to_the_right_and_one_in_the_pond_is_a_higher_note_to_the_right() {
    // The tick of the sand's press has the pitch of its place: found as the pitch of the whole take, which the noise around it does not move, since it is far above it.
    let sand = tables::of_program("falling-sand").unwrap();
    let press = &sand.cues.iter().find(|(moment, _)| *moment == Moment::Click).unwrap().1;
    let ticks = press.layers.iter().find(|layer| layer.play == synth::Play::Pick).unwrap();
    assert!(ticks.notes.windows(2).all(|pair| pair[0] < pair[1]), "left to right the ticks go up: {:?}", ticks.notes);
    let pond = tables::of_program("koi-pond").unwrap();
    let press = &pond.cues.iter().find(|(moment, _)| *moment == Moment::Click).unwrap().1;
    for layer in press.layers.iter().filter(|layer| layer.play == synth::Play::Pick) {
        assert!(layer.notes.windows(2).all(|pair| pair[0] < pair[1]), "left to right the notes go up: {:?}", layer.notes);
        assert!(layer.notes.iter().all(|hz| *hz > 0.0), "no place of the window is a rest");
    }
}
