//! The tones that a scene's sound is made of.
//!
//! A scene's sound is numbers and never a recording: a few layers of tones and noise, each with its own wave, level, shape in time, glide of pitch and filter, which this file turns into samples. Nothing in
//! it knows what a window is, so that every rule of it is held without one: the same numbers and the same seed always make the same samples, no sample is ever outside the range of a speaker, a note has
//! the pitch it is named by, and a loop has no seam that the ear can find.
//!
//! WHAT A LAYER IS. A `wave` (a sine, a triangle, white, pink or brown noise, or the sparse ticks of a crackle), a `gain`, a shape in time (`attack` rises, `release` falls, both in seconds), a `glide` (how many
//! semitones the pitch moves over the life of a note), notes (names such as `F#5`, Hertz, or a rest, which is 0), a `filter` (low, high or band, which may sweep from one frequency to another) and a
//! slow `tremolo`. A layer that is a `drone` goes on for as long as the loop does; any other makes events: its notes sound together, one after the other (`Play::Then`) or one chosen by where a press landed
//! (`Play::Pick`), and in an ambience a layer with a `scatter` makes one event at random about that many times a second.
//!
//! A SOUND is an ambience (the layers that go on, and the events that come now and then) and cues (what the Thread's moments sound like), each with a reverb.

use std::f32::consts::{PI, TAU};

/// How many samples a second.
pub const RATE: u32 = 44_100;

/// How long the loop of an ambience is, in seconds: every swell and sweep of its drones comes round in exactly this long, so the end of it joins the beginning.
pub const LOOP_SECONDS: f32 = 16.0;

/// How long the end of a loop is blended into its beginning, in seconds.
const SEAM: f32 = 1.0;

/// How long the tail of a reverb is given after the last event ends, in seconds, and how much of its end is faded to nothing so that no click ends it.
const TAIL: f32 = 1.5;
const FADE_OUT: f32 = 0.03;

/// How often the filter of a voice is tuned again, in samples: a sweep is smooth to the ear at this step and the work is a sixteenth of what a step of one would cost.
const TUNE_EVERY: usize = 16;

/// What a layer is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    White,
    Pink,
    Brown,
    /// Single grains of random strength with air between them: what a filter turns into ticks.
    Crackle,
}

impl Wave {
    /// Whether the wave has a pitch (the others are noise and have none).
    pub fn is_tone(self) -> bool {
        matches!(self, Wave::Sine | Wave::Triangle)
    }
}

/// What a filter lets through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Band,
    Low,
    High,
}

/// A filter, at `hz`, and where it goes to over the life of an event (`to`), or over one round of a drone's loop and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub pass: Pass,
    pub hz: f32,
    pub to: Option<f32>,
}

/// A slow swell of the level: `hz` swells a second, and the level falls by `depth` (0 to 1) at the bottom of each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tremolo {
    pub hz: f32,
    pub depth: f32,
}

/// How the notes of a layer are played in an event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Play {
    /// All at once, as a chord.
    Together,
    /// One after the other, this many seconds apart; a rest takes its time and makes no sound.
    Then(f32),
    /// One of them, chosen by where a press landed across the window.
    Pick,
}

/// One layer of a sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub wave: Wave,
    pub gain: f32,
    pub attack: f32,
    pub release: f32,
    /// Semitones the pitch moves over the life of a note: up when it is more than nothing.
    pub glide: f32,
    /// The pitch of each note, in Hertz; 0 is a rest.
    pub notes: Vec<f32>,
    pub play: Play,
    pub filter: Option<Filter>,
    pub tremolo: Option<Tremolo>,
    /// How many events a second an ambience makes of this layer, at random; 0 where it makes none.
    pub scatter: f32,
    pub drone: bool,
}

impl Layer {
    /// A layer of `wave` at `gain`, one short event with no notes, which is what a hiss or a tick is.
    pub fn of(wave: Wave, gain: f32) -> Layer {
        Layer { wave, gain, attack: 0.005, release: 0.1, glide: 0.0, notes: Vec::new(), play: Play::Together, filter: None, tremolo: None, scatter: 0.0, drone: false }
    }
    /// The notes of the layer, by name (`A5`, `F#6`) or in Hertz (a number), 0 for a rest.
    pub fn notes(mut self, names: &[&str]) -> Layer {
        self.notes = names.iter().map(|name| name.parse::<f32>().unwrap_or_else(|_| note(name))).collect();
        self
    }
    pub fn attack(mut self, seconds: f32) -> Layer {
        self.attack = seconds;
        self
    }
    pub fn release(mut self, seconds: f32) -> Layer {
        self.release = seconds;
        self
    }
    pub fn glide(mut self, semitones: f32) -> Layer {
        self.glide = semitones;
        self
    }
    pub fn then(mut self, step: f32) -> Layer {
        self.play = Play::Then(step);
        self
    }
    pub fn pick(mut self) -> Layer {
        self.play = Play::Pick;
        self
    }
    pub fn filter(mut self, pass: Pass, hz: f32, to: Option<f32>) -> Layer {
        self.filter = Some(Filter { pass, hz, to });
        self
    }
    pub fn tremolo(mut self, hz: f32, depth: f32) -> Layer {
        self.tremolo = Some(Tremolo { hz, depth });
        self
    }
    pub fn scatter(mut self, per_second: f32) -> Layer {
        self.scatter = per_second;
        self
    }
    pub fn drone(mut self) -> Layer {
        self.drone = true;
        self
    }
    /// How long one event of the layer lasts, in seconds.
    pub fn life(&self) -> f32 {
        (self.attack + self.release).max(0.001)
    }
}

/// A set of layers with a reverb (0 none; the tail is that much of what sounded, as a send).
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub reverb: f32,
    pub layers: Vec<Layer>,
}

/// The moments of a Thread that a scene's sound marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Moment {
    /// A press on the backdrop.
    Click,
    /// A message goes out.
    Send,
    /// The turn is over.
    Done,
    /// The agent waits on the person.
    Ask,
    /// The turn ended in an error.
    Error,
    /// A tool call.
    Tool,
}

/// A scene's whole sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// What goes on under the work: the drones, and the layers with a `scatter` that make an event now and then.
    pub ambience: Cue,
    pub cues: Vec<(Moment, Cue)>,
}

// ---- notes -------------------------------------------------------------------------------------------------------

/// The pitch of a note named by its letter, an optional sharp or flat and its octave (`A4` is 440 Hertz, `F#5`, `Bb3`); 0 (a rest) for a name that is none.
pub fn note(name: &str) -> f32 {
    let mut chars = name.trim().chars();
    let semitone = match chars.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => return 0.0,
    };
    let rest: String = chars.collect();
    let (shift, octave) = match rest.chars().next() {
        Some('#') => (1, &rest[1..]),
        Some('b') => (-1, &rest[1..]),
        _ => (0, rest.as_str()),
    };
    let Ok(octave) = octave.parse::<i32>() else { return 0.0 };
    let midi = 12 * (octave + 1) + semitone + shift;
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

// ---- the sources ---------------------------------------------------------------------------------------------------

/// A small stream of noise, the same for the same seed: white noise, and the pink and brown that are made from it.
#[derive(Clone, Debug)]
struct Noise {
    state: u32,
    pink: [f32; 7],
    brown: f32,
}

/// How many grains a second a crackle has, on average.
const GRAINS: f32 = 150.0;

impl Noise {
    fn new(seed: u32) -> Noise {
        // A seed that is zero would stay zero for ever; mixing it first makes the neighbouring seeds unlike each other.
        let state = seed.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9);
        Noise { state: if state == 0 { 1 } else { state }, pink: [0.0; 7], brown: 0.0 }
    }
    /// 0 up to but not including 1.
    fn unit(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
    fn white(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
    fn pink(&mut self) -> f32 {
        let white = self.white();
        let b = &mut self.pink;
        b[0] = 0.998_86 * b[0] + white * 0.055_517_9;
        b[1] = 0.993_32 * b[1] + white * 0.075_075_9;
        b[2] = 0.969_00 * b[2] + white * 0.153_852;
        b[3] = 0.866_50 * b[3] + white * 0.310_485_6;
        b[4] = 0.550_00 * b[4] + white * 0.532_952_2;
        b[5] = -0.761_6 * b[5] - white * 0.016_898_0;
        let out = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + white * 0.536_2;
        b[6] = white * 0.115_926;
        out * 0.11
    }
    fn brown(&mut self) -> f32 {
        let white = self.white();
        self.brown = (self.brown + 0.02 * white) / 1.02;
        self.brown * 3.5
    }
    fn crackle(&mut self) -> f32 {
        if self.unit() < GRAINS / RATE as f32 { self.white() } else { 0.0 }
    }
    /// One sample of a noise wave; a tone is made by the voice, which has its phase.
    fn of(&mut self, wave: Wave) -> f32 {
        match wave {
            Wave::White => self.white(),
            Wave::Pink => self.pink(),
            Wave::Brown => self.brown(),
            Wave::Crackle => self.crackle(),
            Wave::Sine | Wave::Triangle => 0.0,
        }
    }
}

/// A filter that can be moved while it runs without a click (a state-variable filter in its trapezoidal form: it is stable at any frequency under the Nyquist, and a sweep does not make it ring).
#[derive(Clone, Debug, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    fn tuned(hz: f32, q: f32) -> Svf {
        let mut filter = Svf::default();
        filter.tune(hz, q);
        filter
    }
    fn tune(&mut self, hz: f32, q: f32) {
        let hz = if hz.is_finite() { hz.clamp(20.0, RATE as f32 * 0.45) } else { 1000.0 };
        let g = (PI * hz / RATE as f32).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    fn run(&mut self, x: f32, pass: Pass) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match pass {
            Pass::Low => v2,
            // A band with the same strength at its centre whatever its width.
            Pass::Band => self.k * v1,
            Pass::High => x - self.k * v1 - v2,
        }
    }
}

/// How sharp each kind of filter is: a band is as wide as it is high (Q 1), a low or a high pass has no bump at its corner.
fn q_of(pass: Pass) -> f32 {
    match pass {
        Pass::Band => 1.0,
        Pass::Low | Pass::High => std::f32::consts::FRAC_1_SQRT_2,
    }
}

// ---- voices ------------------------------------------------------------------------------------------------------

/// The level of an event `t` seconds into its life: it rises over `attack` and falls over `release` as a struck thing does (quickly at first and then slowly), and is nothing at both ends.
fn envelope(t: f32, attack: f32, release: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    if t < attack {
        return if attack > 0.0 { t / attack } else { 1.0 };
    }
    let along = ((t - attack) / release.max(0.001)).clamp(0.0, 1.0);
    (1.0 - along) * (-4.5 * along).exp()
}

/// How far a swell has come at `t` seconds: 1 at the top, `1 - depth` at the bottom.
fn swell(t: f32, tremolo: Option<Tremolo>) -> f32 {
    match tremolo {
        Some(Tremolo { hz, depth }) => 1.0 - depth.clamp(0.0, 1.0) * 0.5 * (1.0 - (TAU * hz * t).cos()),
        None => 1.0,
    }
}

/// Where a sweeping filter stands `along` its way (0 to 1): the frequency it begins at to the one it goes to, by ratio, as the ear hears pitch.
fn swept(filter: Filter, along: f32) -> f32 {
    let along = if along.is_finite() { along.clamp(0.0, 1.0) } else { 0.0 };
    match filter.to {
        Some(to) if filter.hz > 0.0 && to > 0.0 => filter.hz * (to / filter.hz).powf(along),
        _ => filter.hz,
    }
}

/// A tone or a noise through the filter and the shape of an event: adds the event of one note (or none, for noise) of `layer`, from sample `from` on, to `out`.
fn add_event(out: &mut [f32], from: usize, layer: &Layer, hz: f32, noise: &mut Noise) {
    let count = (layer.life() * RATE as f32).ceil() as usize + 1;
    let mut filter = layer.filter.map(|filter| Svf::tuned(filter.hz, q_of(filter.pass)));
    let mut phase = noise.unit();
    // A crackle of an event as short as a grain must have one: the first lands at the top of the event's shape, whatever the chance gave.
    let first_grain = (layer.attack * RATE as f32) as usize;
    for step in 0..count {
        let Some(slot) = out.get_mut(from + step) else { break };
        let t = step as f32 / RATE as f32;
        let along = (t / layer.life()).clamp(0.0, 1.0);
        let level = envelope(t, layer.attack, layer.release);
        let mut sample = if layer.wave.is_tone() {
            let pitch = hz * 2f32.powf(layer.glide * along / 12.0);
            phase = (phase + pitch / RATE as f32).fract();
            match layer.wave {
                Wave::Triangle => 2.0 * (2.0 * (phase - (phase + 0.5).floor()).abs()) - 1.0,
                _ => (TAU * phase).sin(),
            }
        } else {
            let grain = noise.of(layer.wave);
            if layer.wave == Wave::Crackle && step == first_grain { grain.signum() * grain.abs().max(0.6) } else { grain }
        };
        if let (Some(state), Some(set)) = (filter.as_mut(), layer.filter) {
            if step % TUNE_EVERY == 0 {
                state.tune(swept(set, along), q_of(set.pass));
            }
            sample = state.run(sample, set.pass);
        }
        *slot += sample * level * layer.gain;
    }
}

/// A drone of `layer` for `count` samples: noise (or a tone) held at its level, swelling by its tremolo and with its filter going to its other frequency and back once in `period` seconds. The swell and the
/// filter move slowly, so they are worked out once in `TUNE_EVERY` samples and held between.
fn drone(layer: &Layer, count: usize, period: f32, noise: &mut Noise) -> Vec<f32> {
    let mut out = vec![0.0; count];
    let mut filter = layer.filter.map(|filter| Svf::tuned(filter.hz, q_of(filter.pass)));
    let mut phase = noise.unit();
    let pitch = layer.notes.first().copied().unwrap_or(220.0);
    let mut level = 1.0;
    for (step, slot) in out.iter_mut().enumerate() {
        let t = step as f32 / RATE as f32;
        let tune = step % TUNE_EVERY == 0;
        if tune {
            level = swell(t, layer.tremolo);
        }
        let mut sample = if layer.wave.is_tone() {
            phase = (phase + pitch / RATE as f32).fract();
            (TAU * phase).sin()
        } else {
            noise.of(layer.wave)
        };
        if let (Some(state), Some(set)) = (filter.as_mut(), layer.filter) {
            if tune {
                let round = 0.5 * (1.0 - (TAU * t / period).cos());
                state.tune(swept(set, round), q_of(set.pass));
            }
            sample = state.run(sample, set.pass);
        }
        *slot = sample * level * layer.gain;
    }
    out
}

// ---- the reverb ----------------------------------------------------------------------------------------------------

/// A room made of parallel combs and series allpasses (the arrangement of Schroeder's, with the delays of Freeverb's, which are not multiples of one another so that the tail has no pitch).
struct Room {
    combs: Vec<Comb>,
    allpasses: Vec<Allpass>,
    /// What each comb is given of the input, so that the tail has as much strength as what made it.
    send: f32,
}

struct Comb {
    line: Vec<f32>,
    at: usize,
    feedback: f32,
    damp: f32,
    last: f32,
}

struct Allpass {
    line: Vec<f32>,
    at: usize,
}

/// The delays at 44.1 kHz, in samples.
const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];

impl Room {
    /// A room that rings the longer the more `amount` (0 to 1) of reverb is asked for.
    fn new(amount: f32) -> Room {
        let scale = RATE as f32 / 44_100.0;
        let feedback = 0.74 + 0.2 * amount.clamp(0.0, 1.0);
        Room {
            combs: COMBS.iter().map(|delay| Comb { line: vec![0.0; ((*delay as f32 * scale) as usize).max(1)], at: 0, feedback, damp: 0.25, last: 0.0 }).collect(),
            allpasses: ALLPASSES.iter().map(|delay| Allpass { line: vec![0.0; ((*delay as f32 * scale) as usize).max(1)], at: 0 }).collect(),
            send: ((1.0 - feedback * feedback) / COMBS.len() as f32).sqrt(),
        }
    }
    fn run(&mut self, input: f32) -> f32 {
        let fed = input * self.send;
        let mut wet = 0.0;
        for comb in &mut self.combs {
            let out = comb.line[comb.at];
            comb.last = out * (1.0 - comb.damp) + comb.last * comb.damp;
            comb.line[comb.at] = fed + comb.last * comb.feedback;
            comb.at = (comb.at + 1) % comb.line.len();
            wet += out;
        }
        for pass in &mut self.allpasses {
            let held = pass.line[pass.at];
            let out = held - wet;
            pass.line[pass.at] = wet + held * 0.5;
            pass.at = (pass.at + 1) % pass.line.len();
            wet = out;
        }
        wet
    }
}

/// `dry` with a reverb of `amount` added as a send, and room for the tail to ring out (`TAIL` seconds longer), ending in nothing.
fn with_reverb(mut dry: Vec<f32>, amount: f32) -> Vec<f32> {
    if amount <= 0.0 {
        return dry;
    }
    let sounded = dry.len();
    dry.resize(sounded + (TAIL * RATE as f32) as usize, 0.0);
    let mut room = Room::new(amount);
    for sample in &mut dry {
        let wet = room.run(*sample);
        *sample += amount * wet;
    }
    let fade = ((FADE_OUT * RATE as f32) as usize).min(dry.len());
    let from = dry.len() - fade;
    for (at, sample) in dry[from..].iter_mut().enumerate() {
        *sample *= 1.0 - (at + 1) as f32 / fade as f32;
    }
    dry
}

// ---- making a sound ------------------------------------------------------------------------------------------------

/// The pitches that an event of `layer` plays, each with when it starts (seconds): a chord, a run, or the one note that a press at `at` (0 to 1 across the window) picked.
fn plan(layer: &Layer, at: f32) -> Vec<(f32, f32)> {
    match layer.play {
        _ if layer.notes.is_empty() => vec![(0.0, 0.0)],
        Play::Together => layer.notes.iter().filter(|hz| **hz > 0.0).map(|hz| (0.0, *hz)).collect(),
        Play::Then(step) => layer.notes.iter().enumerate().filter(|(_, hz)| **hz > 0.0).map(|(index, hz)| (index as f32 * step, *hz)).collect(),
        Play::Pick => {
            let at = if at.is_finite() { at.clamp(0.0, 1.0) } else { 0.5 };
            let index = ((at * layer.notes.len() as f32) as usize).min(layer.notes.len() - 1);
            vec![(0.0, layer.notes[index])]
        }
    }
}

/// How long a cue lasts before its reverb, in seconds.
fn length_of(cue: &Cue, at: f32) -> f32 {
    cue.layers.iter().flat_map(|layer| plan(layer, at).into_iter().map(move |(start, _)| start + layer.life())).fold(0.0, f32::max)
}

/// The samples of a cue, before the level is set: every layer's events laid in a buffer, and the reverb after. A press at `at` (0 to 1 across the window) picks the notes of a `Pick` layer. The same
/// `seed` makes the same noise.
pub fn render_cue(cue: &Cue, at: f32, seed: u32) -> Vec<f32> {
    let mut mix = vec![0.0; (length_of(cue, at) * RATE as f32).ceil() as usize + 2];
    for (index, layer) in cue.layers.iter().enumerate() {
        let mut noise = Noise::new(seed.wrapping_add(index as u32 * 7919));
        for (start, hz) in plan(layer, at) {
            add_event(&mut mix, (start * RATE as f32) as usize, layer, hz, &mut noise);
        }
    }
    with_reverb(mix, cue.reverb)
}

/// The samples of one event of the ambience's layer `layer` playing its note number `note`: what comes now and then, with the ambience's reverb.
pub fn render_event(ambience: &Cue, layer: usize, note: usize, seed: u32) -> Vec<f32> {
    let Some(layer) = ambience.layers.get(layer) else { return Vec::new() };
    let hz = layer.notes.get(note).copied().unwrap_or(0.0);
    let mut mix = vec![0.0; (layer.life() * RATE as f32).ceil() as usize + 2];
    add_event(&mut mix, 0, layer, hz, &mut Noise::new(seed));
    with_reverb(mix, ambience.reverb)
}

/// The loop of an ambience: its drones for `LOOP_SECONDS`, whose end is blended into its beginning so that the sound goes round with no seam. The swells and the sweeps come round in exactly this long, so
/// what is blended are two stretches of noise with the same shape.
pub fn render_loop(ambience: &Cue, seed: u32) -> Vec<f32> {
    render_loop_of(ambience, seed, LOOP_SECONDS)
}

/// The same for a loop of `seconds` (a test's short one).
fn render_loop_of(ambience: &Cue, seed: u32, seconds: f32) -> Vec<f32> {
    let length = (seconds * RATE as f32) as usize;
    let seam = ((SEAM * RATE as f32) as usize).min(length / 4);
    let mut mix = vec![0.0; length + seam];
    for (index, layer) in ambience.layers.iter().filter(|layer| layer.drone).enumerate() {
        let mut noise = Noise::new(seed.wrapping_add(index as u32 * 104_729));
        for (slot, sample) in mix.iter_mut().zip(drone(layer, length + seam, seconds, &mut noise)) {
            *slot += sample;
        }
    }
    let mut out = mix[..length].to_vec();
    for (step, slot) in out.iter_mut().take(seam).enumerate() {
        // Equal power: the two stretches are not alike, so the sum of their squares, and not of themselves, stays level.
        let along = (step as f32 + 0.5) / seam as f32 * (PI / 2.0);
        *slot = mix[step] * along.sin() + mix[length + step] * along.cos();
    }
    out
}

/// How loud the loudest of `samples` is, 0 to beyond 1.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most, sample| most.max(sample.abs()))
}

/// The samples at `level` as a speaker takes them: a number that is not a number is silence, and nothing goes past the edge.
pub fn to_pcm(samples: &[f32], level: f32) -> Vec<i16> {
    samples
        .iter()
        .map(|sample| {
            let value = if sample.is_finite() { sample * level } else { 0.0 };
            (value.clamp(-0.99, 0.99) * f32::from(i16::MAX)) as i16
        })
        .collect()
}

/// The letters R I F F that open a WAV file and W A V E that name its kind, written as the numbers of their letters: they are marks of the format and no word
/// of the window, and a text in capitals would be taken for one.
const RIFF: [u8; 4] = 0x5249_4646_u32.to_be_bytes();
const WAVE: [u8; 4] = 0x5741_5645_u32.to_be_bytes();

/// The bytes of a mono WAV file of 16-bit samples at `RATE`, which the system's own sound service plays from memory.
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let data = (pcm.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + pcm.len() * 2);
    bytes.extend_from_slice(&RIFF);
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(&WAVE);
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in pcm {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
#[path = "scene_sound_synth_tests.rs"]
mod tests;
