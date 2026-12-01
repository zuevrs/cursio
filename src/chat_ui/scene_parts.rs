//! The painter's side of a scene made of PARTS (`plugin_scenes::nest`): where the canvas lies in the room, where a part's picture lies on it once the parts that carry it have moved, and the pictures that
//! are made for the parts that turn or shear (`scene_turn`), kept from one frame to the next so that a part that has not moved by a pixel is not drawn again.
//!
//! THE CANVAS lies where a whole picture of the same layer would (`place_posed`): fitted to cover the box that the layer's depth makes of the card, in the middle of it, moved by the spring. Every part of one
//! drawing has the depth of the others, so they follow the pointer together and no seam opens between them.
//!
//! THE TURNED PICTURES. A part that is only grown and shifted is the picture the card has, drawn in a rectangle. A part that turns or shears is drawn through its map into a picture of its own (`scene_turn::turn`)
//! at the screen's resolution and drawn in a rectangle that lies on whole pixels, so that the card does not blur it a second time. The picture stays while the map's matrix is within `TOLERANCE` of a device pixel of
//! what it was made for, at the farthest corner of the part; the shift is not part of that, since the picture is simply laid somewhere else. At most `BUDGET` pixels are made in one frame, and a part that has
//! a picture that is a little old keeps it for that frame, so that a scene whose every part turns spreads its work over frames and not over one.

use super::scale;
use super::turn::{self, MOST_PIXELS};
use super::{Rect, SWING};
use crate::plugin_scenes::nest::{Affine, Canvas};
use crate::plugin_scenes::{SceneData, SceneLayer};
use gpui_kit::RenderImage;
use std::sync::Arc;

/// How far, in device pixels at the farthest corner of a part, a turned picture may be from what its pose asks for before it is made again.
const TOLERANCE: f32 = 0.45;
/// The most pixels of turned pictures that one frame makes, when each of the parts that turn has a picture already.
const BUDGET: usize = 2_500_000;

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

/// The turned pictures of a scene's parts, one place for each layer, and the ones that were given up and are to be handed to the window's atlas.
#[derive(Default)]
pub struct Turns {
    held: Vec<Option<Held>>,
    retired: Vec<Arc<RenderImage>>,
    spent: usize,
}

impl Turns {
    /// A new frame: nothing has been made in it yet.
    pub fn begin(&mut self) {
        self.spent = 0;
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
        all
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
            let at = Rect::new(map.e, map.f, map.a * width as f32, map.d * height as f32);
            return (at.w > 0.0 && at.h > 0.0 && at.w.is_finite() && at.h.is_finite()).then(|| (at, image.clone()));
        }
        if self.held.len() <= index {
            self.held.resize_with(index + 1, || None);
        }
        // The map in device pixels, without its shift: the picture is the same wherever it is laid.
        let linear = Affine { a: map.a * device, b: map.b * device, c: map.c * device, d: map.d * device, e: 0.0, f: 0.0 };
        let corners = [[width as f32, 0.0], [0.0, height as f32], [width as f32, height as f32]];
        let fresh = |held: &Held| held.source == image.id.0 && corners.iter().all(|corner| held.linear.gap(linear, *corner) <= TOLERANCE);
        let reuse = match &self.held[index] {
            Some(held) => fresh(held) || self.spent >= BUDGET,
            None => false,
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
