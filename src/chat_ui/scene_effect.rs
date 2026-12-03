//! What a scene wears over its picture: one of the four looks of the field of letters (`Effect`: dither, ascii, halftone, scanlines), made of the very pixels the scene shows and drawn as ONE picture over its
//! layers and its veil. The window reads the layers where they lie (`composed`), a cell at a time, and makes the picture from the colours that the veil leaves of them (`Veil`), so the effect follows what moves under it, reads as plainly on a scene that is shown quietly as on one that is shown whole, and it is the same
//! picture at a still moment (a window that asked for less motion wears it over the scene as it was composed). A plugin that is data only gets it from its `[[settings]]` (`effect`, `effect_strength` and
//! `effect_characters`): no program of the plugin is asked, and no picture of it is drawn again for each look.
//!
//! Nothing here knows a window: the card, the layers' pixels and a tick go in, the picture's pixels come out, so that the same moment is the same bytes. The picture is made at about two points to a pixel and the
//! window stretches it over the card; it is made again at the field's own twelve a second (`TICKS_A_SECOND`), not for every frame that the layers are drawn in. The effect is strongest at the top of the room
//! and gives way where the reading column stands (`clearing`), as the field of letters does, so that the words of a Thread are never read through it.

use crate::layout::Rect;
use crate::plugin_scenes::{Density, Effect, Strength};
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// How many times a second the effect's picture is made again, and the most the letters of the ascii look change their step: the field's own rate.
pub const TICKS_A_SECOND: f32 = 12.0;

/// The most pixels the picture is across or down: a card wider than that is stretched more, so a very large screen does not make a picture of many millions of pixels twelve times a second.
const MOST_SIDE: usize = 1400;

/// The least covering of the layers (0 to 1) that a place of the card has to wear anything, and the least alpha that is worth a pixel.
const MIN_COVER: f32 = 0.03;
const MIN_ALPHA: f32 = 0.01;

/// Where the effect gives way: how far past the column's edge it takes to come back, in points; how much of the room's height from the top stands whole; how far down it then gives way, as a share of the
/// room; and how much of it is left in the column at the end of that.
const COLUMN_EDGE: f32 = 140.0;
const FULL_TOP: f32 = 0.14;
const FADE_SPAN: f32 = 0.36;
const LEAST: f32 = 0.10;

/// How far a letter of the ascii look may be taken one step up or down the ramp by the slow wave of change that every cell has, so that no letter stands for ever.
const FLICKER: f32 = 0.09;

/// A layer of the scene as the effect reads it: where its picture lies in the room (points from the room's corner), its pixels as the window holds them (blue, green, red and alpha, the colour not multiplied
/// by the alpha), their number across and down, and how much of the picture shows in this pose.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    pub at: Rect,
    pub bgra: &'a [u8],
    pub size: (usize, usize),
    pub opacity: f32,
}

/// What the person chose: the look, how much of it, and how many letters it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub effect: Effect,
    pub strength: Strength,
    pub density: Density,
}

/// The room the effect is made for: its size, and how wide the Thread's reading column is, both in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub size: (f32, f32),
    pub column: f32,
}

/// What lies over the layers when the effect is drawn over them: the pane's colour (red, green and blue, 0 to 1), how much of the layers the veil leaves (what the words of the Thread bear of them) and how far
/// the scene has come in (its arrival and the calm of a conversation behind it, 0 to 1). The effect is made from the colours the person sees, so a scene that is shown quietly wears it as plainly as one that is
/// shown whole: made of the scene's own colours and drawn under the veil, it was dimmed with the scene (a pale scene in a dark window wore a dither at a fifth of what a dark one did).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veil {
    pub pane: [f32; 3],
    pub share: f32,
    pub dynamic: f32,
}

impl Veil {
    /// No veil: the layers as they are composed, shown whole (the tests' layers).
    #[cfg(test)]
    pub const NONE: Veil = Veil { pane: [0.0; 3], share: 1.0, dynamic: 1.0 };

    /// The colour the person sees where the layers make `colour` and cover `cover` (0 to 1) of the pane: the pane with `share` of the layers on it.
    fn seen(&self, colour: [f32; 3], cover: f32) -> [f32; 3] {
        let part = self.share.clamp(0.0, 1.0) * cover.clamp(0.0, 1.0);
        [0, 1, 2].map(|at| self.pane[at] + part * (colour[at] - self.pane[at]))
    }
}

/// The picture of an effect: pixels, blue, green, red and alpha, the colour not multiplied by the alpha, as the window holds the pictures it draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

/// Which of the two inks the effect is drawn in: the letters, the dots and the lines of a dark scene are light, of a light scene dark, so that the effect shows on either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Light,
    Dark,
}

/// The step of a tick of the field's clock that the scene's seconds come to.
pub fn tick_of(seconds: f64) -> u32 {
    (seconds.max(0.0) * f64::from(TICKS_A_SECOND)) as u32
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// A colour taken a part of the way up to white, and one taken down toward black: the two tones that a dark and a light ink are drawn in.
fn lift(c: [f32; 3]) -> [f32; 3] {
    [c[0] * 0.55 + 0.45, c[1] * 0.55 + 0.45, c[2] * 0.55 + 0.45]
}

/// The dark ink of a light scene is its own colour a little darker, not nearly black: the scene stays one scene under it (the first try, at a quarter of the colour, was a grey dirt over a cream sky).
fn shade(c: [f32; 3]) -> [f32; 3] {
    [c[0] * 0.72, c[1] * 0.72, c[2] * 0.72]
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// What share of the picture's own colour the effect mixes in, for each step of its strength. The least step is one that can be seen at all on a dark scene, which the veil already dims (a step of a fifth
/// of it, tried first, showed nothing on the dark ones).
fn share(strength: Strength) -> f32 {
    match strength {
        Strength::Subtle => 0.30,
        Strength::Medium => 0.52,
        Strength::Strong => 0.80,
    }
}

/// How much of its step a look keeps over a light scene. Dark ink on a light scene is the more seen of the two for the same alpha (the scene is nearly white, the lines nearly black), so the lines of a
/// light scene are drawn at a third of it, and a dither, which fills half the card with its cells where the letters and dots fill a tenth, at under a half; the letters and dots are not (their ink is already
/// a tone of the scene's own colour, `shade`). Measured on the top of a light scene at the middle step, the four looks then change it by the same twelve levels of 255 on the average (`criticism.md`).
const LIGHT_SCENE_LINES: f32 = 0.35;
const LIGHT_SCENE_DITHER: f32 = 0.45;

/// How many pixels of the picture there are to a point of the card: the scanlines are made at a pixel to a point, the letters at the size their number says, everything else at half that.
fn per_point(look: Look) -> f32 {
    match (look.effect, look.density) {
        (Effect::Scanlines, _) => 1.0,
        (Effect::Ascii, Density::Sparse) => 0.35,
        (Effect::Ascii, Density::Medium) => 0.5,
        (Effect::Ascii, Density::Dense) => 0.7,
        _ => 0.5,
    }
}

/// How much of the effect stands at the point `x`, `y` of the room (points from its corner), 0 to 1: the whole of it at the top and beside the reading column, and, down from the top, less and less of it in
/// the column and a little way beside it, down to `LEAST` of it.
pub fn clearing(room: Room, x: f32, y: f32) -> f32 {
    // Under two and a quarter points across, 45% of the width is less than the one point that half the column is held to, and `clamp` panics where its most is below its least.
    let half = (room.column / 2.0).clamp(1.0, (room.size.0.max(2.0) * 0.45).max(1.0));
    let in_column = 1.0 - smooth(((x - room.size.0 / 2.0).abs() - half) / COLUMN_EDGE);
    let lower = smooth((y / room.size.1.max(1.0) - FULL_TOP) / FADE_SPAN);
    1.0 - (1.0 - LEAST) * in_column * lower
}

/// How far outside a layer's box, in points, a point may lie and still be asked of the layer by the exact test: that test divides, and a division can take a point that lies a hair outside onto the box. A point
/// further out than this is left out of the layer without the divisions (b4916).
const EDGE: f32 = 0.01;

/// The colours that layers make where they lie on each other, laid one at a time from the back to the front.
#[derive(Default)]
struct Pile {
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
}

impl Pile {
    /// Lays `source` on what lies there, if the layer covers the point `x`, `y` of the room.
    fn lay(&mut self, source: &Source<'_>, x: f32, y: f32) {
        #[cfg(test)]
        visits::count();
        if source.opacity <= 0.0 || source.at.w <= 0.0 || source.at.h <= 0.0 || source.size.0 == 0 || source.size.1 == 0 {
            return;
        }
        // A point well outside the layer's box is outside it by the exact test below as well: this spares that test's two divisions for every layer that does not lie at the point, which is most of them in a scene made of parts.
        if x < source.at.x - EDGE || x > source.at.x + source.at.w + EDGE || y < source.at.y - EDGE || y > source.at.y + source.at.h + EDGE {
            return;
        }
        let (u, v) = ((x - source.at.x) / source.at.w, (y - source.at.y) / source.at.h);
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return;
        }
        let (across, down) = source.size;
        let (column, row) = (((u * across as f32) as usize).min(across - 1), ((v * down as f32) as usize).min(down - 1));
        let at = (row * across + column) * 4;
        let Some(pixel) = source.bgra.get(at..at + 4) else { return };
        let own = f32::from(pixel[3]) / 255.0 * source.opacity.min(1.0);
        if own <= 0.0 {
            return;
        }
        let keep = 1.0 - own;
        self.blue = f32::from(pixel[0]) / 255.0 * own + self.blue * keep;
        self.green = f32::from(pixel[1]) / 255.0 * own + self.green * keep;
        self.red = f32::from(pixel[2]) / 255.0 * own + self.red * keep;
        self.alpha = own + self.alpha * keep;
    }

    /// What the layers laid so far make: red, green and blue (0 to 1, not multiplied by the alpha) and the alpha, or nothing where they cover nothing.
    fn colour(&self) -> [f32; 4] {
        if self.alpha <= 1e-4 { [0.0; 4] } else { [self.red / self.alpha, self.green / self.alpha, self.blue / self.alpha, self.alpha] }
    }
}

/// The colour that the layers make at the point `x`, `y` of the room, laid on each other from the back to the front, each by its own alpha and the opacity of its pose: red, green and blue (0 to 1, not
/// multiplied by the alpha) and the alpha they make together. A point that no layer covers is nothing.
pub fn composed(sources: &[Source<'_>], x: f32, y: f32) -> [f32; 4] {
    let mut pile = Pile::default();
    for source in sources {
        pile.lay(source, x, y);
    }
    pile.colour()
}

/// For each row of a picture of `rows` rows over `card`, which of the layers can reach a point of it (their places in `sources`, the back one first): a layer whose box lies clear of the strip of the room that a row
/// stands for is never asked about a point of that row. A look reads one point for every cell of the picture, so a scene of many small parts asked every part about every cell (b4916); now it asks the few that
/// lie in the row. The strip is taken a row wider on each side and the box by `EDGE`, so a layer that the exact test would keep is never left out.
fn reach_of(sources: &[Source<'_>], card: Rect, scale_y: f32, rows: usize) -> Vec<Vec<usize>> {
    let mut reach = vec![Vec::new(); rows];
    for (place, source) in sources.iter().enumerate() {
        if source.opacity <= 0.0 || source.at.w <= 0.0 || source.at.h <= 0.0 || source.size.0 == 0 || source.size.1 == 0 {
            continue;
        }
        let top = ((source.at.y - EDGE - card.y) * scale_y).floor() - 1.0;
        let bottom = ((source.at.y + source.at.h + EDGE - card.y) * scale_y).ceil() + 1.0;
        // `as usize` takes what is below nothing, or not a number, to the first row, and what is beyond the last to the last.
        let (first, last) = (top.max(0.0) as usize, (bottom.max(0.0) as usize).min(rows.saturating_sub(1)));
        for row in first..=last {
            if let Some(list) = reach.get_mut(row) {
                list.push(place);
            }
        }
    }
    reach
}

/// How light the scene is over the card as the person sees it (with the veil's share of it on the pane), 0 to 1, taken at a few dozen places of it and weighted by how much of the picture is there; none where
/// the layers draw nothing over the card.
fn mean_luma(sources: &[Source<'_>], card: Rect, veil: &Veil) -> Option<f32> {
    let (mut sum, mut weight) = (0.0f32, 0.0f32);
    for row in 0..8 {
        for column in 0..12 {
            let (x, y) = (card.x + card.w * (column as f32 + 0.5) / 12.0, card.y + card.h * (row as f32 + 0.5) / 8.0);
            let [r, g, b, a] = composed(sources, x, y);
            sum += luma(veil.seen([r, g, b], a)) * a;
            weight += a;
        }
    }
    (weight > 0.0).then(|| sum / weight)
}

/// Which ink the scene takes: the one that shows on it, by how light the scene is over the card (a card with nothing in it takes the light ink).
fn ink_for(mean: Option<f32>) -> Ink {
    if mean.is_some_and(|mean| mean >= 0.5) { Ink::Dark } else { Ink::Light }
}

/// The pixels of a picture being made.
struct Canvas {
    width: usize,
    height: usize,
    bgra: Vec<u8>,
}

impl Canvas {
    /// Lays a pixel: where one is already, the stronger of the two stands, so that the dots of a halftone that meet are not drawn over each other.
    fn put(&mut self, x: usize, y: usize, tone: [f32; 3], alpha: f32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let at = (y * self.width + x) * 4;
        let alpha = byte(alpha);
        if alpha <= self.bgra[at + 3] {
            return;
        }
        self.bgra[at] = byte(tone[2]);
        self.bgra[at + 1] = byte(tone[1]);
        self.bgra[at + 2] = byte(tone[0]);
        self.bgra[at + 3] = alpha;
    }
}

/// What a look is made from: the layers, the card and the room, how many pixels there are to a point each way, the strength, the ink, how light the scene is on the whole, the tick and the veil.
struct Made<'a> {
    sources: &'a [Source<'a>],
    room: Room,
    card: Rect,
    scale: (f32, f32),
    share: f32,
    ink: Ink,
    mean: f32,
    tick: u32,
    veil: Veil,
    /// For each row of the picture the layers that can reach it (`reach_of`).
    reach: Vec<Vec<usize>>,
}

impl Made<'_> {
    /// How much of its ink a colour of the scene asks for, 0 to 1: the lighter the colour the more of the light ink on a dark scene, the darker the more of the dark ink on a light one.
    fn want(&self, colour: [f32; 3]) -> f32 {
        match self.ink {
            Ink::Light => luma(colour),
            Ink::Dark => 1.0 - luma(colour),
        }
    }

    /// What the whole scene asks for on the average (`want` of its mean lightness): the middle that a dither measures each cell against, so that a flat scene is dithered whatever its lightness.
    fn want_on_the_whole(&self) -> f32 {
        match self.ink {
            Ink::Light => self.mean,
            Ink::Dark => 1.0 - self.mean,
        }
    }

    /// The tone the ink is drawn in over a colour of the scene.
    fn ink_tone(&self, colour: [f32; 3]) -> [f32; 3] {
        match self.ink {
            Ink::Light => lift(colour),
            Ink::Dark => shade(colour),
        }
    }

    /// What `composed` makes at the point `x`, `y` of the room, which is the row `py` of the picture, asking only the layers that can reach that row; a row that is not one of the picture's asks them all.
    fn composed_at(&self, x: f32, y: f32, py: f32) -> [f32; 4] {
        let Some(list) = (py >= 0.0).then(|| self.reach.get(py as usize)).flatten() else { return composed(self.sources, x, y) };
        let mut pile = Pile::default();
        for place in list {
            pile.lay(&self.sources[*place], x, y);
        }
        pile.colour()
    }

    /// The colour the person sees at the pixel `px`, `py` (the middle of it, in pixels from the picture's corner: the layers there with the veil's share of them on the pane) and how much of the effect stands
    /// there: none where no layer covers the card, the effect has given way or the scene has not come in.
    fn read(&self, px: f32, py: f32) -> Option<([f32; 3], f32)> {
        let (x, y) = (self.card.x + px / self.scale.0, self.card.y + py / self.scale.1);
        let [r, g, b, a] = self.composed_at(x, y, py);
        if a < MIN_COVER {
            return None;
        }
        let alpha = self.share * a * clearing(self.room, x, y) * self.veil.dynamic;
        (alpha >= MIN_ALPHA).then(|| (self.veil.seen([r, g, b], a), alpha))
    }
}

/// The effect over the card as one picture: none for `Effect::None` or a card with no size. The layers are read where they lie in the room (`sources`, from the back), and `tick` is the moment of the
/// field's clock (`tick_of`), which moves the letters of the ascii look and nothing else. `veil` is what lies over the layers when the picture is drawn over them.
pub fn overlay(look: Look, room: Room, card: Rect, sources: &[Source<'_>], tick: u32, veil: Veil) -> Option<Overlay> {
    if look.effect == Effect::None || card.w < 1.0 || card.h < 1.0 {
        return None;
    }
    let per = per_point(look);
    let width = if look.effect == Effect::Scanlines { 1 } else { ((card.w * per).ceil() as usize).clamp(1, MOST_SIDE) };
    let height = ((card.h * per).ceil() as usize).clamp(1, MOST_SIDE);
    let mean = mean_luma(sources, card, &veil);
    let scale = (width as f32 / card.w, height as f32 / card.h);
    let reach = reach_of(sources, card, scale.1, height);
    let made = Made { sources, room, card, scale, share: share(look.strength), ink: ink_for(mean), mean: mean.unwrap_or(0.5), tick, veil, reach };
    let mut canvas = Canvas { width, height, bgra: vec![0; width * height * 4] };
    match look.effect {
        Effect::None => return None,
        Effect::Scanlines => scanlines(&mut canvas, &made),
        Effect::Dither => dither(&mut canvas, &made),
        Effect::Halftone => halftone(&mut canvas, &made),
        Effect::Ascii => letters(&mut canvas, &made),
    }
    Some(Overlay { width, height, bgra: canvas.bgra })
}

// ---- the four looks --------------------------------------------------------------------------------------------

/// Dark lines across the card, one pixel of every three (`LIGHT_SCENE_LINES` of their step over a light scene); the picture is one pixel wide and the window stretches it across the card, and the lines give way
/// from the top as the rest do.
fn scanlines(canvas: &mut Canvas, made: &Made<'_>) {
    let across = made.room.size.0 / 2.0;
    let kept = if made.ink == Ink::Dark { LIGHT_SCENE_LINES } else { 1.0 };
    for row in (0..canvas.height).step_by(3) {
        let y = made.card.y + (row as f32 + 0.5) / made.scale.1;
        canvas.put(0, row, [0.0; 3], made.share * kept * clearing(made.room, across, y));
    }
}

/// The Bayer matrix of four by four, as a threshold from 0 to 1 for the cell at `column`, `row`.
fn bayer(column: usize, row: usize) -> f32 {
    const MATRIX: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    (f32::from(MATRIX[row % 4][column % 4]) + 0.5) / 16.0
}

/// An ordered dither: the card in cells of two pixels, a cell drawn in the scene's ink where the picture asks more of it than the cell's threshold, measured from what the scene asks on the whole, so that a flat
/// sky is a pattern of half its cells (a threshold at one half of the range drew nothing at all over a light sky, whose every cell was lighter than all of them).
fn dither(canvas: &mut Canvas, made: &Made<'_>) {
    const CELL: usize = 2;
    let middle = made.want_on_the_whole();
    for row in 0..canvas.height.div_ceil(CELL) {
        for column in 0..canvas.width.div_ceil(CELL) {
            let Some((colour, alpha)) = made.read((column * CELL) as f32 + CELL as f32 / 2.0, (row * CELL) as f32 + CELL as f32 / 2.0) else { continue };
            let level = (made.want(colour) - middle) * 1.35 + 0.5;
            if level <= bayer(column, row) {
                continue;
            }
            let (tone, alpha) = (made.ink_tone(colour), if made.ink == Ink::Dark { alpha * LIGHT_SCENE_DITHER } else { alpha });
            for dy in 0..CELL {
                for dx in 0..CELL {
                    canvas.put(column * CELL + dx, row * CELL + dy, tone, alpha);
                }
            }
        }
    }
}

/// A halftone: dots on a lattice turned a quarter of a right angle, each as large as the picture asks of its ink at its middle (the lighter the scene's lights, or the darker its darks, the larger).
fn halftone(canvas: &mut Canvas, made: &Made<'_>) {
    const PITCH: f32 = 4.0;
    let (width, height) = (canvas.width as f32, canvas.height as f32);
    let reach = ((width + height) / PITCH).ceil() as i32 + 1;
    for j in -reach..=reach {
        for i in -reach..=reach {
            let (px, py) = ((i as f32 - j as f32) * PITCH * FRAC_1_SQRT_2, (i as f32 + j as f32) * PITCH * FRAC_1_SQRT_2);
            if px < -PITCH || py < -PITCH || px > width + PITCH || py > height + PITCH {
                continue;
            }
            let Some((colour, alpha)) = made.read(px, py) else { continue };
            // The share of the cell that the dot covers: a dot that is no more than a speck is left out, and one never fills the cell.
            let covers = 0.15 + 0.62 * made.want(colour);
            let radius = PITCH * (covers / std::f32::consts::PI).sqrt();
            let tone = made.ink_tone(colour);
            let (first_x, last_x) = ((px - radius - 1.0).floor().max(0.0) as usize, (px + radius + 1.0).ceil().max(0.0) as usize);
            let (first_y, last_y) = ((py - radius - 1.0).floor().max(0.0) as usize, (py + radius + 1.0).ceil().max(0.0) as usize);
            for y in first_y..=last_y.min(canvas.height.saturating_sub(1)) {
                for x in first_x..=last_x.min(canvas.width.saturating_sub(1)) {
                    let reach = (x as f32 + 0.5 - px).hypot(y as f32 + 0.5 - py);
                    let cover = (radius + 0.5 - reach).clamp(0.0, 1.0);
                    if cover > 0.0 {
                        canvas.put(x, y, tone, alpha * cover);
                    }
                }
            }
        }
    }
}

/// The letters of the ascii look, from the faintest to the fullest, each of five by seven pixels, the top row first and the leftmost pixel of a row the highest bit; the first of them is the blank.
const RAMP: [[u8; 7]; 10] = [
    [0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0b01100, 0b01100],
    [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
    [0, 0, 0, 0b11111, 0, 0, 0],
    [0, 0, 0b11111, 0, 0b11111, 0, 0],
    [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
    [0, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0],
    [0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010],
    [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
    [0b01110, 0b10001, 0b10111, 0b10101, 0b10111, 0b10000, 0b01110],
];

/// A number from 0 up to but not including 1 that the cell has of its own, the same for the same cell.
fn own(column: usize, row: usize) -> f32 {
    let mixed = (column as u32).wrapping_mul(73_856_093) ^ (row as u32).wrapping_mul(19_349_663);
    (mixed.wrapping_mul(2_654_435_761) >> 16) as f32 / 65_536.0
}

/// Letters in cells of six pixels by eight: the one of the ramp that the picture's ink asks for at the cell's middle, taken a step up or down and back by a slow wave of the cell's own, so that the letters of the
/// field change as the field's do and none stands for ever.
fn letters(canvas: &mut Canvas, made: &Made<'_>) {
    const CELL: (usize, usize) = (6, 8);
    let moment = made.tick as f32 / TICKS_A_SECOND * 0.35;
    for row in 0..canvas.height / CELL.1 {
        for column in 0..canvas.width / CELL.0 {
            let Some((colour, alpha)) = made.read((column * CELL.0) as f32 + CELL.0 as f32 / 2.0, (row * CELL.1) as f32 + CELL.1 as f32 / 2.0) else { continue };
            let level = (made.want(colour) + FLICKER * ((moment + own(column, row)) * TAU).sin()).clamp(0.0, 1.0);
            let step = (level * (RAMP.len() - 1) as f32 + 0.5) as usize;
            if step == 0 {
                continue;
            }
            let tone = made.ink_tone(colour);
            for (line, bits) in RAMP[step.min(RAMP.len() - 1)].iter().enumerate() {
                for across in 0..5 {
                    if bits & (0b1_0000 >> across) != 0 {
                        canvas.put(column * CELL.0 + across, row * CELL.1 + line, tone, alpha);
                    }
                }
            }
        }
    }
}

/// How many times a layer was asked about a point, counted by the thread that asks (the tests that say that a scene of many parts does not ask every part about every cell).
#[cfg(test)]
mod visits {
    std::thread_local! {
        static ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    pub fn count() {
        ASKED.with(|asked| asked.set(asked.get() + 1));
    }

    pub fn so_far() -> u64 {
        ASKED.with(std::cell::Cell::get)
    }
}

#[cfg(test)]
#[path = "scene_effect_reach_tests.rs"]
mod reach_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of one colour, `size` pixels square, and its layer over the rectangle `at`.
    fn flat(colour: [u8; 4], size: usize) -> Vec<u8> {
        (0..size * size).flat_map(|_| colour).collect()
    }

    fn room() -> Room {
        Room { size: (800.0, 600.0), column: 400.0 }
    }

    fn card() -> Rect {
        Rect::new(0.0, 0.0, 800.0, 600.0)
    }

    fn look(effect: Effect, strength: Strength) -> Look {
        Look { effect, strength, density: Density::Medium }
    }

    fn weight(overlay: &Overlay) -> u64 {
        overlay.bgra.as_chunks::<4>().0.iter().map(|pixel| u64::from(pixel[3])).sum()
    }

    #[test]
    fn the_layers_lie_on_each_other_by_their_alpha_and_the_opacity_of_their_pose() {
        let (back, front) = (flat([0, 0, 255, 255], 2), flat([255, 0, 0, 255], 2));
        let sources = [
            Source { at: Rect::new(0.0, 0.0, 100.0, 100.0), bgra: &back, size: (2, 2), opacity: 1.0 },
            Source { at: Rect::new(0.0, 0.0, 100.0, 50.0), bgra: &front, size: (2, 2), opacity: 0.5 },
        ];
        let [red, green, blue, alpha] = composed(&sources, 10.0, 10.0);
        assert!((alpha - 1.0).abs() < 1e-4 && green.abs() < 1e-4);
        assert!((red - 0.5).abs() < 0.01 && (blue - 0.5).abs() < 0.01, "half of each where the front layer stands at half: {red} {blue}");
        let [red, _, blue, _] = composed(&sources, 10.0, 80.0);
        assert!(red > 0.99 && blue < 0.01, "only the back layer below the front one: {red} {blue}");
        assert_eq!(composed(&sources, 150.0, 10.0), [0.0; 4], "a point that no layer covers is nothing");
        assert_eq!(composed(&[], 1.0, 1.0), [0.0; 4]);
        let clear = flat([10, 20, 30, 0], 2);
        assert_eq!(composed(&[Source { at: Rect::new(0.0, 0.0, 10.0, 10.0), bgra: &clear, size: (2, 2), opacity: 1.0 }], 5.0, 5.0), [0.0; 4], "a see-through pixel is nothing");
    }

    #[test]
    fn no_effect_and_no_card_make_no_picture() {
        let grey = flat([128, 128, 128, 255], 4);
        let sources = [Source { at: card(), bgra: &grey, size: (4, 4), opacity: 1.0 }];
        assert!(overlay(look(Effect::None, Strength::Strong), room(), card(), &sources, 0, Veil::NONE).is_none());
        assert!(overlay(look(Effect::Ascii, Strength::Strong), room(), Rect::new(0.0, 0.0, 0.0, 600.0), &sources, 0, Veil::NONE).is_none());
    }

    #[test]
    fn a_picture_is_the_same_for_the_same_moment_and_the_letters_change_with_the_moment() {
        let grey = flat([128, 128, 128, 255], 4);
        let sources = [Source { at: card(), bgra: &grey, size: (4, 4), opacity: 1.0 }];
        for effect in [Effect::Dither, Effect::Ascii, Effect::Halftone, Effect::Scanlines] {
            let first = overlay(look(effect, Strength::Medium), room(), card(), &sources, 7, Veil::NONE).expect("a picture");
            let again = overlay(look(effect, Strength::Medium), room(), card(), &sources, 7, Veil::NONE).expect("a picture");
            assert_eq!(first, again, "{effect:?}: a moment is made one way");
            assert!(weight(&first) > 0, "{effect:?}: something is drawn over a scene that covers the card");
        }
        let (now, later) = (overlay(look(Effect::Ascii, Strength::Medium), room(), card(), &sources, 7, Veil::NONE).unwrap(), overlay(look(Effect::Ascii, Strength::Medium), room(), card(), &sources, 25, Veil::NONE).unwrap());
        assert_ne!(now, later, "the letters change as the field's do");
        let (dots, later_dots) = (overlay(look(Effect::Halftone, Strength::Medium), room(), card(), &sources, 7, Veil::NONE).unwrap(), overlay(look(Effect::Halftone, Strength::Medium), room(), card(), &sources, 25, Veil::NONE).unwrap());
        assert_eq!(dots, later_dots, "only the letters move with the clock");
    }

    #[test]
    fn a_stronger_step_wears_more_of_the_scene_than_a_weaker_one() {
        let grey = flat([90, 120, 200, 255], 4);
        let sources = [Source { at: card(), bgra: &grey, size: (4, 4), opacity: 1.0 }];
        for effect in [Effect::Dither, Effect::Ascii, Effect::Halftone, Effect::Scanlines] {
            let at = |strength| weight(&overlay(look(effect, strength), room(), card(), &sources, 3, Veil::NONE).unwrap());
            assert!(at(Strength::Subtle) < at(Strength::Medium) && at(Strength::Medium) < at(Strength::Strong), "{effect:?}: {} {} {}", at(Strength::Subtle), at(Strength::Medium), at(Strength::Strong));
        }
    }

    #[test]
    fn nothing_is_worn_where_the_scene_draws_nothing() {
        let clear = flat([200, 100, 50, 0], 4);
        let sources = [Source { at: card(), bgra: &clear, size: (4, 4), opacity: 1.0 }];
        for effect in [Effect::Dither, Effect::Ascii, Effect::Halftone] {
            assert_eq!(weight(&overlay(look(effect, Strength::Strong), room(), card(), &sources, 0, Veil::NONE).unwrap()), 0, "{effect:?}");
        }
    }

    #[test]
    fn the_effect_gives_way_from_the_top_where_the_reading_column_stands_and_stays_beside_it() {
        let room = room();
        let top = clearing(room, 400.0, 0.0);
        let middle_of_column = clearing(room, 400.0, 330.0);
        let beside = clearing(room, 20.0, 330.0);
        assert!((top - 1.0).abs() < 1e-4, "whole at the top of the room");
        assert!(middle_of_column < top && middle_of_column > 0.0, "less in the column, and never none: {middle_of_column}");
        assert!(beside > middle_of_column, "more beside the column than in it: {beside} {middle_of_column}");
        assert!(clearing(room, 400.0, 560.0) <= clearing(room, 400.0, 200.0), "and lower down no more than higher up");
        for x in [-50.0, 0.0, 400.0, 800.0, 900.0] {
            for y in [-30.0, 0.0, 100.0, 300.0, 600.0, 700.0] {
                let at = clearing(room, x, y);
                assert!((0.0..=1.0).contains(&at), "{x} {y}: {at}");
            }
        }
    }

    #[test]
    fn a_room_a_few_points_across_has_a_clearing_and_does_not_ask_clamp_for_a_most_below_its_least() {
        for width in [0.0, 1.0, 2.0, 2.2, 2.3, 3.0] {
            for column in [0.0, 1.0, 400.0] {
                let room = Room { size: (width, 600.0), column };
                for (x, y) in [(0.0, 0.0), (width / 2.0, 330.0), (width, 599.0)] {
                    let at = clearing(room, x, y);
                    assert!((0.0..=1.0).contains(&at), "a room {width} across, a column of {column}, at {x} {y}: {at}");
                }
            }
        }
        // A width that is not a number gives no answer worth looking at, and it must not panic.
        let _ = clearing(Room { size: (f32::NAN, 600.0), column: 400.0 }, 0.0, 0.0);
    }

    #[test]
    fn the_picture_stays_small_on_a_card_as_large_as_a_screen_can_be_and_a_denser_look_has_more_pixels() {
        let grey = flat([128, 128, 128, 255], 2);
        let huge = Rect::new(0.0, 0.0, 20_000.0, 12_000.0);
        let sources = [Source { at: huge, bgra: &grey, size: (2, 2), opacity: 1.0 }];
        let big = overlay(Look { effect: Effect::Ascii, strength: Strength::Medium, density: Density::Sparse }, Room { size: (20_000.0, 12_000.0), column: 780.0 }, huge, &sources, 0, Veil::NONE).unwrap();
        assert!(big.width <= MOST_SIDE && big.height <= MOST_SIDE && big.bgra.len() == big.width * big.height * 4);
        let sources = [Source { at: card(), bgra: &grey, size: (2, 2), opacity: 1.0 }];
        let width = |density| overlay(Look { effect: Effect::Ascii, strength: Strength::Medium, density }, room(), card(), &sources, 0, Veil::NONE).unwrap().width;
        assert!(width(Density::Sparse) < width(Density::Medium) && width(Density::Medium) < width(Density::Dense));
        let lines = overlay(look(Effect::Scanlines, Strength::Medium), room(), card(), &sources, 0, Veil::NONE).unwrap();
        assert_eq!(lines.width, 1, "the lines are one pixel wide and the window stretches them");
    }

    #[test]
    fn the_ink_is_the_one_that_shows_on_the_scene() {
        let (dark, light) = (flat([10, 12, 20, 255], 2), flat([240, 235, 225, 255], 2));
        let on = |bgra: &[u8]| ink_for(mean_luma(&[Source { at: card(), bgra, size: (2, 2), opacity: 1.0 }], card(), &Veil::NONE));
        assert_eq!(on(&dark), Ink::Light);
        assert_eq!(on(&light), Ink::Dark);
        assert_eq!(ink_for(mean_luma(&[], card(), &Veil::NONE)), Ink::Light, "a card with nothing in it takes the light ink");
    }

    #[test]
    fn a_flat_scene_is_dithered_whether_it_is_light_or_dark() {
        let (dark, light) = (flat([10, 12, 20, 255], 2), flat([240, 235, 225, 255], 2));
        for bgra in [&dark, &light] {
            let sources = [Source { at: card(), bgra, size: (2, 2), opacity: 1.0 }];
            let made = overlay(look(Effect::Dither, Strength::Medium), room(), card(), &sources, 0, Veil::NONE).unwrap();
            let cells = made.bgra.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 0).count();
            let share = cells as f32 / (made.width * made.height) as f32;
            assert!((0.2..0.8).contains(&share), "about half of the cells of a flat scene carry the ink, not none and not all: {share}");
        }
    }

    #[test]
    fn a_scene_that_the_veil_dims_is_worn_in_the_ink_of_what_is_seen_and_as_plainly_as_one_shown_whole() {
        // A pale scene in a dark window: the veil leaves a third of it on a dark pane, so what is seen is dark and wears the light ink, where the same scene shown whole is light and wears the dark one.
        let pale = flat([235, 232, 225, 255], 2);
        let sources = [Source { at: card(), bgra: &pale, size: (2, 2), opacity: 1.0 }];
        let veil = Veil { pane: [0.06, 0.06, 0.08], share: 0.3, dynamic: 1.0 };
        assert_eq!(ink_for(mean_luma(&sources, card(), &veil)), Ink::Light, "what the person sees is dark");
        assert_eq!(ink_for(mean_luma(&sources, card(), &Veil::NONE)), Ink::Dark, "the same scene shown whole is light");
        // The dither of the veiled scene is the dither of a dark scene shown whole, not a fifth of it.
        let seen = flat([86, 85, 84, 255], 2);
        let dark = [Source { at: card(), bgra: &seen, size: (2, 2), opacity: 1.0 }];
        let veiled = overlay(look(Effect::Dither, Strength::Medium), room(), card(), &sources, 0, veil).unwrap();
        let whole = overlay(look(Effect::Dither, Strength::Medium), room(), card(), &dark, 0, Veil::NONE).unwrap();
        assert!(weight(&veiled) > 0 && weight(&veiled) == weight(&whole), "{} against {}", weight(&veiled), weight(&whole));
    }

    #[test]
    fn the_effect_comes_in_and_goes_with_the_scene() {
        let grey = flat([128, 128, 128, 255], 4);
        let sources = [Source { at: card(), bgra: &grey, size: (4, 4), opacity: 1.0 }];
        let at = |dynamic: f32| weight(&overlay(look(Effect::Dither, Strength::Strong), room(), card(), &sources, 0, Veil { dynamic, ..Veil::NONE }).unwrap());
        assert_eq!(at(0.0), 0, "a scene that has not come in wears nothing");
        assert!(at(0.0) < at(0.5) && at(0.5) < at(1.0), "{} {} {}", at(0.0), at(0.5), at(1.0));
    }
}
