//! The tones of the grid's Sound column: short, quiet sounds that Cursio makes itself, as the bytes of a WAV file in memory. There is no sound
//! file in the program and no new crate: a tone is a few sine waves with a soft start and a long fade, which the system plays by its own
//! sound service (`macos::play_tone` on a Mac, `os_sound::play` on Windows, the same bytes to both). The system's own sounds are left alone, so
//! that a tone never wears the name of one of them and never changes when the system's sounds do.
//!
//! Eight tones (`SoundTone`), and each state of the grid is given one by `notifications.working_tone` and the three like it (b3507): the four
//! that the states always had (a tone each for what asks, what failed and what finished, and a quieter tick for work that has begun) and four more to
//! pick from in Settings, Notifications. None is longer than a third of a second, and none is louder than a fifth of the most a sound can be at the
//! volume that the tones always had (`SoundVolume::Normal`); the setting `notifications.sound_volume` takes the whole of them one step down (half) or
//! one step up (twice, two fifths of the most, which never clips), and the system's own volume rules the sound after that. A tone starts and ends at
//! silence, so that it never clicks.

use crate::config::{SoundTone, SoundVolume};
#[cfg(any(windows, test))]
use std::sync::OnceLock;

/// Samples in a second of a tone: enough for the highest of the notes, and small for a sound that is a few kilobytes.
pub const RATE: u32 = 22_050;

/// The loudest a tone gets, as a part of the most a sample can hold: about 14 decibels under it.
pub const PEAK: f32 = 0.2;

/// The longest a tone goes on, in milliseconds.
pub const LONGEST_MS: u32 = 340;

/// One note of a tone: where it begins, how long it lasts before it is let go, its pitch, and how much of the tone's peak it has.
struct Note {
    /// Milliseconds from the start of the tone.
    at: u32,
    /// Milliseconds from its own start to the end of its fade.
    lasts: u32,
    /// Its pitch in hertz.
    hertz: f32,
    /// Its share of the peak, from 0 to 1.
    weight: f32,
}

/// The notes of a tone. A rise (a question: what asks has it), a fall (a lower, longer fall: an error has it), one bell (done) and a tick (work that begins) are the four of the
/// states; a chime is three notes that climb, a drop two high ones that fall quickly, a knock two low ones of one pitch and a trill four that alternate.
fn notes(tone: SoundTone) -> &'static [Note] {
    match tone {
        SoundTone::Rise => &[
            Note { at: 0, lasts: 150, hertz: 659.25, weight: 0.8 },
            Note { at: 120, lasts: 200, hertz: 880.0, weight: 1.0 },
        ],
        SoundTone::Fall => &[
            Note { at: 0, lasts: 170, hertz: 392.0, weight: 1.0 },
            Note { at: 150, lasts: 190, hertz: 311.13, weight: 0.9 },
        ],
        SoundTone::Bell => &[Note { at: 0, lasts: 330, hertz: 783.99, weight: 1.0 }],
        SoundTone::Tick => &[Note { at: 0, lasts: 60, hertz: 1318.5, weight: 0.5 }],
        SoundTone::Chime => &[
            Note { at: 0, lasts: 140, hertz: 523.25, weight: 0.7 },
            Note { at: 80, lasts: 150, hertz: 659.25, weight: 0.85 },
            Note { at: 160, lasts: 180, hertz: 783.99, weight: 1.0 },
        ],
        SoundTone::Drop => &[
            Note { at: 0, lasts: 90, hertz: 1396.9, weight: 0.8 },
            Note { at: 70, lasts: 150, hertz: 880.0, weight: 1.0 },
        ],
        SoundTone::Knock => &[
            Note { at: 0, lasts: 80, hertz: 220.0, weight: 1.0 },
            Note { at: 110, lasts: 100, hertz: 220.0, weight: 0.9 },
        ],
        SoundTone::Trill => &[
            Note { at: 0, lasts: 70, hertz: 1046.5, weight: 0.8 },
            Note { at: 60, lasts: 70, hertz: 1318.5, weight: 0.9 },
            Note { at: 120, lasts: 70, hertz: 1046.5, weight: 0.8 },
            Note { at: 180, lasts: 90, hertz: 1318.5, weight: 1.0 },
        ],
    }
}

/// How long the soft start of a note is, in milliseconds: long enough that the sound does not click, short enough to be a sound at once.
const ATTACK_MS: f32 = 8.0;

/// The samples of a tone at a volume, mono, 16 bits, at `RATE`.
pub fn samples(tone: SoundTone, volume: SoundVolume) -> Vec<i16> {
    render(notes(tone), loudness(tone), volume)
}

/// The samples of a tone made of `notes`, mono, 16 bits, at `RATE`, as loud as `loudness` of `PEAK` and at a volume (the volume of Cursio's own sounds: `notifications.sound_volume`).
fn render(notes: &[Note], loudness: f32, volume: SoundVolume) -> Vec<i16> {
    let total = notes.iter().map(|note| note.at + note.lasts).max().unwrap_or(0).min(LONGEST_MS);
    let count = (u64::from(total) * u64::from(RATE) / 1000) as usize;
    let mut wave = vec![0.0_f32; count];
    for note in notes {
        let first = (u64::from(note.at) * u64::from(RATE) / 1000) as usize;
        let length = (u64::from(note.lasts) * u64::from(RATE) / 1000) as usize;
        for at in 0..length {
            let Some(slot) = wave.get_mut(first + at) else { break };
            let seconds = at as f32 / RATE as f32;
            let ms = seconds * 1000.0;
            // A soft start, then a fade that is a curve and ends at nothing: the fall of a struck bell, not of a switch.
            let start = (ms / ATTACK_MS).min(1.0);
            let left = 1.0 - at as f32 / length as f32;
            let envelope = start * left * left;
            let turn = std::f32::consts::TAU * note.hertz * seconds;
            // The note and, a little under it, its octave: a bell and not a whistle.
            let tone = turn.sin() + 0.25 * (2.0 * turn).sin();
            *slot += tone * envelope * note.weight;
        }
    }
    let loudest = wave.iter().fold(0.0_f32, |most, sample| most.max(sample.abs())).max(f32::EPSILON);
    let gain = loudness * PEAK * volume.gain() * f32::from(i16::MAX) / loudest;
    wave.iter().map(|sample| (sample * gain).round() as i16).collect()
}

/// How much of `PEAK` a tone reaches: all but the tick are at it, and the tick, the tone of work that begins, is quieter still.
fn loudness(tone: SoundTone) -> f32 {
    match tone {
        SoundTone::Tick => 0.55,
        SoundTone::Rise | SoundTone::Fall | SoundTone::Bell | SoundTone::Chime | SoundTone::Drop | SoundTone::Knock | SoundTone::Trill => 1.0,
    }
}

/// The notes of the tone of a capture of a window (b2604): two quick ticks that rise, as a shutter's does, dry and short beside the bells of what asks and what finished.
#[cfg(any(target_os = "macos", test))]
const CAPTURE: [Note; 2] = [Note { at: 0, lasts: 55, hertz: 1318.5, weight: 0.8 }, Note { at: 50, lasts: 90, hertz: 1760.0, weight: 1.0 }];

/// The samples of the tone of a capture at a volume, as loud as the tones of what asks: it is one of Cursio's own sounds and the volume row of Notifications rules it as it rules the rest.
#[cfg(any(target_os = "macos", test))]
pub fn capture_samples(volume: SoundVolume) -> Vec<i16> {
    render(&CAPTURE, 0.8, volume)
}

/// The tone of a capture at a volume as the bytes of a WAV file: the sound service plays it as it plays the others.
#[cfg(any(target_os = "macos", test))]
pub fn capture_wav(volume: SoundVolume) -> Vec<u8> {
    wav_of(capture_samples(volume))
}

/// A tone at a volume as the bytes of a WAV file (a 44-byte header and the samples as little-endian 16-bit numbers).
pub fn wav(tone: SoundTone, volume: SoundVolume) -> Vec<u8> {
    wav_of(samples(tone, volume))
}

/// The bytes of a WAV file of these samples.
fn wav_of(samples: Vec<i16>) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    // PCM, one channel, the rate, bytes a second, bytes a frame, bits a sample.
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

/// The bytes of a tone at a volume as a sound service may go on reading them while the sound plays: `PlaySoundW` of Windows takes the memory of a
/// sound and plays it by itself after the call has returned, so the memory must be there for the rest of the run. Each tone is made once for each volume, the
/// first time it is wanted, and is the same bytes as `wav` makes for the Mac.
#[cfg(any(windows, test))]
pub fn kept(tone: SoundTone, volume: SoundVolume) -> &'static [u8] {
    static KEPT: [[OnceLock<Vec<u8>>; 3]; 8] = [const { [const { OnceLock::new() }; 3] }; 8];
    let at = SoundTone::ALL.iter().position(|one| *one == tone).expect("a tone is one of the eight");
    let step = SoundVolume::ALL.iter().position(|one| *one == volume).expect("a volume is one of the three");
    KEPT[at][step].get_or_init(|| wav(tone, volume))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tone_is_short_and_quiet_and_starts_and_ends_at_silence() {
        for tone in SoundTone::ALL {
            let wave = samples(tone, SoundVolume::Normal);
            assert!(!wave.is_empty(), "{tone:?}");
            let ms = wave.len() as u64 * 1000 / u64::from(RATE);
            assert!(ms <= u64::from(LONGEST_MS), "{tone:?} lasts {ms} ms");
            let peak = wave.iter().map(|sample| i32::from(*sample).abs()).max().unwrap();
            // Quiet: never louder than the fifth of what a sample can hold (plus the rounding), and loud enough to be a sound.
            assert!(peak <= (PEAK * f32::from(i16::MAX)).round() as i32 + 1, "{tone:?} peaks at {peak}");
            assert!(peak >= 1_000, "{tone:?} peaks at {peak}: that is not heard");
            // No click: the first and the last sample are near nothing.
            assert!(i32::from(wave[0]).abs() <= 50, "{tone:?} starts at {}", wave[0]);
            assert!(i32::from(*wave.last().unwrap()).abs() <= 120, "{tone:?} ends at {}", wave.last().unwrap());
        }
    }

    #[test]
    fn the_volume_takes_the_whole_tone_a_step_down_or_up_and_normal_is_what_the_tones_always_were() {
        for tone in SoundTone::ALL {
            let (quiet, normal, loud) = (samples(tone, SoundVolume::Quiet), samples(tone, SoundVolume::Normal), samples(tone, SoundVolume::Loud));
            assert!(quiet.len() == normal.len() && normal.len() == loud.len(), "{tone:?}: the same notes at every volume, only the size changes");
            // Half the tone and twice it, sample by sample, to the rounding of a sample.
            for (at, ((q, n), l)) in quiet.iter().zip(&normal).zip(&loud).enumerate() {
                assert!((i32::from(*q) * 2 - i32::from(*n)).abs() <= 2, "{tone:?} sample {at}: quiet {q} is not half of normal {n}");
                assert!((i32::from(*n) * 2 - i32::from(*l)).abs() <= 2, "{tone:?} sample {at}: loud {l} is not twice normal {n}");
            }
            let peak = |wave: &[i16]| wave.iter().map(|sample| i32::from(*sample).abs()).max().unwrap();
            // Loud is two fifths of what a sample can hold at most: louder than a tone was, and never clipped. Quiet is still a sound that is heard.
            assert!(peak(&loud) <= (2.0 * PEAK * f32::from(i16::MAX)).round() as i32 + 1, "{tone:?} loud peaks at {}", peak(&loud));
            assert!(peak(&loud) > peak(&normal) && peak(&normal) > peak(&quiet), "{tone:?}: three steps");
            assert!(peak(&quiet) >= 500, "{tone:?} quiet peaks at {}: that is not heard", peak(&quiet));
            // The start and the end of a tone at every volume are near silence.
            for wave in [&quiet, &loud] {
                assert!(i32::from(wave[0]).abs() <= 100 && i32::from(*wave.last().unwrap()).abs() <= 240, "{tone:?}: a tone starts and ends at silence at every volume");
            }
        }
    }

    #[test]
    fn the_tones_are_not_one_tone() {
        let tones: Vec<Vec<i16>> = SoundTone::ALL.into_iter().map(|tone| samples(tone, SoundVolume::Normal)).collect();
        for first in 0..tones.len() {
            for second in first + 1..tones.len() {
                assert_ne!(tones[first], tones[second], "{:?} and {:?} sound the same", SoundTone::ALL[first], SoundTone::ALL[second]);
            }
        }
        // What asks and what failed are told apart by more than the pitch: one rises and one falls, which is the second half against the first.
        let pitch_of = |wave: &[i16], from: usize, to: usize| {
            let crossings = wave[from..to].windows(2).filter(|pair| (pair[0] < 0) != (pair[1] < 0)).count();
            crossings as f32 * RATE as f32 / 2.0 / (to - from) as f32
        };
        let rate = RATE as usize;
        let needs = samples(SoundTone::Rise, SoundVolume::Normal);
        let error = samples(SoundTone::Fall, SoundVolume::Normal);
        let (n_a, n_b) = (pitch_of(&needs, rate * 20 / 1000, rate * 100 / 1000), pitch_of(&needs, rate * 160 / 1000, rate * 240 / 1000));
        let (e_a, e_b) = (pitch_of(&error, rate * 20 / 1000, rate * 120 / 1000), pitch_of(&error, rate * 200 / 1000, rate * 290 / 1000));
        assert!(n_b > n_a * 1.2, "blocked rises: {n_a} then {n_b}");
        assert!(e_b < e_a * 0.9, "an error falls: {e_a} then {e_b}");
    }

    #[test]
    fn the_wav_is_a_whole_file_of_one_channel_of_sixteen_bits() {
        for tone in SoundTone::ALL {
            let bytes = wav(tone, SoundVolume::Normal);
            let count = samples(tone, SoundVolume::Normal).len();
            assert_eq!(&bytes[0..4], b"RIFF");
            assert_eq!(&bytes[8..16], b"WAVEfmt ");
            assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8, "the size of the file");
            assert_eq!(u16::from_le_bytes(bytes[20..22].try_into().unwrap()), 1, "PCM");
            assert_eq!(u16::from_le_bytes(bytes[22..24].try_into().unwrap()), 1, "mono");
            assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), RATE);
            assert_eq!(u16::from_le_bytes(bytes[34..36].try_into().unwrap()), 16);
            assert_eq!(&bytes[36..40], b"data");
            assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize, count * 2);
            assert_eq!(bytes.len(), 44 + count * 2);
        }
    }

    #[test]
    fn the_tone_of_a_capture_is_short_and_quiet_starts_and_ends_at_silence_and_is_none_of_the_eight() {
        let wave = capture_samples(SoundVolume::Normal);
        let ms = wave.len() as u64 * 1000 / u64::from(RATE);
        assert!(ms > 0 && ms <= u64::from(LONGEST_MS), "it lasts {ms} ms");
        let peak = wave.iter().map(|sample| i32::from(*sample).abs()).max().unwrap();
        assert!(peak <= (PEAK * f32::from(i16::MAX)).round() as i32 + 1 && peak >= 1_000, "it peaks at {peak}");
        assert!(i32::from(wave[0]).abs() <= 50 && i32::from(*wave.last().unwrap()).abs() <= 120, "it starts at {} and ends at {}", wave[0], wave.last().unwrap());
        for tone in SoundTone::ALL {
            assert_ne!(wave, samples(tone, SoundVolume::Normal), "it sounds as {tone:?} does");
        }
        let bytes = capture_wav(SoundVolume::Normal);
        assert_eq!((&bytes[0..4], &bytes[8..16], &bytes[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        assert_eq!(bytes.len(), 44 + wave.len() * 2);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8, "the size of the file");
    }
}
