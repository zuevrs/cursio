//! The capsules of a bar whose strip floats (b3314). Rex Beta lays its toolbar in three capsules, the row of the tabs, the picker of the
//! project and the buttons, and only while the toolbar hides (`floatsItemsInCapsules` is set from `autoHidesToolbar`); with the toolbar always there it is a flat bar. The window
//! does the same: a strip that hides (`tabs_hide`) comes as one capsule of tabs, with the chip of the project and the buttons each in a capsule beside it, and a strip that stays
//! is flat on the bar as it was. The three have one shape (a pill) and one fill, so that the chips inside keep their corner (`inner_radius`) and the capsules read as one set.
//!
//! All three are as thick as the capsules of the row they stand in (`Workspace::capsule_height`: 30 or 28, along the top and at the foot alike): in his screenshot of Rex Beta's bar the capsule of its
//! one tab and the capsule of its project are the same height. A chip of the tabs is not the capsule: it is the capsule less `CAPSULE_GAP` at each side (`plate_in`: 24 in 30, 22 in 28; the chip of a bar that
//! stays flat is the capsule's own thickness, 30 and 28), so that what lights in the capsule (the plate of the open tab, the wash of the one pointed at) lies INSIDE its rim with the same gap above, below and at the ends, and its corner is
//! the capsule's less that gap. The gap is one point more than the track's (`controls::HAIR`), so that the plate reads as a capsule inside a capsule and not as a second line beside the rim (his A1254f). The one chip of the picker is
//! the capsule and lights as it (`whole_chip`); the only tab wears no plate, its capsule says it is the open one (his A1158a), and what lights under the pointer is its wash, inside the rim like any chip's;
//! a disc of a button is `rhythm::PLATE_DISC` with the room that is left (`rhythm::room_in`) at its ends and above and below it.

use super::*;
use crate::design::{self, Surface, Tone, rhythm};
use crate::design::{Form, Shaped};

/// How far a plate lies inside the EDGE of the quiet plate that holds a Manager's group, on every side (and how far a helper's pill lies inside its Manager's chip): the gap of the app's own track
/// (`controls::HAIR`: the choice that is chosen in a row of choices lies this far inside its track, with the track's corner less this).
pub(super) const PLATE_GAP: f32 = controls::HAIR;

/// How far a plate lies inside the EDGE of the CAPSULE that holds it, on every side: the capsule's hairline and two points of its own fill, so that the rim and the plate read as two
/// capsules one inside the other and not as two lines a point apart (a capsule of 30 holds chips of 24, 28 holds 22). One point more than the track's gap: at the ends of the capsule the plate of the
/// open tab stood 1 pt inside the rim and the two edges read as one thick line (his A1254f and A1254g).
pub(super) const CAPSULE_GAP: f32 = PLATE_GAP + 1.0;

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
    PlateIn { thick: (thick - 2.0 * CAPSULE_GAP).max(0.0), air: CAPSULE_GAP - rhythm::RIM }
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

/// A capsule `thick` across that holds a group of things of the bar, the thickest `inside` across: what floats (`Surface::plate_at`: its fill, its rim and its shadow, cast toward the panes from the row's
/// `edge`), as thick as the caller says and a pill whatever that is. Its width is what it holds, and where it stands is the caller's.
pub(super) fn capsule(theme: &Theme, thick: f32, inside: f32, edge: design::RowEdge) -> gpui_kit::Div {
    div().plate_at(theme, edge).h(px(thick)).shaped(Form::Plate).flex().items_center().px(px(rhythm::room_in(thick, inside)))
}

/// The capsule of the row of the tabs: the same as the other two, and made to give way when the room is short, as the strip inside it does. It has the fill of the others and not a tint of its own
/// (it was a twentieth of the text's colour over the ground, a grey well among two white plates on a Light look, and with ONE tab in it the chip stood four points of luminance over the ground
/// where the capsules beside it stood a half, his A1158a): what lights in it is the plate of the open tab and the tile of its mark.
pub(super) fn tabs_capsule(theme: &Theme, thick: f32, inside: f32, edge: design::RowEdge) -> gpui_kit::Div {
    capsule(theme, thick, inside, edge).min_w_0()
}
