//! Where the cards of the parked panes stand, in the pile and in the hand, how the pocket under the pile is laid and what colours a card: plain
//! arithmetic of counts and sizes, so that `park_tests.rs` can pin each number against Tern 0.9.5's (the table of the study `research18_tern_tabs_panes`,
//! rows `park`). The window's drawing (`pile.rs`, `hand.rs`) only reads them.
//!
//! The numbers of the pile and of the pocket (tall cards in a pile, the disc under them) are the look that was before `design44_park_calm`: the row of
//! chips is `foot.rs`'s and nothing draws them any more. They stand under `cfg(test)`, so that `park_tests.rs` still pins them until they are taken out.

use crate::layout::Rect;
use crate::mark::Status;
use crate::theme::Theme;
use gpui_kit::Hsla;

/// The box of the pile: 260 by 140 points (Tern's `.pk-pile`). It stands in the middle of the foot of the panes.
#[cfg(test)]
pub(in crate::workspace) const PILE_W: f32 = 260.0;
#[cfg(test)]
pub(in crate::workspace) const PILE_H: f32 = 140.0;
/// How far above the foot of the panes the pile stands.
#[cfg(test)]
pub(in crate::workspace) const PILE_FOOT: f32 = 8.0;
/// How many cards the pile draws. Before 0.6.3 Tern drew them all, and many parked panes buried the screen and kept the GPU busy: the
/// rest is a count, `+N`, that opens the hand.
#[cfg(test)]
pub(in crate::workspace) const PILE_SHOWN: usize = 6;
/// A card of the pile: 70 by 138 points (its corners are the ladder's `R_CONTROL`, Tern's 8 made 10).
#[cfg(test)]
pub(in crate::workspace) const CARD_W: f32 = 70.0;
#[cfg(test)]
pub(in crate::workspace) const CARD_H: f32 = 138.0;
/// The tile of an agent on a card of the pile, and on one of the hand. Both are the one tile of the tabs and the rail (`mark::tile`), at
/// the size that the corner rule of `widgets::tile_corner` knows, so that the picture of an agent is the same size everywhere
/// (Tern 0.9.0 mended the icon that was not).
#[cfg(test)]
pub(in crate::workspace) const CARD_TILE: f32 = 24.0;
pub(in crate::workspace) const HAND_TILE: f32 = 32.0;
/// A card of the hand: bigger, with the same corners.
pub(in crate::workspace) const HAND_W: f32 = 168.0;
pub(in crate::workspace) const HAND_H: f32 = 236.0;
/// What the hand keeps clear at the sides of the panes, and between two cards when there is room.
pub(in crate::workspace) const HAND_MARGIN: f32 = 40.0;
pub(in crate::workspace) const HAND_GAP: f32 = 14.0;
/// The most a card of the pile lies over the one before it: with room the cards stand apart by this much and no more.
#[cfg(test)]
const PILE_STEP: f32 = 44.0;
/// The ends of the fan stand this much lower than the middle (a pile cannot turn its cards, so the fan is a shallow arc).
#[cfg(test)]
const PILE_ARC: f32 = 4.0;

/// The pocket under the pile that a carried pane is dropped on: a disc of 200 points, half of it below the foot of the panes (Tern's
/// `.pk-pile` while a drag runs).
#[cfg(test)]
pub(in crate::workspace) const POCKET_SIZE: f32 = 200.0;
/// The label over the pocket: 24 high, 56 wide at the least, its bottom edge 116 points above the foot.
#[cfg(test)]
pub(in crate::workspace) const POCKET_LABEL_H: f32 = 24.0;
#[cfg(test)]
pub(in crate::workspace) const POCKET_LABEL_MIN_W: f32 = 56.0;
#[cfg(test)]
pub(in crate::workspace) const POCKET_LABEL_BOTTOM: f32 = 116.0;

/// The cards that the pile draws, oldest to newest: the newest `PILE_SHOWN` of `count`, and how many more there are (`+N`).
#[cfg(test)]
pub(in crate::workspace) fn pile_cards(count: usize) -> (std::ops::Range<usize>, usize) {
    let shown = count.min(PILE_SHOWN);
    (count - shown..count, count - shown)
}

/// The rectangle of each card of the pile, in the pile's own coordinates (its top left is 0, 0), oldest first, so the newest is the last
/// and is painted over the rest. The cards stand apart as far as the pile's width lets them, up to `PILE_STEP`, and are centred.
#[cfg(test)]
pub(in crate::workspace) fn pile_slots(shown: usize) -> Vec<Rect> {
    if shown == 0 {
        return Vec::new();
    }
    let step = if shown == 1 { 0.0 } else { ((PILE_W - CARD_W) / (shown - 1) as f32).min(PILE_STEP) };
    let span = step * (shown - 1) as f32 + CARD_W;
    let start = (PILE_W - span) / 2.0;
    let middle = (shown as f32 - 1.0) / 2.0;
    (0..shown)
        .map(|n| {
            // How far from the middle card, as a share of the way to the end: 0 in the middle, 1 at the ends.
            let away = if middle == 0.0 { 0.0 } else { ((n as f32 - middle) / middle).abs() };
            Rect::new(start + step * n as f32, PILE_H - CARD_H + PILE_ARC * away * away, CARD_W, CARD_H)
        })
        .collect()
}

/// Where the pile stands in the panes' area: in the middle of its foot.
#[cfg(test)]
pub(in crate::workspace) fn pile_in(area: Rect) -> Rect {
    Rect::new(area.x + (area.w - PILE_W) / 2.0, area.y + area.h - PILE_H - PILE_FOOT, PILE_W, PILE_H)
}

/// The rectangle of each of `count` cards of the hand, in the coordinates of the area it covers, oldest first. With room they stand apart by
/// `HAND_GAP`; without, each lies over the one before it so that all of them fit between the margins. They are centred across and down.
pub(in crate::workspace) fn hand_slots(count: usize, area_w: f32, area_h: f32) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let room = (area_w - 2.0 * HAND_MARGIN).max(HAND_W);
    let wanted = HAND_W + HAND_GAP;
    let step = if count == 1 { 0.0 } else { wanted.min((room - HAND_W) / (count - 1) as f32) };
    let span = step * (count - 1) as f32 + HAND_W;
    let start = (area_w - span) / 2.0;
    let top = ((area_h - HAND_H) / 2.0).max(HAND_MARGIN.min(area_h / 8.0));
    (0..count).map(|n| Rect::new(start + step * n as f32, top, HAND_W, HAND_H)).collect()
}

/// The disc of the pocket in the window's coordinates, `grown` times its size (1.0 at rest, up to `POCKET_GROWS_TO` with a pane over it):
/// its middle is at the foot of the panes' area, so that half of it shows, and it grows about that middle.
#[cfg(test)]
pub(in crate::workspace) fn pocket_in(area: Rect, grown: f32) -> Rect {
    let size = POCKET_SIZE * grown;
    Rect::new(area.x + (area.w - size) / 2.0, area.y + area.h - size / 2.0, size, size)
}

/// Whether the point `x`, `y` is over the part of the pocket that shows: the box of its disc above the foot of the area, which is the
/// box that takes the drop (a drop is taken by a box, not by the curve of the disc).
#[cfg(test)]
pub(in crate::workspace) fn over_pocket(area: Rect, grown: f32, x: f32, y: f32) -> bool {
    let disc = pocket_in(area, grown);
    let foot = area.y + area.h;
    x >= disc.x && x <= disc.x + disc.w && y >= disc.y && y <= foot
}

/// The label over the pocket: where it stands and how wide it is for a text of `text_w` points.
#[cfg(test)]
pub(in crate::workspace) fn pocket_label_in(area: Rect, text_w: f32) -> Rect {
    let width = (text_w + 24.0).max(POCKET_LABEL_MIN_W);
    Rect::new(area.x + (area.w - width) / 2.0, area.y + area.h - POCKET_LABEL_BOTTOM - POCKET_LABEL_H, width, POCKET_LABEL_H)
}

/// How a card looks by how its pane stands. It is the rail's own reading (`mark::Status`), so a card and a row never disagree: a pane that
/// asks or failed turns red; one at work is slate; the rest are dimmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum CardState {
    Idle,
    Working,
    NeedsYou,
}

impl CardState {
    pub(in crate::workspace) fn of(status: Option<Status>) -> CardState {
        match status {
            Some(Status::Needs | Status::Failed | Status::Limit) => CardState::NeedsYou,
            Some(Status::Working) => CardState::Working,
            Some(Status::Unseen) | None => CardState::Idle,
        }
    }

    /// The fill of the card, the ink on it and the line round it, all of the theme: a deep colour with light words for a card at work (the
    /// picked row of a list is the same pair), red with the words of a fill for a card that asks, and the raised tone with dim words for
    /// the rest.
    pub(in crate::workspace) fn paint(self, theme: &Theme) -> (Hsla, Hsla, Hsla) {
        match self {
            CardState::Idle => (theme.raised, theme.text_dim, theme.card_border),
            CardState::Working => (theme.pick, theme.on_pick, theme.pick),
            CardState::NeedsYou => (theme.danger, theme.on_fill, theme.danger),
        }
    }

    /// The word a script reads in `describe`.
    pub(in crate::workspace) fn id(self) -> &'static str {
        match self {
            CardState::Idle => "idle",
            CardState::Working => "working",
            CardState::NeedsYou => "needs you",
        }
    }

    /// The word that stands over the name on a card, for a card that says how it stands.
    pub(in crate::workspace) fn word(self) -> Option<&'static str> {
        match self {
            CardState::Idle => None,
            CardState::Working => Some(tr!("Working")),
            CardState::NeedsYou => Some(tr!("Needs you")),
        }
    }
}

/// The card that is picked when the hand opens: the newest, which is the one that was parked last.
pub(in crate::workspace) fn first_pick(count: usize) -> usize {
    count.saturating_sub(1)
}

/// The card picked after a step to the left (`-1`) or the right (`1`) from `picked` among `count`; it stops at the ends.
pub(in crate::workspace) fn step_pick(picked: usize, count: usize, by: isize) -> usize {
    if count == 0 {
        return 0;
    }
    picked.saturating_add_signed(by).min(count - 1)
}
