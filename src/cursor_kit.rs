//! The cursor kit of a pane (`build68_cursor_kit`, the first question of `research18_tern_all_versions`, way A): the shape of the cursor, how it
//! blinks and how it fades. `element.rs` paints a frame and asks this file what to paint; everything that is arithmetic is here, so that the
//! numbers are pinned by tests that need no window.
//!
//! Three keys of `[terminal]` are behind it: `cursor_shape` (what is drawn: what the program asks for, or one shape that stays), `cursor_blink`
//! and `cursor_fade`. A trail, a glide and a pulse are not in the kit (the study's way B).

use crate::config::{CursorShapeSetting, TerminalConfig};
use alacritty_terminal::vte::ansi::CursorShape;
use gpui_kit::{BorderStyle, Bounds, Hsla, Pixels, Window, fill, outline, point, px, quad, size};

/// The keys of `[terminal]` that are about the cursor, as the window hands them to each pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub shape: CursorShapeSetting,
}

impl Keys {
    /// What the config says.
    pub fn of(config: &TerminalConfig) -> Keys {
        Keys { shape: config.cursor_shape }
    }
}

/// What a pane keeps for its cursor.
#[derive(Debug, Default)]
pub struct Cursor {
    pub keys: Keys,
}

/// The forms that the cursor is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The whole cell.
    Block,
    /// The whole cell with soft corners.
    Rounded,
    /// A thin line down the left of the cell, where the next letter goes.
    Bar,
    /// A thin line along the foot of the cell.
    Underline,
}

/// What is drawn for the cursor: a form, filled or as an outline (the outline is what a pane that has not the keyboard keeps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub form: Form,
    pub hollow: bool,
}

impl Paint {
    /// Whether the cursor fills the cell under its glyph: the glyph is then drawn again in the colour of the text of the cursor, which is what
    /// can be read on it. An outline never does.
    pub fn fills_cell(self) -> bool {
        matches!(self.form, Form::Block | Form::Rounded) && !self.hollow
    }
}

/// What to draw for a cursor that the program asked for in the shape `asked`, when the setting is `setting` and the pane has the keyboard or
/// has not (`focused`). None draws nothing: a program that hides the cursor (a screen of its own draws its own) is believed, whatever the setting.
///
/// `auto` is what the panes have always done: the shape the program asked for, with the block of a pane that has lost the keyboard as an
/// outline; a bar or an underline is left as it is. A shape that is set wins over what the program asks, and a pane that has lost the keyboard
/// keeps an outline of that shape, whichever it is.
pub fn shape_to_paint(asked: CursorShape, setting: CursorShapeSetting, focused: bool) -> Option<Paint> {
    let paint = |form, hollow| Some(Paint { form, hollow });
    match (asked, setting) {
        (CursorShape::Hidden, _) => None,
        (CursorShape::Block, CursorShapeSetting::Auto) => paint(Form::Block, !focused),
        (CursorShape::HollowBlock, CursorShapeSetting::Auto) => paint(Form::Block, true),
        (CursorShape::Underline, CursorShapeSetting::Auto) => paint(Form::Underline, false),
        (CursorShape::Beam, CursorShapeSetting::Auto) => paint(Form::Bar, false),
        (_, CursorShapeSetting::Block) => paint(Form::Block, !focused),
        (_, CursorShapeSetting::Rounded) => paint(Form::Rounded, !focused),
        (_, CursorShapeSetting::Bar) => paint(Form::Bar, !focused),
        (_, CursorShapeSetting::Underline) => paint(Form::Underline, !focused),
    }
}

/// How thick a bar and an underline are, in points: what the panes have always drawn, and what Tern draws.
pub const THIN: f32 = 2.0;

/// The corners of the soft block, in points, for a cell of `cell_w` by `cell_h`. Tern rounds its block `40% / 25%`: a corner 0.4 of the width
/// across and a quarter of the height down. A quad of ours has one radius for a corner, so it takes the one that has the same area in the corner
/// as those two (their geometric mean), which for a cell of 8 by 17 is 3.7 against Tern's 3.2 by 4.3, and never more than half the width.
pub fn soft_radius(cell_w: f32, cell_h: f32) -> f32 {
    (0.4 * cell_w * 0.25 * cell_h).sqrt().min(cell_w / 2.0)
}

/// The part of `cell` that a form covers.
pub fn covers(form: Form, cell: Bounds<Pixels>) -> Bounds<Pixels> {
    match form {
        Form::Block | Form::Rounded => cell,
        Form::Bar => Bounds::new(cell.origin, size(px(THIN), cell.size.height)),
        Form::Underline => Bounds::new(point(cell.origin.x, cell.origin.y + cell.size.height - px(THIN)), size(cell.size.width, px(THIN))),
    }
}

/// One frame of the cursor, laid out: what `element.rs` has this file draw, before and after the text.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub paint: Paint,
    /// The cell that the cursor is on (two cells for a wide character).
    pub cell: Bounds<Pixels>,
    /// The corner of a soft block; nothing for the other forms.
    pub radius: Pixels,
    pub color: Hsla,
}

impl Drawn {
    /// A filled block goes under the text, which is drawn again over it in the colour of the cursor's text.
    pub fn paint_under(&self, window: &mut Window) {
        if self.paint.fills_cell() {
            window.paint_quad(match self.paint.form {
                Form::Rounded => quad(self.cell, self.radius, self.color, 0.0, gpui_kit::transparent_black(), BorderStyle::Solid),
                _ => fill(self.cell, self.color),
            });
        }
    }

    /// The rest goes over the text: an outline, a bar, an underline. (The glyph of a filled block is the caller's, and goes after this.)
    pub fn paint_over(&self, window: &mut Window) {
        let area = covers(self.paint.form, self.cell);
        if self.paint.hollow {
            // A plain outline is the quad that `outline` draws; a soft one keeps the corner.
            window.paint_quad(match self.paint.form {
                Form::Rounded => quad(area, self.radius, gpui_kit::transparent_black(), 1.0, self.color, BorderStyle::Solid),
                _ => outline(area, self.color, BorderStyle::Solid),
            });
        } else if !self.paint.fills_cell() {
            window.paint_quad(fill(area, self.color));
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
