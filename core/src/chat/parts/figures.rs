//! How a snapshot is shaped for the eye: the slices that are drawn, what is left of the window, and where each slice stands on a bar.
//!
//! The rules are the ones that Cursor's own tray follows, read from its code and written again here:
//! - A category that was said with no count is not drawn and is not a count of nothing (`Shape::unnamed`); one that was said as nothing is not drawn either, as it has no width.
//! - The total is the GREATER of what the source says and what its categories add up to, so that what is drawn is one coherent whole.
//! - A positive part of the total that no category covers is `Other`, said as such (`Slice::residual`), and is never given the name of a category that it is not.
//! - A snapshot whose categories add up to more than its total, past what rounding explains, says so (`Shape::conflict`): the figures come from more than one count and are not one measurement.
//! - What is left of the window is the window less the total, and never below nothing. A total that passes the window is `over`, and a bar that is drawn for it is bounded to its track.
//!
//! All sums saturate, and every width is a finite number inside the track, so that a count that an agent got wrong by the size of a word of memory draws a full bar and not a broken one.

use super::{Known, Measure, Snapshot};

/// One slice that is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub id: String,
    /// What the source calls it.
    pub name: String,
    pub tokens: u64,
    pub measure: Measure,
    /// How many items the source lists under it.
    pub items: usize,
    /// The part of the total that no category covers: made here, and never a count that the source gave.
    pub residual: bool,
}

/// What a snapshot comes to when its figures are put in one scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// How big the window is, where the snapshot or the ring says.
    pub window: Option<u64>,
    /// The greater of what the source says is used and what its categories add up to.
    pub total: u64,
    /// What the source said is used, as it said it.
    pub said: Option<u64>,
    /// The slices to draw, in the order of a legend: those with an id that every agent has, the agent's own after them, `Other` last.
    pub slices: Vec<Slice>,
    /// The categories that were named and given no count: shown as unknown, never as nothing.
    pub unnamed: Vec<String>,
    /// What is left of the window, where it is known.
    pub free: Option<u64>,
    /// What the source keeps of that free room for its own compaction, where it says.
    pub buffer: Option<u64>,
    /// The total passes the window.
    pub over: bool,
    /// The categories add up to more than the total they were said with, past what their rounding is.
    pub conflict: bool,
    /// Some of the figures are an estimate: of the agent or of Cursio.
    pub estimated: bool,
}

/// How far the categories may pass the total they were said with before it is a conflict: a count of a snapshot is written to a tenth of a thousand, so each may be fifty off, and a
/// hundredth of the whole besides.
fn tolerance(total: u64, parts: usize) -> u64 {
    total / 100 + 50 * parts as u64
}

/// The place of an id in a legend: the eight that every agent has in their order, then the agent's own, and `Other` after all.
fn rank(id: &str) -> usize {
    if id == Known::OTHER {
        return usize::MAX;
    }
    Known::ORDER.iter().position(|known| *known == id).unwrap_or(Known::ORDER.len())
}

impl Shape {
    /// The shape of `snapshot`, with `window` for the size of the window where the snapshot says none (the ring's).
    pub fn of(snapshot: &Snapshot, window: Option<u64>) -> Shape {
        let mut slices: Vec<Slice> = Vec::new();
        let mut unnamed = Vec::new();
        let mut parts = 0usize;
        for category in &snapshot.categories {
            match category.tokens {
                None => unnamed.push(category.id.clone()),
                Some(0) => {}
                Some(tokens) => {
                    parts += 1;
                    match slices.iter_mut().find(|slice| slice.id == category.id) {
                        Some(slice) => {
                            slice.tokens = slice.tokens.saturating_add(tokens);
                            slice.items += category.items.len();
                            slice.measure = weaker(slice.measure, category.measure);
                        }
                        None => slices.push(Slice {
                            id: category.id.clone(),
                            name: category.name.clone(),
                            tokens,
                            measure: category.measure,
                            items: category.items.len(),
                            residual: false,
                        }),
                    }
                }
            }
        }
        let sum = slices.iter().fold(0u64, |sum, slice| sum.saturating_add(slice.tokens));
        let said = snapshot.total;
        let total = said.map_or(sum, |said| said.max(sum));
        let conflict = said.is_some_and(|said| sum > said.saturating_add(tolerance(said, parts)));
        // The part of the total that no category covers.
        let residual = total - sum;
        if residual > 0 {
            match slices.iter_mut().find(|slice| slice.id == Known::OTHER) {
                Some(other) => other.tokens = other.tokens.saturating_add(residual),
                None => slices.push(Slice {
                    id: Known::OTHER.to_string(),
                    name: "Other".to_string(),
                    tokens: residual,
                    measure: Measure::Estimated,
                    items: 0,
                    residual: true,
                }),
            }
        }
        slices.sort_by_key(|slice| rank(&slice.id));
        let window = snapshot.window.or(window).filter(|window| *window > 0);
        let free = window.map(|window| window.saturating_sub(total));
        let over = window.is_some_and(|window| total > window);
        // What the source says of the free room and of its own reserve has to fit the window, or the snapshot is made of two counts.
        let stated_room_disagrees = window.is_some_and(|window| {
            snapshot.free.is_some_and(|room| {
                let reserve = snapshot.buffer.unwrap_or(0);
                total.saturating_add(room).saturating_add(reserve).abs_diff(window) > tolerance(window, 0) + 150
            })
        });
        let estimated = slices.iter().any(|slice| slice.measure != Measure::Reported);
        Shape { window, total, said, slices, unnamed, free, buffer: snapshot.buffer.filter(|buffer| *buffer > 0), over, conflict: conflict || stated_room_disagrees, estimated }
    }

    /// How much of the window is used, in tenths of a percent and cut down (`844` is 84.4%): none where the window is not known. Past the window it is past a thousand.
    pub fn tenths(&self) -> Option<u64> {
        let window = self.window?;
        u64::try_from(u128::from(self.total) * 1000 / u128::from(window)).ok().or(Some(u64::MAX))
    }

    /// How much of the window is used, in whole percent and cut down (`84`), so that a window with room in it is never `100%`.
    pub fn percent(&self) -> Option<u64> {
        crate::figures::share(self.total, self.window?)
    }

    /// What the bar is a share of: the window, or the total where the window is not known or is passed.
    pub fn denominator(&self) -> u64 {
        self.window.unwrap_or(0).max(self.total)
    }

    /// The room that is free beside the reserve: `free` less what the source keeps of it for its own compaction. It is what Claude Code calls its free space and omp its free, so that what is used,
    /// this and the reserve are the window, as the source's own table and the ring of the report have them; `free` itself still holds the reserve, and listed beside it the two would count it twice.
    pub fn free_apart(&self) -> Option<u64> {
        self.free.map(|free| free.saturating_sub(self.buffer.unwrap_or(0)))
    }

    /// The share of `tokens` in the whole that a share is told of, in tenths of a percent and cut down: of the window where it is known, else of the total. Never past a thousand.
    pub fn share_tenths(&self, tokens: u64) -> u64 {
        let whole = self.denominator();
        if whole == 0 {
            return 0;
        }
        u64::try_from((u128::from(tokens) * 1000 / u128::from(whole)).min(1000)).unwrap_or(1000)
    }

    /// The largest slice that the source counted: not the part that no category covers, which no one counted.
    pub fn largest(&self) -> Option<&Slice> {
        self.slices.iter().filter(|slice| !slice.residual).max_by_key(|slice| slice.tokens)
    }

    /// Where each slice stands on a bar that is `width` points wide, with `gap` between slices and none narrower than `min` unless the bar cannot hold that: a slice that is a few tokens of the
    /// window is a speck, and the legend row is the way to it. The slices begin at the left, the unused part of the window is the track that is left, and nothing leaves `0..=width`. A shape
    /// with no slice, or no width, has none.
    pub fn spans(&self, width: f32, min: f32, gap: f32) -> Vec<Span> {
        let denominator = self.denominator();
        if !(width.is_finite() && width > 0.0) || denominator == 0 || self.total == 0 || self.slices.is_empty() {
            return Vec::new();
        }
        let (min, gap) = (min.max(0.0), gap.max(0.0));
        let count = self.slices.len();
        let gaps = gap * (count - 1) as f32;
        // How far the used part reaches, with the gaps in it, and what is left of that for the slices themselves.
        let reach = width * (self.total as f64 / denominator as f64) as f32;
        let room = (reach - gaps).max(0.0);
        let raw: Vec<f32> = self.slices.iter().map(|slice| room * (slice.tokens as f64 / self.total as f64) as f32).collect();
        let floor = min.min(room / count as f32);
        // The slices that would be narrower than the floor are held at it, and the others give up what that takes, which may bring one of them under the floor in its turn.
        let mut held = vec![false; count];
        let widths = loop {
            let held_room = held.iter().filter(|held| **held).count() as f32 * floor;
            let loose: f32 = raw.iter().zip(&held).filter(|(_, held)| !**held).map(|(raw, _)| *raw).sum();
            let scale = if loose > 0.0 { ((room - held_room) / loose).max(0.0) } else { 1.0 };
            let mut changed = false;
            for (at, raw) in raw.iter().enumerate() {
                if !held[at] && raw * scale < floor {
                    held[at] = true;
                    changed = true;
                }
            }
            if !changed {
                break raw.iter().zip(&held).map(|(raw, held)| if *held { floor } else { raw * scale }).collect::<Vec<f32>>();
            }
        };
        let mut x = 0.0f32;
        let mut spans = Vec::with_capacity(count);
        for (slice, w) in self.slices.iter().zip(widths) {
            let w = if w.is_finite() { w.clamp(0.0, width) } else { 0.0 };
            spans.push(Span { id: slice.id.clone(), x: x.min(width), w: w.min((width - x).max(0.0)) });
            x += w + gap;
        }
        spans
    }
}

/// Where one slice stands on a bar, in points from its left edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub id: String,
    pub x: f32,
    pub w: f32,
}

/// The weaker of two measures: what is made of a count of the provider and an estimate is an estimate.
fn weaker(a: Measure, b: Measure) -> Measure {
    let order = |measure: Measure| match measure {
        Measure::Reported => 0,
        Measure::Estimated => 1,
        Measure::Local => 2,
    };
    if order(a) >= order(b) { a } else { b }
}

#[cfg(test)]
mod tests;
