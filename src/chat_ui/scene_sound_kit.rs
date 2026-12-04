//! A scene's sound made into the bytes the speaker plays.
//!
//! `scene_sound_synth` makes samples from the numbers of a sound; this makes all of one sound at once, once, away from the window's thread: the loop of its ambience, one take of each of its events, and each of its
//! cues (a press has one take for each note it can pick, so that the place a press lands is a pitch and nothing is made while the person waits). The level is set across the whole sound so that the
//! balance between its parts stays as its numbers have it: the loudest cue peaks at `LOUDEST`, and everything else is as far under it as the numbers say.

use super::synth::{self, Cue, Moment, Play, Sound};
use std::sync::Arc;

/// How loud the loudest cue of a sound peaks, 0 to 1. The system's own volume and the speaker's rule it after this; the three volumes of the menu are half of it, all of it and, with the speaker at its
/// full, twice what the middle one gives.
pub const LOUDEST: f32 = 0.7;

/// The most and the least the level may be raised by to bring the loudest cue to `LOUDEST`.
const MOST_RAISE: f32 = 6.0;
const LEAST_RAISE: f32 = 0.2;

/// How many takes a noise event has (a slide of sand), so that two in a row are not the same.
const NOISE_TAKES: u32 = 3;

/// What one event of the ambience is: the layer it comes from, how many a second at random, and a take for each note it may play (or a few of noise).
pub struct Event {
    pub layer: usize,
    pub per_second: f32,
    pub takes: Vec<Arc<Vec<u8>>>,
}

/// One sound, made.
pub struct Kit {
    /// The WAV of the ambience's drones, which goes round for as long as it plays.
    pub looped: Arc<Vec<u8>>,
    pub events: Vec<Event>,
    /// Each cue with its takes: one, except where a press picks a note by where it landed, which has a take for each note.
    pub cues: Vec<(Moment, Vec<Arc<Vec<u8>>>)>,
}

/// How many takes a cue has: the notes of its longest `Pick` layer, or one.
fn takes_of(cue: &Cue) -> usize {
    cue.layers.iter().filter(|layer| layer.play == Play::Pick).map(|layer| layer.notes.len()).max().unwrap_or(1).max(1)
}

impl Kit {
    /// Makes the whole of `sound`. It takes a moment (a second or less of a computer's time), so the window asks it of a thread of its own.
    pub fn build(sound: &Sound) -> Kit {
        let cues: Vec<(Moment, Vec<Vec<f32>>)> = sound
            .cues
            .iter()
            .map(|(moment, cue)| {
                let takes = takes_of(cue);
                (*moment, (0..takes).map(|take| synth::render_cue(cue, (take as f32 + 0.5) / takes as f32, 1 + take as u32)).collect())
            })
            .collect();
        let loudest = cues.iter().flat_map(|(_, takes)| takes.iter()).map(|samples| synth::peak(samples)).fold(0.0, f32::max);
        let level = if loudest > 0.0 { (LOUDEST / loudest).clamp(LEAST_RAISE, MOST_RAISE) } else { 1.0 };
        let bytes = |samples: &[f32]| Arc::new(synth::wav(&synth::to_pcm(samples, level)));
        let events = sound
            .ambience
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.scatter > 0.0 && !layer.drone)
            .map(|(index, layer)| {
                let takes = if layer.notes.is_empty() {
                    (0..NOISE_TAKES).map(|seed| bytes(&synth::render_event(&sound.ambience, index, 0, 100 + seed))).collect()
                } else {
                    (0..layer.notes.len()).map(|note| bytes(&synth::render_event(&sound.ambience, index, note, 200 + note as u32))).collect()
                };
                Event { layer: index, per_second: layer.scatter, takes }
            })
            .collect();
        Kit {
            looped: bytes(&synth::render_loop(&sound.ambience, 1)),
            events,
            cues: cues.iter().map(|(moment, takes)| (*moment, takes.iter().map(|samples| bytes(samples)).collect())).collect(),
        }
    }

    /// The take of `moment` that a press at `at` (0 to 1 across the window) sounds, or the only one; none where the sound has no such cue.
    pub fn cue(&self, moment: Moment, at: f32) -> Option<&Arc<Vec<u8>>> {
        let (_, takes) = self.cues.iter().find(|(has, _)| *has == moment)?;
        let at = if at.is_finite() { at.clamp(0.0, 1.0) } else { 0.5 };
        takes.get(((at * takes.len() as f32) as usize).min(takes.len().saturating_sub(1)))
    }
}

#[cfg(test)]
#[path = "scene_sound_kit_tests.rs"]
mod tests;
