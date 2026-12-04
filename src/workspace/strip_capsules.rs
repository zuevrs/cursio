//! The capsules of a bar whose strip floats (b3314). Rex Beta lays its toolbar in three capsules, the row of the tabs, the picker of the
//! project and the buttons, and only while the toolbar hides (`floatsItemsInCapsules` is set from `autoHidesToolbar`); with the toolbar always there it is a flat bar. The window
//! does the same: a strip that hides (`tabs_hide`) comes as one capsule of tabs, with the chip of the project and the buttons each in a capsule beside it, and a strip that stays
//! is flat on the bar as it was. The three have one shape (a pill) and one fill, so that the chips inside keep their corner (`inner_radius`) and the capsules read as one set.
//!
//! All three are as thick as the capsules of the row they stand in (`Workspace::capsule_height`: 34 or 32 along the top, the table's own for the foot): in his screenshot of Rex Beta's bar the capsule of its
//! one tab and the capsule of its project are the same height. A chip of the tabs is not the capsule: it is the table's chip (`design::top_row`), the capsule less `PLATE_GAP` at each side, so that what lights
//! in the capsule (the plate of the open tab, the wash of the one pointed at) lies INSIDE its rim with the same gap above, below and at the ends, and its corner is the capsule's less that gap
//! (`plate_in`). It is the one rule of a plate in a holder that the choice of a row of choices has (`controls::HAIR`), not a second capsule laid over the first (his A1176a). The one chip of the picker is
//! the capsule and lights as it (`whole_chip`); the only tab wears no plate, its capsule says it is the open one (his A1158a), and what lights under the pointer is its wash, inside the rim like any chip's;
//! a disc of a button is `rhythm::PLATE_DISC` with the room that is left (`rhythm::room_in`) at its ends and above and below it.

use super::*;
use crate::design::{self, Surface, Tone, rhythm};
use crate::design::{Form, Shaped};

/// How far a plate lies inside the EDGE of the capsule that holds it, on every side: the capsule's hairline and what is left of the gap in its own fill. It is the gap of the app's own track
/// (`controls::HAIR`: the choice that is chosen in a row of choices lies this far inside its track, with the track's corner less this), and what the table of the rows says of the chips of the
/// strip: a capsule of 34 holds chips of 30, 32 holds 28.
pub(super) const PLATE_GAP: f32 = controls::HAIR;

/// What a plate is that lies in a capsule `thick` across: how thick, and how much of the capsule's own fill is seen round it. The one function for the strip along the top and for the strip at the
/// foot, so that the foot is the top turned over and not a second drawing. Its corner is half its thickness (the plate is painted a capsule of its own height, `strip_moves`), which is the
/// capsule's corner less the gap, so the line of fill between the two is one width all the way round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PlateIn {
    /// How thick the plate is, which is how thick the chip is that lights: the capsule less the gap at each side.
    pub thick: f32,
    /// How much of the capsule's fill is seen between its hairline and the plate, on every side and at both ends: the room that the capsule keeps before its first chip and after its last (`capsule`).
    pub air: f32,
}

/// The plate of a capsule `thick` across.
pub(super) fn plate_in(thick: f32) -> PlateIn {
    PlateIn { thick: (thick - 2.0 * PLATE_GAP).max(0.0), air: PLATE_GAP - rhythm::RIM }
}

/// How tall the pill of a Manager's helper is, and the chip that ends the Manager's group: the Manager's own chip less `PLATE_GAP` at each side, so that they lie in the quiet plate of their group
/// (`strip_moves`: as tall as the Manager's chip) as the chips lie in the capsule, with the same gap above, below and at the end. One step in, one rule: a helper is plainly of its Manager and a
/// tab of its own is not.
pub(super) fn helper_pill(chip: f32) -> f32 {
    (chip - 2.0 * PLATE_GAP).max(0.0)
}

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
/// left round a lit fill. The chip of the project's picker is this one: a capsule of one chip is the chip (his A1151b and A1158a). The chips of the tabs are not: they are
/// `plate_in(thick).thick`, with the capsule's fill seen round the one that lights.
pub(super) fn whole_chip(thick: f32) -> f32 {
    thick - 2.0 * rhythm::RIM
}

/// What every capsule of the row is filled with: the fill of what floats (`Surface::plate`), solid. The three capsules have this one fill whatever they hold, and the fade at an end of a strip that goes
/// on beyond its capsule ends in it, for a fade into the ground's own showed as a band of another tone at that end (paler on a Light look, darker on a Dark one).
pub(super) fn capsule_fill(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(theme, Tone::Floating) }
}

/// What the tile of a mark stands on in the row of tabs of a capsule: the capsule's own fill, or, where the chip is lit (the open tab, a tab chosen with others), the plate laid over it. A tile is
/// mixed from the ground it stands on (`widgets::quiet_tile`, with this as the card), so every tile of the row has the same step over its own ground and the open tab's is not a second kind of
/// disc: the discs of his picture 1 were ONE fill on two grounds (his A1176a), the Manager's far from its ground and the helper's hardly off its plate.
pub(super) fn disc_ground(theme: &Theme, lit: bool) -> Hsla {
    let capsule = capsule_fill(theme);
    if lit { crate::theme::over(design::picked_fill(theme, true), capsule) } else { capsule }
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
