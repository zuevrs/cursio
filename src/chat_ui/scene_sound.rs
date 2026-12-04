//! A scene's sound in the Thread: when it plays, and what is asked of the speaker.
//!
//! Koi Pond and Falling Sound have a sound (`tables`), made from numbers by `synth` into a `Kit`, and it is OFF until the person turns it on with the speaker in the head of the Thread (`prefs`; the choice,
//! the volume and whether the steady sound plays at all are kept for every Thread). Where it is on:
//! - the AMBIENCE (the drones of the scene, which go round, and an event now and then at random: a drip, a slide of sand) plays only while the Thread's room shows the scene in a window that is in front with the
//!   keyboard in this Thread, and stops while a permission or a question waits for the person; one Thread at a time has it, the one that was last in use;
//! - the CUES mark a message sent, a finished turn, the agent waiting on the person and a turn that ended in an error, and in the sand each tool call as one grain; they are found in what is NEW in the
//!   Thread's items between two frames, so a history that is loaded or a Thread that is opened is silent, and a burst of work is not a burst of sounds;
//! - a PRESS on the backdrop sounds when it is short, as it is let go, and by where it landed from the window's left edge to its right; a long press or a drag sounds nothing (`scene_answer::Touches`).
//!
//! `Voice` is the Thread's side: from what it is told of a frame it says what is to be asked of the speaker (`Action`), and holds nothing of a window, so every rule of it is held by a test with no window.
//! `Stage` is the one place that knows what plays, for the whole program: a speaker has one ambience, whichever Thread asks it, and a Thread that goes away, or has not been heard of for a few seconds
//! (the window was hidden and stopped drawing), has its ambience ended.

use crate::chat::{How, Item};
use kit::Kit;
use prefs::Prefs;
use speaker::Out;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use synth::Moment;

#[path = "scene_sound_kit.rs"]
pub mod kit;
#[path = "scene_sound_prefs.rs"]
pub mod prefs;
#[path = "scene_sound_speaker.rs"]
pub mod speaker;
#[path = "scene_sound_synth.rs"]
pub mod synth;
#[path = "scene_sound_tables.rs"]
pub mod tables;

/// The name of the program that draws `scene`, when it is one that has a sound.
pub fn program_of(scene: &crate::plugin_scenes::SceneData) -> Option<&'static str> {
    scene.shader.as_deref().and_then(tables::program_named)
}

// ---- what is new ---------------------------------------------------------------------------------------------------

/// How many of the Thread's items there were at the last frame, so that a frame finds what came since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    len: usize,
}

/// The most items that may come between two frames and still be what a conversation does: more than this is a history that was loaded, and is not sounded.
const MOST_NEW: usize = 24;

/// The most grains of tool calls that one frame sounds.
const MOST_GRAINS: usize = 3;

/// The moments in the items that came since `seen`, which is moved on to now. The first look at a Thread has nothing new, and neither has a list that is shorter than it was (a history cut) or one that came all
/// at once. Each kind of moment is told once for a frame but the tool calls, which are a grain each.
pub fn moments(seen: &mut Option<Seen>, items: &[Item]) -> Vec<Moment> {
    let len = items.len();
    let Some(before) = seen.replace(Seen { len }) else { return Vec::new() };
    if len <= before.len || len - before.len > MOST_NEW {
        return Vec::new();
    }
    let mut told = Vec::new();
    let mut grains = 0;
    let once = |told: &mut Vec<Moment>, moment: Moment| {
        if !told.contains(&moment) {
            told.push(moment);
        }
    };
    for item in &items[before.len..] {
        match item {
            Item::User { .. } => once(&mut told, Moment::Send),
            Item::Tool(_) if grains < MOST_GRAINS => {
                grains += 1;
                told.push(Moment::Tool);
            }
            Item::Ask(ask) if ask.answer.is_none() => once(&mut told, Moment::Ask),
            Item::Footer { how: How::Fine, .. } => once(&mut told, Moment::Done),
            Item::Footer { how: How::Failed, .. } => once(&mut told, Moment::Error),
            // The agent's own record of a failure; one that is only a warning lets the turn go on, and is not a sound.
            Item::Failure(failure) if failure.error => once(&mut told, Moment::Error),
            _ => {}
        }
    }
    told
}

// ---- the Thread's side ---------------------------------------------------------------------------------------------

/// What a frame of the Thread tells the voice.
pub struct Heard<'a> {
    /// The program of the scene that the room shows and that has a sound; none where the scene has none or there is no scene.
    pub program: Option<&'static str>,
    /// Whether the person is here: the room shows the scene, the window is in front and the keyboard is in this Thread.
    pub here: bool,
    /// Whether a permission or a question waits for the person.
    pub waiting: bool,
    pub items: &'a [Item],
    /// The short presses since the last frame, each where it landed across the room (0 to 1).
    pub taps: &'a [f32],
    /// Whether the ambience that plays is this Thread's, with this scene's sound.
    pub playing: bool,
    /// The events that the scene's ambience makes now and then, with how many takes each has.
    pub events: &'a [Chance],
    pub prefs: Prefs,
    /// Seconds on the program's clock (`now`).
    pub now: f64,
}

/// One kind of event of an ambience: its layer in the sound, how many a second at random, and how many takes it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chance {
    pub layer: usize,
    pub per_second: f32,
    pub takes: usize,
}

/// What the speaker is asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Cue { moment: Moment, at: f32 },
    /// Begins the ambience (asked again each frame while it is wanted and is not playing, which is how a sound that is still being made is waited for).
    StartLoop,
    /// Ends it: faded where the scene is still seen, at once where it is not.
    StopLoop { fade: bool },
    Event { layer: usize, take: usize },
}

/// The least seconds between two of the same moment, so that work that comes in a rush is a few sounds, and a press held down and let go again and again is not a roll.
fn spacing(moment: Moment) -> f64 {
    match moment {
        Moment::Tool => 0.12,
        Moment::Click => 0.1,
        _ => 0.25,
    }
}

/// The least and the most seconds between two events of one kind: a slide of sand is never on the heels of another, and none waits for ever.
const LEAST_BETWEEN: f64 = 2.0;
const MOST_BETWEEN: f64 = 90.0;

/// A Thread's voice: what it has seen of the Thread's items, and when each event of the ambience is next due.
pub struct Voice {
    id: u64,
    seen: Option<Seen>,
    due: Vec<(usize, f64)>,
    dice: u32,
    last: Vec<(Moment, f64)>,
    /// A timer that ends the ambience of a Thread that has stopped being drawn (`watch`); it is let go of when the ambience ends.
    watchdog: Option<gpui_kit::Task<()>>,
}

static VOICES: AtomicU64 = AtomicU64::new(1);

impl Default for Voice {
    fn default() -> Voice {
        let id = VOICES.fetch_add(1, Ordering::Relaxed);
        Voice { id, seen: None, due: Vec::new(), dice: (id as u32).wrapping_mul(2_246_822_519) | 1, last: Vec::new(), watchdog: None }
    }
}

impl Voice {
    /// What is to be asked of the speaker for a frame.
    pub fn step(&mut self, heard: &Heard) -> Vec<Action> {
        // The items are looked at in every frame, so that what came while the person was not here is not told when they come back.
        let new = moments(&mut self.seen, heard.items);
        // A speaker that was turned off is silent at once; a person who has gone elsewhere (another pane, a window behind) is let go of with a fade.
        if heard.program.is_none() || !heard.prefs.on {
            self.due.clear();
            return if heard.playing { vec![Action::StopLoop { fade: false }] } else { Vec::new() };
        }
        if !heard.here {
            self.due.clear();
            return if heard.playing { vec![Action::StopLoop { fade: true }] } else { Vec::new() };
        }
        let mut actions = Vec::new();
        for moment in new {
            if self.spaced(moment, heard.now) {
                actions.push(Action::Cue { moment, at: 0.5 });
            }
        }
        // A press sounds the place where it landed.
        for at in heard.taps {
            if self.spaced(Moment::Click, heard.now) {
                actions.push(Action::Cue { moment: Moment::Click, at: *at });
            }
        }
        let wanted = heard.prefs.ambience && !heard.waiting;
        if wanted && !heard.playing {
            actions.push(Action::StartLoop);
            self.due.clear();
        } else if !wanted && heard.playing {
            actions.push(Action::StopLoop { fade: true });
            self.due.clear();
        } else if wanted {
            self.events(heard, &mut actions);
        }
        actions
    }

    /// Whether `moment` may sound at `now`: a long enough time has gone since it last did. It is counted as sounded.
    fn spaced(&mut self, moment: Moment, now: f64) -> bool {
        match self.last.iter_mut().find(|(was, _)| *was == moment) {
            Some((_, at)) if now - *at < spacing(moment) => false,
            Some((_, at)) => {
                *at = now;
                true
            }
            None => {
                self.last.push((moment, now));
                true
            }
        }
    }

    /// The events of the ambience that are due, and the next time of each: an event is at random, so it comes after a time that is drawn (about as many a second as the sound says), and two are not alike.
    fn events(&mut self, heard: &Heard, actions: &mut Vec<Action>) {
        for chance in heard.events {
            if chance.per_second <= 0.0 || chance.takes == 0 {
                continue;
            }
            match self.due.iter().position(|(layer, _)| *layer == chance.layer) {
                None => {
                    let at = heard.now + self.between(chance.per_second);
                    self.due.push((chance.layer, at));
                }
                Some(index) if self.due[index].1 <= heard.now => {
                    let take = (self.unit() * chance.takes as f32) as usize % chance.takes;
                    actions.push(Action::Event { layer: chance.layer, take });
                    self.due[index].1 = heard.now + self.between(chance.per_second);
                }
                Some(_) => {}
            }
        }
    }

    /// Seconds to the next event of a kind that comes `per_second` times a second at random.
    fn between(&mut self, per_second: f32) -> f64 {
        let draw = f64::from(-(1.0 - self.unit()).max(1e-6).ln() / per_second);
        draw.clamp(LEAST_BETWEEN, MOST_BETWEEN)
    }

    fn unit(&mut self) -> f32 {
        let mut x = self.dice.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// The Thread wears a scene with no sound now: what it had seen and what was due is not true of the next time it wears one, so that the items that come in between are not told as news.
    pub fn forget(&mut self) {
        self.seen = None;
        self.due.clear();
        self.watchdog = None;
    }

    /// Whether this voice has nothing to do and nothing playing: a Thread with no sound scene asks nothing of the frame beyond this.
    pub fn is_idle(&self) -> bool {
        self.due.is_empty() && self.watchdog.is_none()
    }

    pub fn set_watchdog(&mut self, task: Option<gpui_kit::Task<()>>) {
        self.watchdog = task;
    }

    pub fn has_watchdog(&self) -> bool {
        self.watchdog.is_some()
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        let id = self.id;
        let _ = STAGE.try_with(|stage| {
            if let Ok(mut stage) = stage.try_borrow_mut() {
                stage.end(id, false);
            }
        });
    }
}

// ---- the program's side --------------------------------------------------------------------------------------------

/// How long the ambience takes to come up and to go down, in seconds, and how long it may go on without its Thread being drawn (the window hidden, a Thread that is gone but for a task).
pub const FADE: f32 = 0.4;
pub const STALE: f64 = 2.5;

/// The sounds that are made, by program: made once for the program on a thread of its own, and then held.
static KITS: Mutex<Vec<Made>> = Mutex::new(Vec::new());

/// A program's name with its kit once that is made, none while it is being made.
type Made = (&'static str, Option<Arc<Kit>>);

/// The kit of `program` if it is made. The first ask starts making it away from the window's thread and says none; it is asked again each frame while it is wanted.
fn made(program: &'static str) -> Option<Arc<Kit>> {
    let mut kits = KITS.lock().ok()?;
    if let Some((_, slot)) = kits.iter().find(|(name, _)| *name == program) {
        return slot.clone();
    }
    kits.push((program, None));
    #[cfg(not(test))]
    {
        let _ = std::thread::Builder::new().name("scene-sound".to_string()).spawn(move || {
            let Some(sound) = tables::of_program(program) else { return };
            let kit = Arc::new(Kit::build(sound));
            if let Ok(mut kits) = KITS.lock()
                && let Some((_, slot)) = kits.iter_mut().find(|(name, _)| *name == program)
            {
                *slot = Some(kit);
            }
        });
    }
    None
}

/// The ambience that plays: whose it is, which scene's, how to change or end it, and how loud it stands and is going to.
struct Ambient {
    owner: u64,
    program: &'static str,
    handle: u64,
    level: f32,
    target: f32,
    ending: bool,
    beat: f64,
}

/// What plays, for the whole program.
pub struct Stage {
    out: Box<dyn Out>,
    kits: HashMap<&'static str, Arc<Kit>>,
    ambient: Option<Ambient>,
    ticked: Option<f64>,
}

std::thread_local! {
    static STAGE: RefCell<Stage> = RefCell::new(Stage::new(speaker::system()));
}

/// Seconds since the program first asked: the one clock that the voice and the stage count by.
pub fn now() -> f64 {
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    BEGAN.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// How loud a sound is played for a volume of the menu: the loudest cue is made to peak at `kit::LOUDEST`, and the speaker's own volume takes it from there, a quarter, a half or all.
pub fn level_of(prefs: Prefs) -> f32 {
    (prefs.volume.gain() / 2.0).clamp(0.0, 1.0)
}

impl Stage {
    pub fn new(out: Box<dyn Out>) -> Stage {
        Stage { out, kits: HashMap::new(), ambient: None, ticked: None }
    }

    fn kit(&mut self, program: &'static str) -> Option<Arc<Kit>> {
        if let Some(kit) = self.kits.get(program) {
            return Some(kit.clone());
        }
        let kit = made(program)?;
        self.kits.insert(program, kit.clone());
        Some(kit)
    }

    /// A kit that was made some other way (a test's small one).
    #[cfg(test)]
    pub fn hold(&mut self, program: &'static str, kit: Kit) {
        self.kits.insert(program, Arc::new(kit));
    }

    /// The events of `program`'s ambience, for the voice to count: none while the sound is still being made.
    pub fn chances(&mut self, program: &'static str) -> Vec<Chance> {
        self.kit(program).map(|kit| kit.events.iter().map(|event| Chance { layer: event.layer, per_second: event.per_second, takes: event.takes.len() }).collect()).unwrap_or_default()
    }

    /// Whether the ambience that plays is `owner`'s, and of `program`'s sound.
    pub fn plays(&self, owner: u64, program: &'static str) -> bool {
        self.ambient.as_ref().is_some_and(|ambient| ambient.owner == owner && ambient.program == program && !ambient.ending)
    }

    /// Does what the voice asked for a frame of the Thread `owner`, with the speaker at `volume`. A Thread's ask is a sign that it is still drawn.
    pub fn apply(&mut self, owner: u64, program: Option<&'static str>, actions: &[Action], volume: f32, now: f64) {
        if let Some(ambient) = self.ambient.as_mut().filter(|ambient| ambient.owner == owner) {
            ambient.beat = now;
            if !ambient.ending {
                ambient.target = volume;
            }
        }
        for action in actions {
            match (action, program) {
                (Action::Cue { moment, at }, Some(program)) => {
                    if let Some(wav) = self.kit(program).and_then(|kit| kit.cue(*moment, *at).cloned()) {
                        self.out.play(&wav, volume);
                    }
                }
                (Action::Event { layer, take }, Some(program)) => {
                    let wav = self.kit(program).and_then(|kit| kit.events.iter().find(|event| event.layer == *layer).and_then(|event| event.takes.get(*take).cloned()));
                    if let Some(wav) = wav {
                        self.out.play(&wav, volume);
                    }
                }
                (Action::StartLoop, Some(program)) => self.begin(owner, program, volume, now),
                (Action::StopLoop { fade }, _) => self.end(owner, *fade),
                _ => {}
            }
        }
        self.tick(now);
    }

    /// Begins the ambience of `program` for `owner`, if its sound is made: the one that played before, whoever's it was, is ended first, and this one comes up from nothing.
    fn begin(&mut self, owner: u64, program: &'static str, volume: f32, now: f64) {
        if self.plays(owner, program) {
            return;
        }
        let Some(kit) = self.kit(program) else { return };
        if let Some(old) = self.ambient.take() {
            self.out.end_loop(old.handle);
        }
        if let Some(handle) = self.out.begin_loop(&kit.looped, 0.0) {
            self.ambient = Some(Ambient { owner, program, handle, level: 0.0, target: volume, ending: false, beat: now });
        }
    }

    /// Ends `owner`'s ambience, if it has one: faded out over `FADE` seconds, or at once.
    pub fn end(&mut self, owner: u64, fade: bool) {
        let Some(ambient) = self.ambient.as_mut().filter(|ambient| ambient.owner == owner) else { return };
        if fade && ambient.level > 0.0 {
            ambient.target = 0.0;
            ambient.ending = true;
        } else if let Some(old) = self.ambient.take() {
            self.out.end_loop(old.handle);
        }
    }

    /// Moves the volume of the ambience on to `now`: up and down by the whole of the speaker's range in `FADE` seconds.
    pub fn tick(&mut self, now: f64) {
        let dt = self.ticked.replace(now).map_or(0.0, |before| (now - before).clamp(0.0, 0.25)) as f32;
        let Some(ambient) = self.ambient.as_mut() else { return };
        let step = dt / FADE;
        let level = if ambient.target > ambient.level { (ambient.level + step).min(ambient.target) } else { (ambient.level - step).max(ambient.target) };
        if (level - ambient.level).abs() > f32::EPSILON {
            ambient.level = level;
            self.out.set_volume(ambient.handle, level);
        }
        if ambient.ending && ambient.level <= 0.0
            && let Some(old) = self.ambient.take()
        {
            self.out.end_loop(old.handle);
        }
    }

    /// Whether `owner` has an ambience in the speaker, playing or going down.
    pub fn holds(&self, owner: u64) -> bool {
        self.ambient.as_ref().is_some_and(|ambient| ambient.owner == owner)
    }

    /// Whether the ambience of `owner` is still wanted by a Thread that is drawn: where its Thread has not been heard from for `STALE` seconds, it is ended and this says no.
    pub fn alive(&mut self, owner: u64, now: f64) -> bool {
        match &self.ambient {
            Some(ambient) if ambient.owner == owner => {
                if now - ambient.beat > STALE {
                    self.end(owner, false);
                    false
                } else {
                    true
                }
            }
            _ => false,
        }
    }

}

/// Runs `with` on the program's stage (the window's thread has one).
pub fn on_stage<T>(with: impl FnOnce(&mut Stage) -> T) -> Option<T> {
    STAGE.try_with(|stage| stage.try_borrow_mut().ok().map(|mut stage| with(&mut stage))).ok().flatten()
}

/// Puts `stage` in place of the program's own, for a test that holds the other end of its recorder.
#[cfg(test)]
pub fn install(stage: Stage) {
    STAGE.with(|held| *held.borrow_mut() = stage);
}

/// The sign of the speaker in the head of a Thread: what its button shows and does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub on: bool,
}

/// The state of the speaker for a scene: none where the scene has no sound, or this build has no speaker to reach.
pub fn speaker_for(scene: &crate::plugin_scenes::SceneData) -> Option<Speaker> {
    (speaker::available() && program_of(scene).is_some()).then(|| Speaker { on: prefs::get().on })
}

/// What a press on the speaker does: turns the sound on or off, and keeps the choice. Turning it on is told by the sound of a press itself, so that the person hears what they chose.
pub fn toggle() -> Prefs {
    prefs::change(|prefs| prefs.on = !prefs.on)
}

/// The volume after this one, round to the quietest.
pub fn next_volume(now: crate::config::SoundVolume) -> crate::config::SoundVolume {
    use crate::config::SoundVolume::{Loud, Normal, Quiet};
    match now {
        Quiet => Normal,
        Normal => Loud,
        Loud => Quiet,
    }
}

#[cfg(test)]
#[path = "scene_sound_taps_tests.rs"]
mod taps_tests;
#[cfg(test)]
#[path = "scene_sound_tests.rs"]
mod tests;
