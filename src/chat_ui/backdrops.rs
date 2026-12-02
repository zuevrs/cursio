//! The backgrounds of an empty Thread besides the field of letters (b2636, the row `Empty Thread background`): Plain, Aurora, Dot grid and Dusk, and the LIST that holds all
//! five (`LIST`: for each its key in the file, its name in the row of Settings and how it is drawn), so that the row is made from the list.
//!
//! A scene that a plugin gives is one entry more (b2695, data only, `plugin_scenes`): its key is `plugin-id/scene-id`, an owned string, and it is drawn from DATA (`Draw::Scene`), not by a
//! function of ours. The scenes of the plugins that are on are a runtime registry that the window fills from its own plugin folder (`set_scenes`); `all` is the five and then the registry, and
//! `of` finds a key LATE, when the Thread is drawn: a key that finds nothing (its plugin is off or gone) draws the first entry, the field of letters, and the setting keeps the key as it
//! was written (`config::ThreadBackground`), so that the choice is there again when the plugin is. The pictures of a scene are painted by `scene_paint`, one painter for all of them: the layers
//! with their depth, a spring on the pointer, and a veil that keeps the words legible.
//!
//! The three that draw are made of the same few PIECES (`Piece`: a ramp of one ink down the card, a soft light, a dot) that a PLAN gives out of a SCENE (the look, the size of the room, the
//! field's clock, how awake the person is and where the pointer is), and ONE painter gives them to the window (`paint`). The plan is arithmetic, so the tests read it (`Plan::over`) as the
//! field's ground is read (`surface`), in every scheme, and the pictures that show the backgrounds are drawn from it. Nothing here is an image: a piece is a ramp, a blurred rectangle or a rounded one.
//!
//! THE INKS are the look's own: the colours of Projects (`Theme::project`, which are fitted to read on every surface) for the three that have a hue, and the text's own ink for the dots; no
//! colour is typed in this file. All of it is ink UNDER the words, so it is held to what the words need (`bearable`): the strongest a picture may be is the one under which the text, the dim
//! and the faint words of the Thread still read what the look lint asks of them (`FAINT_LEAST`, or what they read on the bare pane where that is less), at the place where it is strongest. A
//! scheme whose words bear little has a quieter picture, never an unreadable one. The share is of the look alone, never of the time or of the size of the pane, so a picture does not breathe.
//!
//! WHERE THEY STAND (A1145: a scene that left with the first message was seen on the start screen only). The field of letters is the first screen's own mark and keeps its rule: it is the
//! EMPTY Thread's, and the first message dissolves it. A picture of this list and a plugin's scene stand behind the Thread whatever is in it (`Stands::BehindThread`, `calm_of`): the first
//! message does not dissolve one, the conversation stands over it under a stronger veil (`CONVERSATION_SHARE` of what the empty room shows, reached over `CALM_SECONDS`), so the words read at
//! least as well as in the empty room; a state that covers the Thread, or a sheet over the pane, takes it away as it takes the room's. A scene's own motion goes on
//! behind a conversation as it does in the empty room (`scene_paint::clock_runs`: the window in front and the keyboard here, the agent at work or not); one that stood still from the first message on was the
//! second complaint of the owner about it (A1212).
//!
//! THE CLOCK is the field's (`rhythm`): they come over 0.4 s, are dissolved over 0.4 s when the Thread stops having a room for them, move only while the window is in front and this pane has the keyboard, rest after
//! twenty seconds without a key, the pointer or a scroll, and take `widgets::moves()` first: a window that asked for less motion and a scripted run draw the still picture (the moment 0,
//! no pointer), the same in every frame. Aurora is the one that drifts (a few points in a second at the most) and keeps where it was when the pane cannot move, so that it does not jump
//! back when the window goes behind another; Dusk never changes; the dots change with the pointer, which asks for a frame thirty times a second at the most while it goes over the
//! room (a frame is the Thread's whole render, and a hand reports itself ninety times a second).

use super::glyph_field::engine::{Moment, TICKS_A_SECOND};
use super::glyph_field::paint::MIN_WIDTH;
use super::glyph_field::rhythm::{self, Heard, Shown};
use super::glyph_field::surface::{Reach, reach, spread};
use super::process_slot::Slot;
use super::{ChatView, pane};
use crate::config::ThreadBackground;
use crate::layout::Rect;
use crate::plugin_scenes::SceneData;
use crate::probe;
use crate::scale;
use crate::theme::{FAINT_LEAST, PROJECT_NAMES, Theme, contrast, over};
use crate::widgets;
use gpui_kit::{AnyElement, Bounds, BoxShadow, Context, Corners, Hsla, IntoElement, Pixels, SharedString, Styled, WeakEntity, Window, canvas, fill, linear_color_stop, linear_gradient, point, px, size};
use std::borrow::{Borrow, Cow};
use std::f32::consts::TAU;
use std::rc::Rc;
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
    /// Pieces out of a plan, which the painter of this file gives to the window. `follows` is whether the picture changes with the pointer, so that the pointer's going about over the
    /// room asks for frames (`Heard::pointed`).
    Pieces { plan: fn(&Scene) -> Plan, follows: bool },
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
    /// The word of the file for it (`thread_background = "aurora"`) or, for a plugin's scene, its key (`plugin-id/scene-id`): the key of the entry, and the one thing that tells two entries apart.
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

/// The backgrounds that are Cursio's own, in the order the row has them: the field of glyphs (the one a file that says nothing gets), the plain ground, and the three that are drawn here.
pub static LIST: [Backdrop; 5] = [
    Backdrop { key: Cow::Borrowed("glyphs"), name: Name::Own(tr_const!("Glyphs")), draw: Draw::Field },
    Backdrop { key: Cow::Borrowed("off"), name: Name::Own(tr_const!("Plain")), draw: Draw::Nothing },
    Backdrop { key: Cow::Borrowed("aurora"), name: Name::Own(tr_const!("Aurora")), draw: Draw::Pieces { plan: aurora, follows: false } },
    Backdrop { key: Cow::Borrowed("dots"), name: Name::Own(tr_const!("Dot grid")), draw: Draw::Pieces { plan: dots, follows: true } },
    Backdrop { key: Cow::Borrowed("dusk"), name: Name::Own(tr_const!("Dusk")), draw: Draw::Pieces { plan: dusk, follows: false } },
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

/// The scene that has this key, if a plugin that is on gives it.
fn scene(key: &str) -> Option<Arc<SceneData>> {
    let (plugin, id) = crate::plugin_scenes::parse_key(key)?;
    scenes().into_iter().find(|scene| scene.plugin == plugin && scene.id == id)
}

/// Every background of the list, in the order the row has them: the five of ours and then the scenes of the plugins that are on.
pub fn all() -> Vec<Backdrop> {
    let mut list = LIST.to_vec();
    list.extend(scenes().iter().map(Backdrop::of_scene));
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
}

/// The room, in points, that the thumbnail of a picture drawn by code is made for: a Thread's pane is about this big, and the thumbnail is the whole of it in miniature.
const THUMB_ROOM: (f32, f32) = (420.0, 260.0);

/// A live thumbnail of a picture that is drawn by code: its plan for a room of `THUMB_ROOM` as it is at rest (the moment 0, no pointer, the whole of it shown) in the look `theme`, painted by the
/// one painter shrunk to the box it is put in (a tile of `scene_card`, a box in Settings). It is the picture the Thread draws, as it draws it, in the size of the box.
pub fn thumbnail_of(plan: fn(&Scene) -> Plan, theme: Theme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let scene = Scene { theme, size: THUMB_ROOM, seconds: 0.0, awake: 0.0, fade: 1.0, pointer: None };
            paint_at(&plan(&scene), bounds, f32::from(bounds.size.width) / THUMB_ROOM.0, window);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

// ---- where a background stands ---------------------------------------------------------------------------------

/// Where a background stands in a Thread. New ways go at the END.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// In the empty room only: the field of letters is the first screen's own mark and dissolves with the first message, and the plain ground draws nothing.
    EmptyRoom,
    /// Behind the Thread, whatever is in it: a picture of the list or a plugin's scene. A conversation stands over it under a stronger veil (`CONVERSATION_SHARE`).
    BehindThread,
}

impl Draw {
    /// Where this way of drawing stands: the pictures stay behind a conversation, the field of letters and the plain ground do not.
    pub fn stands(&self) -> Stands {
        match self {
            Draw::Field | Draw::Nothing => Stands::EmptyRoom,
            Draw::Pieces { .. } | Draw::Scene(_) => Stands::BehindThread,
        }
    }
}

/// What a Thread's frame is, for the background behind it (`paint::room` is given one by the Thread's frame).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// The empty room that has its animation: nothing said and no state over it (`chat_states::room_is_alive`).
    pub empty: bool,
    /// No state covers the Thread (`States::covers` is false): there are rows in it, or it began anew, or its program ended and what was said stays.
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

/// What a plan is made from.
#[derive(Clone, Copy)]
pub struct Scene {
    pub theme: Theme,
    /// The room's size in points.
    pub size: (f32, f32),
    /// The field's clock, in seconds: 0 for a picture that stands still.
    pub seconds: f32,
    /// How awake the person is, 0 to 1 (`Moment::lit`): the light of the field comes up while a hand is at the window and goes down before the rest.
    pub awake: f32,
    /// How much of the picture shows, 0 to 1: the arrival and the dissolving.
    pub fade: f32,
    /// Where the pointer is over the room, in points from its corner; none where it is out of it or the pane may not move.
    pub pointer: Option<(f32, f32)>,
}

/// One piece of a picture, in points from the room's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A ramp of one ink over the card the room stands in, from `top` of alpha at the card's top to `foot` at its foot.
    Ramp { ink: Hsla, top: f32, foot: f32 },
    /// A soft light: the rectangle `core` blurred by `blur` (the sigma of the gaussian). `ink.a` is what the rectangle is painted with and `peak` is what its middle comes to once blurred,
    /// which is what the settings of the ink speak of.
    Light { core: Rect, ink: Hsla, blur: f32, peak: f32 },
    /// A round dot, `ink.a` of alpha.
    Dot { at: (f32, f32), radius: f32, ink: Hsla },
}

/// What a picture is: its pieces, in the order they are painted, and the card they lie over (`on_card`).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub size: (f32, f32),
    pub card: Rect,
    pub radius: f32,
    pub pieces: Vec<Piece>,
}

impl Plan {
    fn new(size: (f32, f32), pieces: Vec<Piece>) -> Plan {
        Plan { size, card: Rect::new(0.0, 0.0, size.0, size.1), radius: 0.0, pieces }
    }

    /// The same picture laid over the card that `reach` says the room stands in: a ramp runs from the top of the card to its foot, with the card's own corners (its line takes one point
    /// of the card's radius) where the card is more than the room at all, as the ground of the field does (`surface::Plan::on_card`).
    pub fn on_card(mut self, reach: Reach) -> Plan {
        self.card = Rect::new(-reach.left, -reach.top, self.size.0 + reach.left + reach.right, self.size.1 + reach.top + reach.bottom);
        self.radius = if reach == Reach::default() { 0.0 } else { crate::design::Form::Card.corner().points() - 1.0 };
        self
    }

    /// What the point `x`, `y` of a room whose own tone is `ground` looks like once the pieces are on it, in the order they are painted. A dot has an edge of half a point.
    #[cfg(test)]
    pub fn over(&self, ground: Hsla, x: f32, y: f32) -> Hsla {
        self.pieces.iter().fold(ground, |under, piece| match *piece {
            Piece::Ramp { ink, top, foot } => {
                let share = ((y - self.card.y) / self.card.h.max(1.0)).clamp(0.0, 1.0);
                over(Hsla { a: top + (foot - top) * share, ..ink }, under)
            }
            Piece::Light { core, ink, blur, .. } => {
                let (middle_x, middle_y) = (core.x + core.w / 2.0, core.y + core.h / 2.0);
                over(Hsla { a: ink.a * spread(x - middle_x, core.w / 2.0, blur) * spread(y - middle_y, core.h / 2.0, blur), ..ink }, under)
            }
            Piece::Dot { at, radius, ink } => {
                let cover = (radius + 0.5 - (x - at.0).hypot(y - at.1)).clamp(0.0, 1.0);
                over(Hsla { a: ink.a * cover, ..ink }, under)
            }
        })
    }
}

/// 0 up to 1 along a curve with no slope at either end.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The colour of a Project by its name, whole: the look's own hue, fitted to read on every surface.
fn hue(theme: &Theme, name: &str) -> Hsla {
    let at = PROJECT_NAMES.iter().position(|known| *known == name).unwrap_or(0);
    Hsla { a: 1.0, ..theme.project[at] }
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

/// One of the soft lights of Aurora: the swatch of the Project it takes, where its middle is at home and how far it drifts from there (shares of the room's width and height), the periods
/// of the drift along each axis in seconds and where in each it begins, the half of its rectangle (shares of the room) and the alpha it comes to at its middle once blurred.
struct Wanderer {
    hue: &'static str,
    home: (f32, f32),
    reach: (f32, f32),
    periods: (f32, f32),
    phase: (f32, f32),
    half: (f32, f32),
    peak: f32,
}

/// The three lights: teal at the top left, purple at the right, blue at the foot. Their homes and the room they drift in (`home` less and plus `reach`) never meet: the nearest two are a
/// quarter of the room's height apart, so that where one is at its peak the others are at two fifths of theirs or less (`OVERLAP`; a test holds it over the whole of their way).
const WANDERERS: [Wanderer; 3] = [
    Wanderer { hue: "teal", home: (0.24, 0.30), reach: (0.10, 0.07), periods: (97.0, 131.0), phase: (0.0, 1.3), half: (0.12, 0.10), peak: 0.10 },
    Wanderer { hue: "blue", home: (0.52, 0.74), reach: (0.12, 0.05), periods: (139.0, 103.0), phase: (4.0, 2.6), half: (0.14, 0.08), peak: 0.08 },
    Wanderer { hue: "purple", home: (0.76, 0.36), reach: (0.09, 0.07), periods: (113.0, 89.0), phase: (2.1, 0.4), half: (0.12, 0.10), peak: 0.09 },
];

/// How much of its peak another light may have at the place where one is at its own, as a share: what `bearable` is asked about, and what the test over the whole of their way holds the
/// lights to.
pub const OVERLAP: f32 = 0.4;

/// The blur of a light, as a share of the room's width and at most and at least so many points: a wide room's light is wider, not taller.
const AURORA_BLUR: f32 = 0.10;
const AURORA_BLUR_LEAST: f32 = 48.0;
const AURORA_BLUR_MOST: f32 = 150.0;

/// Aurora: three soft lights of the look's own hues that drift very slowly (a period of one and a half to two and a half minutes), so that the colour behind the room is never the same
/// and never seen to move.
fn aurora(scene: &Scene) -> Plan {
    let (width, height) = scene.size;
    let theme = &scene.theme;
    let blur = (AURORA_BLUR * width).clamp(AURORA_BLUR_LEAST, AURORA_BLUR_MOST);
    let places: Vec<Vec<Hsla>> = (0..WANDERERS.len())
        .map(|strong| {
            WANDERERS
                .iter()
                .enumerate()
                .map(|(at, light)| Hsla { a: if at == strong { light.peak } else { light.peak * OVERLAP }, ..hue(theme, light.hue) })
                .collect()
        })
        .collect();
    let strength = bearable(theme, &places) * scene.fade;
    let pieces = WANDERERS
        .iter()
        .map(|light| {
            let x = width * (light.home.0 + light.reach.0 * (TAU * scene.seconds / light.periods.0 + light.phase.0).sin());
            let y = height * (light.home.1 + light.reach.1 * (TAU * scene.seconds / light.periods.1 + light.phase.1).sin());
            let (half_w, half_h) = (light.half.0 * width, light.half.1 * height);
            let core = Rect::new(x - half_w, y - half_h, 2.0 * half_w, 2.0 * half_h);
            // The rectangle is fainter at its middle than it is painted (it is not wider than a blur or two), so it is painted with what makes its middle `peak`.
            let middle = spread(0.0, half_w, blur) * spread(0.0, half_h, blur);
            let peak = light.peak * strength;
            Piece::Light { core, ink: Hsla { a: (peak / middle.max(1e-3)).min(1.0), ..hue(theme, light.hue) }, blur, peak }
        })
        .collect();
    Plan::new(scene.size, pieces)
}

/// Dusk: the top of the card is violet and its foot is warm, one ramp of each hue, the alpha of one going down as the other's comes up. It has no clock and no pointer.
const DUSK_TOP: (&str, f32) = ("purple", 0.11);
const DUSK_FOOT: (&str, f32) = ("orange", 0.08);
/// The places along the card that the words are asked at (the two ramps are one over the other, the sum is the worst at each).
const DUSK_STEPS: u32 = 10;

fn dusk(scene: &Scene) -> Plan {
    let theme = &scene.theme;
    let (top, foot) = (hue(theme, DUSK_TOP.0), hue(theme, DUSK_FOOT.0));
    let places: Vec<Vec<Hsla>> = (0..=DUSK_STEPS)
        .map(|step| {
            let share = step as f32 / DUSK_STEPS as f32;
            vec![Hsla { a: DUSK_TOP.1 * (1.0 - share), ..top }, Hsla { a: DUSK_FOOT.1 * share, ..foot }]
        })
        .collect();
    let strength = bearable(theme, &places) * scene.fade;
    Plan::new(scene.size, vec![Piece::Ramp { ink: top, top: DUSK_TOP.1 * strength, foot: 0.0 }, Piece::Ramp { ink: foot, top: 0.0, foot: DUSK_FOOT.1 * strength }])
}

/// The dot grid: a lattice of small dots in the text's ink, `DOT_PITCH` apart and centred in the room, a little fainter where the words stand (the middle wears `DOT_MIDDLE` of the rim's
/// alpha), that come up and grow within `DOT_REACH` of the pointer as it goes over the room.
const DOT_PITCH: f32 = 26.0;
const DOT_REST_RADIUS: f32 = 1.1;
const DOT_NEAR_RADIUS: f32 = 2.2;
const DOT_REACH: f32 = 150.0;
/// The alpha of a dot at the rim of the room, and of one at the pointer, as the words allow (`bearable`, `lit_alpha`).
const DOT_REST: f32 = 0.07;
const DOT_NEAR: f32 = 0.24;
const DOT_MIDDLE: f32 = 0.5;
/// What the text and the dim words read over a dot at the pointer, at the least: the lit glyph of the field is held to the same (`legibility_tests`).
const DOT_NEAR_LEAST: f32 = 3.0;
/// How fast the pointer's reach comes up with how awake the person is: whole from a third of the light on, so that a hand that comes to a field at rest is answered at once and the highlight
/// still goes down over the last second or so before the rest.
const DOT_RISE: f32 = 3.0;

/// The alpha of the dot at the pointer for `theme`: `DOT_NEAR` or the most of it under which the text and the dim words still read `DOT_NEAR_LEAST` over the dot on the pane.
fn lit_alpha(theme: &Theme, ink: Hsla) -> f32 {
    let ground = pane(*theme);
    (0..=20)
        .map(|step| DOT_NEAR * (1.0 - step as f32 * 0.05))
        .find(|alpha| {
            let under = over(Hsla { a: *alpha, ..ink }, ground);
            [theme.text, theme.text_dim].into_iter().all(|word| reads(word, under) >= DOT_NEAR_LEAST.min(reads(word, ground)))
        })
        .unwrap_or(0.0)
}

fn dots(scene: &Scene) -> Plan {
    let theme = &scene.theme;
    let (width, height) = scene.size;
    let ink = Hsla { a: 1.0, ..theme.text };
    let rest = DOT_REST * bearable(theme, &[vec![Hsla { a: DOT_REST, ..ink }]]) * scene.fade;
    let lit = lit_alpha(theme, ink) * scene.fade;
    let follow = (scene.awake * DOT_RISE).min(1.0);
    let cols = ((width / DOT_PITCH).floor() as u32).max(1);
    let rows = ((height / DOT_PITCH).floor() as u32).max(1);
    let (left, top) = ((width - (cols - 1) as f32 * DOT_PITCH) / 2.0, (height - (rows - 1) as f32 * DOT_PITCH) / 2.0);
    let mut pieces = Vec::with_capacity((cols * rows) as usize);
    for row in 0..rows {
        for col in 0..cols {
            let at = (left + col as f32 * DOT_PITCH, top + row as f32 * DOT_PITCH);
            let away = ((at.0 - width / 2.0) / (width / 2.0)).hypot((at.1 - height / 2.0) / (height / 2.0)).min(1.0);
            let mut alpha = rest * (DOT_MIDDLE + (1.0 - DOT_MIDDLE) * smooth(away));
            let mut radius = DOT_REST_RADIUS;
            if let Some((pointer_x, pointer_y)) = scene.pointer {
                let near = smooth(1.0 - (at.0 - pointer_x).hypot(at.1 - pointer_y) / DOT_REACH) * follow;
                alpha += (lit - alpha).max(0.0) * near;
                radius += (DOT_NEAR_RADIUS - DOT_REST_RADIUS) * near;
            }
            pieces.push(Piece::Dot { at, radius, ink: Hsla { a: alpha, ..ink } });
        }
    }
    Plan::new(scene.size, pieces)
}

/// The least alpha that is worth a quad: a dot that is going out or coming in has less than this for a few frames and is not drawn.
const MIN_ALPHA: f32 = 0.0025;

/// Paints the plan: the points of it are from the corner of the room, `bounds`.
fn paint(plan: &Plan, bounds: Bounds<Pixels>, window: &mut Window) {
    paint_at(plan, bounds, scale::factor(), window);
}

/// Paints the plan with a point of it drawn `k` pixels long: the interface's scale for a room of the Thread, and less for the thumbnail of one (`thumbnail_of`), which is the whole room shrunk.
fn paint_at(plan: &Plan, bounds: Bounds<Pixels>, k: f32, window: &mut Window) {
    let area = |at: Rect| Bounds::new(point(bounds.origin.x + px(at.x * k), bounds.origin.y + px(at.y * k)), size(px(at.w * k), px(at.h * k)));
    for piece in &plan.pieces {
        match *piece {
            Piece::Ramp { ink, top, foot } => {
                if top <= 0.0 && foot <= 0.0 {
                    continue;
                }
                let tone = |alpha: f32| Hsla { a: alpha, ..ink };
                let ramp = linear_gradient(180.0, linear_color_stop(tone(top), 0.0), linear_color_stop(tone(foot), 1.0));
                window.paint_quad(fill(area(plan.card), ramp).corner_radii(Corners::all(px(plan.radius * k))));
            }
            Piece::Light { core, ink, blur, peak } => {
                if peak <= 0.0 {
                    continue;
                }
                let shadow = BoxShadow { color: ink, offset: point(px(0.0), px(0.0)), blur_radius: px(blur * k), spread_radius: px(0.0), inset: false };
                window.paint_drop_shadows(area(core), Corners::all(px(0.0)), &[shadow]);
            }
            Piece::Dot { at, radius, ink } => {
                if ink.a < MIN_ALPHA {
                    continue;
                }
                window.paint_quad(fill(area(Rect::new(at.0 - radius, at.1 - radius, 2.0 * radius, 2.0 * radius)), ink).corner_radii(Corners::all(px(radius * k))));
            }
        }
    }
}

/// What the picture of the last frame was, for the window tests: the plan with the moment it was made at.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Painted {
    pub plan: Plan,
    pub seconds: f32,
    pub awake: f32,
    pub fade: f32,
    /// How calm the picture stood in this frame (`Calm`): 0 in the empty room, 1 behind a conversation.
    pub calm: f32,
    pub pointer: Option<(f32, f32)>,
}

#[cfg(test)]
std::thread_local! {
    /// The last frame of the layer on this thread (a window is one thread), or none where it painted nothing.
    pub static LAST: std::cell::RefCell<Option<Painted>> = const { std::cell::RefCell::new(None) };
    /// How many frames of the layer this thread has painted since it started.
    pub static FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Forgets what the layer painted (the Thread has none of these backgrounds in this frame): its name and its record, and the record of a plugin's scene.
pub fn forget() {
    probe::forget_exact(MARK);
    #[cfg(test)]
    {
        LAST.with(|last| *last.borrow_mut() = None);
        super::scene_paint::forget_record();
    }
}

/// What one frame of the layer is made of.
#[derive(Clone, Copy)]
struct Frame {
    plan: fn(&Scene) -> Plan,
    theme: Theme,
    seconds: f32,
    awake: f32,
    fade: f32,
    /// How calm the picture stands (`Calm`): the plan is made with `fade` times `calmed(calm)` of its strength, so a conversation stands over a quieter picture.
    calm: f32,
    /// Whether the calm is still on its way from one strength to the other: the next frame is asked for until it has come (`Heard::settle`).
    calming: bool,
    /// Whether the pointer counts: the pane may move now (the window in front, the keyboard here) and the picture follows the pointer.
    follows: bool,
}

/// The layer: a canvas over the whole room that paints the plan if the room is wide enough for it (`MIN_WIDTH`, as the field's is), over the card the room stands in as far as the card lets it
/// be seen, and puts up the listeners of the pointer, the clicks and the wheel (`rhythm::listen`) for the frame. It takes no room, and it is first in the Thread's root, so the room is painted over it.
fn layer(frame: Frame, heard: Rc<Heard>, view: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            rhythm::listen(window, bounds, &heard, &view);
            let size = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            let wide = size.0 >= MIN_WIDTH;
            heard.set_drawn(wide);
            heard.set_follows(wide && frame.follows);
            if !wide {
                forget();
                return;
            }
            let pointer = if frame.follows { heard.pointer() } else { None };
            let scene = Scene { theme: frame.theme, size, seconds: frame.seconds, awake: frame.awake, fade: frame.fade * calmed(frame.calm), pointer };
            let plan = (frame.plan)(&scene).on_card(reach(bounds, window.content_mask().bounds));
            paint(&plan, bounds, window);
            if frame.calming {
                heard.settle(&view, cx);
            }
            probe::note(MARK, bounds);
            #[cfg(test)]
            {
                LAST.with(|last| *last.borrow_mut() = Some(Painted { plan, seconds: frame.seconds, awake: frame.awake, fade: frame.fade, calm: frame.calm, pointer }));
                FRAMES.with(|frames| frames.set(frames.get() + 1));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The layers of a background that is drawn here, for the frame the room's clock gave `shown` (none: the window may not move, so the picture is the still one, if the room is one that has it).
/// `on` is whether this frame is a room that has the background (`calm_of` said so: the empty room, or a conversation that no state or sheet covers) and `calm` how calm it stands, 0 to 1 (none:
/// the background is on its way out and keeps the calm it had); `keyed` whether the pane may move (`paint::room`). Where `on` is not so, no layer is made (but for the 400 ms in which a
/// background that was on dissolves).
#[allow(clippy::too_many_arguments)]
pub fn layers(view: &mut ChatView, plan: fn(&Scene) -> Plan, follows: bool, on: bool, calm: Option<f32>, keyed: bool, shown: Option<Shown>, cx: &mut Context<ChatView>) -> Vec<AnyElement> {
    let Some((fade, moment)) = clock_of(view, on, keyed, shown) else { return Vec::new() };
    let now = rhythm::clock(cx);
    let (calm, calming) = {
        let state = view.glyphs.scene();
        let mut state = state.borrow_mut();
        let calm = state.calm_mut().step(calm, now, !widgets::moves());
        (calm, !state.calm_mut().is_at(now))
    };
    let frame = Frame { plan, theme: view.theme, seconds: moment.tick as f32 / TICKS_A_SECOND as f32, awake: moment.lit, fade, calm, calming, follows: follows && keyed };
    vec![layer(frame, view.glyphs.heard(), cx.entity().downgrade())]
}

/// What the room's clock gives a background of this file for the frame: how much of it shows and the moment it is drawn at, or none where there is no room for one (it is forgotten then). A pane
/// that may not move keeps the picture it had, so that Aurora does not jump back to its first moment when the window goes behind another; one that is going keeps its last. A plugin's scene lives by
/// the same clock (`scene_paint`), so that it comes, goes and rests as the others do.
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
