//! The capsules of a bar whose strip floats (b3314). Rex Beta lays its toolbar in three capsules, the row of the tabs, the picker of the
//! project and the buttons, and only while the toolbar hides (`floatsItemsInCapsules` is set from `autoHidesToolbar`); with the toolbar always there it is a flat bar. The window
//! does the same: a strip that hides (`tabs_hide`) comes as one capsule of tabs, with the chip of the project and the buttons each in a capsule beside it, and a strip that stays
//! is flat on the bar as it was. The three have one height and one shape, a pill, so that the chips inside keep their corner (`inner_radius`) and the capsules read as one set.

use super::*;
use crate::design::{self, Surface, Tone, rhythm};

/// How much of the text's colour the row of the tabs is tinted with over the ground it floats on: Rex's fill of that capsule, a twentieth.
const ROW_TINT: f32 = 0.05;

impl Workspace {
    /// Whether the bar lays the strip, the project's chip and the buttons in capsules in this frame: while the strip hides, the way Rex lays its own. A strip that stays has none.
    pub(super) fn strip_in_capsules(&self) -> bool {
        in_capsules(self.strip_hides())
    }
}

/// The rule of `strip_in_capsules`, which is the whole of it: the capsules are for a strip that floats.
pub(super) fn in_capsules(strip_hides: bool) -> bool {
    strip_hides
}

/// How tall every capsule of a row is: the chip with the room that a plate keeps round what stands in it, and never less than a plate, so that the capsule of the small chips at the
/// window's foot is a plate too.
pub(super) fn height(chip: f32) -> f32 {
    (chip + 2.0 * rhythm::PLATE_ROOM).max(rhythm::PLATE)
}

/// A capsule `height` tall that holds a group of things of the bar: what floats (`Surface::plate`: its fill, its rim and its shadow), as tall as the row's chips ask and a pill whatever
/// that is. Its width is what it holds, and where it stands is the caller's.
pub(super) fn capsule(theme: &Theme, height: f32) -> gpui_kit::Div {
    div().plate(theme).h(px(height)).rounded(px(design::capsule_corner(height))).flex().items_center().px(px(rhythm::PLATE_ROOM))
}

/// The capsule of the row of the tabs: the same, tinted by a twentieth of the text's colour over the ground (`ROW_TINT`) so that it reads as a place the tabs lie in and not as a
/// button, and made to give way when the room is short, as the strip inside it does.
pub(super) fn tabs_capsule(theme: &Theme, height: f32) -> gpui_kit::Div {
    capsule(theme, height).min_w_0().bg(tabs_capsule_fill(theme))
}

/// What the capsule of the tabs is filled with: a twentieth of the text's colour over the ground. The fade at an end of the strip that goes on beyond it ends in THIS colour, and in the
/// ground's own it showed as a band of another tone at that end of the capsule (paler on a Light look, darker on a Dark one).
pub(super) fn tabs_capsule_fill(theme: &Theme) -> Hsla {
    let ground = Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) };
    crate::theme::over(theme.text.opacity(ROW_TINT), ground)
}
