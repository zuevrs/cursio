//! Parts that carry parts: the flat maps of the plane that a layer's pose and the poses of the layers it follows (`PluginBackgroundLayer::follows`) make, and where a part's picture lies once they are
//! put together. A flipper that goes with the turtle, a leaf with its stem and a star with the sky that turns are each their own table of keys (a period of their own, a pivot of their own), and what the eye
//! sees of one is all of them at once: the parent's turn, growth and shift, and on top of them the part's own. Every map is worked out from the poses of one moment, so a part is in the same place at
//! the same second on every machine, and a part that is carried is never ahead of or behind the one that carries it.
//!
//! THE UNITS. The canvas is the drawing that the parts are cut from. It is measured in HEIGHTS of the canvas, so that a turn is a turn: a point of it is `(u, v)` with `v` from 0 (the top) to 1 (the bottom) and
//! `u` from 0 (the left) to the canvas's `aspect` (its width over its height). A share of the canvas's width is `aspect` of those across, a share of its height is the same number down. A shift in a table is
//! in shares of the canvas (`x` of its width, `y` of its height) for a part, a node and a layer with a frame, and of the picture's own size for a layer that is the whole picture (the first scenes: `basis`).
//!
//! THE ORDER. A pose is applied to a picture as a stylesheet applies `translate() rotate() skewX() scale()`: the picture is grown first, then sheared, then turned, each about the pivot, and then shifted. A
//! layer that follows another is put through the other's map after its own.

use crate::plugin_scenes::motion::Pose;
use crate::plugin_scenes::{SceneData, SceneLayer};

/// The shape of a canvas that a scene did not give: only a scene with no part and no turn is without one, and it has no use for it.
pub const DEFAULT_ASPECT: f32 = 16.0 / 9.0;

/// A flat map of the plane: a point `(x, y)` goes to `(a x + c y + e, b x + d y + f)` (the matrix of a stylesheet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    /// The map that leaves every point where it is: the tests start from it, the window builds its maps from a frame and a pose.
    #[cfg(any(test, test_support))]
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    /// Where the map takes a point.
    pub fn apply(self, point: [f32; 2]) -> [f32; 2] {
        [self.a * point[0] + self.c * point[1] + self.e, self.b * point[0] + self.d * point[1] + self.f]
    }

    /// The map that takes a point through `inner` first and then through this one.
    pub fn after(self, inner: Affine) -> Affine {
        Affine {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    /// A map that grows by `x` across and `y` down and then shifts by `(e, f)`.
    pub fn scaled_and_shifted(x: f32, y: f32, e: f32, f: f32) -> Affine {
        Affine { a: x, b: 0.0, c: 0.0, d: y, e, f }
    }

    /// How much the map grows an area: the determinant of its matrix. None of it is a map that flattens the picture to a line.
    pub fn determinant(self) -> f32 {
        self.a * self.d - self.b * self.c
    }

    /// Whether every number of it is a number.
    pub fn is_finite(self) -> bool {
        [self.a, self.b, self.c, self.d, self.e, self.f].iter().all(|n| n.is_finite())
    }

    /// Whether the map neither turns nor shears (it only grows and shifts): a picture that goes through it is a rectangle, and the graphics card can draw it as it is. A half turn is not one: it turns the
    /// rectangle inside out, and a rectangle of negative width is no picture.
    pub fn is_straight(self) -> bool {
        self.b.abs() <= 1.0e-6 && self.c.abs() <= 1.0e-6 && self.a > 0.0 && self.d > 0.0
    }

    /// The map that undoes this one, none where there is none (the matrix has no inverse, or is not finite).
    pub fn inverse(self) -> Option<Affine> {
        let det = self.determinant();
        if !self.is_finite() || !det.is_finite() || det.abs() < 1.0e-12 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Affine { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }

    /// How far apart this map and `other` take a point `at` from the origin, with the shifts left out: the number that says whether a picture drawn through the one is as good as drawn through the other.
    pub fn gap(self, other: Affine, at: [f32; 2]) -> f32 {
        let (x, y) = (self.apply(at), other.apply(at));
        let (dx, dy) = ((x[0] - self.e) - (y[0] - other.e), (x[1] - self.f) - (y[1] - other.f));
        dx.hypot(dy)
    }
}

/// A number that is one, held between `low` and `high`, else `fallback`: a pose of a manifest that was built by hand is not trusted to have been checked.
fn held(value: f32, low: f32, high: f32, fallback: f32) -> f32 {
    if value.is_finite() { value.clamp(low, high) } else { fallback }
}

/// The map that a pose makes: the picture grown by `scale` (and by `scale_y` more down), sheared by `skew` degrees along its width, turned by `rotate` degrees (clockwise where positive, on a screen that counts down) about `pivot`, and
/// then shifted by `shift`; all in the canvas's units (heights). A pose with a number in it that is not one is a pose with that part at rest.
pub fn local_of(pose: &Pose, pivot: [f32; 2], shift: [f32; 2]) -> Affine {
    let (turn, scale, skew) = (held(pose.rotate, -1440.0, 1440.0, 0.0).to_radians(), held(pose.scale, 0.0, 16.0, 1.0), held(pose.skew, -80.0, 80.0, 0.0).to_radians());
    // `scale_y` is the growth down on top of the growth in both ways (a stylesheet's `scaleY` after a `scale`).
    let down = scale * held(pose.scale_y, 0.0, 16.0, 1.0);
    let (sin, cos, lean) = (turn.sin(), turn.cos(), skew.tan());
    // The matrix is turn . shear . growth, which the columns of it are written out of.
    let (a, b) = (cos * scale, sin * scale);
    let (c, d) = (down * (cos * lean - sin), down * (sin * lean + cos));
    let pivot = [held(pivot[0], -8.0, 8.0, 0.0), held(pivot[1], -8.0, 8.0, 0.0)];
    let shift = [held(shift[0], -8.0, 8.0, 0.0), held(shift[1], -8.0, 8.0, 0.0)];
    Affine { a, b, c, d, e: pivot[0] + shift[0] - (a * pivot[0] + c * pivot[1]), f: pivot[1] + shift[1] - (b * pivot[0] + d * pivot[1]) }
}

/// What each layer of a scene is, once what it follows is put to it: the map from the canvas's points at rest to where they are now, and how much of the layer shows (its own opacity and that of every layer
/// it follows, one on the other). `follows` names for each layer the layer that it follows, which counts only where it is an EARLIER layer (a layer that names itself, or one after it, follows nothing, so no
/// chain can come round); `locals` is each layer's own map and `opacities` its own opacity.
pub fn carried(follows: &[Option<usize>], locals: &[Affine], opacities: &[f32]) -> Vec<(Affine, f32)> {
    let mut out: Vec<(Affine, f32)> = Vec::with_capacity(locals.len());
    for (at, local) in locals.iter().enumerate() {
        let opacity = held(opacities.get(at).copied().unwrap_or(1.0), 0.0, 1.0, 1.0);
        let parent = follows.get(at).copied().flatten().filter(|parent| *parent < at).map(|parent| out[parent]);
        out.push(match parent {
            Some((map, above)) => (map.after(*local), above * opacity),
            None => (*local, opacity),
        });
    }
    out
}

/// The frame that a layer's picture lies in on the canvas, as `[x, y, width, height]` in shares of its width and height: the layer's own where it is a part, else the whole canvas with the layer's bleed on every side.
pub fn frame_of(layer: &SceneLayer) -> [f32; 4] {
    picture_frame(layer.frame, layer.bleed)
}

/// The Scene card also lays out a theme before it has files or a running plugin.
pub fn picture_frame(frame: Option<crate::plugin_proto::LayerFrame>, bleed: f32) -> [f32; 4] {
    match frame {
        Some(frame) => frame.rect(),
        None => {
            let bleed = if bleed.is_finite() { bleed.clamp(0.0, crate::plugin_proto::MAX_BLEED) } else { 0.0 };
            [-bleed, -bleed, 1.0 + 2.0 * bleed, 1.0 + 2.0 * bleed]
        }
    }
}

/// What every layer of `scene` is for the poses of one moment (`poses`, one for each layer, each as its own table gave it): the map from the canvas's points at rest to where they are now, in the canvas's units, and how
/// much of the layer shows once the layers it follows are put to it. A layer that is the whole picture is shifted in shares of its picture (which holds its bleed), a part or a node in shares of the canvas, and a turn,
/// a growth and a shear are about the table's `pivot` or, where it says none, the middle of the layer's frame.
pub fn worlds(scene: &SceneData, poses: &[Pose]) -> Vec<(Affine, f32)> {
    let aspect = scene.canvas.filter(|aspect| aspect.is_finite() && *aspect > 0.0).unwrap_or(DEFAULT_ASPECT);
    let mut follows = Vec::with_capacity(scene.layers.len());
    let mut locals = Vec::with_capacity(scene.layers.len());
    let mut opacities = Vec::with_capacity(scene.layers.len());
    for (index, layer) in scene.layers.iter().enumerate() {
        let pose = poses.get(index).copied().unwrap_or_else(|| Pose::at_rest(layer.rest));
        let frame = frame_of(layer);
        let basis = if layer.frame.is_some() || layer.is_node() { [1.0, 1.0] } else { [frame[2], frame[3]] };
        let pivot = layer.motion.as_ref().and_then(|motion| motion.pivot).unwrap_or([frame[0] + frame[2] / 2.0, frame[1] + frame[3] / 2.0]);
        locals.push(local_of(&pose, [pivot[0] * aspect, pivot[1]], [pose.x * basis[0] * aspect, pose.y * basis[1]]));
        follows.push(layer.follows);
        opacities.push(pose.opacity);
    }
    carried(&follows, &locals, &opacities)
}

/// The canvas as the window lays it: the corner of it, in points of the room, and how many points its height is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub aspect: f32,
}

impl Canvas {
    /// The map from the canvas's own units (heights) to points of the room.
    pub fn to_room(self) -> Affine {
        Affine::scaled_and_shifted(self.height, self.height, self.x, self.y)
    }
}

/// The map from the pixels of a part's picture (`picture` across and down) to points of the room: the picture lies in `frame` of the canvas (shares of its width and height: `[x, y, width, height]`), is
/// carried by `world`, and the canvas lies where `canvas` says. None for a picture that has no size.
pub fn laid(canvas: Canvas, frame: [f32; 4], picture: (f32, f32), world: Affine) -> Option<Affine> {
    if picture.0 <= 0.0 || picture.1 <= 0.0 || !picture.0.is_finite() || !picture.1.is_finite() {
        return None;
    }
    let own = Affine::scaled_and_shifted(frame[2] * canvas.aspect / picture.0, frame[3] / picture.1, frame[0] * canvas.aspect, frame[1]);
    Some(canvas.to_room().after(world.after(own)))
}

#[cfg(test)]
#[path = "plugin_scenes_nest_tests.rs"]
mod tests;
