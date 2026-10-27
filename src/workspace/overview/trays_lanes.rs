//! The Board's three lanes (Needs you, Running, Done): which tabs stand in which, how wide each lane is, how high its well is and how far it
//! scrolls, and where the card the keys are on lies in it. A tab that is ready to look over is a card of Done whose button is Review, so the
//! four trays of the layout (`Column`) are drawn as three lanes, and the lane that a card is in is the one its tray puts it in: nothing here
//! changes which. Each lane scrolls by itself, with its head over it: what is in one lane never moves what is in another.

use super::*;

/// The Board has three lanes, as the owner's reference has them.
pub(in crate::workspace::overview) const LANES: usize = 3;

/// The room a lane's well has for the one line it says when it has no card: the air over it, the line, and the air under.
pub(super) const EMPTY_LINE_H: f32 = 16.0;
const EMPTY_WELL_H: f32 = CARD_GAP_Y + EMPTY_LINE_H + TRAY_PAD;

/// The tray whose name, head and words a lane has: the lane of what is done has the last one's.
pub(in crate::workspace::overview) fn lane_column(lane: usize) -> Column {
    match lane {
        0 => Column::NeedsInput,
        1 => Column::Working,
        _ => Column::IdleDone,
    }
}

/// The tabs of each lane, in the order they are drawn: a family together, as `Laid::by_col` has them, and in the last lane the ones to look
/// over before the rest.
pub(in crate::workspace::overview) fn lanes_of(by_col: &[Vec<usize>; 4]) -> [Vec<usize>; LANES] {
    [by_col[0].clone(), by_col[1].clone(), by_col[2].iter().chain(by_col[3].iter()).copied().collect()]
}

/// The number in the pill of a lane's head, and how many cards the lane holds: for the first lane the cards that call for the person
/// (`Laid::head`), for the others all of theirs.
pub(in crate::workspace::overview) fn lane_count(laid: &Laid, lane: usize) -> (usize, usize) {
    match lane {
        0 => (laid.head(0), laid.by_col[0].len()),
        1 => (laid.by_col[1].len(), laid.by_col[1].len()),
        _ => {
            let all = laid.by_col[2].len() + laid.by_col[3].len();
            (all, all)
        }
    }
}

/// How wide each of the three lanes of the Board is in a window `width` wide, how wide the row of them is, and where it begins. The heads
/// over the lanes and the lanes under them are both laid by this, so that each head is over its own lane, and so is the line over them
/// (`head_line`).
pub(super) fn board_row(width: f32) -> (f32, f32, f32) {
    let lanes = LANES as f32;
    let inner = (width - 2.0 * PANEL_PAD).max(320.0);
    let tray_w = ((inner - (lanes - 1.0) * TRAY_GAP) / lanes).clamp(TRAY_MIN, TRAY_MAX);
    let row_w = lanes * tray_w + (lanes - 1.0) * TRAY_GAP;
    (tray_w, row_w, ((width - row_w) / 2.0).max(PANEL_PAD))
}

/// How far the Board can be taken sideways in a window `width` wide: the row of lanes with its margin at each end, less the window. It is
/// nothing in a window that holds the three lanes (the row is centred there), and in a narrower one the row begins at the left margin, so
/// that the first lane, the one that calls the person, is whole, and the rest is reached by scrolling.
pub(in crate::workspace::overview) fn most_sideways(width: f32) -> f32 {
    (board_row(width).1 + 2.0 * PANEL_PAD - width).max(0.0)
}

/// How far from its left end the Board is taken once the lane at `slot` is whole in a window `width` wide, from where it was (`seen`): what
/// is already in sight with a margin round it stays, and where the window cannot show a lane and its margins the lane's left edge wins.
/// The keys that walk onto a card in a lane that is out of sight bring it in with this.
pub(in crate::workspace::overview) fn seen_with_tray(width: f32, slot: usize, seen: f32) -> f32 {
    let (tray_w, _, left) = board_row(width);
    let from = left + slot.min(LANES - 1) as f32 * (tray_w + TRAY_GAP);
    let (latest, earliest) = ((from - PANEL_PAD).max(0.0), from + tray_w + PANEL_PAD - width);
    seen.max(earliest).min(latest).clamp(0.0, most_sideways(width))
}

/// The most that the well of a lane is high in a room `room` high (the window less the bar): what is under the line over the lanes and
/// their heads, less the margin at the foot and a point that the sizes of a frame do not quite agree on, so that a lane never makes the
/// page scroll.
pub(in crate::workspace::overview) fn lane_cap(room: f32) -> f32 {
    (room - HEADER_H - TRAY_HEAD_H).max(160.0) - PANEL_PAD - 1.0
}

/// How high everything in a lane is, under its head: the air over the first card, the cards with the air between them, and the room at the
/// foot; a lane with no card has the one line of its words.
pub(in crate::workspace::overview) fn lane_content_h(heights: &[f32]) -> f32 {
    if heights.is_empty() {
        return EMPTY_WELL_H;
    }
    CARD_GAP_Y + heights.iter().sum::<f32>() + CARD_GAP_Y * (heights.len() - 1) as f32 + TRAY_PAD
}

/// How far down a lane is scrolled once the span `top..bottom` of its content is in sight in a well `well_h` high, from where it was
/// (`seen`): what is in sight with the air of a gap round it stays, and a span that is higher than the well has its top shown.
pub(in crate::workspace::overview) fn seen_in_lane(seen: f32, top: f32, bottom: f32, well_h: f32, content_h: f32) -> f32 {
    let air = CARD_GAP_Y;
    let next = if bottom - top + 2.0 * air > well_h || top - air < seen {
        top - air
    } else if bottom + air > seen + well_h {
        bottom + air - well_h
    } else {
        seen
    };
    next.clamp(0.0, (content_h - well_h).max(0.0))
}

impl Workspace {
    /// How high each card of each lane is at rest, in the order they are drawn: what `Build` says of each (`trays_height.rs`), which the
    /// layout of the lanes (the slice that is built, the spacers, where each card lies), the keys and the drawing of a card all read.
    pub(super) fn lane_heights(&self, lanes: &[Vec<usize>; LANES], laid: &Laid, agents: &[rail::Agent], tray_w: f32, cx: &gpui_kit::App) -> [Vec<f32>; LANES] {
        let asks = self.board_asks(lanes, agents, cx);
        std::array::from_fn(|slot| lanes[slot].iter().map(|&ix| self.card_rest_h(ix, laid, &asks, tray_w, cx)).collect())
    }

    /// Where the card of the tab at `ix` lies in its lane, for the keys to bring it into sight: the lane, the top and the bottom of the card
    /// (open, which is how it is when the keys are on it) in the lane's content, and how high that content is while the card is open (the
    /// lane is that much longer, and the keys go to the end of it). None for a tab that is in no lane.
    pub(in crate::workspace::overview) fn lane_place(&self, ix: usize, lanes: &[Vec<usize>; LANES], laid: &Laid, agents: &[rail::Agent], width: f32, cx: &gpui_kit::App) -> Option<(usize, f32, f32, f32)> {
        let slot = lanes.iter().position(|members| members.contains(&ix))?;
        let at = lanes[slot].iter().position(|&one| one == ix)?;
        let tray_w = board_row(width).0;
        let heights = self.lane_heights(lanes, laid, agents, tray_w, cx);
        let top = CARD_GAP_Y + heights[slot][..at].iter().map(|height| height + CARD_GAP_Y).sum::<f32>();
        // The card is open when the keys are on it, as high as its own face says: what a finished agent concluded and the buttons of its
        // state are in it too.
        let face = self.inbox_face(ix, laid, agents, &[], self.overview.as_ref()?, false, cx);
        let open = face.build(card_inner_w(tray_w, laid.under[ix].is_some())).open();
        // The block of the helpers that are over under the last card of a family is not the card: it is in the lane's length whatever the
        // card's height is, and what the keys bring into sight is the card.
        let block = self.closed_height(ix, laid);
        Some((slot, top, top + open, lane_content_h(&heights[slot]) - heights[slot][at] + open + block))
    }
}
