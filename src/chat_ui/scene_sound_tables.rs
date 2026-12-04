//! The numbers of the two scenes that have a sound: Koi Pond and Falling Sand.
//!
//! The first is tonal and has a reverb: still water, a drip now and then, and a plop where a press drops food. The second is mostly noise and has none: a faint pour, a slide of sand now and then, and a short
//! pour at a press. Both are meant to be quiet and sparse, to sit under hours of work. A scene finds its sound by the name of the program that draws it (`PluginBackgroundSpec::shader`), so the entry for a
//! light window and the entry for a dark one have the one sound, and going from one to the other keeps the ambience playing. The numbers are adapted from the theme-examples plugin of Anthropic
//! (Apache-2.0, see the plugin's NOTICE): the layers, the notes and the gains are theirs, the way they are made into samples is this app's own (`scene_sound_synth`).

use super::synth::{Cue, Layer, Moment, Pass, Sound, Wave};
use std::sync::OnceLock;

/// The sound of the scene that is drawn by the program `name`, if it has one.
pub fn of_program(name: &str) -> Option<&'static Sound> {
    static KOI: OnceLock<Sound> = OnceLock::new();
    static SAND: OnceLock<Sound> = OnceLock::new();
    match name {
        "koi-pond" => Some(KOI.get_or_init(koi_pond)),
        "falling-sand" => Some(SAND.get_or_init(falling_sand)),
        _ => None,
    }
}

/// The name of the program that has a sound, as the table holds it (a name that is `'static`, which a scene's own is not).
pub fn program_named(name: &str) -> Option<&'static str> {
    PROGRAMS.iter().copied().find(|program| *program == name)
}

/// The programs that have a sound.
pub const PROGRAMS: [&str; 2] = ["koi-pond", "falling-sand"];

fn cue(reverb: f32, layers: Vec<Layer>) -> Cue {
    Cue { reverb, layers }
}

/// Koi Pond: tonal, with reverb. A press is pitched by where it lands: the upper note glides up and the lower, an octave under it, glides down; all are notes of one pentatonic scale, as the drips are.
fn koi_pond() -> Sound {
    let plips = ["E5", "F#5", "A5", "B5", "D6"];
    let bodies = ["E4", "F#4", "A4", "B4", "D5"];
    Sound {
        ambience: cue(
            0.3,
            vec![
                // The water: a low wash whose filter opens and closes once in 16 seconds, with two slow swells on the way.
                Layer::of(Wave::Pink, 0.6).drone().filter(Pass::Band, 380.0, Some(620.0)).tremolo(0.125, 0.35),
                // A thin, high hiss that rises and falls a little, three times in the same 16 seconds.
                Layer::of(Wave::Pink, 0.135).drone().filter(Pass::Band, 2400.0, Some(3400.0)).tremolo(0.1875, 0.4),
                // A drip every eight seconds or so. Its note rises, as a drop's does.
                Layer::of(Wave::Sine, 0.26).notes(&["A5", "B5", "D6", "E6", "F#6", "A6"]).scatter(0.12).glide(5.0).attack(0.003).release(0.11),
                // Rarer and lower: a koi turning at the surface.
                Layer::of(Wave::Sine, 0.19).notes(&["D4", "E4", "A4"]).scatter(0.04).glide(-4.0).attack(0.012).release(0.3).filter(Pass::Low, 900.0, None),
            ],
        ),
        cues: vec![
            // A press drops a pellet: a plop, pitched by where it lands.
            (
                Moment::Click,
                cue(
                    0.22,
                    vec![
                        Layer::of(Wave::Sine, 0.4).notes(&plips).pick().glide(9.0).attack(0.003).release(0.1),
                        Layer::of(Wave::Sine, 0.26).notes(&bodies).pick().glide(-5.0).attack(0.004).release(0.16),
                        Layer::of(Wave::Pink, 0.18).attack(0.002).release(0.035).filter(Pass::High, 2600.0, None),
                    ],
                ),
            ),
            // A message goes out: two quick drops, the second higher.
            (Moment::Send, cue(0.2, vec![Layer::of(Wave::Sine, 0.38).notes(&["E5", "A5"]).then(0.08).glide(4.0).attack(0.003).release(0.1)])),
            // The turn is over: one slow, low ring, with a drop on top.
            (
                Moment::Done,
                cue(
                    0.45,
                    vec![
                        Layer::of(Wave::Sine, 0.18).notes(&["D4", "A4"]).attack(0.06).release(1.3).filter(Pass::Low, 1200.0, None),
                        Layer::of(Wave::Sine, 0.14).notes(&["F#5"]).glide(3.0).attack(0.004).release(0.22),
                    ],
                ),
            ),
            // The agent waits on the person: a koi turns, and two drops follow, the second higher. The drops are short and slide a long way up, to keep them from ringing like a chime.
            (
                Moment::Ask,
                cue(
                    0.15,
                    vec![
                        Layer::of(Wave::Sine, 0.3).notes(&["D4"]).glide(-4.0).attack(0.008).release(0.22).filter(Pass::Low, 900.0, None),
                        Layer::of(Wave::Sine, 0.4).notes(&["0", "F#5", "B5"]).then(0.13).glide(9.0).attack(0.003).release(0.08),
                        Layer::of(Wave::Pink, 0.12).attack(0.002).release(0.04).filter(Pass::High, 2600.0, None),
                    ],
                ),
            ),
            // The turn ended in an error: a low note that sinks, like a stone going down.
            (
                Moment::Error,
                cue(
                    0.25,
                    vec![
                        Layer::of(Wave::Sine, 0.34).notes(&["A3"]).glide(-7.0).attack(0.006).release(0.4),
                        Layer::of(Wave::Sine, 0.1).notes(&["A4"]).glide(-7.0).attack(0.006).release(0.22),
                        Layer::of(Wave::Brown, 0.2).attack(0.004).release(0.22).filter(Pass::Low, 480.0, None),
                    ],
                ),
            ),
        ],
    }
}

/// Falling Sand: mostly noise, with no reverb. A press pours sand at the pointer; the first grain ticks on the stone, lower at the left and higher at the right.
fn falling_sand() -> Sound {
    let ticks = ["1400", "1650", "1900", "2200", "2500", "2850"];
    Sound {
        ambience: cue(
            0.0,
            vec![
                // The nozzles' steady pour: a wide hiss in two layers. The lower one drifts a little up and back once in 16 seconds, with two slow swells.
                Layer::of(Wave::White, 0.18).drone().filter(Pass::Band, 2400.0, Some(2700.0)).tremolo(0.125, 0.25),
                Layer::of(Wave::White, 0.14).drone().filter(Pass::Band, 4200.0, None),
                // Grains ticking in the pour.
                Layer::of(Wave::Crackle, 0.03).drone().filter(Pass::High, 2800.0, None),
                // A heap gives way: a short slide of sand every ten seconds or so, lower than the pour, to stand clear of it.
                Layer::of(Wave::Pink, 0.5).scatter(0.1).attack(0.06).release(0.55).filter(Pass::Band, 1500.0, Some(600.0)),
                // Now and then a grain lands on stone: a short tick, like the one a press starts with.
                Layer::of(Wave::Triangle, 0.2).notes(&["1400", "1900", "2500"]).scatter(0.25).glide(-9.0).attack(0.002).release(0.03),
            ],
        ),
        cues: vec![
            // A press pours: a hiss that falls as it thins, grains in it, and the tick of the first grain on stone.
            (
                Moment::Click,
                cue(
                    0.0,
                    vec![
                        Layer::of(Wave::White, 1.0).attack(0.015).release(0.32).filter(Pass::Band, 5200.0, Some(2300.0)),
                        Layer::of(Wave::Crackle, 0.2).attack(0.004).release(0.3).filter(Pass::Band, 4000.0, Some(2000.0)),
                        Layer::of(Wave::Triangle, 0.15).notes(&ticks).pick().glide(-9.0).attack(0.002).release(0.03),
                    ],
                ),
            ),
            // A message goes out: a pinch of sand thrown up.
            (
                Moment::Send,
                cue(
                    0.0,
                    vec![
                        Layer::of(Wave::White, 1.0).attack(0.004).release(0.16).filter(Pass::Band, 2600.0, Some(6200.0)),
                        Layer::of(Wave::White, 0.75).attack(0.004).release(0.12).filter(Pass::High, 3000.0, None),
                    ],
                ),
            ),
            // A tool call: one grain. It comes often, so it is about as loud as the ambience's own ticks.
            (Moment::Tool, cue(0.0, vec![Layer::of(Wave::Crackle, 0.12).attack(0.002).release(0.025).filter(Pass::High, 4200.0, None)])),
            // The turn is over: the last of a pour settles, and two pebbles come to rest.
            (
                Moment::Done,
                cue(
                    0.0,
                    vec![
                        Layer::of(Wave::White, 0.75).attack(0.02).release(0.6).filter(Pass::Band, 4200.0, Some(1100.0)),
                        Layer::of(Wave::Crackle, 0.25).attack(0.02).release(0.8).filter(Pass::Band, 4200.0, Some(1100.0)),
                        Layer::of(Wave::Triangle, 0.2).notes(&["1760", "1320"]).then(0.1).glide(-5.0).attack(0.002).release(0.05),
                    ],
                ),
            ),
            // The agent waits on the person: a pebble knocks on stone, twice and then once more. Each knock is two notes that make no chord and drop fast, to keep it from ringing like a chime.
            (
                Moment::Ask,
                cue(
                    0.0,
                    vec![
                        Layer::of(Wave::Triangle, 0.55).notes(&["950", "950", "0", "1130"]).then(0.09).glide(-14.0).attack(0.002).release(0.05),
                        Layer::of(Wave::Triangle, 0.35).notes(&["1340", "1340", "0", "1600"]).then(0.09).glide(-14.0).attack(0.002).release(0.035),
                        Layer::of(Wave::White, 0.1).attack(0.003).release(0.05).filter(Pass::High, 5000.0, None),
                    ],
                ),
            ),
            // The turn ended in an error: a shelf of sand slumps.
            (
                Moment::Error,
                cue(
                    0.0,
                    vec![
                        Layer::of(Wave::Pink, 1.0).attack(0.008).release(0.45).filter(Pass::Band, 700.0, Some(240.0)),
                        Layer::of(Wave::Pink, 1.0).attack(0.008).release(0.4).filter(Pass::Band, 1100.0, Some(450.0)),
                        Layer::of(Wave::White, 1.0).attack(0.008).release(0.35).filter(Pass::Band, 1800.0, Some(800.0)),
                        Layer::of(Wave::Crackle, 0.3).attack(0.01).release(0.3).filter(Pass::Band, 1800.0, None),
                    ],
                ),
            ),
        ],
    }
}
