//! What the panes of a tab stand on, and how the sheet draws its lines (`pane_surface`, `sheet_lines`, `sheet_line_tone`: b3440, the second look of the panes that Rex Beta has
//! beside its cards). The window's side is `workspace/sheet_look.rs` and `design/sheet.rs`; this is only what the file may say.

use serde::Deserialize;

/// What the panes of a tab stand on (`pane_surface`). `cards` is the look the window has always had: every pane is a card of its own with the window's ground between
/// them. `sheet` is one surface cut by thin lines, with no ground between the panes: the surface has the one round corner at its own four corners, and the line of a
/// card is the line round the whole of it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PaneSurface {
    #[default]
    Cards,
    Sheet,
}

impl PaneSurface {
    /// Every choice, in the order Settings lists them (a test goes through them; the page names its words itself).
    #[cfg(any(test, test_support))]
    pub const ALL: [PaneSurface; 2] = [PaneSurface::Cards, PaneSurface::Sheet];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            PaneSurface::Cards => "cards",
            PaneSurface::Sheet => "sheet",
        }
    }

    /// Whether the panes stand on one sheet.
    pub fn is_sheet(self) -> bool {
        self == PaneSurface::Sheet
    }
}

/// How far the lines of a sheet go (`sheet_lines`): `between_panes` ends each line where the two panes it parts end; `top_and_bottom` takes a line on through the
/// ground above and below the sheet, to the edge of the window (a line that parts two rows goes on to the sides the same way). These are the two scopes that Rex Beta's
/// lines of a sheet have.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SheetLines {
    #[default]
    BetweenPanes,
    TopAndBottom,
}

impl SheetLines {
    /// Every choice, in the order Settings lists them.
    #[cfg(any(test, test_support))]
    pub const ALL: [SheetLines; 2] = [SheetLines::BetweenPanes, SheetLines::TopAndBottom];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            SheetLines::BetweenPanes => "between_panes",
            SheetLines::TopAndBottom => "top_and_bottom",
        }
    }
}

/// Which way the lines of a sheet are pushed from the surface (`sheet_line_tone`). `automatic` is the line of a card, the window's own faint one, which is lighter than the
/// surface in a dark look and darker in a light one; `darker` and `lighter` take the line that way in either look. A real blend of the line with what is under it is not
/// drawn (the window's renderer has no blend modes): each is one solid colour made from the surface.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SheetLineTone {
    #[default]
    Automatic,
    Darker,
    Lighter,
}

impl SheetLineTone {
    /// Every choice, in the order Settings lists them.
    #[cfg(any(test, test_support))]
    pub const ALL: [SheetLineTone; 3] = [SheetLineTone::Automatic, SheetLineTone::Darker, SheetLineTone::Lighter];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            SheetLineTone::Automatic => "automatic",
            SheetLineTone::Darker => "darker",
            SheetLineTone::Lighter => "lighter",
        }
    }
}
