//! The capsules of a bar whose strip floats (b3314). Rex Beta lays its toolbar in three capsules, the row of the tabs, the picker of the
//! project and the buttons, and only while the toolbar hides (`floatsItemsInCapsules` is set from `autoHidesToolbar`); with the toolbar always there it is a flat bar. The window
//! does the same: a strip that hides (`tabs_hide`) comes as one capsule of tabs, with the chip of the project and the buttons each in a capsule beside it, and a strip that stays
//! is flat on the bar as it was. The three have one height, one shape (a pill) and one fill, so that the chips inside keep their corner (`inner_radius`) and the capsules read as one set.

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

/// How tall every capsule of a row is: the chip with the room that a plate keeps round what stands in it, and never less than a plate, so that the capsule of the small chips at the
/// window's foot is a plate too.
pub(super) fn height(chip: f32) -> f32 {
    (chip + 2.0 * rhythm::PLATE_ROOM).max(rhythm::PLATE)
}

/// How wide the rim of a capsule is: the one hairline of what floats (`Surface::plate` draws it as a border inside the box, so a capsule `height` tall has `height - 2 * RIM` inside it).
pub(super) const RIM: f32 = 1.0;

/// How tall the room inside the rim of a capsule `height` tall is.
pub(super) fn inner(height: f32) -> f32 {
    height - 2.0 * RIM
}

/// How tall a chip is that is the whole of its capsule: it fills what lies inside the rim, so that when it lights the capsule lights and no ring of the capsule's own fill is left round a lit fill (a
/// ring inside the ring, his A1151b and A1158a). The chip of the project and the only tab of a strip are these; a capsule that holds several chips keeps a point of room round each (`end_room`).
pub(super) fn whole_chip(chip: f32) -> f32 {
    inner(height(chip))
}

/// The room between the end of a capsule `height` tall (its rim in that) and what stands in it, `inside` tall: half of what the capsule has inside its rim over it, so that it is the same at the end as
/// at the top. A disc or a chip that lights in the capsule is then concentric with the capsule's end (its corner is the capsule's less this room, `design::inner_radius`) and the gap between the two is
/// one width all round and not thicker at the end, where a lit button hugged the rim (two points at the end, four above) and a lit chip left a crescent of the capsule's fill (two at the end, one above;
/// his A1151b, «кривые»).
pub(super) fn end_room(height: f32, inside: f32) -> f32 {
    ((height - 2.0 * RIM - inside) / 2.0).max(0.0)
}

/// What every capsule of the row is filled with: the fill of what floats (`Surface::plate`), solid. The three capsules have this one fill whatever they hold, and the fade at an end of a strip that goes
/// on beyond its capsule ends in it, for a fade into the ground's own showed as a band of another tone at that end (paler on a Light look, darker on a Dark one).
pub(super) fn capsule_fill(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(theme, Tone::Floating) }
}

/// A capsule `height` tall that holds a group of things of the bar, the tallest `inside` tall: what floats (`Surface::plate`: its fill, its rim and its shadow), as tall as the row's chips ask and a
/// pill whatever that is. Its width is what it holds, and where it stands is the caller's.
pub(super) fn capsule(theme: &Theme, height: f32, inside: f32) -> gpui_kit::Div {
    div().plate(theme).h(px(height)).shaped(Form::Plate).flex().items_center().px(px(end_room(height, inside)))
}

/// The capsule of the row of the tabs: the same as the other two, and made to give way when the room is short, as the strip inside it does. It has the fill of the others and not a tint of its own
/// (it was a twentieth of the text's colour over the ground, a grey well among two white plates on a Light look, and with ONE tab in it the chip stood four points of luminance over the ground
/// where the capsules beside it stood a half, his A1158a): what lights in it is the plate of the open tab and the tile of its mark.
pub(super) fn tabs_capsule(theme: &Theme, height: f32, inside: f32) -> gpui_kit::Div {
    capsule(theme, height, inside).min_w_0()
}
