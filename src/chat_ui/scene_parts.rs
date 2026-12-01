//! The painter's side of a scene made of PARTS (`plugin_scenes::nest`): where the canvas lies in the room, where a part's picture lies on it once the parts that carry it have moved, and the pictures that
//! are made for the parts that turn or shear (`scene_turn`), kept from one frame to the next so that a part that has not moved by a pixel is not drawn again.
//!
//! THE CANVAS lies where a whole picture of the same layer would (`place_posed`): fitted to cover the box that the layer's depth makes of the card, in the middle of it, moved by the spring. Every part of one
//! drawing has the depth of the others, so they follow the pointer together and no seam opens between them.
//!
//! THE TURNED PICTURES. A part that is only grown and shifted is the picture the card has, drawn in a rectangle. A part that turns or shears is drawn through its map into a picture of its own (`scene_turn::turn`)
//! at the screen's resolution and drawn in a rectangle that lies on whole pixels, so that the card does not blur it a second time. The picture stays while the map's matrix is within `TOLERANCE` of a device pixel of
//! what it was made for, at the farthest corner of the part; the shift is not part of that, since the picture is simply laid somewhere else. At most `BUDGET` pixels are made in one frame, and a part that has
//! a picture that is a little old keeps it for that frame, so that a scene whose every part turns spreads its work over frames and not over one. While the scene runs the pictures are made on threads of their own
//! (`scene_turn::spawn`) and the window draws the picture it has until the new one is there, so that no frame waits for the sampling at all.

use super::scale;
use super::turn::{self, MOST_PIXELS};
use super::{Rect, SWING};
use crate::plugin_scenes::nest::{Affine, Canvas};
use crate::plugin_scenes::{SceneData, SceneLayer};
use gpui_kit::RenderImage;
use std::sync::Arc;

/// How far, in device pixels at the farthest corner of a part, a turned picture may be from what its pose asks for before it is made again.
const TOLERANCE: f32 = 0.45;
/// The most pixels of turned pictures that one frame makes, when each of the parts that turn has a picture already; and, where they are made on other threads, the most that one frame takes in.
const BUDGET: usize = 2_500_000;
/// The most pictures that are on their way from the threads at once: a part whose picture is old waits for a place, and is drawn as it was.
const MOST_APART: usize = 8;

/// Where the canvas of `layer` lies, in points from the room's corner, with the shape `aspect` (width over height): the box that the layer's depth makes of `card`, covered by the canvas, in the middle, and moved by the
/// spring `at` (in halves of the room) times what the layer can travel.
pub fn canvas_of(card: Rect, layer: &SceneLayer, scene: &SceneData, aspect: f32, at: [f32; 2]) -> Canvas {
    let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 16.0 / 9.0 };
    let reach = layer.depth * scene.follow.factor();
    let travel = (scene.parallax.0 * reach, scene.parallax.1 * reach);
    let (more_x, more_y) = (travel.0.abs() * SWING, travel.1.abs() * SWING);
    let boxed = Rect::new(card.x - more_x, card.y - more_y, card.w + 2.0 * more_x, card.h + 2.0 * more_y);
    let height = (boxed.w / aspect).max(boxed.h);
    let width = height * aspect;
    Canvas { x: boxed.x + (boxed.w - width) / 2.0 + travel.0 * at[0], y: boxed.y + (boxed.h - height) / 2.0 + travel.1 * at[1], height, aspect }
}

/// A picture made for a part that turns: what it was made from and for, and where it lies relative to the part's own origin.
struct Held {
    /// The decoded picture it was made from, by its number, and the map's matrix (device pixels for a pixel of the picture) it was made for.
    source: usize,
    linear: Affine,
    /// The top left of the picture, in whole device pixels from where the map takes the part's own top left corner.
    left: i32,
    top: i32,
    image: Arc<RenderImage>,
}

/// A picture that is being made on another thread for a part: the picture it is made from, the map it is made for, and where it will be left.
struct Making {
    source: usize,
    linear: Affine,
    slot: turn::Slot,
}

/// The turned pictures of a scene's parts, one place for each layer, and the ones that were given up and are to be handed to the window's atlas.
#[derive(Default)]
pub struct Turns {
    held: Vec<Option<Held>>,
    /// The pictures on their way from the threads that make them, one place for each layer: only while the scene runs (`begin_live`).
    making: Vec<Option<Making>>,
    retired: Vec<Arc<RenderImage>>,
    spent: usize,
    live: bool,
}

impl Turns {
    /// A new frame in which the pictures are made where they are asked for: nothing has been made in it yet (the window begins its frames with `begin_live`; the tests of the pieces begin theirs here).
    #[cfg(test)]
    pub fn begin(&mut self) {
        self.begin_live(false);
    }

    /// A new frame: nothing has been made or taken in yet. Where `live` is true the scene is running and a picture that is wanted is made on another thread, the window drawing the one it has until
    /// it comes (a part that has none is not drawn for those frames); where it is false (a scene that stands still, a script) the picture is made here and now, so that the frame is whole.
    pub fn begin_live(&mut self, live: bool) {
        self.spent = 0;
        self.live = live;
        if !live {
            self.making.clear();
        }
    }

    /// The pictures that were given up since the last call: the window frees their place in its atlas.
    pub fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.retired)
    }

    /// Takes over pictures that another state gave up, to be handed to the window's atlas with the ones given up here.
    pub fn adopt(&mut self, images: Vec<Arc<RenderImage>>) {
        self.retired.extend(images);
    }

    /// Gives up every picture held, for a scene that has gone.
    pub fn give_up(&mut self) -> Vec<Arc<RenderImage>> {
        let mut all = std::mem::take(&mut self.retired);
        all.extend(self.held.drain(..).flatten().map(|held| held.image));
        self.making.clear();
        all
    }

    /// Whether a picture is on its way from a thread: the scene looks again soon, to draw it.
    pub fn is_waiting(&self) -> bool {
        self.making.iter().flatten().next().is_some()
    }

    /// Whether any picture is held (for the tests).
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.held.iter().flatten().count()
    }

    fn let_go(&mut self, index: usize) {
        if let Some(held) = self.held.get_mut(index).and_then(Option::take) {
            self.retired.push(held.image);
        }
    }

    /// Takes in the picture that a thread made for the part `index`, where it is done and this frame has room for it: it becomes the one held (the one it replaces is given up), made for the map it was asked
    /// for and not for the part's map now, which the next frame measures it against.
    fn receive(&mut self, index: usize) {
        let Some(making) = self.making[index].take() else { return };
        let done = if self.spent >= BUDGET { None } else { making.slot.lock().ok().and_then(|mut slot| slot.take()) };
        let Some(result) = done else {
            self.making[index] = Some(making);
            return;
        };
        let Some(made) = result else { return };
        self.spent += made.width * made.height;
        let Some(buffer) = image::RgbaImage::from_raw(made.width as u32, made.height as u32, made.bgra) else { return };
        let rendered = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
        self.let_go(index);
        self.held[index] = Some(Held { source: making.source, linear: making.linear, left: made.left, top: made.top, image: rendered });
    }

    /// Where the part `index` lies and the picture to draw there: `image` is the part's decoded picture, `map` takes a pixel of it to a point of the room, and `device` is how many device pixels a point of the
    /// room is. A map that only grows and shifts gives the picture itself in the rectangle that the map says; one that turns or shears gives a picture made for it, in a rectangle of whole device pixels. None
    /// where the part has no size, the map is not one, or the picture it needs would be more than `MOST_PIXELS`.
    pub fn place(&mut self, index: usize, image: &Arc<RenderImage>, map: Affine, device: f32) -> Option<(Rect, Arc<RenderImage>)> {
        let size = image.size(0);
        let (width, height) = (usize::from(size.width), usize::from(size.height));
        if width == 0 || height == 0 || !map.is_finite() || !device.is_finite() || device <= 0.0 {
            return None;
        }
        if map.is_straight() {
            self.let_go(index);
            if let Some(making) = self.making.get_mut(index) {
                *making = None;
            }
            let at = Rect::new(map.e, map.f, map.a * width as f32, map.d * height as f32);
            return (at.w > 0.0 && at.h > 0.0 && at.w.is_finite() && at.h.is_finite()).then(|| (at, image.clone()));
        }
        if self.held.len() <= index {
            self.held.resize_with(index + 1, || None);
        }
        if self.making.len() <= index {
            self.making.resize_with(index + 1, || None);
        }
        // The map in device pixels, without its shift: the picture is the same wherever it is laid.
        let linear = Affine { a: map.a * device, b: map.b * device, c: map.c * device, d: map.d * device, e: 0.0, f: 0.0 };
        let corners = [[width as f32, 0.0], [0.0, height as f32], [width as f32, height as f32]];
        let fresh = |held: &Held| held.source == image.id.0 && corners.iter().all(|corner| held.linear.gap(linear, *corner) <= TOLERANCE);
        // While the scene runs the picture is made on another thread: it is taken in when it is done, asked for when the one held is old and none is on its way, and until it is there the old one is drawn (or
        // none, for a part that has never had one). Where no thread could be given the job, it is made here as when the scene stands still.
        let mut apart = false;
        if self.live {
            self.receive(index);
            apart = true;
            let stale = self.held[index].as_ref().is_none_or(|held| !fresh(held));
            if stale && self.making[index].is_none() && self.making.iter().flatten().count() < MOST_APART {
                match turn::spawn(image.clone(), width, height, linear, MOST_PIXELS) {
                    Some(slot) => self.making[index] = Some(Making { source: image.id.0, linear, slot }),
                    None => apart = false,
                }
            }
        }
        let reuse = match &self.held[index] {
            Some(held) => fresh(held) || apart || self.spent >= BUDGET,
            None => apart,
        };
        if !reuse {
            let bytes = image.as_bytes(0)?;
            let made = turn::turn(bytes, width, height, linear, MOST_PIXELS)?;
            self.spent += made.width * made.height;
            let buffer = image::RgbaImage::from_raw(made.width as u32, made.height as u32, made.bgra)?;
            let rendered = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            self.let_go(index);
            self.held[index] = Some(Held { source: image.id.0, linear, left: made.left, top: made.top, image: rendered });
        }
        let held = self.held[index].as_ref()?;
        let picture = held.image.size(0);
        let (left, top) = ((map.e * device).round() + held.left as f32, (map.f * device).round() + held.top as f32);
        Some((Rect::new(left / device, top / device, usize::from(picture.width) as f32 / device, usize::from(picture.height) as f32 / device), held.image.clone()))
    }
}

/// How many device pixels a point of the room is on this screen.
pub fn device_of(window_scale: f32) -> f32 {
    scale::factor() * window_scale
}

#[cfg(test)]
#[path = "scene_parts_tests.rs"]
mod tests;
