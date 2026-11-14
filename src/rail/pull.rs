//! The pull that keeps the rail out. A press on the rail where nothing is to be clicked takes it. A hand that then goes mostly ALONG the edge drags the
//! rail along it, and to the other edge: the drag the rail has always had. A hand that goes mostly ACROSS, away from the edge, PULLS the plate: the plate
//! follows the hand by a third of the way and a bell grows out of it toward the hand (`plate::pulled`). Let go past `THRESHOLD`, the rail is PINNED: it
//! stays out when the pointer leaves, as the pill, and does not shrink to the notch. A pull past it once more gives the rail back to its rest. A pull
//! that did not get there springs back.
//!
//! This is the arithmetic of it, with no window and no clock in it (a spring is a function of the time it is asked at): the shell reads the pointer and
//! says what it found, `Host` draws what this says. The pin is kept for as long as the process lives and no longer.

use super::Side;
use crate::design::springs::{self, Glide};
use std::time::Instant;

/// How far the pointer must go from where the button went down before the press is a drag or a pull and not a click: the drag's own five points.
pub const COUNTS_AT: f64 = 5.0;

/// How much of the way of the hand the plate follows: a third. The rest is the bell's, which goes the whole way to the hand.
pub const FOLLOW: f64 = 1.0 / 3.0;

/// How far the hand must have pulled, in points, for the pull to count: let go there, the rail is pinned (or let go of). It is a hand's width and a half: far enough
/// that a hand that is only taking the rail along the edge does not come to it by chance, near enough to be reached without leaving the plate's reach.
pub const THRESHOLD: f64 = 72.0;

/// The most of the hand's way that the plate and the bell show: past it the plate does not follow further, as a thing that has been pulled as far as it goes.
/// Twice the threshold, so that the pull is seen to be past it.
pub const LIMIT: f64 = 144.0;

/// What a press that has gone from where it began is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// The rail goes along the edge with the hand, and to the other edge.
    Drag,
    /// The plate is pulled away from the edge.
    Pull,
}

/// What a press is, after the pointer has gone `across` the edge and `along` it since the button went down (the signed distances in points, in the
/// screen's own directions), or none yet: less than `COUNTS_AT` is a click, and is left to be one. Mostly along the edge is the drag; mostly across it is
/// a pull; a hand that went exactly as far one way as the other is dragging, as it did before there was a pull.
pub fn gesture(across: f64, along: f64) -> Option<Gesture> {
    if across.hypot(along) < COUNTS_AT {
        None
    } else if across.abs() > along.abs() {
        Some(Gesture::Pull)
    } else {
        Some(Gesture::Drag)
    }
}

/// How far the hand has gone from where it took the plate, away from the edge `side` (`began` and `now` are the pointer's x): a hand that goes back
/// toward the edge, past where it began, has pulled nothing.
pub fn travel(side: Side, began: f64, now: f64) -> f64 {
    let across = match side {
        Side::Left => now - began,
        Side::Right => began - now,
    };
    across.max(0.0)
}

/// A pull as the plate is drawn from it: how far the hand has gone and where along the edge it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    /// The hand's way from where it took the plate, away from the edge, in points (`travel`).
    pub travel: f64,
    /// Where along the edge the hand is, as the system measures it (its y, counted upwards): the bell grows toward this.
    pub level: f64,
}

impl Pull {
    /// The part of the hand's way that is shown (up to `LIMIT`).
    fn shown(&self) -> f64 {
        self.travel.clamp(0.0, LIMIT)
    }

    /// How far the plate has followed the hand: the plate is stretched this far from the edge.
    pub fn shift(&self) -> f64 {
        self.shown() * FOLLOW
    }

    /// How far the bell's tip is out of the plate: what the plate has not followed, so that the tip is at the hand.
    pub fn reach(&self) -> f64 {
        self.shown() - self.shift()
    }
}

/// What letting go of a pull does to the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// It did not reach the threshold: the plate goes back, and the pin is what it was.
    Back,
    /// It did, and the rail was free: it is pinned out.
    Pin,
    /// It did, and the rail was pinned: it is given back to its rest.
    Unpin,
}

/// What letting go does, after a pull of `travel` points, to a rail that is `pinned` or is not.
pub fn release(travel: f64, pinned: bool) -> Release {
    if travel < THRESHOLD {
        Release::Back
    } else if pinned {
        Release::Unpin
    } else {
        Release::Pin
    }
}

/// What a press that did not move, on a quiet place of the plate (a place that is no tile), does to the pin: it gives a pinned rail back to its rest, as a pull that
/// comes to the threshold does, and does nothing to a free one.
pub fn press(pinned: bool) -> Option<Release> {
    pinned.then_some(Release::Unpin)
}

impl Release {
    /// Whether the rail is pinned after it, when it was `was` before.
    pub fn pinned(self, was: bool) -> bool {
        match self {
            Release::Back => was,
            Release::Pin => true,
            Release::Unpin => false,
        }
    }
}

/// A tap on the trackpad: the hand is told what it has done, softly, where the trackpad can say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    /// The pull has come to the threshold: letting go now counts.
    Threshold,
    /// The rail is pinned.
    Pinned,
    /// The rail is let go of.
    Unpinned,
}

impl Tap {
    /// What a script reads of it in the rail's report.
    pub fn word(self) -> &'static str {
        match self {
            Tap::Threshold => "threshold",
            Tap::Pinned => "pinned",
            Tap::Unpinned => "unpinned",
        }
    }
}

/// The tap due when a pull goes from `before` points to `now`: one when it comes to the threshold from under it, none while it stays on one side, and
/// none for going back under it (the plate goes back, and the hand feels nothing).
pub fn crossing(before: f64, now: f64) -> Option<Tap> {
    (before < THRESHOLD && now >= THRESHOLD).then_some(Tap::Threshold)
}

impl Release {
    /// The tap for letting go: the pin and the unpin say themselves; a pull that did not count says nothing.
    pub fn tap(self) -> Option<Tap> {
        match self {
            Release::Back => None,
            Release::Pin => Some(Tap::Pinned),
            Release::Unpin => Some(Tap::Unpinned),
        }
    }
}

/// The way back of a pull of `from` points that was let go of under the threshold, begun at `now`: the soft spring of the window's table, which does not
/// swing past the end and is over in about a quarter of a second. Where motion is not wanted the plate is back at once (`Glide::drawn`).
pub fn back(from: f64, now: Instant) -> Glide<1> {
    Glide::between(springs::SOFT, [from as f32], [0.0], now)
}
