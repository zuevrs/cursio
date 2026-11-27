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
//! the layers, which is what turns that share of the picture into the share of the plan's arithmetic: the pane with `share` of the picture's alpha on it, exactly. A scene whose tones the words bear
//! shows whole; a bright one on a dark look, or a dark one on a light look, shows quietly, and the words read in every case. What was measured is kept with the pictures it was measured on and with the
//! colours of the look (a look that changes measures again), so a frame looks at no pixel.
//!
//! THE CLOCK AND THE MOTION. The scene lives by the field's clock (`rhythm`) as the pictures of `backdrops` do: it comes over 0.4 s once its pictures are all read, STAYS behind the Thread when the first message comes (the
//! veil then rises from the empty room's strength to a conversation's over half a second: `backdrops::Calm`, `CONVERSATION_SHARE`; a state or a sheet over the pane dissolves it), follows
//! the pointer only while the window is in front and this pane has the keyboard, and rests after twenty seconds without input with its layers where they lie. A window that asked for less motion and a
//! scripted run (`widgets::moves()`) draw the still picture: every layer at rest with no depth, whole at once, the same in every frame; a scene that says `reduced_motion = "off"` draws nothing there, the
//! plain ground. A picture that is still being read draws nothing yet (a scene never shows with only some of its layers), and one that cannot be decoded is left out and the others are drawn.

use super::backdrops::{self, MARK};
use super::glyph_field::paint::MIN_WIDTH;
use super::glyph_field::rhythm::{self, Heard, Shown};
use super::glyph_field::surface::{Reach, reach};
use super::{ChatView, pane};
use crate::layout::Rect;
use crate::picture_cache::{self, Picture};
use crate::plugin_scenes::{ReducedMotion, SceneData, SceneLayer};
use crate::probe;
use crate::scale;
use crate::theme::Theme;
use crate::widgets;
use crate::workspace::CARD_RADIUS;
use gpui_kit::{AnyElement, Bounds, Context, Corners, Hsla, IntoElement, Pixels, RenderImage, Rgba, Styled, WeakEntity, Window, canvas, fill, point, px, size};
use std::cell::RefCell;
#[cfg(test)]
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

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
/// the picture's size in pixels, which only its proportions are taken from. None for a picture that has no size.
pub fn place(card: Rect, layer: &SceneLayer, scene: &SceneData, picture: (f32, f32), at: [f32; 2]) -> Option<Rect> {
    if picture.0 <= 0.0 || picture.1 <= 0.0 {
        return None;
    }
    let reach = layer.depth * scene.follow.factor();
    let travel = (scene.parallax.0 * reach, scene.parallax.1 * reach);
    let (more_x, more_y) = (travel.0.abs() * SWING, travel.1.abs() * SWING);
    let boxed = Rect::new(card.x - more_x, card.y - more_y, card.w + 2.0 * more_x, card.h + 2.0 * more_y);
    let fit = (boxed.w / picture.0).max(boxed.h / picture.1);
    let (width, height) = (picture.0 * fit, picture.1 * fit);
    Some(Rect::new(boxed.x + (boxed.w - width) / 2.0 + travel.0 * at[0], boxed.y + (boxed.h - height) / 2.0 + travel.1 * at[1], width, height))
}

// ---- how much of a scene the words bear ------------------------------------------------------------------------

/// The colours a picture has, a block at a time: `bgra` is the picture's pixels as the window holds them (blue, green, red and alpha, the colour not multiplied by the alpha), `width` and `height`
/// its size. Each block's colour is the mean of the pixels it reads (transparent ones count for nothing in the colour and for what they are in the alpha), and a block that is all but see-through is left
/// out. The words of the Thread are read against what is round them, so a single bright pixel is not a place and a bright block is.
pub fn tones_of(bgra: &[u8], width: usize, height: usize) -> Vec<Hsla> {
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
            tones.push(Rgba { r: red / alpha, g: green / alpha, b: blue / alpha, a: alpha / read }.into());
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

/// What was measured of a scene's pictures, with what it was measured on: the pictures (by the number each decoded one has, an unreadable one by none) and the colours of the look that the words read in.
struct Measured {
    pictures: Vec<usize>,
    look: [Hsla; 4],
    share: f32,
}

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
    #[cfg(test)]
    file: PathBuf,
    at: Rect,
    image: Arc<RenderImage>,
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
}

/// What a frame paints: the layers, how much of the scene shows and how, and whether anything of it is still on its way (a frame is asked for then). For the tests it also says where the pointer pulled
/// and where the spring was.
struct Output {
    placed: Vec<Placed>,
    share: f32,
    /// How calm the scene stands in this frame: `backdrops::calmed` of it is what is left of `share` behind a conversation.
    calm: f32,
    fade: f32,
    #[cfg(test)]
    pull: [f32; 2],
    #[cfg(test)]
    spring: [f32; 2],
    settled: bool,
}

fn since(from: Instant, to: Instant) -> f32 {
    to.saturating_duration_since(from).as_secs_f32()
}

impl State {
    /// The frame: none while a picture of the scene is still being read or none can be read, else the layers where they lie and how much of them shows. The spring is worked by the time since the
    /// last frame, and the scene is measured when its pictures are first all there (or the look changed).
    fn frame(&mut self, input: &Input<'_>) -> Option<Output> {
        if !self.pictures.as_ref().is_some_and(|held| held.is_of(input.scene)) {
            *self = State { pictures: Some(Kept::of(input.scene)), calm: self.calm, ..State::default() };
        }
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
        let share = self.share(input.theme, &images);
        let calm = self.calm.step(input.calm, input.now, input.still);
        let ready = *self.ready.get_or_insert(input.now);
        let arrived = if input.still { 1.0 } else { rhythm::arrival(since(ready, input.now)) };
        let target = if input.still || !input.follows { [0.0; 2] } else { pull(input.pointer, input.room, (input.awake * FOLLOW_RISE).min(1.0)) };
        if input.still {
            self.spring = Spring::default();
            self.stepped = None;
        } else {
            if let Some(last) = self.stepped {
                self.spring.advance(target, since(last, input.now));
            }
            self.stepped = Some(input.now);
        }
        let placed = input
            .scene
            .layers
            .iter()
            .zip(&images)
            .filter_map(|(layer, image)| {
                let image = (*image)?;
                let picture = image.size(0);
                let at = place(input.card, layer, input.scene, (usize::from(picture.width) as f32, usize::from(picture.height) as f32), self.spring.at())?;
                Some(Placed {
                    #[cfg(test)]
                    file: layer.file.clone(),
                    at,
                    image: image.clone(),
                })
            })
            .collect();
        Some(Output {
            placed,
            share,
            calm,
            fade: input.fade * arrived,
            #[cfg(test)]
            pull: target,
            #[cfg(test)]
            spring: self.spring.at(),
            settled: self.spring.is_at(target) && arrived >= 1.0 && self.calm.is_at(input.now),
        })
    }

    /// The calm of the Thread, which the pictures of `backdrops` that are drawn by code keep here as the scenes do.
    pub fn calm_mut(&mut self) -> &mut backdrops::Calm {
        &mut self.calm
    }

    /// How much of the scene the words bear: what was measured of these pictures in this look, or the measure now (the pictures that were read are looked at once, and again only when they or the colours of
    /// the look are others).
    fn share(&mut self, theme: &Theme, images: &[Option<&Arc<RenderImage>>]) -> f32 {
        let pictures: Vec<usize> = images.iter().map(|image| image.map_or(usize::MAX, |image| image.id.0)).collect();
        let look = [pane(*theme), theme.text, theme.text_dim, theme.text_faint];
        if let Some(held) = self.measured.as_ref().filter(|held| held.pictures == pictures && held.look == look) {
            return held.share;
        }
        let mut tones = Vec::new();
        for image in images.iter().flatten() {
            let picture = image.size(0);
            if let Some(bytes) = image.as_bytes(0) {
                tones.extend(tones_of(bytes, usize::from(picture.width), usize::from(picture.height)));
            }
        }
        let share = share_for(theme, &tones);
        self.measured = Some(Measured { pictures, look, share });
        share
    }
}

// ---- the painter -----------------------------------------------------------------------------------------------

/// Paints a frame: the layers from the back to the front, each in the box of its own over the card (the visible part is the card, with its corners), and over them the veil in the pane's colour, which
/// leaves `share` times `fade` of the pictures, and of that what the calm leaves (`backdrops::calmed`: less behind a conversation than in the empty room). Nothing is painted where that is less than a
/// quad is worth.
fn paint(output: &Output, card: Rect, radius: f32, theme: &Theme, bounds: Bounds<Pixels>, window: &mut Window) {
    let shown = output.share * backdrops::calmed(output.calm) * output.fade;
    if shown < MIN_ALPHA {
        return;
    }
    let k = scale::factor();
    let area = |at: Rect| Bounds::new(point(bounds.origin.x + px(at.x * k), bounds.origin.y + px(at.y * k)), size(px(at.w * k), px(at.h * k)));
    let corners = Corners::all(px(radius * k));
    let visible = area(card);
    for placed in &output.placed {
        // A picture that the graphics card cannot take is a layer left out, and the others are drawn.
        let _ = window.paint_image(visible, area(placed.at), corners, placed.image.clone(), 0, false);
    }
    let veil = 1.0 - shown;
    if veil >= MIN_ALPHA {
        window.paint_quad(fill(visible, Hsla { a: veil, ..pane(*theme) }).corner_radii(corners));
    }
}

/// What the last frame of the layer painted, for the window tests.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Painted {
    pub key: String,
    /// Each layer's file and where its picture lay, in points from the room's corner, from the back to the front.
    pub placed: Vec<(PathBuf, Rect)>,
    pub card: Rect,
    /// How much of the scene the words bear, how much of it the clock showed, where the pointer pulled and where the spring was.
    pub share: f32,
    pub fade: f32,
    /// How calm the scene stood: 0 in the empty room, 1 behind a conversation.
    pub calm: f32,
    pub pull: [f32; 2],
    pub spring: [f32; 2],
    pub awake: f32,
    pub pointer: Option<(f32, f32)>,
    pub still: bool,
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
}

/// The layer: a canvas over the whole room that reads its pictures through the picture cache, works the spring, and paints the layers and the veil over the card the room stands in as far as the card lets
/// it be seen, if the room is wide enough (`MIN_WIDTH`, as the field's is); it puts up the listeners of the pointer, the clicks and the wheel (`rhythm::listen`) for the frame. It takes no room, and it is first
/// in the Thread's root, so the room is painted over it.
fn layer(frame: Frame, heard: Rc<Heard>, state: Rc<RefCell<State>>, view: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            rhythm::listen(window, bounds, &heard, &view);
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
            let radius = if past == Reach::default() { 0.0 } else { CARD_RADIUS - 1.0 };
            let pictures: Vec<Picture> = frame.scene.layers.iter().map(|layer| picture_cache::loaded_layer(&layer.file, window, cx)).collect();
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
            };
            let Some(output) = state.borrow_mut().frame(&input) else {
                // Nothing to show yet: the pictures are being read (the window is told when they are), or none of them can be.
                backdrops::forget();
                return;
            };
            paint(&output, card, radius, &frame.theme, bounds, window);
            if !frame.still && !output.settled {
                heard.settle(&view, cx);
            }
            probe::note(MARK, bounds);
            #[cfg(test)]
            {
                LAST.with(|last| {
                    *last.borrow_mut() = Some(Painted {
                        key: frame.scene.key(),
                        placed: output.placed.iter().map(|placed| (placed.file.clone(), placed.at)).collect(),
                        card,
                        share: output.share,
                        fade: output.fade,
                        calm: output.calm,
                        pull: output.pull,
                        spring: output.spring,
                        awake: frame.awake,
                        pointer,
                        still: frame.still,
                    })
                });
                backdrops::FRAMES.with(|frames| frames.set(frames.get() + 1));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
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
    let follows = keyed && !still && scene.travels();
    let frame = Frame { scene, theme: view.theme, awake: moment.lit, fade, calm, follows, still };
    vec![layer(frame, view.glyphs.heard(), view.glyphs.scene(), cx.entity().downgrade())]
}
