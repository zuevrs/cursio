//! The ticks of the strip as numbers, with no drawing: how long each one is while the pointer is on the strip, and how a change of length is
//! glided to. They are Cursor's own, measured on the owner's picture of its strip (`06_message_rail_tip.png`, study `research39`): 31 ticks
//! 10 points apart, 2 thick, 6 long at rest, left-aligned, and the one under the pointer 19 long with its neighbours grown after it like the
//! Dock. `history_rail.rs` draws from these and `tests/strip_ticks.rs` holds them.

use crate::design::motion::FOLLOW;
use std::time::Instant;

/// The distance between the middles of two ticks.
pub(in crate::chat_ui) const PITCH: f32 = 10.0;
/// How thick a tick is.
pub(in crate::chat_ui) const THICK: f32 = 2.0;
/// How long a tick is at rest, and how long the one under the pointer is.
pub(in crate::chat_ui) const REST: f32 = 6.0;
pub(in crate::chat_ui) const PEAK: f32 = 19.0;
/// How far in from the left edge of the strip's frame the ticks begin: they are left-aligned, all of them from one line.
pub(in crate::chat_ui) const LEFT: f32 = 4.0;

/// How long a tick is that is `away` ticks from the lit one, on the side of it that the pointer is on. Read from the picture, where the pointer
/// stood a little above the lit tick: going up the ticks were 15, 10.5, 8.5, 6.5 and 6 long, going down 13.5, 9.5, 7.5 and 6, a smooth bump about
/// four ticks wide that is 3.2 times the rest length at its top. A tick farther from the lit one than the table goes is at rest.
const NEAR: [f32; 6] = [PEAK, 15.0, 10.5, 8.5, 6.5, REST];
/// The same for the ticks on the other side of the lit one from the pointer.
const FAR: [f32; 6] = [PEAK, 13.5, 9.5, 7.5, REST, REST];

/// The length of a tick `away` ticks from the lit one: on the side that the pointer is on (`near`) or on the other.
pub(in crate::chat_ui) fn grown(away: usize, near: bool) -> f32 {
    let table = if near { &NEAR } else { &FAR };
    table.get(away).copied().unwrap_or(REST)
}

/// The tick that is lit, and whether the pointer is in the upper half of it. The keyboard has no half of a tick to be in: it is in the upper one,
/// which is the table as it was measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Lighted {
    pub(in crate::chat_ui) tick: usize,
    pub(in crate::chat_ui) above: bool,
}

/// How long each of `count` ticks is, the one that is lit in the middle of its bump. None lit: every tick is at rest.
pub(in crate::chat_ui) fn lengths(count: usize, lit: Option<Lighted>) -> Vec<f32> {
    (0..count)
        .map(|k| match lit {
            None => REST,
            // The ticks on the pointer's side of the lit one are above it when the pointer is in its upper half, and below it when it is in the lower.
            Some(Lighted { tick, above }) => grown(k.abs_diff(tick), (k < tick) == above),
        })
        .collect()
}

/// The ticks as they glide from the lengths they had to the ones that are wanted. A tick that has begun to move and is told another length goes on from
/// where it is, so a pointer that crosses the strip leaves no jump behind it. The motion is `FOLLOW`, 100 ms out-cubic, which is the table's own for what
/// answers a pointer; Cursor's own is not known (a still picture does not say), so this is the stand-in.
#[derive(Clone, Debug, Default)]
pub(in crate::chat_ui) struct Growth {
    from: Vec<f32>,
    to: Vec<f32>,
    since: Option<Instant>,
}

impl Growth {
    /// The lengths to draw at `now` for the lengths that are `wanted`, and whether they are still on their way (a frame is asked for while they are). Where
    /// motion is not wanted, or the number of ticks is not what it was, there is no way to glide and they are the lengths wanted.
    pub(in crate::chat_ui) fn at(&mut self, wanted: &[f32], moves: bool, now: Instant) -> (Vec<f32>, bool) {
        if !moves || self.to.len() != wanted.len() {
            self.from = wanted.to_vec();
            self.to = wanted.to_vec();
            self.since = None;
            return (wanted.to_vec(), false);
        }
        if self.to != wanted {
            self.from = self.drawn(now);
            self.to = wanted.to_vec();
            self.since = Some(now);
        }
        let on_its_way = self.since.is_some_and(|since| now.saturating_duration_since(since) < FOLLOW.time);
        (self.drawn(now), on_its_way)
    }

    /// The lengths at `now`: each `from` that much of the way to its `to`.
    fn drawn(&self, now: Instant) -> Vec<f32> {
        let Some(since) = self.since else { return self.to.clone() };
        let done = now.saturating_duration_since(since).as_secs_f32() / FOLLOW.time.as_secs_f32();
        let way = FOLLOW.curve.at(done);
        self.from.iter().zip(&self.to).map(|(from, to)| from + (to - from) * way).collect()
    }
}
