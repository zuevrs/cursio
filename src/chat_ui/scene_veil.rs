//! Where the veil of a scene lies (the pack `scenes_originals_1to1`, row `under_words`, b4633).
//!
//! The veil is there for the words: a scene's colours are held back until the words that stand over them read what the look asks (`scene_paint::share_for`). It used to be laid over the whole card, so a
//! sun in the corner of the room that no word ever touches was as pale as the middle of it, and next to the original (whose scenes show in full colour wherever no words are) every scene looked washed out. The
//! words of the Thread stand in the reading column, so that is where the veil lies: whole under the column, coming in over a feather at each side of it, and nothing in the margins, where the scene shows
//! as it was drawn.
//!
//! In the empty room the words are the field and what hangs round it, in the middle of the pane and a hand's breadth tall, so the veil is a plate round them (`plate`): whole under the block of the room's middle,
//! coming in over a feather above and below it as it does at the sides, and the scene whole over and under it. Behind a conversation the words are the whole column, from the top of the card to its foot,
//! and the plate grows to that as the room's calm rises.
//!
//! This file is the geometry of that and nothing else, so that it is held to its edges without a window: the card's width in, slabs out that tile it, each with how much of the scene shows at its two
//! ends; the plate as one small picture of how much veil lies over each part of the card; and which blocks of the canvas the column stands over, which is what the share of the words is measured on.

use crate::layout::Rect;
use std::ops::Range;

/// How far outside the column the veil takes to come in, in points: wide enough that nobody sees where it begins, and not wider than a margin of a window that has room for one.
pub const FEATHER: f32 = 96.0;

/// How many slabs a feather is cut into. Each slab is one straight run of alpha, so the feather is a smooth step to within a hundredth of its swing.
const STEPS: usize = 8;

/// The most slabs a card is cut into: a margin and the middle each side of the feathers.
#[cfg(test)]
pub const MOST_SLABS: usize = 2 * STEPS + 3;

/// How far above and below the block of words in the empty room the veil takes to go, in points, and how far past the block's own edge it stays whole (the words' own edge is not where a person's eye
/// ends: a line has air round it).
pub const FEATHER_Y: f32 = 72.0;
pub const PAD_Y: f32 = 24.0;

/// How many points of the card one sample of the plate is, and the most samples across and down: a feather is more than ten samples, the picture is some tens of kilobytes, and a card of any size is
/// held to the most.
pub const TEXEL: f32 = 6.0;
const MOST_ACROSS: usize = 640;
const MOST_DOWN: usize = 480;

/// One slab of the veil: from `x0` to `x1` across the card (points from the room's corner), with how much of the scene shows at each end of it, 0 to 1. The veil over it is the rest, in the pane's colour,
/// a straight run from one end to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slab {
    pub x0: f32,
    pub x1: f32,
    pub shown0: f32,
    pub shown1: f32,
}

/// How much of the veil's own strength lies at `x`, 0 to 1, for a column from `left` to `right`: all of it inside, none from `feather` outside, and a smooth step between (no slope at either end, so the
/// eye finds no edge). Numbers that are not numbers say the whole of it: a veil that is too strong is a scene a little pale, one that is too weak is words nobody can read.
pub fn strength_at(x: f32, left: f32, right: f32, feather: f32) -> f32 {
    if x.is_nan() || left.is_nan() || right.is_nan() {
        return 1.0;
    }
    let outside = (left - x).max(x - right);
    if outside <= 0.0 {
        return 1.0;
    }
    let feather = if feather.is_nan() { 0.0 } else { feather };
    if feather <= 0.0 || outside >= feather {
        return 0.0;
    }
    let along = 1.0 - outside / feather;
    along * along * (3.0 - 2.0 * along)
}

/// A share of the scene that shows, as a number the painter can use: 0 to 1, and 0 (all veil) for what is not a number.
fn share(value: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) }
}

/// The slabs that tile the card's width, from its left edge to its right: the reading column of the words stands at `centre` (points from the room's corner), `column` wide, and under it `under` of the scene
/// shows; beside it, past the feather, `outside` shows. Where the column is the whole card (a narrow pane) or is no width that can be told, it is one slab with `under`: the card is all words. None where
/// the card has no width.
pub fn slabs(card: Rect, centre: f32, column: f32, outside: f32, under: f32) -> Vec<Slab> {
    let (first, last) = (card.x, card.x + card.w);
    if !(first.is_finite() && last.is_finite()) || last <= first {
        return Vec::new();
    }
    let (under, outside) = (share(under), share(outside));
    let whole = |shown: f32| vec![Slab { x0: first, x1: last, shown0: shown, shown1: shown }];
    if !(column.is_finite() && column > 0.0) {
        return whole(under);
    }
    let centre = if centre.is_finite() { centre } else { (first + last) / 2.0 };
    let (left, right) = (centre - column / 2.0, centre + column / 2.0);
    if left <= first && right >= last {
        return whole(under);
    }
    // Where the slabs begin and end: the card's edges, and between them the column's edges, the feathers' edges and the steps between, those that fall inside the card and are not a hair from one another.
    let mut cuts: Vec<f32> = vec![left, right, left - FEATHER, right + FEATHER];
    for step in 1..STEPS {
        let along = step as f32 / STEPS as f32 * FEATHER;
        cuts.push(left - FEATHER + along);
        cuts.push(right + along);
    }
    cuts.retain(|at| at.is_finite() && *at > first + 0.01 && *at < last - 0.01);
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|later, earlier| (*later - *earlier).abs() < 0.01);
    cuts.insert(0, first);
    cuts.push(last);
    let shown_at = |at: f32| {
        let strength = strength_at(at, left, right, FEATHER);
        // The two ends are exactly what was asked, not what a sum of floats comes to.
        if strength >= 1.0 {
            under
        } else if strength <= 0.0 {
            outside
        } else {
            outside + (under - outside) * strength
        }
    };
    cuts.windows(2).map(|pair| Slab { x0: pair[0], x1: pair[1], shown0: shown_at(pair[0]), shown1: shown_at(pair[1]) }).collect()
}

/// How much of the veil's strength lies at `y` (points from the room's corner), 0 to 1, for the words of the empty room that stand from `words.0` down to `words.1`: whole from `PAD_Y` above the first to
/// `PAD_Y` below the last, none from `FEATHER_Y` past that, a smooth step between. `tall`, 0 to 1, is how far the words have grown to the whole card, as they do behind a conversation: at 1 the plate
/// has gone past the card's top and foot, and the veil is whole all down it. No words that can be told (none, or numbers that are not numbers), and a `tall` that is not a number, are the whole card: a veil that is too
/// strong is a scene a little pale, one that is too weak is words nobody can read.
pub fn rise_at(y: f32, card: Rect, words: Option<(f32, f32)>, tall: f32) -> f32 {
    let Some((first, last)) = words.filter(|(first, last)| first.is_finite() && last.is_finite()) else { return 1.0 };
    if tall.is_nan() || !(card.y.is_finite() && card.h.is_finite()) {
        return 1.0;
    }
    let tall = tall.clamp(0.0, 1.0);
    let (first, last) = (first.min(last), first.max(last));
    let grown = |from: f32, to: f32| from + (to - from) * tall;
    strength_at(y, grown(first - PAD_Y, card.y - FEATHER_Y), grown(last + PAD_Y, card.y + card.h + FEATHER_Y), FEATHER_Y)
}

/// How much veil lies over each part of the card, as a picture: `veil` is `cols` by `rows` samples of its alpha, 0 (none) to 255, row after row from the card's top left, each sample at the middle of its
/// part of the card. The picture is drawn stretched over the card with the graphics card's own smoothing between the samples, so the veil is as smooth as the model says and costs one quad.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub cols: usize,
    pub rows: usize,
    pub veil: Vec<u8>,
}

impl Plate {
    /// The plate as the pixels of a picture the graphics card takes: blue, green, red and alpha for each sample, the colour of the pane (`ground`, red, green, blue) in all of them and the veil as their alpha,
    /// not multiplied in, as every picture of a scene is held.
    pub fn bgra(&self, ground: [u8; 3]) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.veil.len() * 4);
        for alpha in &self.veil {
            out.extend_from_slice(&[ground[2], ground[1], ground[0], *alpha]);
        }
        out
    }
}

/// The plate of a card: across it the slabs (`slabs`: the column at `centre`, `column` wide, `under` of the scene shown in it and `outside` beside it), down it `rise_at` (the words from `words.0` to
/// `words.1`, `tall` grown), and the scene's share at a place is `outside` plus what the column's share adds to it as far as the plate has risen there. None where the card has no size that can be told.
pub fn plate(card: Rect, centre: f32, column: f32, outside: f32, under: f32, words: Option<(f32, f32)>, tall: f32) -> Option<Plate> {
    let slabs = slabs(card, centre, column, outside, under);
    if slabs.is_empty() || !(card.y.is_finite() && card.h.is_finite()) || card.h <= 0.0 {
        return None;
    }
    let outside = share(outside);
    let cols = ((card.w / TEXEL).ceil() as usize).clamp(1, MOST_ACROSS);
    let rows = ((card.h / TEXEL).ceil() as usize).clamp(1, MOST_DOWN);
    // What the slabs show at the middle of each column of samples: the slab that holds it, and the straight run of that slab at that place.
    let across: Vec<f32> = (0..cols)
        .map(|column| {
            let x = card.x + (column as f32 + 0.5) / cols as f32 * card.w;
            let slab = slabs.iter().find(|slab| x <= slab.x1).unwrap_or(&slabs[slabs.len() - 1]);
            let along = if slab.x1 > slab.x0 { ((x - slab.x0) / (slab.x1 - slab.x0)).clamp(0.0, 1.0) } else { 0.0 };
            slab.shown0 + (slab.shown1 - slab.shown0) * along
        })
        .collect();
    let mut veil = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        let y = card.y + (row as f32 + 0.5) / rows as f32 * card.h;
        let risen = rise_at(y, card, words, tall);
        for shown in &across {
            // The two ends are exactly what was asked, not what a sum of floats comes to.
            let shown = if risen >= 1.0 { *shown } else if risen <= 0.0 { outside } else { outside + (shown - outside) * risen };
            veil.push(((1.0 - shown) * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    Some(Plate { cols, rows, veil })
}

/// The columns of the canvas's blocks (`blocks` across it) that the words stand over, with one more at each side: the canvas is as wide as `aspect` makes it over the card, the picture covering the
/// card in the middle, and the column is where `slabs` holds the veil whole. The extra block is what the pointer can bring under the words when it moves the layers. Every column where nothing can be told.
pub fn block_columns(card: Rect, aspect: f32, centre: f32, column: f32, blocks: usize) -> Range<usize> {
    let all = 0..blocks;
    let sized = card.x.is_finite() && card.w.is_finite() && card.h.is_finite() && card.w > 0.0 && card.h > 0.0;
    if blocks == 0 || !sized || !(aspect.is_finite() && aspect > 0.0) || !centre.is_finite() || !(column.is_finite() && column > 0.0) {
        return all;
    }
    let height = card.h.max(card.w / aspect);
    let width = height * aspect;
    let origin = card.x + (card.w - width) / 2.0;
    let (left, right) = ((centre - column / 2.0 - origin) / width, (centre + column / 2.0 - origin) / width);
    let across = blocks as f32;
    let first = (left * across).floor().clamp(0.0, across) as usize;
    let last = (right * across).ceil().clamp(0.0, across) as usize;
    let (first, last) = (first.saturating_sub(1), (last + 1).min(blocks));
    if last > first { first..last } else { all }
}

#[cfg(test)]
#[path = "scene_veil_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "scene_veil_plate_tests.rs"]
mod plate_tests;
