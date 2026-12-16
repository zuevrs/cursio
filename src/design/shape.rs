//! The family of shapes in code: what a frame IS, and the one corner it has wherever it stands (the owner's A900d and A1152a: «все в разнобой по формам элементов»).
//!
//! A frame is of one FORM, and a form has ONE corner in every place of the window. A call site says what the frame is (`.shaped(Form::Card)`) and never writes a number, a rung of the ladder
//! or a radius of its own: `look_rules` fails on `.rounded(`, `.rounded_full()` and the one-sided forms outside `design/`, and its table of what is left only gets shorter. The table of the
//! forms, with the height, the rim and the fill of each, is the doc of `design`; `Form::corner` is the only place a number is written for a form.
//!
//! A frame that stands inside another one, a little way from its edge, is concentric with it (`Form::within`): where the room between them is under 4 points the corner is the holder's less
//! that room, exactly; from 4 up it is the rung of `inner_radius`. Never below 6. A capsule in a capsule is a capsule. A frame that stands far from its holder's edge (more than the holder's own
//! corner) is no nest and has the corner of its form.
//!
//! A frame that is only the OUTLINE of another box (the keyboard's ring, the shade that a drop makes, a wash laid over a card) is no form of its own and follows the box it draws round
//! (`Corner::following`): the one corner that takes a number, which is the holder's own and is never written at the call site.
//!
//! Where a corner is DRAWN as a path and not as GPUI's circular box (a pane, a float, a sheet, the focus line: `skin`, `continuous`), it bends continuously at its rung; every other form is a
//! circle of it. The two differ by 0.22 point at most at a corner of 16 (measured with the cut of both at the same area), which no eye finds, so the family has no rule for the curve beyond
//! this one: big surfaces that do not scroll in a list are paths, the rest are circles, and a row of a list is never a path.
//!
//! The rim is one way: a neutral edge round a form that has one (a field, Card, Composer, Panel, Popup) is the token (`Surface::edge`, a ring inside the box that takes no room); a frame draws a
//! `border` of its own only for a colour that says something (the keyboard's ring, a state, a drop place) or where the room of a border is what its parts are laid out in (the plate).

use super::{R_CONTROL, R_FIELD, R_FULL, R_PANEL, R_POPUP, R_SMALL, inner_radius, rhythm};
use crate::scale::px;
use gpui_kit::Styled;

/// What a frame is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// A dot, a bar, a ring, a track and its fill, a state or count pill.
    Round,
    /// What is pressed and is round by decision: the chip of a tab, the disc of an icon-only button, the rail's capsule. A label that is a control is a Chip or a Control.
    Press,
    /// The track of a switch.
    Switch,
    /// The frame that holds a group of round things.
    Plate,
    /// What is pressed, lit or typed in and is up to 26 points tall, wherever it stands: a chip, a button of words, a small field, an icon button, a small row, a tip.
    Chip,
    /// The same from 28 points tall, and a row of a list: a text field is as round as the button beside it.
    Control,
    /// The writing field of a Thread.
    Composer,
    /// A small mark, up to 24 points across.
    Mark,
    /// A bigger one.
    Tile,
    /// A block on a sheet or a pane.
    Card,
    /// What holds cards, or comes over the window as a card.
    Panel,
    /// What comes up beside what asked for it.
    Popup,
}

/// A corner: all the way round (a capsule, or a disc when the box is square), or a number of points that only `Form::corner`, `Form::within` and `Corner::following` can make.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner(f32);

impl Corner {
    /// Half of the smaller side, whatever it is. A box is given `R_FULL`, which GPUI clamps to half of the smaller side.
    pub const CAPSULE: Corner = Corner(R_FULL);

    /// The corner of a frame that only follows another box: the outline of a control that has the keyboard, the shade of a drop, a wash over a card. `radius` is the holder's own corner,
    /// asked of the holder and never a number of the call site.
    pub const fn following(radius: f32) -> Corner {
        Corner(radius)
    }

    /// The number a box is given.
    pub const fn points(self) -> f32 {
        self.0
    }

    /// This corner on a box whose smaller side is `side`: no more than half of it, so a box smaller than its form's corner is a capsule (a disc, if it is square) and not a number that GPUI clamps
    /// for it behind the program's back (the cards behind in a stack are smaller than the one in front).
    pub fn on(self, side: f32) -> Corner {
        Corner(self.0.min(side / 2.0))
    }

    /// Whether this corner is a capsule. The tests ask it of what `Form::within` and `Form::around` give; the program asks the form.
    #[cfg(test)]
    pub const fn is_capsule(self) -> bool {
        self.0 >= R_FULL
    }
}

/// How tall a frame has to be to be a control (10) and not a chip (6): the height of a control of a form and of the bar (`rhythm::CONTROL`).
pub const CONTROL_TALL: f32 = rhythm::CONTROL;

/// How far across a mark can be before it is a tile: 24 points, the agent's tile in a row, a tab or a head.
pub const MARK_WIDE: f32 = 24.0;

/// The room between a frame and its holder under which the corner is worked out exactly and not taken to a rung: the spacing's smallest step.
pub const THIN: f32 = super::XS;

impl Form {
    /// Every form, in the order of the table of `design`.
    #[cfg(test)]
    pub const ALL: [Form; 12] = [
        Form::Round,
        Form::Press,
        Form::Switch,
        Form::Plate,
        Form::Chip,
        Form::Control,
        Form::Composer,
        Form::Mark,
        Form::Tile,
        Form::Card,
        Form::Panel,
        Form::Popup,
    ];

    /// The form of a pressed or lit frame that is `height` points tall: a chip up to 26, a control from 28. For a builder that is given its height and has no other way to know.
    pub const fn of_height(height: f32) -> Form {
        if height >= CONTROL_TALL { Form::Control } else { Form::Chip }
    }

    /// The form of a small picture `side` points across: a mark up to 24, a tile above.
    pub const fn of_side(side: f32) -> Form {
        if side > MARK_WIDE { Form::Tile } else { Form::Mark }
    }

    /// Whether the corner of this form is a capsule.
    pub const fn is_capsule(self) -> bool {
        matches!(self, Form::Round | Form::Press | Form::Switch | Form::Plate)
    }

    /// The corner of this form: the one place that writes a number for it.
    pub const fn corner(self) -> Corner {
        match self {
            Form::Round | Form::Press | Form::Switch | Form::Plate => Corner::CAPSULE,
            Form::Chip | Form::Mark => Corner(R_SMALL),
            Form::Control | Form::Tile | Form::Card => Corner(R_CONTROL),
            Form::Panel => Corner(R_PANEL),
            Form::Popup => Corner(R_POPUP),
            Form::Composer => Corner(R_FIELD),
        }
    }

    /// The corner of this form when it stands inside a holder whose corner is `holder` points, `pad` points from its edge. Where the room is under `THIN` the line between the two is what
    /// the eye reads, so the corner is the holder's less the room, exactly (a lit choice in the well of its track: 10 less 2); from `THIN` up it is the rung that `inner_radius` finds. Never
    /// below the smallest rung. A capsule stays a capsule: the disc in a plate is half of its own height, which is what the plate's corner less its room comes to.
    pub fn within(self, holder: f32, pad: f32) -> Corner {
        if self.is_capsule() {
            Corner::CAPSULE
        } else if pad < THIN {
            Corner((holder - pad).max(R_SMALL))
        } else {
            Corner(inner_radius(holder, pad))
        }
    }

    /// The corner of this form inside a capsule `height` points tall, `pad` points from its edge: the end of a capsule is half a circle of half its height, and a frame that stands in it runs
    /// concentric with that end (the mark of a tab in the chip of the tab: a rounded square in a capsule is two shapes where the eye wants one).
    pub fn within_capsule(self, height: f32, pad: f32) -> Corner {
        self.within(super::capsule_corner(height), pad)
    }

    /// The corner of a shape that stands `gap` points OUTSIDE a frame of this form and follows it (a wash that bleeds beyond a block, a ring round a control): the form's corner and the gap,
    /// so that the two stay concentric. A capsule stays a capsule.
    pub fn around(self, gap: f32) -> Corner {
        if self.is_capsule() { Corner::CAPSULE } else { Corner(self.corner().points() + gap) }
    }
}

/// The corner of a round button that stands in a plate of the bar: a capsule in a capsule is a capsule, whatever the room between the two (`Form::Press.within`: a plate of 26 holds its
/// discs with no room at all, one of 34 with four points at each end, and the disc is round in both).
pub fn in_plate() -> Corner {
    Form::Press.within(super::capsule_corner(rhythm::PLATE), 0.0)
}

/// How much of its height the pill of a row of the tab list rounds: Rex Beta's `min(0.45 x height, 18)` (`SidebarView+Rows`, 0x10063bacc).
const ROW_CORNER_SHARE: f32 = 0.45;
/// The most that such a pill rounds, in points.
const ROW_CORNER_MOST: f32 = 18.0;

/// The corner of the pill of a row of the tab list, whatever it lights (the plate of the one in front, the wash of the one pointed at, the ring of the keyboard, the lit place of a drop): 13.5 on the
/// 30 point row, 16.2 on the 36, 18 on the two-line row. It is one corner for all of them, worked out from the row's own height, so that a fill, a plate and a ring of one row are concentric and none
/// stands outside the pill of the row.
pub fn row_corner(height: f32) -> Corner {
    Corner::following((height * ROW_CORNER_SHARE).min(ROW_CORNER_MOST))
}

/// What a call site says of the shape of a frame: its form, and nothing else. The element it is said of takes the corner at all four sides (`shaped`) or at the two of one side
/// (`shaped_top`, `shaped_bottom`, `shaped_left`, `shaped_right`: a body that a card cuts, a head that stands on one).
pub trait Shaped: Styled + Sized {
    /// The corner of `form`, all round.
    fn shaped(self, form: Form) -> Self {
        self.rounded_by(form.corner())
    }

    /// The corner of `form` inside a holder whose corner is `holder` points, `pad` points from its edge (`Form::within`).
    fn shaped_in(self, form: Form, holder: f32, pad: f32) -> Self {
        self.rounded_by(form.within(holder, pad))
    }

    /// The corners at the top of the box only, those of `form`; the lower two stay square.
    fn shaped_top(self, form: Form) -> Self {
        self.rounded_t(px(form.corner().points()))
    }

    /// The corners at the foot of the box only, those of `form`.
    fn shaped_bottom(self, form: Form) -> Self {
        self.rounded_b(px(form.corner().points()))
    }

    /// The corners at the left of the box only, those of `form`.
    fn shaped_left(self, form: Form) -> Self {
        self.rounded_l(px(form.corner().points()))
    }

    /// The corners at the right of the box only, those of `form`.
    fn shaped_right(self, form: Form) -> Self {
        self.rounded_r(px(form.corner().points()))
    }

    /// A corner already worked out by this module (`Form::corner`, `Form::within`, `Corner::following`): the one place that turns it into a box's.
    fn rounded_by(self, corner: Corner) -> Self {
        self.rounded(px(corner.points()))
    }
}

impl<T: Styled + Sized> Shaped for T {}
