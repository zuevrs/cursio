//! The rows of the Terminal page that say how the panes of a tab stand (b3440): as cards with a gap between them, or on one sheet cut by thin lines; and, for a sheet, how far its lines
//! run and what tone they are (one row) (`design/sheet.rs`, `workspace/sheet_look.rs`). The page and its search read the same words, as the rows of `pane_rows.rs` do.

use super::*;
use crate::config::{PaneSurface, SheetLineTone, SheetLines};

/// What the row of the surface says under its title, and the words a search for it goes by.
pub(super) const SURFACE: (&str, &str) = (
    tr_const!("Cards keep a gap between panes; a sheet is one surface cut by thin lines"),
    "pane panes surface sheet cards card look layout divider dividers line lines hairline gap gutter touch touching one surface seam seams flat joined",
);

/// The row of the lines of a sheet: how far they run, and what tone they are. The tone is a control of this row, so the search finds the row by its words too.
pub(super) const LINES: (&str, &str) = (
    tr_const!("Between panes only, or on to the top and bottom of the window"),
    "sheet lines line dividers divider between panes top bottom edge window run through end hairline seam tone darker lighter automatic contrast dark light shade blend",
);

/// What the tone of those lines says when its word is rested on.
pub(super) const TONE: &str = tr_const!("Automatic is the theme\u{2019}s own line; Darker or Lighter moves it away from the surface");

impl SettingsView {
    /// The part of the Terminal page that is about the surface the panes stand on. The row under the choice is about a sheet and does nothing while the panes are cards, so it is
    /// not drawn then (`hung.rs`).
    pub(super) fn sheet_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let surface = self.segments(
            "pane-surface",
            &[(tr!("Cards"), PaneSurface::Cards), (tr!("Sheet"), PaneSurface::Sheet)],
            self.config.pane_surface,
            Pick::PaneSurface,
            cx,
        );
        let lines = self.segments(
            "sheet-lines",
            &[(tr!("Between panes"), SheetLines::BetweenPanes), (tr!("Top to bottom"), SheetLines::TopAndBottom)],
            self.config.sheet_lines,
            Pick::SheetLines,
            cx,
        );
        let tone = self.segments(
            "sheet-line-tone",
            &[(tr!("Automatic"), SheetLineTone::Automatic), (tr!("Darker"), SheetLineTone::Darker), (tr!("Lighter"), SheetLineTone::Lighter)],
            self.config.sheet_line_tone,
            Pick::SheetLineTone,
            cx,
        );
        // One row for the lines of a sheet: how far they run, and under it the tone.
        let sheet = self.control_lines(vec![vec![lines.into_any_element()], vec![self.captioned(tr!("Tone"), Some(tr!(TONE)), tone)]]);
        vec![Item::Heading(tr!("Pane surface")), self.row(tr!("Panes stand on"), tr!(SURFACE.0), SURFACE.1, surface), self.row_tall(tr!("Sheet lines"), tr!(LINES.0), LINES.1, sheet)]
    }

    /// What the rows of the surface say, for tests and scripts: what is chosen.
    pub(super) fn describe_sheet(&self) -> String {
        format!("  pane surface: {}, lines {} tone {}\n", self.config.pane_surface.word(), self.config.sheet_lines.word(), self.config.sheet_line_tone.word())
    }
}
