//! What the palette is measured in. The one search is a floating panel and not a card over a scrim, and its numbers are those of the panel of Rex Beta's palette: a row of 28 points (42 when it has a
//! subtitle under its title), a heading cell of 28, a field row of 40, a foot of 34, a title of 13 points, what stands at the end of a row and a heading of 12, a subtitle of 11, and an icon that is bare
//! (16 by 16, with no tile under it). They are said here once, so that the list, the card and the tests that cut the list at a whole row read the same figures.

use super::{Elevation, Form, SHEET};
use crate::config::Density;
use crate::scale;

/// How tall a row of the list is when it is one line: its icon, its title and what stands at its end.
pub const ROW: f32 = 28.0;
/// How tall a row is that has a subtitle under its title.
pub const ROW_SUBTITLED: f32 = 42.0;
/// What Compact takes off a row: the same four points that the rows of every other list lose.
pub const COMPACT_CUT: f32 = 4.0;
/// The cell of the heading of a group of rows.
pub const HEAD: f32 = 28.0;
/// The row of the field at the top of the card.
pub const FIELD: f32 = 40.0;
/// The foot, which says the keys of the row that is lit.
pub const FOOT: f32 = 34.0;

/// The size of a title.
pub const TITLE: f32 = 13.0;
/// The size of what stands after a title on its own line (how the row stands, a value) and of a heading.
pub const VALUE: f32 = 12.0;
/// The size of a subtitle.
pub const SUBTITLE: f32 = 11.0;
/// How big the swatch of a colour scheme is, where a row of another kind has its icon: a row has room for the tile of an icon of the large size.
pub const SWATCH: f32 = crate::controls::ICON_LARGE;

/// How tall a row is, in points of the design, now: Compact takes `COMPACT_CUT` off.
pub fn row(subtitled: bool) -> f32 {
    let height = if subtitled { ROW_SUBTITLED } else { ROW };
    if scale::density() == Density::Compact { height - COMPACT_CUT } else { height }
}

/// The frame of the panel. It is the step of a sheet, which has the ring and the shadow that keep a card that stands alone apart from the window, and the corner of what floats (`Form::Popup`),
/// which is the corner Rex Beta's panel has. There is no scrim under it: the window behind is seen as it is.
pub const PANEL: Elevation = SHEET.of(Form::Popup);
