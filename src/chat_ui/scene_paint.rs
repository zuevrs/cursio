//! The painter of a scene that a plugin gives (b2699): ONE painter for every scene of every plugin. A scene is DATA (`plugin_scenes::SceneData`: layers of pictures from the back to the front, each
//! with how deep it lies, how far a layer one step deep follows the pointer, and how much of that the person lets it make), so nothing here belongs to a scene and no program of a plugin runs for it.
//!
//! THE LAYERS. Each layer is laid in a box that is the card the Thread stands in and as much more on every side as the layer can travel (its depth times the scene's shift times what the person
//! lets it make), so that the picture covers the card wherever the pointer has taken it; the picture is fitted into that box to cover it, in the middle. A layer of depth 0 never moves, and the
//! layers move in the one direction that the scene's own numbers say (a shift of more than nothing follows the pointer, one of less goes against it).
//!
//! THE SPRING. The pointer does not set the layers' place, it pulls them: a spring (stiffness 140, damping 20) takes the place that the pointer asks for, so that a layer eases to it and settles with the
//! hair of an overshoot, and eases home when the pointer leaves the room, when the person is no longer at the window, or at the rest. The spring is worked from the field's clock (`rhythm::clock`) by the
//! time since the last frame, in steps of a hundred and twentieth of a second, so that a frame that came late moves it as far as the time says and no further. The pointer asks for frames at the pace it
//! always does (`Heard::follow`, thirty a second at the most); where the spring is still on its way after the pointer has stopped, the next frame is asked for here (`Heard::settle`, also thirty a second)
//! and none after it has come to rest.
//!
//! THE VEIL. The pictures are the plugin's, and the words of the Thread are ours: a picture that lies under them is held to what they need. The window looks at the pictures it has decoded (`tones_of`: the
//! colours of the blocks they are made of, not of a single pixel, because the words are read against what is round them) and finds, by the very rule that the look's own backgrounds are held to
//! (`backdrops::bearable`), the most of the scene under which the text, the dim and the faint words still read what the look lint asks of them. The rest is a veil in the pane's own colour laid over
//! the layers, which is what turns that share of the picture into the share of the plan's arithmetic: the pane with `share` of the picture's alpha on it, exactly. The veil lies only where the words
//! stand (`scene_veil::plate`, one picture over the card): whole under the reading column and coming in over a feather at each side of it, and in the empty room only round the block of the field and
//! what hangs round it, so the margins and the corners of the room show the scene as it was drawn (a sun that no word touches is a sun in full colour, as in the original), and the share is measured on the
//! blocks of the canvas that the column stands over and on no other. A scene whose tones the words bear shows
//! whole; a bright one on a dark look, or a dark one on a light look, shows quietly under the words, and the words read in every case. What was measured is kept with the pictures it was measured on, the
//! colours of the look and the blocks the column stands over (a look that changes, or a pane that is resized, measures again), so a frame looks at no pixel. The parts of a drawing (a flipper, a leaf, a flake) are not read each in blocks of its own picture, which would make
//! a crop as strong as a whole block of the canvas: each is laid over the canvas and read in the blocks of the canvas (`scene_tones`).
//!
//! THE CLOCK AND THE MOTION. The scene lives by the field's clock (`rhythm`) as the pictures of `backdrops` do: it comes over 0.4 s once its pictures are all read, STAYS behind the Thread when the first message comes (the
//! veil then rises from the empty room's strength to a conversation's over half a second: `backdrops::Calm`, `CONVERSATION_SHARE`; a state or a sheet over the pane dissolves it), follows
//! the pointer only while the window is in front and this pane has the keyboard, and rests after twenty seconds without input with its layers where they lie. A window that asked for less motion and a
//! scripted run (`widgets::moves()`) draw the still picture: every layer at rest with no depth, whole at once, the same in every frame; a scene that says `reduced_motion = "off"` draws nothing there, the
//! plain ground. A picture that is still being read draws nothing yet (a scene never shows with only some of its layers), and one that cannot be decoded is left out and the others are drawn.
//!
//! THE SCENE'S OWN MOTION. A layer may have a table of keys that says what it does while the scene lives (`plugin_proto::LayerMotion`: it drifts, sways, winks, steps, crosses the room), and the person may
//! slow it (`Pace`: normal, calm, off). The scene has a clock of its own that runs wherever the scene is shown, in the empty Thread and behind a conversation alike (a scene that stood still from the first message on
//! was the owner's second complaint of it, A1212), while the pane may move (the window in front, the keyboard here), at the pace the person chose, so a window that is behind another, a pane that has not the keyboard,
//! a window that asked for less motion and a scene whose motion is off draw the scene as it was composed and ask for NO frame.
//! Every layer's pose is a function of that one number (`plugin_scenes::motion`), so a layer is in the same place at the same second on every machine. The clock is moved on, and the poses are worked out,
//! when the Thread is built (`layers`), and the layers are painted from them: a layer that shows only part of itself needs an element of its own whose opacity is the pose's (the painter cannot set one in a
//! picture), so a scene that has such a layer is a canvas that works the frame out (`layer`) and one canvas for each layer and for the veil, and every other scene is the one canvas it was. The next frame is
//! asked for only when some layer's pose would be a step away that shows (`LayerMotion::wait`): a cloud that goes three pixels a second is drawn every third of a second, a table of steps at the moment of the
//! jump, and never more than thirty a second.

use super::backdrops::{self, MARK};
use super::glyph_field::paint::MIN_WIDTH;
use super::glyph_field::rhythm::{self, Heard, Shown};
use super::glyph_field::surface::{corners_over, painter_corners, reach};
#[cfg(target_os = "macos")]
use super::shader_scenes;
use super::{COLUMN, ChatView, pane};
use crate::design::continuous::Radii;
use crate::layout::Rect;
use crate::picture_cache::{self, Picture};
use crate::plugin_scenes::motion::{LONGEST_WAIT, MOST_FRAMES, Pose, Quantum};
use crate::plugin_scenes::nest;
#[cfg(test)]
use crate::plugin_scenes::Pace;
use crate::plugin_scenes::{Effect, ReducedMotion, SceneData, SceneLayer};
use crate::probe;
use crate::scale;
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::{AnyElement, App, Bounds, ContentMask, Context, Corners, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, RenderImage, Rgba, Styled, WeakEntity, Window, canvas, div, fill, point, px, size};
use std::cell::RefCell;
use std::ops::Range;
#[cfg(test)]
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How stiff the spring is that the layers hang on, and how hard it is damped: a little under the damping that would stop it without an overshoot, so that a layer settles softly. The numbers are of
/// the second.
const STIFFNESS: f32 = 140.0;
const DAMPING: f32 = 20.0;
/// The step the spring is worked in, in seconds: arithmetic that is steady however long a frame took.
const STEP: f32 = 1.0 / 120.0;
/// The most time one frame gives the spring, in seconds: a window that was not drawn for a minute does not throw the layers across the room when it is drawn again.
const LONGEST: f32 = 0.25;
/// How near its target (in halves of the room) and how slow the spring has to be to be at rest, and then it is exactly there.
const AT_REST: f32 = 0.002;
const SLOW: f32 = 0.02;
/// How fast the pointer's pull comes up with how awake the person is, as the dots' does: whole from a third of the light on, so that a hand that comes to a room at rest is answered at once and the
/// layers still go home over the last second or so before the rest.
const FOLLOW_RISE: f32 = 3.0;
/// How much more than a layer's travel its picture reaches past the card on each side: the spring swings a little past its target (less than one part in a hundred), and an edge of the picture
/// must never show for it.
const SWING: f32 = 1.03;
/// The least alpha that is worth a quad: a veil that has less is not painted.
const MIN_ALPHA: f32 = 0.0025;
/// How long a scene waits for its next frame while the breath of waiting shows, in seconds, and how much of the scene's colour the cool tint of trouble is at its whole.
const BREATH_WAIT: f32 = 1.0 / 12.0;
/// How soon, in seconds, the scene looks again while a picture of a turning part is on its way from the threads that make it, so that it is drawn in the frame after it is made and not at the scene's own next step.
const PICTURE_WAIT: f32 = 1.0 / 50.0;
const COOL: f32 = 0.30;
/// The most seconds one frame moves the scene's own clock by: a window that was not drawn for a minute while the scene ran (it was asked for nothing) does not jump a minute of its loops.
const LONGEST_GAP: f32 = 30.0;
/// How many blocks across and down a picture is looked at in (a picture with fewer pixels than that is looked at in the pixels it has), and how many points of each block are read.
const BLOCKS: (usize, usize) = (16, 12);
const READ_ACROSS: usize = 16;

// ---- the spring ------------------------------------------------------------------------------------------------

/// The spring that the layers hang on: where it is and how fast it goes, on the two axes, in halves of the room (-1 is the left or top edge's pull, 1 the right or foot's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    at: [f32; 2],
    speed: [f32; 2],
}

impl Spring {
    /// Where the spring is.
    pub fn at(self) -> [f32; 2] {
        self.at
    }

    /// Lets `seconds` go by with the spring pulled towards `target`, in steps of `STEP`, and no more than `LONGEST` of them. A spring that is at rest is exactly at its target.
    pub fn advance(&mut self, target: [f32; 2], seconds: f32) {
        let mut left = seconds.clamp(0.0, LONGEST);
        while left > 0.0 {
            let step = left.min(STEP);
            for (axis, goal) in target.iter().enumerate() {
                let push = STIFFNESS * (goal - self.at[axis]) - DAMPING * self.speed[axis];
                self.speed[axis] += push * step;
                self.at[axis] += self.speed[axis] * step;
            }
            left -= step;
        }
        if self.is_at(target) {
            *self = Spring { at: target, speed: [0.0; 2] };
        }
    }

    /// Whether the spring is at its target and still: nothing more is to be drawn of it.
    pub fn is_at(self, target: [f32; 2]) -> bool {
        (0..2).all(|axis| (target[axis] - self.at[axis]).abs() <= AT_REST && self.speed[axis].abs() <= SLOW)
    }
}

/// Where the pointer pulls the layers: -1 to 1 across and down the room (the middle of the room is no pull), as much of it as `follow` (0 to 1: how awake the person is) lets it. None where there is
/// no pointer in the room.
pub fn pull(pointer: Option<(f32, f32)>, room: (f32, f32), follow: f32) -> [f32; 2] {
    let Some((x, y)) = pointer else { return [0.0; 2] };
    if room.0 <= 0.0 || room.1 <= 0.0 {
        return [0.0; 2];
    }
    let follow = follow.clamp(0.0, 1.0);
    [((x / room.0).clamp(0.0, 1.0) * 2.0 - 1.0) * follow, ((y / room.1).clamp(0.0, 1.0) * 2.0 - 1.0) * follow]
}

// ---- where a layer lies ----------------------------------------------------------------------------------------

/// Where the picture of `layer` lies, in points from the room's corner: fitted to cover the box that is `card` and, on each side, as much more as the layer can travel and the spring can swing past
/// its target (so that it covers `card` wherever the spring takes it), in the middle of the box, and moved by `at` (the spring, in halves of the room) times what the layer can travel. `picture` is
/// the picture's size in pixels, which only its proportions are taken from. None for a picture that has no size. The painter asks `place_posed` with the pose of the moment; this is the same at rest, for the tests.
#[cfg(test)]
pub fn place(card: Rect, layer: &SceneLayer, scene: &SceneData, picture: (f32, f32), at: [f32; 2]) -> Option<Rect> {
    place_posed(card, layer, scene, picture, at, Pose::at_rest(1.0))
}

/// The same, with the layer's own motion on top of the spring's: the picture is moved by the pose's shares of its own width and height, and nothing else about its place changes (it is not grown: a layer that
/// moves has nothing at its edges that the shift would show).
pub fn place_posed(card: Rect, layer: &SceneLayer, scene: &SceneData, picture: (f32, f32), at: [f32; 2], pose: Pose) -> Option<Rect> {
    if picture.0 <= 0.0 || picture.1 <= 0.0 {
        return None;
    }
    let reach = layer.depth * scene.follow.factor();
    let travel = (scene.parallax.0 * reach, scene.parallax.1 * reach);
    let (more_x, more_y) = (travel.0.abs() * SWING, travel.1.abs() * SWING);
    let boxed = Rect::new(card.x - more_x, card.y - more_y, card.w + 2.0 * more_x, card.h + 2.0 * more_y);
    // A picture with a bleed holds more than the room shows, the same share of it on every side, so what is the room's is the picture's size over `1 + 2 * bleed`: that is what covers the box, and the rest lies beyond it.
    let held = 1.0 + 2.0 * layer.bleed;
    let fit = (boxed.w / (picture.0 / held)).max(boxed.h / (picture.1 / held));
    let (width, height) = (picture.0 * fit, picture.1 * fit);
    Some(Rect::new(boxed.x + (boxed.w - width) / 2.0 + travel.0 * at[0] + pose.x * width, boxed.y + (boxed.h - height) / 2.0 + travel.1 * at[1] + pose.y * height, width, height))
}

// ---- how much of a scene the words bear ------------------------------------------------------------------------

/// The colours a picture has, a block at a time: `bgra` is the picture's pixels as the window holds them (blue, green, red and alpha, the colour not multiplied by the alpha), `width` and `height`
/// its size. Each block's colour is the mean of the pixels it reads (transparent ones count for nothing in the colour and for what they are in the alpha), and a block that is all but see-through is left
/// out. The words of the Thread are read against what is round them, so a single bright pixel is not a place and a bright block is.
pub fn tones_of(bgra: &[u8], width: usize, height: usize) -> Vec<Hsla> {
    blocks_of(bgra, width, height).into_iter().map(|(_, tone)| tone).collect()
}

/// The same blocks as `tones_of`, each with the column it lies in (0 up to `BLOCKS.0`): the veil is measured on the columns that the words stand over (`scene_veil`).
pub fn blocks_of(bgra: &[u8], width: usize, height: usize) -> Vec<(usize, Hsla)> {
    if width == 0 || height == 0 || bgra.len() < width * height * 4 {
        return Vec::new();
    }
    let (cols, rows) = (BLOCKS.0.min(width), BLOCKS.1.min(height));
    let mut tones = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        let (top, foot) = (row * height / rows, ((row + 1) * height / rows).max(row * height / rows + 1));
        for col in 0..cols {
            let (left, right) = (col * width / cols, ((col + 1) * width / cols).max(col * width / cols + 1));
            let (along, down) = (((right - left) / READ_ACROSS).max(1), ((foot - top) / READ_ACROSS).max(1));
            let (mut blue, mut green, mut red, mut alpha, mut read) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for y in (top..foot).step_by(down) {
                for x in (left..right).step_by(along) {
                    let at = (y * width + x) * 4;
                    let own = f32::from(bgra[at + 3]) / 255.0;
                    blue += f32::from(bgra[at]) / 255.0 * own;
                    green += f32::from(bgra[at + 1]) / 255.0 * own;
                    red += f32::from(bgra[at + 2]) / 255.0 * own;
                    alpha += own;
                    read += 1.0;
                }
            }
            if read == 0.0 || alpha / read < 0.02 {
                continue;
            }
            // A picture narrower than the blocks across it has fewer columns, each as wide as the canvas's own would be.
            tones.push((col * BLOCKS.0 / cols, Rgba { r: red / alpha, g: green / alpha, b: blue / alpha, a: alpha / read }.into()));
        }
    }
    tones
}

/// How much of the scene the words of the Thread bear, 0 to 1, in the look `theme`: the most of the pictures under which the text, the dim and the faint words still read what the look lint asks of
/// them over the pane with the tone on it, at the place where the tones are strongest (`backdrops::bearable`: the same rule the look's own backgrounds are held to).
pub fn share_for(theme: &Theme, tones: &[Hsla]) -> f32 {
    let places: Vec<Vec<Hsla>> = tones.iter().map(|tone| vec![*tone]).collect();
    backdrops::bearable(theme, &places)
}

/// How much of the scene the words bear where they stand: `share_for` over the places of the columns `columns` of the canvas and no others, which is what the reading column is laid over (`scene_veil`).
/// The margins have no words and are not asked.
pub fn share_in(theme: &Theme, blocks: &[(usize, Hsla)], columns: &Range<usize>) -> f32 {
    let tones: Vec<Hsla> = blocks.iter().filter(|(column, _)| columns.contains(column)).map(|(_, tone)| *tone).collect();
    share_for(theme, &tones)
}

/// What was measured of a scene's pictures, with what it was measured on: the pictures (by the number each decoded one has, an unreadable one by none) and the colours of the look that the words read in.
/// `blocks` are the places the words are read against, each with the column of the canvas it lies in; `shares` what the words bear of the places of a run of columns, kept for the runs that were asked (a
/// window keeps one width for a long time, and the share is found again only for a run that was not asked yet).
struct Measured {
    pictures: Vec<usize>,
    look: [Hsla; 4],
    blocks: Vec<(usize, Hsla)>,
    shares: Vec<(Range<usize>, f32)>,
}

/// How many runs of columns a measure keeps the share of: the window's width, and a few of the widths it passes through when it is dragged.
const RUNS_KEPT: usize = 8;

// ---- what one frame is -----------------------------------------------------------------------------------------

/// What the painter keeps from one frame to the next, for the Thread (`Glyphs::scene`): which scene it is of, the spring, when the pictures were first all read, and what was measured of them.
#[derive(Default)]
pub struct State {
    pictures: Option<Kept>,
    spring: Spring,
    stepped: Option<Instant>,
    ready: Option<Instant>,
    measured: Option<Measured>,
    /// How calm the background of the Thread stands (`backdrops::Calm`): it belongs to the Thread and not to the scene, so a change of the scene does not start it over, and the pictures of
    /// `backdrops` that are drawn by code keep theirs here too.
    calm: backdrops::Calm,
    /// The scene's own clock, the seconds of its motion that have gone.
    clock: SceneClock,
    /// The pose of each layer as `poses` worked it out when the Thread was last built; none (every layer at rest) before that.
    poses: Vec<Pose>,
    /// The pictures made for the parts that turn or shear, kept while they serve (`parts::Turns`).
    turns: parts::Turns,
    /// What the last frame of a scene whose layers are canvases of their own left to paint (`layer`, `moving_layer`, `veil`), with the card it was worked for.
    drawn: Option<Rc<Drawn>>,
    /// The picture of the effect the scene wears, with what it was made from; it stays when the scene changes, so that the next frame can give it up to the window's atlas.
    effect: Option<Held>,
    /// The plate of the veil, as one picture over the card (`scene_veil::plate`), with what it was made from; kept like the effect's.
    plate: Option<PlateHeld>,
    /// The sound of the scene (`sound`): what the Thread's items said when it last listened, and when the next event of the ambience is due. It belongs to the Thread, like the session.
    sound: sound::Voice,
    /// What the show of fireworks has read of the Thread's rows, for the word "merged" (`fireworks::Word`): every Thread is looked at, with a scene or without.
    merged: fireworks::Word,
    /// How the session behind the scene stands and how far the scene shows it (`answer`): they belong to the Thread, so a change of the scene does not start them over.
    session: answer::Session,
    levels: answer::Levels,
    levels_at: Option<Instant>,
    /// How far each layer's own clock is ahead of (or behind) the scene's, in seconds, for the layers that go quicker or slower with the work (`answer::extra_of`): it changes only as the scene's clock does.
    extra: Vec<f64>,
    /// What the ears of the hand heard, and what the hand has raised in the scene (`answer::Field`): the first is shared with the listeners of each frame.
    touches: Rc<RefCell<answer::Touches>>,
    field: Rc<RefCell<answer::Field>>,
    /// The program that draws the scene by the pixel while it runs (`program`), and the name of the one that could not be started for this scene, which is not tried again.
    #[cfg(target_os = "macos")]
    shader: Option<shader_scenes::Live>,
    #[cfg(target_os = "macos")]
    shader_failed: Option<&'static str>,
    /// The last frame the program made, which the window's atlas holds until a frame gives it up.
    #[cfg(target_os = "macos")]
    shader_held: Option<program::Taken>,
}

/// The scene's own clock: how many seconds of its motion have gone (at the pace the person chose: a calm scene's clock runs at half the window's) and when it was last moved on. A clock that did not run in
/// the last frame has no moment, so that the time the scene did not run is not counted when it runs again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneClock {
    pub seconds: f64,
    moved_at: Option<Instant>,
}

impl SceneClock {
    /// Moves the clock on to `now`: by the time since it was last moved, at `factor` of the window's pace and by no more than `LONGEST_GAP`, where the scene `runs`; where it does not the clock stands, and
    /// forgets when it was last moved. The seconds it has then.
    pub fn advance(&mut self, runs: bool, factor: f32, now: Instant) -> f64 {
        if runs {
            if let Some(last) = self.moved_at {
                self.seconds += f64::from(since(last, now).min(LONGEST_GAP) * factor.max(0.0));
            }
            self.moved_at = Some(now);
        } else {
            self.moved_at = None;
        }
        self.seconds
    }
}

/// A frame as the canvases of the layers of a moving scene paint it: the frame itself and the card and the corners it was worked out for.
struct Drawn {
    output: Output,
    card: Rect,
    radii: Radii,
    theme: Theme,
    /// The room's size, in points from its corner: what the reading column stands in, for the effect.
    room: (f32, f32),
}

/// What the picture of an effect was made from: the look, the tick of the field's clock (which only the letters of the ascii look depend on), the card, each layer's place (to half a point) and opacity, and the
/// veil it lies over (what it leaves in hundredths, how far the scene has come in in fiftieths, and the pane's colour).
#[derive(Clone, Debug, PartialEq)]
struct EffectKey {
    look: effect::Look,
    tick: u32,
    card: [i32; 4],
    layers: Vec<[i32; 5]>,
    veil: [i32; 5],
}

/// The picture of the effect that is held, with what it was made from and when.
struct Held {
    key: EffectKey,
    made: Instant,
    image: Arc<RenderImage>,
}

/// What the plate of the veil was made from: the card and the column's place (to half a point), how much of the scene shows beside the column and under the words and how calm it stands (in 255ths, the
/// plate's own steps), the words' place in the empty room (to half a point) and the pane's colour.
#[derive(Clone, Debug, PartialEq)]
struct PlateKey {
    card: [i32; 4],
    centre: i32,
    outside: i32,
    under: i32,
    tall: i32,
    words: Option<[i32; 2]>,
    ground: [u8; 3],
}

/// The picture of the plate that is held, with what it was made from.
struct PlateHeld {
    key: PlateKey,
    image: Arc<RenderImage>,
}

/// The scene a state is of: the plugin's id and the scene's, and its layers as they were read.
struct Kept {
    plugin: String,
    id: String,
    layers: Vec<SceneLayer>,
}

impl Kept {
    fn of(scene: &SceneData) -> Kept {
        Kept { plugin: scene.plugin.clone(), id: scene.id.clone(), layers: scene.layers.clone() }
    }

    /// Whether `scene` is the same pictures: a scene whose plugin, id and layers are as they were keeps its spring and its arrival, though what the person lets it move has changed.
    fn is_of(&self, scene: &SceneData) -> bool {
        self.plugin == scene.plugin && self.id == scene.id && self.layers == scene.layers
    }
}

/// One layer of a frame: where its picture lies and the picture (and, for the tests, the file it came from).
struct Placed {
    /// Which layer of the scene it is.
    index: usize,
    #[cfg(test)]
    file: PathBuf,
    at: Rect,
    image: Arc<RenderImage>,
}

/// One layer's lines in a frame: which layer, how wide a line is (points), the colour, and each line that shows something, in the room.
struct Stroked {
    index: usize,
    width: f32,
    color: [u8; 3],
    lines: Vec<strokes::Stroke>,
}

/// What a frame is made of.
struct Input<'a> {
    scene: &'a SceneData,
    theme: &'a Theme,
    pictures: &'a [Picture],
    /// The room's size, and the card the Thread stands in (the room and what the card has round it), in points from the room's corner.
    room: (f32, f32),
    card: Rect,
    pointer: Option<(f32, f32)>,
    /// How awake the person is, 0 to 1, and how much of the scene the clock lets show (the arrival and the dissolving).
    awake: f32,
    fade: f32,
    /// Whether the pointer counts (the pane may move) and whether this is the still picture.
    follows: bool,
    still: bool,
    /// How calm the Thread asks the scene to stand: 0 in the empty room, 1 behind a conversation, none where it is on its way out and keeps what it had (`backdrops::calm_of`).
    calm: Option<f32>,
    now: Instant,
    /// Whether the scene's clock runs in this frame (see `runs`): its next frame is asked for only then.
    runs: bool,
    /// How many device pixels a point is on this screen, which is what the step of a pose that shows is measured in.
    pixels: f32,
    /// How high the room is over the block of words that stands in the middle of the empty Thread (the field, its row and the starters), in points, as the last frame that had it there measured it; none before one.
    block: Option<f32>,
    /// How much room the Thread keeps at the foot of the room for the field and what is docked over it, in points (`ChatView::field_room`); none while the field stands in the middle of the room. Only
    /// the programs of the scenes read it, and those are the app's on macOS.
    #[cfg(target_os = "macos")]
    foot: Option<f32>,
}

/// What a frame paints: the layers, how much of the scene shows and how, and whether anything of it is still on its way (a frame is asked for then). For the tests it also says where the pointer pulled
/// and where the spring was.
struct Output {
    placed: Vec<Placed>,
    /// The lines of the layers that draw lines (`strokes`), as the frame left them.
    stroked: Vec<Stroked>,
    share: f32,
    /// How calm the scene stands in this frame: `backdrops::calmed` of it is what is left of `share` behind a conversation.
    calm: f32,
    fade: f32,
    #[cfg(test)]
    pull: [f32; 2],
    #[cfg(test)]
    spring: [f32; 2],
    settled: bool,
    /// How long, in seconds of the window's clock, the scene's own motion may go before a frame shows it (`next_wait`); none where its clock does not run.
    wait: Option<f32>,
    /// How much more (positive) or less (negative) of the scene shows for the session (`answer::Levels::lift`), and how far it is cooled by trouble, 0 to 1.
    lift: f32,
    trouble: f32,
    /// What `Input::block` said: where the words of the empty room stand, for the plate of the veil.
    block: Option<f32>,
}

fn since(from: Instant, to: Instant) -> f32 {
    to.saturating_duration_since(from).as_secs_f32()
}

impl State {
    /// The frame: none while a picture of the scene is still being read or none can be read, else the layers where they lie and how much of them shows. The spring is worked by the time since the
    /// last frame, and the scene is measured when its pictures are first all there (or the look changed).
    fn frame(&mut self, input: &Input<'_>) -> Option<Output> {
        self.keep_for(input.scene);
        if input.pictures.iter().any(|picture| matches!(picture, Picture::Reading)) {
            return None;
        }
        let images: Vec<Option<&Arc<RenderImage>>> = input
            .pictures
            .iter()
            .map(|picture| match picture {
                Picture::Ready(image) => Some(image),
                Picture::Reading | Picture::Unreadable => None,
            })
            .collect();
        if images.iter().all(Option::is_none) {
            return None;
        }
        // The words are measured against what the scene shows at rest: a layer that only a moving scene shows (it has no opacity at rest) is no part of the picture they read against.
        let at_rest: Vec<Option<&Arc<RenderImage>>> = images.iter().zip(&input.scene.layers).map(|(image, layer)| if layer.rest > 0.0 { *image } else { None }).collect();
        // The words stand in the reading column, so the veil is measured on the blocks of the canvas that the column is over, and lies there (`scene_veil`): the picture is as wide over the card as the scene's
        // canvas says, or as its own proportions where it says none.
        let aspect = input.scene.canvas.or_else(|| images.iter().flatten().next().map(|image| image.size(0)).map(|size| usize::from(size.width) as f32 / usize::from(size.height).max(1) as f32)).unwrap_or(nest::DEFAULT_ASPECT);
        let columns = veil::block_columns(input.card, aspect, input.room.0 / 2.0, COLUMN, BLOCKS.0);
        let share = self.share(input.theme, &at_rest, &input.scene.layers, &columns);
        let calm = self.calm.step(input.calm, input.now, input.still);
        let ready = *self.ready.get_or_insert(input.now);
        let arrived = if input.still { 1.0 } else { rhythm::arrival(since(ready, input.now)) };
        let target = if input.still || !input.follows || !input.scene.travels() { [0.0; 2] } else { pull(input.pointer, input.room, (input.awake * FOLLOW_RISE).min(1.0)) };
        if input.still {
            self.spring = Spring::default();
            self.stepped = None;
        } else {
            if let Some(last) = self.stepped {
                self.spring.advance(target, since(last, input.now));
            }
            self.stepped = Some(input.now);
        }
        let layers = &input.scene.layers;
        let poses: Vec<Pose> = if self.poses.len() == layers.len() { self.poses.clone() } else { layers.iter().map(|layer| Pose::at_rest(layer.rest)).collect() };
        // What each layer is once the layers that carry it are put to it: the map of its canvas and how much of it shows.
        let worlds = nest::worlds(input.scene, &poses);
        let device = parts::device_of(input.pixels);
        // While the scene runs the pictures of its turning parts are made on threads of their own and the window draws what it has until they are there (`scene_parts::Turns::begin_live`).
        self.turns.begin_live(input.runs && !input.still);
        // How many device pixels each placed picture is across and down: what a step of its pose that shows is measured in. A node, and a layer that carries others, move more than their own picture: they
        // are measured in the pixels of the whole canvas.
        let mut sizes: Vec<Option<(f32, f32)>> = vec![None; layers.len()];
        let mut placed: Vec<Placed> = Vec::with_capacity(layers.len());
        for (index, (layer, image)) in layers.iter().zip(&images).enumerate() {
            let (world, opacity) = worlds[index];
            let carries = layers.iter().any(|other| other.follows == Some(index));
            if layer.is_node() || carries {
                let canvas = parts::canvas_of(input.card, layer, input.scene, input.scene.canvas.unwrap_or(nest::DEFAULT_ASPECT), self.spring.at());
                sizes[index] = Some((canvas.height * canvas.aspect * device, canvas.height * device));
            }
            // A layer that shows nothing in this pose is not placed.
            let Some(image) = *image else { continue };
            if opacity < MIN_ALPHA {
                continue;
            }
            let picture = image.size(0);
            let picture = (usize::from(picture.width) as f32, usize::from(picture.height) as f32);
            let (at, shown) = if layer.is_part() || poses[index].is_affine() {
                // A part of a drawing, or a layer that turns, grows or shears: it lies where its map says on the canvas.
                let canvas = parts::canvas_of(input.card, layer, input.scene, input.scene.canvas.unwrap_or(picture.0 / picture.1), self.spring.at());
                let Some(map) = nest::laid(canvas, nest::frame_of(layer), picture, world) else { continue };
                let Some(pair) = self.turns.place(index, image, map, device) else { continue };
                pair
            } else {
                let Some(at) = place_posed(input.card, layer, input.scene, picture, self.spring.at(), poses[index]) else { continue };
                (at, image.clone())
            };
            if sizes[index].is_none() {
                sizes[index] = Some((at.w * device, at.h * device));
            }
            placed.push(Placed {
                index,
                #[cfg(test)]
                file: layer.file.clone(),
                at,
                image: shown,
            });
        }
        // The lines of the layers that draw lines: each line of a layer is at its own place in the layer's loop, so they are worked out here from the scene's clock and not from the one pose of the layer.
        let animated = !input.still && (input.scene.moves() || input.scene.reacts());
        let mut stroked: Vec<Stroked> = Vec::new();
        for (index, layer) in layers.iter().enumerate() {
            let Some(lines) = &layer.strokes else { continue };
            // How much of the layers that carry it shows: the lines' own opacity is each line's, from its own table.
            let carried = layer.follows.filter(|parent| *parent < index).map_or(1.0, |parent| worlds[parent].1);
            if carried < MIN_ALPHA {
                continue;
            }
            let aspect = input.scene.canvas.unwrap_or(nest::DEFAULT_ASPECT);
            let canvas = parts::canvas_of(input.card, layer, input.scene, aspect, self.spring.at());
            let seconds = self.clock.seconds + self.extra.get(index).copied().unwrap_or(0.0);
            let motion = if animated { layer.motion.as_ref() } else { None };
            let drawn = strokes::lines_of(lines, motion, layer.rest, seconds, carried, canvas.to_room().after(worlds[index].0), canvas.aspect);
            if !drawn.is_empty() {
                stroked.push(Stroked { index, width: lines.width * canvas.height, color: lines.color, lines: drawn });
            }
        }
        let times: Vec<(f64, f32)> = layers.iter().enumerate().map(|(index, layer)| (self.clock.seconds + self.extra.get(index).copied().unwrap_or(0.0), answer::rate_of(layer.answer, &self.levels))).collect();
        let mut wait = next_wait(input.scene, &times, input.runs, &sizes);
        // The breath of waiting changes as the seconds go, and is drawn at a slow pace of its own.
        if !input.still && self.levels.breathes() {
            wait = Some(wait.map_or(BREATH_WAIT, |least| least.min(BREATH_WAIT)));
        }
        if self.turns.is_waiting() {
            wait = Some(wait.map_or(PICTURE_WAIT, |least| least.min(PICTURE_WAIT)));
        }
        let (lift, trouble) = if input.still { (0.0, 0.0) } else { (self.levels.lift(), self.levels.trouble) };
        Some(Output {
            placed,
            stroked,
            share,
            calm,
            fade: input.fade * arrived,
            #[cfg(test)]
            pull: target,
            #[cfg(test)]
            spring: self.spring.at(),
            settled: self.spring.is_at(target) && arrived >= 1.0 && self.calm.is_at(input.now) && (input.still || self.levels.is_at(self.session)),
            wait,
            lift,
            trouble,
            block: input.block,
        })
    }

    /// Forgets what was kept of another scene (its spring, its clock, its arrival and what was measured of its pictures) where `scene` is not the one that was kept; the calm of the Thread stays, as it
    /// belongs to the Thread.
    fn keep_for(&mut self, scene: &SceneData) {
        if !self.pictures.as_ref().is_some_and(|held| held.is_of(scene)) {
            let mut turns = parts::Turns::default();
            turns.adopt(self.turns.give_up());
            *self = State {
                pictures: Some(Kept::of(scene)),
                turns,
                calm: self.calm,
                effect: self.effect.take(),
                plate: self.plate.take(),
                session: self.session,
                levels: self.levels,
                levels_at: self.levels_at,
                touches: self.touches.clone(),
                field: self.field.clone(),
                #[cfg(target_os = "macos")]
                shader_held: self.shader_held.take(),
                ..State::default()
            };
        }
    }

    /// Lets the levels of the session go by to `now` with the session as it stands (`answer::Levels`): they ease, so a state that came or cleared is shown over some seconds and never jumps.
    fn step_levels(&mut self, scene: &SceneData, session: answer::Session, now: Instant) {
        self.keep_for(scene);
        let seconds = self.levels_at.map_or(0.0, |last| since(last, now));
        self.levels_at = Some(now);
        self.session = session;
        self.levels.step(session, seconds);
    }

    /// Where each layer of `scene` is at `now`, with the scene's clock moved on to it: a layer whose table says how it moves takes the pose of the clock where the scene `animated` (it has such a layer,
    /// the person has not turned it off and the window may move), and every other layer is at rest. The clock itself runs only where `runs` (the scene is shown, in the empty room or behind a conversation, and its pane
    /// may move), at the pace the person chose. What is worked out here is what the frame is drawn from, and the opacity of each layer's own element is the pose's.
    fn poses(&mut self, scene: &SceneData, animated: bool, runs: bool, now: Instant) -> Vec<Pose> {
        self.keep_for(scene);
        let before = self.clock.seconds;
        let seconds = self.clock.advance(runs, scene.answers.pace.factor(), now);
        self.extra.resize(scene.layers.len(), 0.0);
        for (extra, layer) in self.extra.iter_mut().zip(&scene.layers) {
            *extra += answer::extra_of(layer.answer, seconds - before, &self.levels);
        }
        let lean = if animated { self.field.borrow().lean() } else { [0.0; 2] };
        let poses: Vec<Pose> = scene
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| {
                let pose = match &layer.motion {
                    Some(motion) if animated => motion.pose(seconds + self.extra[index], layer.rest),
                    _ => Pose::at_rest(layer.rest),
                };
                if animated { answer::answered(layer, pose, &self.levels, lean) } else { pose }
            })
            .collect();
        self.poses.clone_from(&poses);
        poses
    }

    /// The picture of the effect for the frame `drawn`: the one that is held while what it was made from stands, else a new one, and not more often than the field's own tick while the layers are still on their
    /// way (a frame is no reason to make it again); once they have settled it is made at once, so that the picture that stays is made of the layers where they stand. The picture that was held is given up to
    /// the window's atlas when it is replaced. None where no picture can be made.
    fn effect_picture(&mut self, scene: &SceneData, drawn: &Drawn, now: Instant, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
        let answers = &scene.answers;
        let look = effect::Look { effect: answers.effect, strength: answers.strength, density: answers.density };
        let tick = if look.effect == Effect::Ascii { effect::tick_of(self.clock.seconds) } else { 0 };
        let half_points = |value: f32| (value * 2.0).round() as i32;
        let worlds = nest::worlds(scene, &self.poses);
        let opacity_of = |index: usize| worlds.get(index).map_or(1.0, |world| world.1);
        // The effect lies over the veil and is made of the colours the veil leaves: the pane, the share of the layers that the words bear (the effect has its own room kept clear for the column, so what is
        // beside it is made of the scene whole: `scene_veil`), and how far the scene has come in and how calm it stands.
        let ground = Rgba::from(pane(drawn.theme));
        let veil = effect::Veil { pane: [ground.r, ground.g, ground.b], share: 1.0, dynamic: backdrops::calmed(drawn.output.calm) * drawn.output.fade };
        let key = EffectKey {
            look,
            tick,
            card: [half_points(drawn.card.x), half_points(drawn.card.y), half_points(drawn.card.w), half_points(drawn.card.h)],
            layers: drawn.output.placed.iter().map(|placed| [placed.index as i32, half_points(placed.at.x), half_points(placed.at.y), (opacity_of(placed.index) * 50.0).round() as i32, (placed.image.id.0 & 0x7fff_ffff) as i32]).collect(),
            veil: [(veil.share * 100.0).round() as i32, (veil.dynamic * 50.0).round() as i32, (ground.r * 255.0).round() as i32, (ground.g * 255.0).round() as i32, (ground.b * 255.0).round() as i32],
        };
        if let Some(held) = &self.effect {
            let due = drawn.output.settled || since(held.made, now) >= 1.0 / effect::TICKS_A_SECOND;
            if held.key == key || !due {
                return Some(held.image.clone());
            }
        }
        let sources: Vec<effect::Source<'_>> = drawn
            .output
            .placed
            .iter()
            .filter_map(|placed| {
                let picture = placed.image.size(0);
                Some(effect::Source { at: placed.at, bgra: placed.image.as_bytes(0)?, size: (usize::from(picture.width), usize::from(picture.height)), opacity: opacity_of(placed.index) })
            })
            .collect();
        let made = effect::overlay(look, effect::Room { size: drawn.room, column: COLUMN }, drawn.card, &sources, tick, veil)
            .and_then(|overlay| image::RgbaImage::from_raw(overlay.width as u32, overlay.height as u32, overlay.bgra))
            .map(|buffer| Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])));
        if let Some(old) = self.effect.take() {
            cx.drop_image(old.image, Some(window));
        }
        let image = made?;
        self.effect = Some(Held { key, made: now, image: image.clone() });
        Some(image)
    }

    /// The picture of the plate of the veil for the frame `output` over `card`: the one that is held while what it was made from stands, else a new one, and the one that was held is given up to the window's atlas
    /// when it is replaced. None where the card has no size to make one for.
    fn plate_picture(&mut self, output: &Output, card: Rect, room: (f32, f32), theme: &Theme, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
        let (under, shown) = (shown_of(output), margin_of(output));
        let words = output.block.map(|over| (over, room.1 - over));
        let ground = Rgba::from(pane(*theme));
        let half_points = |value: f32| (value * 2.0).round() as i32;
        let steps = |value: f32| (value * 255.0).round() as i32;
        let bytes = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
        let key = PlateKey {
            card: [half_points(card.x), half_points(card.y), half_points(card.w), half_points(card.h)],
            centre: half_points(room.0 / 2.0),
            outside: steps(shown),
            under: steps(under),
            tall: steps(output.calm),
            words: words.map(|(first, last)| [half_points(first), half_points(last)]),
            ground: [bytes(ground.r), bytes(ground.g), bytes(ground.b)],
        };
        if let Some(held) = &self.plate
            && held.key == key
        {
            return Some(held.image.clone());
        }
        let made = veil::plate(card, room.0 / 2.0, COLUMN, shown, under, words, output.calm)
            .and_then(|plate| image::RgbaImage::from_raw(plate.cols as u32, plate.rows as u32, plate.bgra(key.ground)))
            .map(|buffer| Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])));
        if let Some(old) = self.plate.take() {
            cx.drop_image(old.image, Some(window));
        }
        let image = made?;
        self.plate = Some(PlateHeld { key, image: image.clone() });
        Some(image)
    }

    /// How much of the scene the words bear where they stand, the columns `columns` of the canvas: what was measured of these pictures in this look, or the measure now (the pictures that were read are looked
    /// at once, and again only when they or the colours of the look are others; the share of a run of columns is found once for the run).
    fn share(&mut self, theme: &Theme, images: &[Option<&Arc<RenderImage>>], layers: &[SceneLayer], columns: &Range<usize>) -> f32 {
        let pictures: Vec<usize> = images.iter().map(|image| image.map_or(usize::MAX, |image| image.id.0)).collect();
        let look = [pane(*theme), theme.text, theme.text_dim, theme.text_faint];
        if !self.measured.as_ref().is_some_and(|held| held.pictures == pictures && held.look == look) {
            let mut blocks = Vec::new();
            let mut parts = Vec::new();
            for (image, layer) in images.iter().zip(layers) {
                let Some(image) = image else { continue };
                let picture = image.size(0);
                let Some(bytes) = image.as_bytes(0) else { continue };
                let (width, height) = (usize::from(picture.width), usize::from(picture.height));
                // A part of a drawing is read in the blocks of the canvas, a picture that is the whole canvas in the blocks of its own (which are the same).
                if layer.is_part() {
                    parts.push(tones::Part { bgra: bytes, width, height, frame: nest::frame_of(layer) });
                } else {
                    blocks.extend(blocks_of(bytes, width, height));
                }
            }
            blocks.extend(tones::blocks_of_parts(&parts));
            self.measured = Some(Measured { pictures, look, blocks, shares: Vec::new() });
        }
        let Some(held) = self.measured.as_mut() else { return 1.0 };
        if let Some((_, share)) = held.shares.iter().find(|(run, _)| run == columns) {
            return *share;
        }
        let share = share_in(theme, &held.blocks, columns);
        if held.shares.len() >= RUNS_KEPT {
            held.shares.remove(0);
        }
        held.shares.push((columns.clone(), share));
        share
    }
}

/// How long, in seconds of the window's clock, the scene may go before some layer's pose is a step away that shows (`LayerMotion::wait`, in the pixels each picture has on this screen: `sizes`): the least over
/// the layers, never less than a frame of thirty a second and never more than `LONGEST_WAIT`, which is when the scene looks again though nothing is due, since a layer at a still part of its loop starts on
/// its own time. The scene's clock runs at the person's pace, so a calm scene is waited for twice as long. None where the clock does not run (`runs`), and the scene then asks for nothing.
fn next_wait(scene: &SceneData, times: &[(f64, f32)], runs: bool, sizes: &[Option<(f32, f32)>]) -> Option<f32> {
    let factor = scene.answers.pace.factor();
    if !runs || factor <= 0.0 {
        return None;
    }
    let mut least = LONGEST_WAIT;
    for ((layer, size), (seconds, rate)) in scene.layers.iter().zip(sizes).zip(times) {
        let (Some(motion), Some((width, height))) = (&layer.motion, size) else { continue };
        let quantum = Quantum::of_picture(*width, *height);
        // A layer that goes quicker with the work is a step away that much sooner: its own seconds are the scene's and the work's.
        if let Some(gap) = motion.wait(*seconds, layer.rest, quantum) {
            least = least.min(gap / (factor * rate));
        }
        // The lines of a layer are each at a place of their own in its loop, and one may be on the move while the layer's own place is at rest: each place that a line has is looked at.
        if let Some(lines) = &layer.strokes {
            for phase in strokes::phases_of(lines) {
                if let Some(gap) = motion.wait(*seconds + f64::from(phase) * f64::from(motion.period), layer.rest, quantum) {
                    least = least.min(gap / (factor * rate));
                }
            }
        }
    }
    // The letters of the ascii look change at the field's own rate, so a scene that wears them is looked at as often.
    if scene.answers.wears_effect() && scene.answers.effect == Effect::Ascii {
        least = least.min(1.0 / effect::TICKS_A_SECOND / factor);
    }
    Some(least.max(1.0 / MOST_FRAMES))
}

// ---- the painter -----------------------------------------------------------------------------------------------

/// How much of the scene a frame shows under the words (the reading column): what the words bear of it, what the calm leaves of that, and how far the clock has brought it in.
fn shown_of(output: &Output) -> f32 {
    let base = output.share * backdrops::calmed(output.calm) * output.fade;
    // The session lifts or dims it, and a lift never goes past what the words bear (the share, as the clock has brought it in).
    (base * (1.0 + output.lift)).clamp(0.0, (output.share * output.fade).max(base))
}

/// How much of the scene a frame shows where there are no words, in the margins: all of it as far as the clock has brought it in, which is `fade`, and the session may dim it (trouble) but not lift it
/// past that. No veil lies there, so what the words bear and the calm of a conversation do not touch it (`scene_veil`). It is never less than `shown_of`, so it is also how much of the scene shows anywhere.
fn margin_of(output: &Output) -> f32 {
    (output.fade * (1.0 + output.lift)).clamp(0.0, output.fade)
}

/// Where a rectangle of the room lies in the window, from the bounds of the canvas that stands over the room.
fn area_of(bounds: Bounds<Pixels>, at: Rect) -> Bounds<Pixels> {
    let k = scale::factor();
    Bounds::new(point(bounds.origin.x + px(at.x * k), bounds.origin.y + px(at.y * k)), size(px(at.w * k), px(at.h * k)))
}

/// Paints one layer's picture where the frame placed it, over the card (the visible part is the card, with its corners).
fn paint_picture(placed: &Placed, card: Rect, radii: Radii, bounds: Bounds<Pixels>, window: &mut Window) {
    let corners = painter_corners(radii, scale::factor());
    // A picture that the graphics card cannot take is a layer left out, and the others are drawn.
    let _ = window.paint_image(area_of(bounds, card), area_of(bounds, placed.at), corners, placed.image.clone(), 0, false);
}

/// Paints the veil in the pane's colour over the card: the plate (`scene_veil::plate`), one picture of how much veil lies over each part of the card, stretched over the card with the card's corners. `shown_of`
/// of the pictures is left under the words, `margin_of` beside and over and under them, and the veil comes in between over a feather as a smooth step. Nothing is painted where the veil is less than a quad is worth.
fn paint_veil(output: &Output, card: Rect, radii: Radii, theme: &Theme, plate: Option<&Arc<RenderImage>>, bounds: Bounds<Pixels>, window: &mut Window) {
    let (under, shown) = (shown_of(output), margin_of(output));
    if shown < MIN_ALPHA {
        return;
    }
    // Trouble cools the scene a little: a thin blue-grey over the pictures, under the veil, as much as the scene shows. In a dark window the grey is a dark one: a lighter one added light to a scene that
    // is nearly black and read as a haze, where trouble is meant to read as a scene that has lost its colour.
    if output.trouble > 0.0 {
        let lightness = if theme.appearance == crate::theme::Appearance::Dark { 0.16 } else { 0.55 };
        window.paint_quad(fill(area_of(bounds, card), Hsla { h: 0.58, s: 0.42, l: lightness, a: (COOL * output.trouble * shown).min(1.0) }).corner_radii(painter_corners(radii, scale::factor())));
    }
    // No veil anywhere (the scene shows whole under the words and beside them) is no picture to draw.
    if 1.0 - under < MIN_ALPHA && 1.0 - shown < MIN_ALPHA {
        return;
    }
    if let Some(image) = plate {
        let area = area_of(bounds, card);
        let _ = window.paint_image(area, area, painter_corners(radii, scale::factor()), image.clone(), 0, false);
    }
}

/// Paints a frame: the layers from the back to the front, each in the box of its own over the card (the visible part is the card, with its corners), and over them the veil in the pane's colour, which
/// leaves `share` times `fade` of the pictures under the reading column, and of that what the calm leaves (`backdrops::calmed`: less behind a conversation than in the empty room), and all of them beside
/// it (`paint_veil`). Nothing is painted where that is less than a quad is worth.
fn paint(output: &Output, card: Rect, radii: Radii, theme: &Theme, plate: Option<&Arc<RenderImage>>, bounds: Bounds<Pixels>, window: &mut Window) {
    if margin_of(output) < MIN_ALPHA {
        return;
    }
    for placed in &output.placed {
        paint_picture(placed, card, radii, bounds, window);
    }
    paint_veil(output, card, radii, theme, plate, bounds, window);
}

/// What the last frame of the layer painted, for the window tests.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Painted {
    pub key: String,
    /// Each layer's file and where its picture lay, in points from the room's corner, from the back to the front.
    pub placed: Vec<(PathBuf, Rect)>,
    pub card: Rect,
    /// How much of the scene the words bear (in the reading column), how much of it the clock showed, where the pointer pulled and where the spring was.
    pub share: f32,
    pub fade: f32,
    /// How much of the scene showed in the margins beside the reading column (`margin_of`) and under the words (`shown_of`), after the clock, the calm and the session.
    pub margin: f32,
    pub under: f32,
    /// How calm the scene stood: 0 in the empty room, 1 behind a conversation.
    pub calm: f32,
    pub pull: [f32; 2],
    pub spring: [f32; 2],
    pub awake: f32,
    pub pointer: Option<(f32, f32)>,
    pub still: bool,
    /// How long the scene's own motion may go before a frame shows it, none where its clock did not run.
    pub wait: Option<f32>,
    /// The size in pixels of the picture of the effect the scene wore in this frame, none where it wore none.
    pub effect: Option<(usize, usize)>,
    /// For each layer that drew lines in this frame: the layer, how many lines showed something, and the first of them (its points, in the room).
    pub stroked: Vec<(usize, usize, Vec<[f32; 2]>)>,
    /// The plate of the veil as the frame laid it over the card: its samples across and down and the alpha of each (`scene_veil::plate`); none where no veil could be laid.
    pub plate: Option<(usize, usize, Vec<u8>)>,
    /// Where the words of the empty room stood in this frame, from the room's top to its foot, as far as the plate knew; none where it knew none.
    pub words: Option<(f32, f32)>,
}

#[cfg(test)]
std::thread_local! {
    /// The last frame of the layer on this thread (a window is one thread), or none where it painted nothing.
    pub static LAST: RefCell<Option<Painted>> = const { RefCell::new(None) };
}

/// Forgets what the layer painted.
#[cfg(test)]
pub fn forget_record() {
    LAST.with(|last| *last.borrow_mut() = None);
}

/// What one frame of the layer is made of.
struct Frame {
    scene: Arc<SceneData>,
    theme: Theme,
    awake: f32,
    fade: f32,
    /// How calm the Thread asks the scene to stand (`backdrops::calm_of`).
    calm: Option<f32>,
    /// Whether the pointer counts: the pane may move now (the window in front, the keyboard here) and the scene has a layer that follows it.
    follows: bool,
    /// Whether this is the still picture (a window that asked for less motion, a scripted run).
    still: bool,
    /// Whether the scene's clock runs in this frame: the scene moves, the room has it (the empty Thread or a conversation) and the pane may move.
    runs: bool,
    /// Whether the scene is painted by a canvas for each layer (it has a layer that moves or shows only part of itself, which needs an element of its own) and not by this one.
    split: bool,
    /// Whether the hand is heard in the margins (the pane may move and the scene names an answer to it, or has a program that is told of the hand).
    hand: bool,
    /// The program of the app that draws the scene by the pixel, where the scene names one the window carries and may move (`program::program_of`).
    #[cfg(target_os = "macos")]
    shader: Option<&'static shader_scenes::Program>,
    /// How high the room is over the block of words in the middle of the empty Thread (`Input::block`).
    block: Option<f32>,
    /// How much room the Thread keeps at the foot for the field (`Input::foot`).
    #[cfg(target_os = "macos")]
    foot: Option<f32>,
    /// The corners of the pane's card (`ChatView::card_radii`): the pictures and the veil have them over the card.
    card: Radii,
}

/// The layer: a canvas over the whole room that reads its pictures through the picture cache, works the spring, and paints the layers and the veil over the card the room stands in as far as the card lets
/// it be seen, if the room is wide enough (`MIN_WIDTH`, as the field's is); it puts up the listeners of the pointer, the clicks and the wheel (`rhythm::listen`) for the frame. It takes no room, and it is first
/// in the Thread's root, so the room is painted over it.
fn layer(frame: Frame, heard: Rc<Heard>, state: Rc<RefCell<State>>, touches: Rc<RefCell<answer::Touches>>, view: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            rhythm::listen(window, bounds, &heard, &view);
            if frame.hand {
                answer::listen(window, bounds, &touches, &view);
            }
            let room = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            let wide = room.0 >= MIN_WIDTH;
            heard.set_drawn(wide);
            heard.set_follows(wide && frame.follows);
            if !wide {
                backdrops::forget();
                return;
            }
            let past = reach(bounds, window.content_mask().bounds);
            let card = Rect::new(-past.left, -past.top, room.0 + past.left + past.right, room.1 + past.top + past.bottom);
            let radii = corners_over(past, frame.card);
            let pictures: Vec<Picture> = frame.scene.layers.iter().map(|layer| if layer.is_node() { Picture::Unreadable } else { picture_cache::loaded_layer(&layer.file, window, cx) }).collect();
            let pointer = if frame.follows { heard.pointer() } else { None };
            let input = Input {
                scene: &frame.scene,
                theme: &frame.theme,
                pictures: &pictures,
                room,
                card,
                pointer,
                awake: frame.awake,
                fade: frame.fade,
                follows: frame.follows,
                still: frame.still,
                calm: frame.calm,
                now: rhythm::clock(cx),
                runs: frame.runs,
                pixels: window.scale_factor(),
                block: frame.block,
                #[cfg(target_os = "macos")]
                foot: frame.foot,
            };
            let output = state.borrow_mut().frame(&input);
            // A scene that has a program shows what the program drew in place of its first picture; one that has none gives up what a program of it left in the atlas.
            #[cfg(target_os = "macos")]
            let output = program::drive(&state, frame.shader, &input, output, window, cx);
            // The pictures made for the parts that turned and have been given up are given up to the window's atlas too.
            let retired = state.borrow_mut().turns.take_retired();
            for old in retired {
                cx.drop_image(old, Some(window));
            }
            let Some(output) = output else {
                // Nothing to show yet: the pictures are being read (the window is told when they are), or none of them can be.
                backdrops::forget();
                return;
            };
            probe::note(MARK, bounds);
            // The next frame: the spring's, a thirtieth of a second on while it is still on its way, and the scene's own motion's, where some layer's pose is due to show a step. None of either: none is asked for.
            let spring = if frame.still || output.settled { None } else { Some(1.0 / rhythm::FOLLOW_A_SECOND as f32) };
            let next = match (spring, output.wait) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            #[cfg(test)]
            {
                LAST.with(|last| {
                    *last.borrow_mut() = Some(Painted {
                        key: frame.scene.key(),
                        placed: output.placed.iter().map(|placed| (placed.file.clone(), placed.at)).collect(),
                        card,
                        share: output.share,
                        fade: output.fade,
                        margin: margin_of(&output),
                        under: shown_of(&output),
                        calm: output.calm,
                        pull: output.pull,
                        spring: output.spring,
                        awake: frame.awake,
                        pointer,
                        still: frame.still,
                        wait: output.wait,
                        effect: None,
                        stroked: output.stroked.iter().map(|stroked| (stroked.index, stroked.lines.len(), stroked.lines.first().map(|line| line.points.clone()).unwrap_or_default())).collect(),
                        plate: veil::plate(card, room.0 / 2.0, COLUMN, margin_of(&output), shown_of(&output), output.block.map(|over| (over, room.1 - over)), output.calm).map(|plate| (plate.cols, plate.rows, plate.veil)),
                        words: output.block.map(|over| (over, room.1 - over)),
                    })
                });
            }
            if frame.split {
                state.borrow_mut().drawn = Some(Rc::new(Drawn { output, card, radii, theme: frame.theme, room }));
            } else {
                let plate = state.borrow_mut().plate_picture(&output, card, room, &frame.theme, window, cx);
                paint(&output, card, radii, &frame.theme, plate.as_ref(), bounds, window);
            }
            if let Some(wait) = next {
                heard.settle_in(&view, cx, Duration::from_secs_f32(wait));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The element of one layer of a scene that is painted by a canvas for each layer: its own opacity (the pose's, as the scene's clock gave it when the Thread was built) and a canvas that paints the
/// picture where the last frame of `layer` placed it. It stands over the layers before it and under the ones after.
fn moving_layer(index: usize, opacity: f32, state: Rc<RefCell<State>>) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .opacity(opacity)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let Some(drawn) = state.borrow().drawn.clone() else { return };
                    if margin_of(&drawn.output) < MIN_ALPHA {
                        return;
                    }
                    if let Some(placed) = drawn.output.placed.iter().find(|placed| placed.index == index) {
                        paint_picture(placed, drawn.card, drawn.radii, bounds, window);
                    }
                    paint_strokes(&drawn, index, bounds, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .into_any_element()
}

/// Paints the lines that layer `index` drew in the last frame, over the card (they are cut at its edges): each is a stroke of the layer's width and colour, or a round dot where the line shows a point.
fn paint_strokes(drawn: &Drawn, index: usize, bounds: Bounds<Pixels>, window: &mut Window) {
    let Some(stroked) = drawn.output.stroked.iter().find(|stroked| stroked.index == index) else { return };
    let k = scale::factor();
    let at = |room: [f32; 2]| point(bounds.origin.x + px(room[0] * k), bounds.origin.y + px(room[1] * k));
    let width = (stroked.width * k).max(0.0);
    let [red, green, blue] = stroked.color.map(|part| f32::from(part) / 255.0);
    window.with_content_mask(Some(ContentMask { bounds: area_of(bounds, drawn.card) }), |window| {
        for line in &stroked.lines {
            let colour: Hsla = Rgba { r: red, g: green, b: blue, a: line.alpha }.into();
            let Some(first) = line.points.first() else { continue };
            if line.dot {
                let round = Bounds::centered_at(at(*first), size(px(width), px(width)));
                window.paint_quad(fill(round, colour).corner_radii(Corners::all(px(width / 2.0))));
                continue;
            }
            let mut builder = PathBuilder::stroke(px(width));
            builder.move_to(at(*first));
            for next in &line.points[1..] {
                builder.line_to(at(*next));
            }
            // A line that cannot be made into a path (a number the tessellator refuses) is a line left out, and the others are drawn.
            if let Ok(path) = builder.build() {
                window.paint_path(path, colour);
            }
        }
    });
}

/// The effect a scene wears, as one picture over all of its layers and over the veil (`State::effect_picture`, made of the colours the veil leaves): the card's whole area, with its corners. A scene that wears none, or whose layers are not shown, gives
/// up the picture it held.
fn effect_layer(scene: Arc<SceneData>, state: Rc<RefCell<State>>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let wears = scene.answers.wears_effect();
            let drawn = state.borrow().drawn.clone().filter(|drawn| wears && margin_of(&drawn.output) >= MIN_ALPHA);
            let Some(drawn) = drawn else {
                let held = state.borrow_mut().effect.take();
                if let Some(held) = held {
                    cx.drop_image(held.image, Some(window));
                }
                return;
            };
            let now = rhythm::clock(cx);
            let picture = state.borrow_mut().effect_picture(&scene, &drawn, now, window, cx);
            if let Some(image) = picture {
                #[cfg(test)]
                LAST.with(|last| {
                    if let Some(painted) = last.borrow_mut().as_mut() {
                        let size = image.size(0);
                        painted.effect = Some((size.width.0 as usize, size.height.0 as usize));
                    }
                });
                let card = area_of(bounds, drawn.card);
                let _ = window.paint_image(card, card, painter_corners(drawn.radii, scale::factor()), image, 0, false);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The veil of a scene that is painted by a canvas for each layer: over all the layers, in the pane's colour, as `paint` lays it.
fn veil(state: Rc<RefCell<State>>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let Some(drawn) = state.borrow().drawn.clone() else { return };
            let plate = state.borrow_mut().plate_picture(&drawn.output, drawn.card, drawn.room, &drawn.theme, window, cx);
            paint_veil(&drawn.output, drawn.card, drawn.radii, &drawn.theme, plate.as_ref(), bounds, window);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Whether the scene's own clock runs in a frame, and so whether the scene asks for frames at all: the window may move (`still` is false), the scene has a layer that moves and the person has not turned it
/// off, the pane may move (`keyed`: the window in front, the keyboard here) and the room has the scene at all (`calm` is something: the empty Thread and a conversation both have it, whether or not the
/// agent is at work; none is a background on its way out, which keeps the picture it had). Where it does not run the scene is drawn as it was composed and nothing is asked of the window.
pub fn clock_runs(scene: &SceneData, still: bool, keyed: bool, calm: Option<f32>) -> bool {
    !still && keyed && scene.moves() && calm.is_some()
}

/// The layers of a plugin's scene for the frame the room's clock gave `shown` (none: the window may not move, so the picture is the still one, if the room is one that has it). `on` is whether this frame
/// is a room that has a background (`backdrops::calm_of`: the empty room, or a conversation that no state or sheet covers) and `calm` how calm the scene stands in it, 0 to 1 (none: it is on its way out);
/// `keyed` whether the pane may move (`paint::room`). Where `on` is not so, no layer is made (but for the 400 ms in which a background that was on dissolves). A scene that says
/// `reduced_motion = "off"` makes none either where the window may not move: the plain ground.
pub fn layers(view: &mut ChatView, scene: Arc<SceneData>, on: bool, calm: Option<f32>, keyed: bool, shown: Option<Shown>, cx: &mut Context<ChatView>) -> Vec<AnyElement> {
    let still = !widgets::moves();
    if still && scene.reduced_motion == ReducedMotion::Off {
        backdrops::forget();
        return Vec::new();
    }
    let Some((fade, moment)) = backdrops::clock_of(view, on, keyed, shown) else { return Vec::new() };
    // A scene that names a program the window carries is drawn by it, and is told of the pointer: it moves behind the Thread that is in use as it does in the empty one.
    #[cfg(target_os = "macos")]
    let shader = program::program_of(&scene, still);
    #[cfg(target_os = "macos")]
    let programmed = shader.is_some();
    #[cfg(not(target_os = "macos"))]
    let programmed = false;
    let follows = keyed && !still && (scene.travels() || scene.pointer.is_some() || programmed);
    // The scene's own motion: it runs where the window may move and the scene has a layer that does; its clock runs wherever the scene is shown, in the empty room and behind a conversation, while the pane
    // may move (a window behind another stands the scene still), and where it does not run nothing asks for a frame.
    let animated = !still && (scene.moves() || scene.reacts());
    // The session behind the scene, from what the pane knows of it: it does not start or stop the scene's motion, it says how much quicker the layers go and how much of the scene shows while the agent works.
    let session = if still { answer::Session::default() } else { view.terminal.read(cx).chat().map(|log| answer::Session::of(&log.items, log.working.is_some())).unwrap_or_default() };
    let state = view.glyphs.scene();
    let now = rhythm::clock(cx);
    if !still {
        state.borrow_mut().step_levels(&scene, session, now);
    }
    let runs = clock_runs(&scene, still, keyed, calm) || (programmed && keyed && calm.is_some());
    let wears = scene.answers.wears_effect();
    let split = scene.blends() || wears;
    let worn = scene.clone();
    let hand = follows && scene.pointer.is_some();
    state.borrow().field.borrow_mut().keep_for(if hand { scene.pointer } else { None });
    let hears = hand || (follows && programmed);
    let poses = if split { state.borrow_mut().poses(&scene, animated, runs, now) } else { Vec::new() };
    let theme = view.theme;
    let frame = Frame {
        scene,
        theme,
        awake: moment.lit,
        fade,
        calm,
        follows,
        still,
        runs,
        split,
        hand: hears,
        #[cfg(target_os = "macos")]
        shader,
        block: view.block_room(),
        #[cfg(target_os = "macos")]
        foot: view.field_room(),
        card: view.card_radii(),
    };
    let (touches, field) = {
        let kept = state.borrow();
        (kept.touches.clone(), kept.field.clone())
    };
    let mut elements = vec![layer(frame, view.glyphs.heard(), state.clone(), touches.clone(), cx.entity().downgrade())];
    if split {
        // Each layer's own element shows as much as the layers that carry it leave of it (a node has none: it draws nothing).
        let shown = nest::worlds(&worn, &poses);
        // A layer that draws lines shows each line as its own table says (the lines carry what the layers above them leave), so its element is whole.
        elements.extend(shown.iter().enumerate().filter(|(index, (_, opacity))| worn.layers[*index].draws_lines() || (*opacity >= MIN_ALPHA && !worn.layers[*index].is_node())).map(|(index, (_, opacity))| {
            moving_layer(index, if worn.layers[index].draws_lines() { 1.0 } else { *opacity }, state.clone())
        }));
        elements.push(veil(state.clone()));
        if wears || state.borrow().effect.is_some() {
            elements.push(effect_layer(worn, state));
        }
    }
    if hand {
        elements.push(hand_layer(field, touches, view.glyphs.heard(), theme, cx.entity().downgrade()));
    }
    elements
}

/// What a frame of a Thread tells the sound of the scene it wears (`sound`): whether the person is here (the room shows the scene, the window is in front, the keyboard is in this Thread), what is new in the
/// Thread, the short presses of the hand, and whether a question waits. What the voice asks for is done by the stage; while the ambience plays the Thread asks for a frame each second, so that its events come
/// and a Thread that stops being drawn is noticed. A Thread that wears no scene with a sound, and has none playing, costs nothing here.
pub fn hear(view: &mut ChatView, scene: Option<&Arc<SceneData>>, on: bool, window: &mut Window, cx: &mut Context<ChatView>) {
    let state = view.glyphs.scene();
    // A turn that has just ended with the word "merged" in what the agent said sets a show of fireworks off, in any Thread (a scene is no part of it). What comes while the agent is not up yet is a history
    // that loads: it is read as seen, and no cue of the sound is made of it either.
    let (ready, said) = {
        let log = view.terminal.read(cx).chat();
        let ready = log.is_none_or(|log| log.ready);
        let items = log.map_or(&[][..], |log| log.items.as_slice());
        (ready, state.borrow_mut().merged.look(items, ready))
    };
    if said {
        fireworks::on_merge();
    }
    let Some(program) = scene.and_then(|scene| sound::program_of(scene)) else {
        // No scene with a sound is worn: a Thread that has nothing of it costs nothing, and one that just stopped wearing it ends what it had playing.
        if !state.borrow().sound.is_idle() {
            let id = state.borrow().sound.id();
            sound::on_stage(|stage| stage.end(id, false));
            state.borrow_mut().sound.forget();
        }
        return;
    };
    let program = Some(program);
    let prefs = sound::prefs::get();
    let here = ready && program.is_some() && on && prefs.on && crate::notify::window_active(window) && rhythm::keyboard_is_here(view, window, cx);
    let now = sound::now();
    let id = state.borrow().sound.id();
    let taps = state.borrow().touches.borrow_mut().take_taps(Instant::now());
    let playing = program.is_some_and(|program| sound::on_stage(|stage| stage.plays(id, program)).unwrap_or(false));
    let events = match program {
        Some(program) if here => sound::on_stage(|stage| stage.chances(program)).unwrap_or_default(),
        _ => Vec::new(),
    };
    let actions = {
        let log = view.terminal.read(cx).chat();
        let (items, working): (&[crate::chat::Item], bool) = log.map_or((&[], false), |log| (log.items.as_slice(), log.working.is_some()));
        let waiting = here && !items.is_empty() && answer::Session::of(items, working).waiting;
        let heard = sound::Heard { program, here, waiting, items, taps: if here { &taps } else { &[] }, playing, events: &events, prefs, now };
        state.borrow_mut().sound.step(&heard)
    };
    sound::on_stage(|stage| stage.apply(id, program, &actions, sound::level_of(prefs), now));
    let held = sound::on_stage(|stage| stage.holds(id)).unwrap_or(false);
    if held {
        if !state.borrow().sound.has_watchdog() {
            let task = watch(id, cx);
            state.borrow_mut().sound.set_watchdog(Some(task));
        }
        view.glyphs.heard().settle_in(&cx.entity().downgrade(), cx, Duration::from_secs(1));
    } else if actions.contains(&sound::Action::StartLoop) {
        // The sound is wanted and is not there yet (it is still being made, the first time): look again soon, in a scene that stands still too.
        view.glyphs.heard().settle_in(&cx.entity().downgrade(), cx, Duration::from_millis(300));
    } else if state.borrow().sound.has_watchdog() {
        state.borrow_mut().sound.set_watchdog(None);
    }
}

/// The timer of an ambience that is playing: every second and a half it moves the fade on and asks whether the Thread has been drawn lately, and when it has not (its window was hidden, so no frame came) the
/// ambience is ended and the timer with it.
fn watch(id: u64, cx: &mut Context<ChatView>) -> gpui_kit::Task<()> {
    cx.spawn(async move |_view, cx| loop {
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        let alive = sound::on_stage(|stage| {
            let now = sound::now();
            stage.tick(now);
            stage.alive(id, now)
        })
        .unwrap_or(false);
        if !alive {
            break;
        }
    })
}

/// The show of fireworks over this Thread's room, when one goes and the room is shown (not covered by a state or a sheet): one canvas over every layer of the background, of a scene or of none (`fireworks`).
pub fn fireworks(view: &ChatView, room: backdrops::Room, cx: &mut Context<ChatView>) -> Option<AnyElement> {
    if room.sheet || !(room.open || room.empty) {
        return None;
    }
    // In the empty room the words stand only in the block of the field, and the show is quiet only there; behind a conversation they stand the whole height of the column.
    let over = if room.empty { view.block_room() } else { None };
    fireworks::layer(view.theme, view.glyphs.heard(), cx.entity().downgrade(), over)
}

/// What the hand raised, painted over the scene and under the Thread, in the margins only: the field takes what the listeners heard and the time since the last frame, and paints; while any of it is still going
/// the next frame is asked for, a thirtieth of a second on, and when none is nothing is asked for and nothing is painted.
fn hand_layer(field: Rc<RefCell<answer::Field>>, touches: Rc<RefCell<answer::Touches>>, heard: Rc<Heard>, theme: Theme, view: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let room = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            if room.0 < MIN_WIDTH {
                return;
            }
            let mut field = field.borrow_mut();
            field.advance(rhythm::clock(cx), room, &mut touches.borrow_mut());
            field.paint(bounds, room, &theme, window, cx);
            if field.is_alive() {
                heard.settle(&view, cx);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

#[path = "scene_effect.rs"]
mod effect;
#[path = "scene_parts.rs"]
mod parts;
#[path = "scene_turn.rs"]
mod turn;
#[path = "scene_tones.rs"]
mod tones;
#[path = "scene_veil.rs"]
mod veil;
#[path = "scene_strokes.rs"]
mod strokes;
#[path = "scene_answer.rs"]
mod answer;
#[path = "scene_sound.rs"]
pub(super) mod sound;
#[path = "scene_fireworks.rs"]
pub(super) mod fireworks;
#[cfg(target_os = "macos")]
#[path = "scene_program.rs"]
mod program;

#[cfg(test)]
#[path = "scene_paint_motion_tests.rs"]
mod motion_tests;
