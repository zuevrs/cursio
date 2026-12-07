//! The mark a tile of the strip wears at its corner (`design58_rail_modern_look`, way A: the landing's rail in the app's own ladder).
//!
//! A tile says how its agent stands with ONE disc at its top right corner, `DISC` points across and cut out of the tile by a halo in the strip's own
//! tone, so that it is read at a glance and not as a speck on a picture. The states that want a person (`Needs`, `Failed`, `Limit`) have a thin RING
//! standing out of the halo in the same colour; the landing's ring grows and fades, and here it is drawn still, because a picture of a state must not
//! depend on when it was taken and a strip that asked for frames would cost the window more than it says. `Unseen` (it finished and nobody looked) is the
//! disc alone, the quiet one. `Working` keeps the dotted loader of the app, in a halo of its own; where motion is not wanted (a picture, reduced motion) the loader
//! stands still as the ring of work (`mark::work_ring`, which the head of the card beside the tile and the foot of a card on the Board draw too), because a disc on the quietest state would read as a
//! badge that asks for something.

use super::*;
use crate::mark::Status;
use crate::design::{Form, Shaped};

/// How wide the disc is, in points: the landing's badge is 11 on a tile of 40, and the tile of the strip is 32 in a slot of 40.
pub(super) const DISC: f32 = 11.0;
/// The halo round the disc, in the tone of the strip: the disc is cut out of the tile as the tile is cut out of the strip.
pub(super) const HALO: f32 = 2.0;
/// How thick the ring is that stands out of the halo.
pub(super) const RING: f32 = 1.0;
/// How far inside the tile's corner the middle of the disc stands, at the top and at the right (the landing's badge stands 3 points out of the corner).
pub(super) const IN: f32 = 2.5;
/// How much of its colour the ring has, taken SOLID into the strip's tone (never laid as an alpha, so that what is behind it does not shine through the line): a ring at
/// the strength of the disc would be a second disc, at half it is the echo that says "look here".
pub(super) const RING_SHARE: f32 = 0.55;

/// What a state draws at the corner, as data: a test pins it for every state and the drawing reads it, so that a new state has to say what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Corner {
    /// A disc of the state's colour (the loader of work is drawn in its place while motion is wanted).
    pub disc: bool,
    /// The thin ring that stands out of the halo: only where a person is wanted.
    pub ring: bool,
    /// The loader's own still frame, a hollow ring: only work, which is what goes round.
    pub hollow: bool,
}

/// What `status` draws at the corner of its tile.
pub(super) fn corner_of(status: Status) -> Corner {
    match status {
        // What wants the person: the disc and its echo. A limit that ends by itself is as pressing as a failure and is drawn in the amber of waiting.
        Status::Needs | Status::Failed | Status::Limit => Corner { disc: true, ring: true, hollow: false },
        // It finished while the person was elsewhere: nothing is asked but to read it, so the disc stands alone.
        Status::Unseen => Corner { disc: true, ring: false, hollow: false },
        // At work: the loader, which is no disc and has no ring, and where it stands still it is a hollow ring.
        Status::Working => Corner { disc: false, ring: false, hollow: true },
    }
}

/// How wide the box of the mark is: the disc, its halo and, where there is one, the ring.
pub(super) fn across(corner: Corner) -> f32 {
    DISC + 2.0 * HALO + if corner.ring { 2.0 * RING } else { 0.0 }
}

/// How far the box stands out of the tile's edge, at the top and at the right. The strip's column leaves the tile `(PILL_WIDTH - 2 - TILE) / 2` at the
/// side and `PILL_PAD + (DOT - TILE) / 2` over the first tile, and a mark that stands out farther than that is cut by the plate.
pub(super) fn reach(corner: Corner) -> f32 {
    across(corner) / 2.0 - IN
}

/// The mark of `status` to stand on a tile: absolutely placed on the tile's top right corner, so it is the LAST child of the tile and is over its glyph.
/// `plate` is the tone the halo is drawn in, the strip's; `working` is the loader of the work, which only a state that works asks for.
pub(super) fn view(status: Status, theme: Theme, plate: Hsla, working: impl FnOnce() -> AnyElement) -> gpui_kit::Div {
    let corner = corner_of(status);
    let colour = status.colour(theme);
    let inner = match status {
        Status::Working if widgets::moves() => working(),
        // Where motion is not wanted the loader is the ring of work at the size of the discs (the one that the head of the card and the Board's foot draw, `mark::work_ring`),
        // not the speck that stands in its box (5 of 12 points) and not a disc that would read as a badge.
        _ if corner.hollow => crate::probe::named(crate::mark::work_ring(DISC, colour), || "work-still-rail".into()).into_any_element(),
        _ => widgets::dot(colour, DISC).into_any_element(),
    };
    let size = across(corner);
    div()
        .absolute()
        .top(px(-reach(corner)))
        .right(px(-reach(corner)))
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Round)
        .when(corner.ring, |ring| ring.shadow(vec![design::edge_ring(crate::theme::mix(plate, colour, RING_SHARE))]))
        .child(halo(plate, inner))
}

/// The halo of a mark: the round box in the strip's tone that cuts what stands in it (the disc, the loader, the crescent) out of the tile.
fn halo(plate: Hsla, inner: impl IntoElement) -> gpui_kit::Div {
    div().size(px(DISC + 2.0 * HALO)).flex_none().flex().items_center().justify_center().shaped(Form::Round).bg(plate).child(inner)
}

/// The mark of a tile whose agent sleeps, in the place where the disc of the other states stands (`view`): the same halo cut out of the tile in the strip's tone, with a crescent in it and no disc and no
/// ring, since a pane that sleeps asks for nothing and a colour would say it does. The crescent is a picture of the smallest size (`ICON_SMALL`), a point more than the disc. `name` is its name for a script.
pub(super) fn moon(sleep: crate::mark::Sleep, theme: Theme, plate: Hsla, name: String) -> gpui_kit::Div {
    let size = DISC + 2.0 * HALO;
    let reach = size / 2.0 - IN;
    let mark = div().absolute().top(px(-reach)).right(px(-reach)).size(px(size)).flex_none().child(halo(plate, glyph(assets::MOON, crate::controls::ICON_SMALL, sleep.ink(theme))));
    crate::probe::named(mark, move || name.clone())
}
