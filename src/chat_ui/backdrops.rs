//! The backgrounds of an empty Thread besides the field of letters: the plain ground, and the LIST that holds the two of the window's own (`LIST`: for each its key in the file, its name in the card
//! and how it is drawn), so that the card is made from the list. The three small pictures that the window drew itself (Aurora, Dot grid and Dusk) are gone: the card offers the set that Claude Code Desktop
//! offers and nothing else, and a file that still says one of the three words reads as the field of letters, with no fault (`config::ThreadBackground::from_word`).
//!
//! A scene that a plugin gives is one entry more (b2695, data only, `plugin_scenes`): its key is `plugin-id/scene-id`, an owned string, and it is drawn from DATA (`Draw::Scene`), not by a
//! function of ours. The scenes of the plugins that are on are a runtime registry that the window fills from its own plugin folder (`set_scenes`); `all` is the two and then the registry, and
//! `of` finds a key LATE, when the Thread is drawn: a key that finds nothing (its plugin is off or gone) draws the first entry, the field of letters, and the setting keeps the key as it
//! was written (`config::ThreadBackground`), so that the choice is there again when the plugin is. The pictures of a scene are painted by `scene_paint`, one painter for all of them: the layers
//! with their depth, a spring on the pointer, and a veil that keeps the words legible (`bearable`: the most of a picture under which the text, the dim and the faint words still read what the look lint
//! asks of them, at the place where it is strongest).
//!
//! WHERE THEY STAND (A1145: a scene that left with the first message was seen on the start screen only). The field of letters is the first screen's own mark and keeps its rule: it is the
//! EMPTY Thread's, and the first message dissolves it. A plugin's scene stands behind the Thread whatever is in it (`Stands::BehindThread`, `calm_of`): the first message does not dissolve it,
//! the conversation stands over it under a stronger veil (`CONVERSATION_SHARE` of what the empty room shows, reached over `CALM_SECONDS`), so the words read at least as well as in the empty room;
//! a state that covers the Thread, or a sheet over the pane, takes it away as it takes the room's. A scene's own motion goes on
//! behind a conversation as it does in the empty room (`scene_paint::clock_runs`: the window in front and the keyboard here, the agent at work or not); one that stood still from the first message on was the
//! second complaint of the owner about it (A1212).
//!
//! THE CLOCK is the field's (`rhythm`): a scene comes over 0.4 s, is dissolved over 0.4 s when the Thread stops having a room for it, moves only while the window is in front and this pane has the
//! keyboard, rests after twenty seconds without a key, the pointer or a scroll, and takes `widgets::moves()` first: a window that asked for less motion and a scripted run draw the still picture.

use super::glyph_field::engine::Moment;
use super::glyph_field::rhythm::Shown;
use super::process_slot::Slot;
use super::{ChatView, pane};
use crate::config::ThreadBackground;
use crate::design::continuous::Radii;
use crate::plugin_scenes::SceneData;
use crate::probe;
use crate::theme::{FAINT_LEAST, Theme, contrast, over};
use gpui_kit::{Context, Hsla, SharedString};
use std::borrow::{Borrow, Cow};
use std::sync::Arc;
use std::time::Instant;

/// The scene that one Thread chose for itself, kept by the Thread's id (`This Thread` of the card).
#[path = "thread_scene.rs"]
pub mod thread_scene;

/// The name that a scripted run knows the picture's box by (`probe`): it is there while a background of the list that draws is on the screen, and gone in the very frame that it is not.
pub const MARK: &str = "chat-backdrop";

/// How a background is drawn. New ways go at the END.
#[derive(Clone)]
pub enum Draw {
    /// The field of letters: its own ground, letters and rings (`glyph_field`).
    Field,
    /// Nothing: the plain ground.
    Nothing,
    /// A scene that a plugin gives (b2695): layers of pictures as DATA that the window draws itself, never a function of the plugin's (`scene_paint`, b2699). What was read of the scene is told by the
    /// dump that scripts read (`SettingsView::describe`).
    Scene(Arc<SceneData>),
}

/// What an entry of the list is called in the row of Settings.
#[derive(Clone)]
pub enum Name {
    /// One of the window's own words: it is asked for through `tr!`, so a window in another language says it in that language.
    Own(&'static str),
    /// A plugin's own words, shown as they are: it wrote them, and the window has no row of a table for them.
    Plugin(String),
}

/// One background of the list: what the row of Settings is made of, and what a plugin's scene is made of too.
#[derive(Clone)]
pub struct Backdrop {
    /// The word of the file for it (`thread_background = "off"`) or, for a plugin's scene, its key (`plugin-id/scene-id`): the key of the entry, and the one thing that tells two entries apart.
    pub key: Cow<'static, str>,
    /// What the row of Settings calls it.
    pub name: Name,
    /// How it is drawn.
    pub draw: Draw,
}

impl Backdrop {
    /// The entry of a scene that a plugin gives.
    fn of_scene(scene: &Arc<SceneData>) -> Backdrop {
        Backdrop { key: Cow::Owned(scene.key()), name: Name::Plugin(scene.name.clone()), draw: Draw::Scene(scene.clone()) }
    }

    /// The setting that picks it: the key as the file says it.
    pub fn setting(&self) -> ThreadBackground {
        ThreadBackground::from_word(&self.key).unwrap_or_default()
    }

    /// The words the row of Settings shows for it, in the language of the window where they are the window's own.
    pub fn label(&self) -> SharedString {
        match &self.name {
            Name::Own(words) => SharedString::from(tr!(*words)),
            Name::Plugin(words) => SharedString::from(words.clone()),
        }
    }
}

/// The backgrounds that are Cursio's own, in the order the card has them: the field of glyphs (the one a file that says nothing gets) and the plain ground. Both are what Claude's card calls `No theme`:
/// no scene stands behind the Thread.
pub static LIST: [Backdrop; 2] = [
    Backdrop { key: Cow::Borrowed("glyphs"), name: Name::Own(tr_const!("Glyphs")), draw: Draw::Field },
    Backdrop { key: Cow::Borrowed("off"), name: Name::Own(tr_const!("Plain")), draw: Draw::Nothing },
];

/// The scenes of the plugins that are on, as the window last read them from its own plugin folder (`set_scenes`): the one registry the list is made longer by. A test has one for each thread, as
/// the setting has (`glyph_field::set_background`). It holds data and no handle of a window.
#[cfg(not(test))]
static SCENES: Slot<Vec<Arc<SceneData>>> = Slot::new(Vec::new());

#[cfg(test)]
std::thread_local! {
    static SCENES: Slot<Vec<Arc<SceneData>>> = const { Slot::new(Vec::new()) };
}

/// Tells the list which scenes the plugins that are on give now, in the order the row lists them. The window does it when it starts and whenever the plugins or the file change.
pub fn set_scenes(scenes: Vec<Arc<SceneData>>) {
    #[cfg(not(test))]
    SCENES.set(scenes);
    #[cfg(test)]
    SCENES.with(|held| held.set(scenes));
}

/// The scenes the list holds now.
fn scenes() -> Vec<Arc<SceneData>> {
    #[cfg(not(test))]
    let held = SCENES.get();
    #[cfg(test)]
    let held = SCENES.with(Slot::get);
    held
}

/// The scenes of copies that are not on yet (`plugin_customize::trial`), as the window last read them: the card that chooses a background lists them beside the others, so that what an agent changed in a
/// copy is seen next to the original in the card that the person knows. They are DATA that no plugin that is on gave the list: a key finds one only while the card is pointing at exactly it
/// (`trial_scene`), so that no setting is ever drawn from a plugin that was not turned on, and choosing one is no choice (`is_trial`). A test has one for each thread, as the setting has.
#[cfg(not(test))]
static TRIALS: Slot<Vec<Arc<SceneData>>> = Slot::new(Vec::new());

#[cfg(test)]
std::thread_local! {
    static TRIALS: Slot<Vec<Arc<SceneData>>> = const { Slot::new(Vec::new()) };
}

/// Tells the list which scenes of copies that are not on yet there are to look at: the window does it when the card that chooses a background opens, and empties it when the card is put away.
pub fn set_trials(scenes: Vec<Arc<SceneData>>) {
    #[cfg(not(test))]
    TRIALS.set(scenes);
    #[cfg(test)]
    TRIALS.with(|held| held.set(scenes));
}

/// The scenes of copies that are to be looked at now.
fn trials() -> Vec<Arc<SceneData>> {
    #[cfg(not(test))]
    let held = TRIALS.get();
    #[cfg(test)]
    let held = TRIALS.with(Slot::get);
    held
}

/// Whether `key` is a scene of a copy that is not on: it is looked at in the card and never chosen. A scene that a plugin that is on gives is none, even where the list of copies still holds it (the copy was
/// turned on while the card stood open).
pub fn is_trial(key: &str) -> bool {
    trials().iter().any(|scene| scene.key() == key) && !scenes().iter().any(|scene| scene.key() == key)
}

/// The scene of a copy that the card is pointing at: found only while the preview is exactly it.
fn trial_scene(key: &str) -> Option<Arc<SceneData>> {
    preview().filter(|trying| trying.word() == key)?;
    trials().into_iter().find(|scene| scene.key() == key)
}

/// The scene that has this key, if a plugin that is on gives it, or if it is a scene of a copy that the card is pointing at.
fn scene(key: &str) -> Option<Arc<SceneData>> {
    let (plugin, id) = crate::plugin_scenes::parse_key(key)?;
    scenes().into_iter().find(|scene| scene.plugin == plugin && scene.id == id).or_else(|| trial_scene(key))
}

/// Every background of the list, in the order the row has them: the two of ours and then the scenes of the plugins that are on.
pub fn all() -> Vec<Backdrop> {
    let mut list = LIST.to_vec();
    list.extend(scenes().iter().map(Backdrop::of_scene));
    list
}

/// Every background of the list and then the scenes of copies that are not on yet: what the card that chooses the background lists. A scene that the list has already is not given twice.
pub fn all_for_card() -> Vec<Backdrop> {
    let mut list = all();
    let known: Vec<String> = list.iter().map(|entry| entry.key.to_string()).collect();
    list.extend(trials().iter().filter(|scene| !known.contains(&scene.key())).map(Backdrop::of_scene));
    list
}

/// What the row of Settings calls each entry of `list`, in the same order: its `label`, and where two entries would read alike (two plugins that give a scene of the same name, or a plugin's scene that is named
/// like one of ours) a plugin's scene, never one of ours, says which plugin it is from in brackets after its name (b2966). Where no two entries are alike every entry has its own label and nothing is added.
/// Two scenes of ONE plugin that have one name still read alike with the plugin said: each of those says its place among that plugin's scenes of the name too, after the plugin and a comma
/// (`name (plugin, 2)`, b3045); a plugin that has the name once is told by the plugin alone, as it was.
pub fn labels(list: &[Backdrop]) -> Vec<SharedString> {
    let plain: Vec<SharedString> = list.iter().map(Backdrop::label).collect();
    list.iter()
        .enumerate()
        .map(|(at, entry)| match &entry.draw {
            Draw::Scene(scene) if plain.iter().filter(|other| **other == plain[at]).count() > 1 => {
                let twins: Vec<usize> = list
                    .iter()
                    .enumerate()
                    .filter(|(other, twin)| plain[*other] == plain[at] && matches!(&twin.draw, Draw::Scene(twin) if twin.plugin == scene.plugin))
                    .map(|(other, _)| other)
                    .collect();
                if twins.len() > 1 {
                    let place = twins.iter().position(|other| *other == at).map_or(1, |place| place + 1);
                    SharedString::from(format!("{} ({}, {place})", plain[at], scene.plugin))
                } else {
                    SharedString::from(format!("{} ({})", plain[at], scene.plugin))
                }
            }
            _ => plain[at].clone(),
        })
        .collect()
}

/// The entry that has this key: one of ours, or a scene of a plugin that is on. None where the key names nothing the list holds now.
pub fn find(key: &str) -> Option<Backdrop> {
    LIST.iter().find(|entry| entry.key == key).cloned().or_else(|| scene(key).as_ref().map(Backdrop::of_scene))
}

/// The entry of a setting, found now: the entry of its key, and the first one (the field of letters) where the list has none (the plugin that gave the scene is off).
pub fn of(setting: impl Borrow<ThreadBackground>) -> Backdrop {
    find(setting.borrow().word()).unwrap_or_else(|| LIST[0].clone())
}

/// How the setting is drawn now: `of(setting).draw`, without making the entry's names for a frame.
pub fn drawing(setting: impl Borrow<ThreadBackground>) -> Draw {
    let key = setting.borrow().word();
    match LIST.iter().find(|entry| entry.key == key) {
        Some(entry) => entry.draw.clone(),
        None => scene(key).map_or_else(|| LIST[0].draw.clone(), Draw::Scene),
    }
}

/// The setting that the row of Settings shows chosen: the one that is DRAWN, which is the first entry where a scene's plugin is off. The setting itself is not changed by it: the file keeps
/// the key it has until the person picks another.
pub fn shown(setting: impl Borrow<ThreadBackground>) -> ThreadBackground {
    of(setting).setting()
}

/// What every background lies on: the ground of the Thread's pane in the look that is worn. The preview of a scene in Settings is made over it, so that a layer with see-through parts shows what it will show in the Thread.
pub fn ground(theme: &Theme) -> Hsla {
    pane(*theme)
}

// ---- what is worn ----------------------------------------------------------------------------------------------

/// What the card that chooses a background (`scene_card`) is on: every Thread wears it over what the setting says, and nothing is written. None while no card tries one. A test has one for each
/// thread, as the setting has (`glyph_field::set_background`).
#[cfg(not(test))]
static PREVIEW: Slot<Option<ThreadBackground>> = Slot::new(None);

#[cfg(test)]
std::thread_local! {
    static PREVIEW: Slot<Option<ThreadBackground>> = const { Slot::new(None) };
}

/// Tells the Threads what the card is on, or that it is on nothing (the card is put away and the setting stands again).
pub fn set_preview(setting: Option<ThreadBackground>) {
    #[cfg(not(test))]
    PREVIEW.set(setting);
    #[cfg(test)]
    PREVIEW.with(|slot| slot.set(setting));
}

/// What the card is on, if it is on one.
pub fn preview() -> Option<ThreadBackground> {
    #[cfg(not(test))]
    let held = PREVIEW.get();
    #[cfg(test)]
    let held = PREVIEW.with(Slot::get);
    held
}

/// What a Thread wears now, where it is in no project that says a background of its own: what the card is trying where it is trying one, else what the setting says. Every Thread asks it in every
/// frame, so it reads two slots and no file. The Threads ask `worn_in` with their folder; this is the question with no project in it, which the tests of the card and of the shell ask.
#[cfg(test)]
pub fn worn() -> ThreadBackground {
    worn_in(|| None, || None)
}

/// What the person's file says of the projects, as the Threads read it: the config the window holds (`set_projects`), and what it came to for each folder that a Thread was asked about, kept
/// until the config is set again, so that a frame looks a folder up once and the disk is not looked at in every frame (`Config::for_folder` does).
struct Own {
    config: crate::config::Config,
    seen: std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, Option<ThreadBackground>>>,
}

impl Own {
    /// What the project of `folder` says of the background, if its table says one.
    fn in_folder(&self, folder: &std::path::Path) -> Option<ThreadBackground> {
        let mut seen = self.seen.lock().ok()?;
        seen.entry(folder.to_path_buf())
            .or_insert_with(|| {
                let view = self.config.for_folder(folder);
                view.is_set(crate::config::project::Key::ThreadBackground).then(|| view.thread_background.clone())
            })
            .clone()
    }
}

/// The projects' own words, while some project has one: none, and no Thread has to ask which project it is in, while no table says a background (the usual case).
#[cfg(not(test))]
static OWN: Slot<Option<std::sync::Arc<Own>>> = Slot::new(None);

#[cfg(test)]
std::thread_local! {
    static OWN: Slot<Option<std::sync::Arc<Own>>> = const { Slot::new(None) };
}

/// Tells the Threads what the file says of the projects: the window calls it with the setting, at its start and each time the file is read again (A1145: a project may have a scene of its own,
/// `config::project::Key::ThreadBackground`).
pub fn set_projects(config: &crate::config::Config) {
    let held = config.projects_say_thread_background().then(|| std::sync::Arc::new(Own { config: config.clone(), seen: Default::default() }));
    #[cfg(not(test))]
    OWN.set(held);
    #[cfg(test)]
    OWN.with(|slot| slot.set(held));
}

fn own() -> Option<std::sync::Arc<Own>> {
    #[cfg(not(test))]
    let held = OWN.get();
    #[cfg(test)]
    let held = OWN.with(Slot::get);
    held
}

/// What a Thread wears now: what the card is trying where it is trying one (every Thread wears it, whatever its project), else the scene that the Thread chose for itself (`thread_scene`), else the
/// background that the table of its project says, else what the setting says. `thread` is the Thread's id and `folder` its folder: each is asked for only where some Thread or some project says a
/// background of its own, so a Thread of a person who has none spends nothing in a frame; None is a Thread that has no id yet (its agent has not told the session) or is in no folder of this Mac
/// (on another computer).
pub fn worn_in(thread: impl FnOnce() -> Option<String>, folder: impl FnOnce() -> Option<std::path::PathBuf>) -> ThreadBackground {
    if let Some(trying) = preview() {
        return trying;
    }
    if thread_scene::any()
        && let Some(id) = thread()
        && let Some(setting) = thread_scene::of(&id)
    {
        return setting;
    }
    if let Some(own) = own()
        && let Some(folder) = folder()
        && let Some(setting) = own.in_folder(&folder)
    {
        return setting;
    }
    super::glyph_field::background()
}

impl ChatView {
    /// The folder that the Thread is in, as its project is found by it: its terminal's, where the Thread runs on this Mac.
    pub(super) fn scene_folder(&self, cx: &gpui_kit::App) -> Option<std::path::PathBuf> {
        if self.local { self.terminal.read(cx).cwd.clone() } else { None }
    }

    /// The id that the Thread's own choice of a scene is kept by: the session its agent told, where it has told it and the id is one that can be kept (`thread_scene::valid`).
    pub(super) fn scene_thread(&self, cx: &gpui_kit::App) -> Option<String> {
        self.terminal.read(cx).chat()?.session.clone().filter(|id| thread_scene::valid(id))
    }

    /// The speaker of the scene that this Thread wears, for its pane's head: none where the scene has no sound (or this build has no speaker to reach), and so the head draws none.
    pub(crate) fn scene_speaker(&self, cx: &gpui_kit::App) -> Option<SceneSpeaker> {
        match drawing(worn_in(|| self.scene_thread(cx), || self.scene_folder(cx))) {
            Draw::Scene(scene) => super::scene_paint::sound::speaker_for(&scene).map(|_| speaker_now()),
            Draw::Field | Draw::Nothing => None,
        }
    }
}

// ---- the sound of a scene ----------------------------------------------------------------------------------------

/// What the head of a Thread knows of the sound of the scene it wears: whether it is on, how loud, and whether the steady sound plays or only the cues. The choices are the person's and are kept for every Thread
/// (`scene_paint::sound::prefs`); the scene's own sound is `scene_paint::sound`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SceneSpeaker {
    pub on: bool,
    pub volume: crate::config::SoundVolume,
    pub ambience: bool,
}

fn speaker_from(prefs: super::scene_paint::sound::prefs::Prefs) -> SceneSpeaker {
    SceneSpeaker { on: prefs.on, volume: prefs.volume, ambience: prefs.ambience }
}

/// The speaker as the person has set it now.
pub(crate) fn speaker_now() -> SceneSpeaker {
    speaker_from(super::scene_paint::sound::prefs::get())
}

/// A press on the speaker: the sound of scenes goes on if it was off and off if it was on, and the choice is kept.
pub(crate) fn toggle_scene_sound() -> SceneSpeaker {
    speaker_from(super::scene_paint::sound::toggle())
}

/// A press on the line of the volume: the next of quiet, normal and loud, the quiet one after the loud.
pub(crate) fn next_scene_volume() -> SceneSpeaker {
    speaker_from(super::scene_paint::sound::prefs::change(|prefs| prefs.volume = super::scene_paint::sound::next_volume(prefs.volume)))
}

/// A press on the line of the ambience: the steady sound goes on if it was off and off if it was on, and the cues stay either way.
pub(crate) fn toggle_scene_ambience() -> SceneSpeaker {
    speaker_from(super::scene_paint::sound::prefs::change(|prefs| prefs.ambience = !prefs.ambience))
}

// ---- the fireworks -----------------------------------------------------------------------------------------------

/// A Task's pull request was merged where no Thread's room is in view (the Board read it): a show of fireworks waits for the first room that is drawn and then goes off by itself, unless the person turned
/// that off (`/fireworks auto off`).
pub(crate) fn fireworks_for_merge() -> bool {
    super::scene_paint::fireworks::on_merge_unseen()
}

impl ChatView {
    /// `/fireworks` sets a show off; `/fireworks auto off` and `/fireworks auto on` choose whether one goes off by itself when the agent says "merged" or a Task's pull request is merged. The answer is a quiet word of the Thread, and the
    /// command leaves the field as the others do.
    pub(super) fn run_fireworks(&mut self, words: &str, text: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::Context<Self>) {
        let words = words.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>();
        let said = match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
            [] if super::scene_paint::fireworks::start(super::scene_paint::sound::now()) => tr!("Fireworks."),
            [] => tr!("Fireworks are already going."),
            ["auto", "off"] => {
                super::scene_paint::sound::prefs::change(|choice| choice.fireworks_auto = false);
                tr!("Fireworks no longer go off by themselves. /fireworks still starts a show.")
            }
            ["auto", "on"] => {
                super::scene_paint::sound::prefs::change(|choice| choice.fireworks_auto = true);
                tr!("Fireworks go off by themselves when the agent says \"merged\" or a pull request is merged.")
            }
            _ => tr!("Try /fireworks, /fireworks auto off or /fireworks auto on."),
        };
        self.spent(text, window, cx);
        self.quiet(said, cx);
    }
}

// ---- where a background stands ---------------------------------------------------------------------------------

/// Where a background stands in a Thread. New ways go at the END.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// In the empty room only: the field of letters is the first screen's own mark and dissolves with the first message, and the plain ground draws nothing.
    EmptyRoom,
    /// Behind the Thread, whatever is in it: a plugin's scene. A conversation stands over it under a stronger veil (`CONVERSATION_SHARE`).
    BehindThread,
}

impl Draw {
    /// Where this way of drawing stands: a scene stays behind a conversation, the field of letters and the plain ground do not.
    pub fn stands(&self) -> Stands {
        match self {
            Draw::Field | Draw::Nothing => Stands::EmptyRoom,
            Draw::Scene(_) => Stands::BehindThread,
        }
    }
}

/// What a Thread's frame is, for the background behind it (`paint::room` is given one by the Thread's frame).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// The empty room that has its animation: nothing said and no state over it (`chat_states::room_is_alive`).
    pub empty: bool,
    /// No state covers the Thread (`Start::covers` is false): there are rows in it, or it began anew, or its program ended and what was said stays.
    pub open: bool,
    /// A sheet is over the pane (the omp sheet, the picker): it covers the room, and what is painted under it is painted for nothing.
    pub sheet: bool,
}

/// How calm the background of a Thread stands in this frame, or none where it is not drawn at all: 0 in the empty room (the picture as the window fitted it to the words) and 1 behind a
/// conversation (`calmed` says what is left of the picture). A sheet over the pane takes every background away; the empty room has the one that stands in it; a Thread that is open but not empty
/// has only the one that stands behind a conversation, so the field of letters is gone with the first message as it always was.
pub fn calm_of(stands: Stands, room: Room) -> Option<f32> {
    if room.sheet {
        return None;
    }
    if room.empty {
        return Some(0.0);
    }
    (room.open && stands == Stands::BehindThread).then_some(1.0)
}

/// What is left of a picture behind a conversation, as a part of what the empty room shows of it: the words are many there, and a picture that was fitted to the faint words at its strongest must
/// not compete with a page of them. It only ever takes from the share that `bearable` allowed, so the dim and the faint words read what the look lint asks (`FAINT_LEAST`) at least as well as
/// they do in the empty room.
pub const CONVERSATION_SHARE: f32 = 0.65;

/// How much of the picture shows at `calm` (0 to 1): all of it in the empty room, `CONVERSATION_SHARE` of it behind a conversation, a straight line between.
pub fn calmed(calm: f32) -> f32 {
    1.0 - calm.clamp(0.0, 1.0) * (1.0 - CONVERSATION_SHARE)
}

/// How long the veil takes to go from the empty room's strength to a conversation's and back, in seconds of the room's clock.
pub const CALM_SECONDS: f32 = 0.5;

/// How the calm of one Thread goes from 0 to 1 when its first message comes (and back when it is emptied): by the CLOCK from the frame that sees the change, along a curve with no slope at
/// either end, so that a Thread that was not drawn for a minute (the room rests after twenty seconds) still has its half second when the message wakes it, and a Thread that is first drawn
/// with a conversation in it begins at the conversation's strength. A background that is on its way out (none asked for) keeps what it had. It is kept for the Thread with the scene's own
/// state (`scene_paint::State`), which a change of the scene does not reset.
#[derive(Clone, Copy, Debug, Default)]
pub struct Calm {
    from: f32,
    to: f32,
    since: Option<Instant>,
    known: bool,
}

impl Calm {
    /// Where the calm is at `now`.
    pub fn at(&self, now: Instant) -> f32 {
        match self.since {
            Some(since) => {
                let part = now.saturating_duration_since(since).as_secs_f32() / CALM_SECONDS;
                if part >= 1.0 { self.to } else { self.from + (self.to - self.from) * smooth(part) }
            }
            None => self.to,
        }
    }

    /// Whether the calm has come to where it was asked to go at `now`: a frame is asked for until it has.
    pub fn is_at(&self, now: Instant) -> bool {
        self.since.is_none_or(|since| now.saturating_duration_since(since).as_secs_f32() >= CALM_SECONDS)
    }

    /// The calm of this frame, given what the room asks (`calm_of`) and whether the window may not move (`still`: the strength is the asked one at once, as every still picture is whole at once).
    pub fn step(&mut self, asked: Option<f32>, now: Instant, still: bool) -> f32 {
        let here = self.at(now);
        let Some(asked) = asked else { return here };
        if !self.known || still {
            *self = Calm { from: asked, to: asked, since: None, known: true };
            return asked;
        }
        if (asked - self.to).abs() > f32::EPSILON {
            *self = Calm { from: here, to: asked, since: Some(now), known: true };
        }
        here
    }
}

/// 0 up to 1 along a curve with no slope at either end.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// What a word of `ink` (it may let some through, as the quiet words do) reads over `under`, as the web counts contrast.
fn reads(word: Hsla, under: Hsla) -> f32 {
    contrast(over(word, under), under)
}

/// How much of what a picture wants of its ink the words of the Thread bear, 1 down to 0 in twentieths: `places` are the inks that lie over one another at the worst places of the picture
/// (each with the alpha it is wanted at, at its strongest), and the share is the most of them under which the text, the dim and the faint words still read `FAINT_LEAST` over the pane with the
/// inks laid on it, or what they read on the bare pane where that is less (a word that is under it already is never made to read less).
pub(super) fn bearable(theme: &Theme, places: &[Vec<Hsla>]) -> f32 {
    let ground = pane(*theme);
    let holds = |share: f32| {
        places.iter().all(|inks| {
            let under = inks.iter().fold(ground, |under, ink| over(Hsla { a: ink.a * share, ..*ink }, under));
            [theme.text, theme.text_dim, theme.text_faint].into_iter().all(|word| reads(word, under) + 0.01 >= reads(word, ground).min(FAINT_LEAST))
        })
    };
    (0..=20).map(|step| 1.0 - step as f32 * 0.05).find(|share| holds(*share)).unwrap_or(0.0)
}

/// Forgets what the layer painted (the Thread has no scene in this frame): its name and, in a test, the record of the scene.
pub fn forget() {
    probe::forget_exact(MARK);
    #[cfg(test)]
    super::scene_paint::forget_record();
}

/// What the room's clock gives a scene for the frame: how much of it shows and the moment it is drawn at, or none where there is no room for one (it is forgotten then). A pane that may not move
/// keeps the picture it had, so that a scene does not jump back to its first moment when the window goes behind another; one that is going keeps its last. A scene lives by the field's clock
/// (`scene_paint`), so that it comes, goes and rests as the field of letters does.
pub(super) fn clock_of(view: &ChatView, on: bool, keyed: bool, shown: Option<Shown>) -> Option<(f32, Moment)> {
    let heard = view.glyphs.heard();
    match shown {
        Some(shown) => {
            let moment = if keyed {
                heard.keep(shown.moment);
                shown.moment
            } else if on {
                heard.kept().unwrap_or(shown.moment)
            } else {
                shown.moment
            };
            Some((shown.fade, moment))
        }
        None if on => Some((1.0, Moment::STILL)),
        None => {
            forget();
            None
        }
    }
}

impl ChatView {
    /// The corners of the card that this Thread's pane is, in points (`set_card_radii`): the ground of the empty Thread and the scene behind the words take them over the card they lie on.
    pub fn card_radii(&self) -> Radii {
        self.card_radii
    }

    /// Tells the Thread the corners of its pane's card (`Workspace::card_radii`: round at all four on a card, and on a sheet only at the corners that are the sheet's), which the ground of the empty
    /// Thread and the scene behind it take over the card (`surface::corners_over`). The window says it in every frame that it draws the pane, and a change draws the Thread again.
    pub fn set_card_radii(&mut self, radii: Radii, cx: &mut Context<Self>) {
        if self.card_radii != radii {
            self.card_radii = radii;
            cx.notify();
        }
    }

    /// Tells the Thread how far under its top the pane's head reaches (`top_room::head_band`): a head that lies over the first rows of its card covers the top of the Thread, and the bar of the
    /// find, which is a row of the Thread, begins under it. The window says it in every frame that it draws the pane, and a change draws the Thread again.
    pub fn set_head_clear(&mut self, clear: f32, cx: &mut Context<Self>) {
        if (self.head_clear - clear).abs() > 0.01 {
            self.head_clear = clear;
            cx.notify();
        }
    }
}
