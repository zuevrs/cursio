//! The capsules of a bar whose strip floats (b3314). Rex Beta lays its toolbar in three capsules, the row of the tabs, the picker of the
//! project and the buttons, and only while the toolbar hides (`floatsItemsInCapsules` is set from `autoHidesToolbar`); with the toolbar always there it is a flat bar. The window
//! does the same: a strip that hides (`tabs_hide`) comes as one capsule of tabs, with the chip of the project and the buttons each in a capsule beside it, and a strip that stays
//! is flat on the bar as it was. The three have one shape (a pill) and one fill, so that the chips inside keep their corner (`inner_radius`) and the capsules read as one set.
//!
//! How thick they are is the thickness of the row they stand in: the picker and the buttons are as thick as the capsules of the row (`Workspace::capsule_height`, 34 or 32 along the top and 26
//! at the foot, Rex Beta's own numbers: 0x1000a218c, 0x1000c0740, 0x1000c0894) and the capsule of the tabs as thick as the row's chips (`Workspace::chip_thickness`), which along the top are two
//! points less at each side: in a picture of Rex Beta's bar its lights, its project and its buttons are 34 across and its tab 30. A chip in one of them is the whole of what lies inside its
//! hairline (`whole_chip`) and a disc of a button is `rhythm::PLATE_DISC` with the room that is left (`rhythm::room_in`) at its ends and above and below it.

use super::*;
use crate::design::{self, Surface, Tone, rhythm};
use crate::design::{Form, Shaped};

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

/// How tall a chip is that is the whole of its capsule `thick` across: it fills what lies inside the hairline, so that when it lights the capsule lights and no ring of the capsule's own fill is
/// left round a lit fill (a ring inside the ring, his A1151b and A1158a). Every chip of a strip that floats is this one, the only tab and the project's chip as much as the tabs of a row of
/// them: the capsule is as thick as its own chips are, so its chips are what its hairline leaves.
pub(super) fn whole_chip(thick: f32) -> f32 {
    thick - 2.0 * rhythm::RIM
}

/// What every capsule of the row is filled with: the fill of what floats (`Surface::plate`), solid. The three capsules have this one fill whatever they hold, and the fade at an end of a strip that goes
/// on beyond its capsule ends in it, for a fade into the ground's own showed as a band of another tone at that end (paler on a Light look, darker on a Dark one).
pub(super) fn capsule_fill(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(theme, Tone::Floating) }
}

/// A capsule `thick` across that holds a group of things of the bar, the thickest `inside` across: what floats (`Surface::plate`: its fill, its rim and its shadow), as thick as the caller says
/// and a pill whatever that is. Its width is what it holds, and where it stands is the caller's.
pub(super) fn capsule(theme: &Theme, thick: f32, inside: f32) -> gpui_kit::Div {
    div().plate(theme).h(px(thick)).shaped(Form::Plate).flex().items_center().px(px(rhythm::room_in(thick, inside)))
}

/// The capsule of the row of the tabs: the same as the other two, and made to give way when the room is short, as the strip inside it does. It has the fill of the others and not a tint of its own
/// (it was a twentieth of the text's colour over the ground, a grey well among two white plates on a Light look, and with ONE tab in it the chip stood four points of luminance over the ground
/// where the capsules beside it stood a half, his A1158a): what lights in it is the plate of the open tab and the tile of its mark.
pub(super) fn tabs_capsule(theme: &Theme, thick: f32, inside: f32) -> gpui_kit::Div {
    capsule(theme, thick, inside).min_w_0()
}
