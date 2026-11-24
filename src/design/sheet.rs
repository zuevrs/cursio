//! The sheet: the panes of a tab as ONE surface cut by thin lines, the second look that Rex Beta has beside its cards (b3440). Its panes have no ground between them (the divider
//! has a layout length of none there, and a hand takes hold of it over the two panes beside it), the surface has the one round corner at each of ITS four corners and a pane has
//! a corner only where it is one of those, and the line of a card is drawn once round the whole of it. This file is the arithmetic of that with no drawing and no window
//! (`workspace/sheet_look.rs` draws it): which panes have which corners, where a line lies and how far it goes, the strip that takes hold of it, and the colour of it.
//!
//! The look is read where a pane tree is laid out, in places that have no window to ask (`pane_gap`), so it is one flag, set where the file is read and again when it changes
//! (`set_surface`), as the style of a pane's head is (`set_pane_style`).
//!
//! Rex Beta's divider of a sheet has a blend mode (automatic, normal, plus darker, plus lighter, colour dodge, overlay, colour) that blends the line with the surface under it.
//! GPUI draws no blend, so the line is one solid colour made from the surface (`line_colour`): `automatic` is the line of a card, which is already lighter than the surface in
//! a dark look and darker in a light one, and `darker` and `lighter` push it the one way or the other in either.

use super::continuous::Radii;
use crate::config::{PaneSurface, SheetLineTone, SheetLines};
use crate::layout::{Axis, Divider, Rect};
use crate::theme::Theme;
use gpui_kit::{Hsla, black, white};

#[cfg(not(test))]
static SHEET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// In the test binary the look is the test's own, as the style of a head is (`design::PANE_COMPACT`): the tests are threads of one process.
#[cfg(test)]
thread_local! {
    static SHEET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What the panes of every tab are drawn on from now on, in every window. The caller asks for a new frame.
pub fn set_surface(surface: PaneSurface) {
    let sheet = surface.is_sheet();
    #[cfg(not(test))]
    SHEET.store(sheet, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    SHEET.set(sheet);
}

/// Whether the panes stand on a sheet now.
#[cfg(not(test))]
pub fn on() -> bool {
    SHEET.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the panes stand on a sheet now, as the test that is running has set it.
#[cfg(test)]
pub fn on() -> bool {
    SHEET.get()
}

/// How much room a split of panes leaves between its two sides: `cards` (the gutter of the cards) while the panes are cards, none on a sheet, where what parts two panes is a
/// line that takes no room.
pub fn pane_gap(cards: f32) -> f32 {
    if on() { 0.0 } else { cards }
}

/// How thick a line of a sheet is, in points: one, as every divider of the window is.
pub const LINE: f32 = 1.0;

/// How near two edges are to be one edge, in points: the sums of the layout's floats are not exact (`workspace::split_motion::EDGE`).
const SAME_EDGE: f32 = 0.5;

/// What a set of panes covers together: the room a tab's tree was laid out in, which is the sheet. None for no pane. The window reads that room from `Surface::panes`; this is how a
/// test says that the panes do cover all of it.
#[cfg(test)]
pub fn cover(panes: impl IntoIterator<Item = Rect>) -> Option<Rect> {
    panes.into_iter().fold(None, |covered: Option<Rect>, pane| {
        Some(match covered {
            None => pane,
            Some(so_far) => {
                let (x, y) = (so_far.x.min(pane.x), so_far.y.min(pane.y));
                Rect::new(x, y, so_far.right().max(pane.right()) - x, so_far.bottom().max(pane.bottom()) - y)
            }
        })
    })
}

/// The radius of each corner of the pane at `pane` on a sheet that covers `sheet`: `radius` at a corner that is one of the sheet's own and none at any other, so a pane that is
/// in the middle of the sheet is square, one that is at an edge is round at the corners that touch it, and a pane that is the whole of the sheet is round at all four.
pub fn corners(pane: Rect, sheet: Rect, radius: f32) -> Radii {
    let same = |a: f32, b: f32| (a - b).abs() <= SAME_EDGE;
    let (left, top, right, bottom) = (same(pane.x, sheet.x), same(pane.y, sheet.y), same(pane.right(), sheet.right()), same(pane.bottom(), sheet.bottom()));
    let at = |own: bool| if own { radius } else { 0.0 };
    Radii { top_left: at(top && left), top_right: at(top && right), bottom_right: at(bottom && right), bottom_left: at(bottom && left) }
}

/// Where the line of `divider` lies on the sheet `sheet`, in the window's points: a thin box on the seam of the two panes (the middle of the divider's own gap, which is none on a
/// sheet) that is as long as the split it parts. `TopAndBottom` takes a line that reaches the edge of the sheet on by `through` points past it, to the edge of the window; a line that
/// stops short of the edge (the seam of two panes of one half of the sheet) stops where it did. A line is put on a whole point so that it is as crisp as a box beside it.
pub fn line_rect(divider: &Divider, sheet: Rect, lines: SheetLines, through: f32) -> Rect {
    let bar = divider.rect;
    let reaches = |own: f32, edge: f32| lines == SheetLines::TopAndBottom && (own - edge).abs() <= SAME_EDGE;
    match divider.axis {
        Axis::Columns => {
            let x = (bar.x + bar.w / 2.0 - LINE / 2.0).round();
            let top = bar.y - if reaches(bar.y, sheet.y) { through } else { 0.0 };
            let bottom = bar.bottom() + if reaches(bar.bottom(), sheet.bottom()) { through } else { 0.0 };
            Rect::new(x, top, LINE, bottom - top)
        }
        Axis::Rows => {
            let y = (bar.y + bar.h / 2.0 - LINE / 2.0).round();
            let left = bar.x - if reaches(bar.x, sheet.x) { through } else { 0.0 };
            let right = bar.right() + if reaches(bar.right(), sheet.right()) { through } else { 0.0 };
            Rect::new(left, y, right - left, LINE)
        }
    }
}

/// The strip that takes hold of the divider, over the two panes beside it: the line's own box (as long as the split it parts, and not the part of a line that goes on past the
/// sheet, which is the window's bar or its foot, where a press is the window's) made `reach` wider on each side across it. The reach is what the divider of a gap has over the panes
/// beside it (`Workspace::divider_reach`: four points, and no more than a pane keeps of room round its content).
pub fn grip_rect(divider: &Divider, sheet: Rect, reach: f32) -> Rect {
    let line = line_rect(divider, sheet, SheetLines::BetweenPanes, 0.0);
    let by = reach.max(0.0);
    match divider.axis {
        Axis::Columns => Rect::new(line.x - by, line.y, line.w + 2.0 * by, line.h),
        Axis::Rows => Rect::new(line.x, line.y - by, line.w, line.h + 2.0 * by),
    }
}

/// How much stronger than the line of a card a darker or a lighter line is drawn: the card's line is a share of the TEXT colour, which is as far from the surface as a colour
/// goes, and a black line on a dark surface or a white one on a light one has no such help, so it takes twice as much to be seen as far.
const PUSH: f32 = 2.0;

/// The colour of the lines of a sheet. `Automatic` is the line round a card (`design::card_line`), so a sheet and a card have one line, lighter than the surface in a dark look and
/// darker in a light one; `Darker` is black and `Lighter` is white, each at `PUSH` times the strength of the card's own alpha (`Theme::card_border`), whatever the look is.
pub fn line_colour(theme: &Theme, tone: SheetLineTone) -> Hsla {
    match tone {
        SheetLineTone::Automatic => super::card_line(theme),
        SheetLineTone::Darker => black().opacity((theme.card_border.a * PUSH).min(1.0)),
        SheetLineTone::Lighter => white().opacity((theme.card_border.a * PUSH).min(1.0)),
    }
}
