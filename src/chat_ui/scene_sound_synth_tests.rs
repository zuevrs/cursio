//! The tones of a scene's sound as logic: a note has the pitch it is named by, a layer has the character of its wave and its filter, a reverb rings and ends, a loop has no seam, and nothing that comes out is
//! outside the range of a speaker or a number that is none. Nothing here is a loudness, a colour or a size of the window.

use super::*;

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count()
}

/// How much of `hz` there is in `samples`, as the mean square of that one frequency.
fn energy_at(samples: &[f32], hz: f32) -> f32 {
    let (mut cosine, mut sine) = (0.0f64, 0.0f64);
    for (at, sample) in samples.iter().enumerate() {
        let angle = f64::from(TAU * hz / RATE as f32) * at as f64;
        cosine += f64::from(*sample) * angle.cos();
        sine += f64::from(*sample) * angle.sin();
    }
    ((cosine * cosine + sine * sine) / (samples.len() * samples.len()) as f64) as f32
}

/// The energy over a few frequencies, so that one lucky or unlucky bin of noise does not decide.
fn band_energy(samples: &[f32], hzs: &[f32]) -> f32 {
    hzs.iter().map(|hz| energy_at(samples, *hz)).sum::<f32>() / hzs.len() as f32
}

const LOW: [f32; 6] = [100.0, 150.0, 200.0, 250.0, 300.0, 350.0];
const HIGH: [f32; 6] = [5000.0, 5500.0, 6000.0, 6500.0, 7000.0, 7500.0];

fn dry_with(layer: Layer, seed: u32) -> Vec<f32> {
    render_cue(&Cue { reverb: 0.0, layers: vec![layer] }, 0.5, seed)
}

fn noise_layer(wave: Wave) -> Layer {
    Layer::of(wave, 1.0).attack(0.001).release(1.0)
}

#[test]
fn a_note_has_the_pitch_it_is_named_by_and_a_name_that_is_none_is_a_rest() {
    assert!((note("A4") - 440.0).abs() < 0.01);
    assert!((note("A5") - 880.0).abs() < 0.02);
    assert!((note("C4") - 261.63).abs() < 0.02);
    assert!((note("F#5") - 739.99).abs() < 0.05);
    assert!((note("Bb3") - 233.08).abs() < 0.05);
    for none in ["", "H4", "A", "Ab", "#4", "A#", "4", "nonsense"] {
        assert_eq!(note(none), 0.0, "{none:?} is no note");
    }
    let layer = Layer::of(Wave::Sine, 1.0).notes(&["A4", "440", "0", "nonsense"]);
    assert!((layer.notes[0] - 440.0).abs() < 0.01 && layer.notes[1] == 440.0, "a name or a number of Hertz");
    assert_eq!((layer.notes[2], layer.notes[3]), (0.0, 0.0), "0 and a name that is none are rests");
}

#[test]
fn a_sine_sounds_at_the_pitch_it_is_given_and_a_glide_moves_it_up_by_its_semitones() {
    let steady = dry_with(Layer::of(Wave::Sine, 1.0).notes(&["A4"]).attack(0.001).release(1.0), 1);
    let first = (0.05 * RATE as f32) as usize;
    let span = (0.3 * RATE as f32) as usize;
    let cycles = crossings(&steady[first..first + span]);
    assert!((130..=134).contains(&cycles), "0.3 s of 440 Hz is 132 cycles, not {cycles}");

    let rising = dry_with(Layer::of(Wave::Sine, 1.0).notes(&["A4"]).glide(12.0).attack(0.001).release(1.0), 1);
    let hundred = (0.1 * RATE as f32) as usize;
    let early = crossings(&rising[hundred / 2..hundred / 2 + hundred]);
    let late = crossings(&rising[hundred * 17 / 2..hundred * 17 / 2 + hundred]);
    assert!(late * 2 > early * 3, "an octave of glide: the pitch near the end ({late} cycles) is well above the pitch near the start ({early})");
}

#[test]
fn a_note_rises_over_its_attack_and_dies_away_over_its_release_and_is_nothing_at_both_ends() {
    assert_eq!(envelope(-1.0, 0.1, 1.0), 0.0);
    assert_eq!(envelope(0.0, 0.1, 1.0), 0.0);
    assert!((envelope(0.05, 0.1, 1.0) - 0.5).abs() < 1e-6, "half way up at half the attack");
    assert!((envelope(0.1, 0.1, 1.0) - 1.0).abs() < 1e-6, "the top is at the end of the attack");
    assert_eq!(envelope(1.1, 0.1, 1.0), 0.0, "and nothing at the end of the release");
    let mut before = envelope(0.1, 0.1, 1.0);
    for step in 1..=20 {
        let now = envelope(0.1 + step as f32 * 0.05, 0.1, 1.0);
        assert!(now < before, "it only falls after the top");
        before = now;
    }
    assert_eq!(envelope(0.0, 0.0, 1.0), 1.0, "an attack of no time is the top at once");
    assert!(envelope(0.5, 0.0, 0.0).is_finite(), "a release of no time is not a division by nothing");
}

#[test]
fn noise_is_the_same_for_the_same_seed_and_not_the_same_for_another() {
    let layer = || noise_layer(Wave::White);
    assert_eq!(dry_with(layer(), 4), dry_with(layer(), 4));
    assert_ne!(dry_with(layer(), 4), dry_with(layer(), 5));
    assert_ne!(dry_with(layer(), 0), dry_with(layer(), 1), "a seed of nothing does not make a silence or the same as its neighbour");
}

#[test]
fn white_is_even_pink_leans_to_the_low_and_brown_leans_more() {
    let spread = |wave: Wave| {
        let samples = dry_with(noise_layer(wave), 9);
        band_energy(&samples[..RATE as usize], &LOW) / band_energy(&samples[..RATE as usize], &HIGH)
    };
    let (white, pink, brown) = (spread(Wave::White), spread(Wave::Pink), spread(Wave::Brown));
    assert!((0.25..4.0).contains(&white), "white has about as much low as high: {white}");
    assert!(pink > 6.0, "pink has far more low than high: {pink}");
    assert!(brown > pink * 4.0, "brown has more again: {brown} against {pink}");
}

#[test]
fn a_crackle_is_ticks_with_air_between_them_and_one_as_short_as_a_grain_has_its_tick() {
    let samples = dry_with(Layer::of(Wave::Crackle, 1.0).attack(0.001).release(1.0), 3);
    let ticks = samples.iter().filter(|sample| **sample != 0.0).count();
    assert!((60..400).contains(&ticks), "about a hundred and fifty grains in the second and a bit it lasts: {ticks}");
    assert!(ticks * 50 < samples.len(), "the air between is most of it");
    for seed in 0..20 {
        let short = dry_with(Layer::of(Wave::Crackle, 1.0).attack(0.0).release(0.01), seed);
        assert!(peak(&short) >= 0.59, "seed {seed}: a tick that is short has one, and not a faint one");
    }
}

#[test]
fn a_band_lets_its_own_pitch_through_a_low_pass_the_low_and_a_high_pass_the_high() {
    let through = |pass: Pass, hz: f32| {
        let samples = dry_with(noise_layer(Wave::White).filter(pass, hz, None), 11);
        let samples = &samples[..RATE as usize];
        (band_energy(samples, &LOW), band_energy(samples, &[hz * 0.9, hz, hz * 1.1]), band_energy(samples, &HIGH))
    };
    let (low, middle, high) = through(Pass::Band, 2000.0);
    assert!(middle > low * 4.0 && middle > high * 4.0, "a band at 2 kHz: {low} below, {middle} in it, {high} above");
    let (low, _, high) = through(Pass::Low, 500.0);
    assert!(low > high * 50.0, "a low pass at 500 Hz keeps the low ({low}) and holds back the high ({high})");
    let (low, _, high) = through(Pass::High, 5000.0);
    assert!(high > low * 50.0, "a high pass at 5 kHz keeps the high ({high}) and holds back the low ({low})");
}

#[test]
fn a_sweep_goes_from_one_frequency_to_the_other_by_ratio_and_a_bad_one_stands_still() {
    let filter = Filter { pass: Pass::Band, hz: 200.0, to: Some(2000.0) };
    assert_eq!(swept(filter, 0.0), 200.0);
    assert!((swept(filter, 1.0) - 2000.0).abs() < 0.1);
    assert!((swept(filter, 0.5) - 632.46).abs() < 0.5, "half way is the middle by ratio, as the ear hears it");
    assert_eq!(swept(filter, f32::NAN), 200.0);
    assert_eq!(swept(filter, 7.0), swept(filter, 1.0));
    assert_eq!(swept(Filter { to: None, ..filter }, 0.5), 200.0);
    assert_eq!(swept(Filter { to: Some(0.0), ..filter }, 0.5), 200.0);
    let mut state = Svf::default();
    state.tune(f32::NAN, 1.0);
    assert!(state.a1.is_finite() && state.a2.is_finite() && state.a3.is_finite(), "a frequency that is none is not a filter that blows up");
    state.tune(1.0e9, 1.0);
    let held = (0..2000).map(|_| state.run(1.0, Pass::Low)).fold(0.0f32, |most, sample| most.max(sample.abs()));
    assert!(held.is_finite() && held < 4.0, "a corner over the Nyquist is held under it: {held}");
}

#[test]
fn a_reverb_rings_on_after_the_sound_is_over_more_for_more_and_ends_in_nothing() {
    let blip = |reverb: f32| render_cue(&Cue { reverb, layers: vec![Layer::of(Wave::Sine, 1.0).notes(&["A5"]).attack(0.001).release(0.05)] }, 0.5, 1);
    let dry = blip(0.0);
    let wet = blip(0.45);
    assert_eq!(wet.len(), dry.len() + (TAIL * RATE as f32) as usize, "room for the tail, and no more");
    let after = |samples: &[f32], from: f32, to: f32| rms(&samples[dry.len() + (from * RATE as f32) as usize..dry.len() + (to * RATE as f32) as usize]);
    assert!(after(&wet, 0.2, 0.4) > rms(&dry) * 0.01, "it still rings a fifth of a second after the sound");
    assert_eq!(*wet.last().unwrap(), 0.0, "and ends in nothing, not in a click");
    assert!(after(&blip(1.0), 1.0, 1.4) > after(&blip(0.1), 1.0, 1.4), "the more reverb, the longer it rings");
    let burst = render_cue(&Cue { reverb: 1.0, layers: vec![Layer::of(Wave::White, 4.0).attack(0.0).release(0.3)] }, 0.5, 2);
    assert!(burst.iter().all(|sample| sample.is_finite()) && peak(&burst) < 40.0, "the most reverb does not run away");
}

#[test]
fn notes_are_played_together_one_after_the_other_or_one_by_where_a_press_landed() {
    let chord = Layer::of(Wave::Sine, 1.0).notes(&["A4", "0", "C5"]);
    assert_eq!(plan(&chord, 0.5).iter().map(|(start, _)| *start).collect::<Vec<_>>(), vec![0.0, 0.0], "a chord sounds at once and a rest in it is silent");
    let run = Layer::of(Wave::Sine, 1.0).notes(&["A4", "0", "C5"]).then(0.1);
    let starts: Vec<f32> = plan(&run, 0.5).iter().map(|(start, _)| *start).collect();
    assert_eq!(starts.len(), 2);
    assert!((starts[1] - 0.2).abs() < 1e-6, "a rest takes its time in a run: {starts:?}");
    let press = Layer::of(Wave::Sine, 1.0).notes(&["C4", "E4", "G4", "C5"]).pick();
    let picked = |at: f32| plan(&press, at)[0].1;
    assert_eq!(picked(0.0), press.notes[0]);
    assert_eq!(picked(0.3), press.notes[1]);
    assert_eq!(picked(0.6), press.notes[2]);
    assert_eq!(picked(1.0), press.notes[3], "the right edge is the last note, not one past it");
    assert_eq!((picked(-5.0), picked(9.0)), (press.notes[0], press.notes[3]), "a place outside the window is the nearest edge");
    assert_eq!(picked(f32::NAN), press.notes[2], "a place that is none is the middle");
    assert_eq!(plan(&Layer::of(Wave::Pink, 1.0), 0.5), vec![(0.0, 0.0)], "noise has no notes and is one event");
}

#[test]
fn a_loop_comes_round_to_where_it_began_with_no_seam() {
    let ambience = Cue { reverb: 0.0, layers: vec![Layer::of(Wave::Pink, 1.0).filter(Pass::Band, 400.0, Some(1600.0)).tremolo(1.0, 0.5).drone()] };
    let seconds = 2.0;
    let samples = render_loop_of(&ambience, 7, seconds);
    assert_eq!(samples.len(), (seconds * RATE as f32) as usize);
    let window = (0.05 * RATE as f32) as usize;
    let (begin, end) = (rms(&samples[..window]), rms(&samples[samples.len() - window..]));
    assert!(end > begin * 0.6 && end < begin * 1.6, "the level at the end ({end}) is the level at the beginning ({begin})");
    let jump = (samples[samples.len() - 1] - samples[0]).abs();
    assert!(jump < rms(&samples) * 6.0, "no click where the end meets the beginning: a step of {jump}");
    assert!(samples.iter().all(|sample| sample.is_finite()));
    let none = render_loop(&Cue { reverb: 0.0, layers: vec![Layer::of(Wave::Sine, 1.0).notes(&["A5"]).scatter(0.5)] }, 1);
    assert_eq!(none.len(), (LOOP_SECONDS * RATE as f32) as usize, "a loop of the full length even where nothing goes on in it");
    assert_eq!(peak(&none), 0.0, "a layer that is not a drone is not in the loop");
}

#[test]
fn what_is_handed_to_the_speaker_never_leaves_its_range_and_a_number_that_is_none_is_silence() {
    let pcm = to_pcm(&[0.0, 0.5, -0.5, 10.0, -10.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY], 1.0);
    assert_eq!(pcm[0], 0);
    assert!((i32::from(pcm[1]) - 16_383).abs() <= 1 && (i32::from(pcm[2]) + 16_383).abs() <= 1);
    assert_eq!(pcm[3], (0.99 * f32::from(i16::MAX)) as i16);
    assert_eq!(pcm[4], -(0.99 * f32::from(i16::MAX)) as i16);
    assert_eq!(&pcm[5..], &[0, 0, 0], "not a number and infinity are silence");
    assert!(to_pcm(&[0.7, -0.7], 0.0).iter().all(|sample| *sample == 0));
    assert!(to_pcm(&[0.7], f32::NAN).iter().all(|sample| *sample == 0));
    assert_eq!(peak(&[0.1, -0.9, 0.4]), 0.9);
    assert_eq!(peak(&[]), 0.0);
}

#[test]
fn a_wave_file_has_the_header_that_the_systems_player_reads() {
    let bytes = wav(&[1, -2, 3]);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 36 + 6);
    assert_eq!(&bytes[8..16], b"WAVEfmt ");
    assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 16);
    assert_eq!(u16::from_le_bytes(bytes[20..22].try_into().unwrap()), 1, "plain samples");
    assert_eq!(u16::from_le_bytes(bytes[22..24].try_into().unwrap()), 1, "one channel");
    assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), RATE);
    assert_eq!(u32::from_le_bytes(bytes[28..32].try_into().unwrap()), RATE * 2);
    assert_eq!(u16::from_le_bytes(bytes[32..34].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(bytes[34..36].try_into().unwrap()), 16);
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 6);
    assert_eq!(bytes.len(), 44 + 6);
    assert_eq!(i16::from_le_bytes(bytes[46..48].try_into().unwrap()), -2);
    assert_eq!(wav(&[]).len(), 44, "an empty sound is a header and nothing else");
}
