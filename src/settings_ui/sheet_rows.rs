//! The rows of the Terminal page that say how the panes of a tab stand (b3440): as cards with a gap between them, or on one sheet cut by thin lines; and, for a sheet, how far its lines
//! run and what tone they are (`design/sheet.rs`, `workspace/sheet_look.rs`). The page and its search read the same words, as the rows of `pane_rows.rs` do.

use super::*;
use crate::config::{PaneSurface, SheetLineTone, SheetLines};

/// What the row of the surface says under its title, and the words a search for it goes by.
pub(super) const SURFACE: (&str, &str) = (
    tr_const!("Cards keep a gap between panes; a sheet is one surface cut by thin lines, and the panes touch"),
    "pane panes surface sheet cards card look layout divider dividers line lines hairline gap gutter touch touching one surface seam seams flat joined",
);

/// The row of how far the lines of a sheet run.
pub(super) const LINES: (&str, &str) = (
    tr_const!("Between panes only, or on to the top and bottom of the window; it does nothing while the panes are cards"),
    "sheet lines line dividers divider between panes top bottom edge window run through end hairline seam",
);

/// The row of the tone of the lines of a sheet.
pub(super) const TONE: (&str, &str) = (
    tr_const!("Automatic is the theme\u{2019}s own line; Darker or Lighter pushes it further from the surface it is on"),
    "sheet lines line tone darker lighter automatic contrast dark light shade hairline blend",
);

impl SettingsView {
    /// The part of the Terminal page that is about the surface the panes stand on. The two rows under the choice are about a sheet and do nothing while the panes are cards, so they
    /// have the look of what cannot be used then; they still work, so that the lines can be chosen first and the sheet after it (the amount of the fade of `pane_rows.rs` is the same).
    pub(super) fn sheet_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let surface = self.segments(
            "pane-surface",
            &[(tr!("Cards"), PaneSurface::Cards), (tr!("Sheet"), PaneSurface::Sheet)],
            self.config.pane_surface,
            Pick::PaneSurface,
            cx,
        );
        let on_a_sheet = self.config.pane_surface.is_sheet();
        let lines = self.segments(
            "sheet-lines",
            &[(tr!("Between panes"), SheetLines::BetweenPanes), (tr!("Top to bottom"), SheetLines::TopAndBottom)],
            self.config.sheet_lines,
            Pick::SheetLines,
            cx,
        );
        let lines = if on_a_sheet { lines } else { lines.opacity(controls::DISABLED) };
        let tone = self.segments(
            "sheet-line-tone",
            &[(tr!("Automatic"), SheetLineTone::Automatic), (tr!("Darker"), SheetLineTone::Darker), (tr!("Lighter"), SheetLineTone::Lighter)],
            self.config.sheet_line_tone,
            Pick::SheetLineTone,
            cx,
        );
        let tone = if on_a_sheet { tone } else { tone.opacity(controls::DISABLED) };
        vec![
            Item::Heading(tr!("Pane surface")),
            self.row(tr!("Panes stand on"), tr!(SURFACE.0), SURFACE.1, surface),
            self.row(tr!("Lines of a sheet"), tr!(LINES.0), LINES.1, lines),
            self.row(tr!("Tone of the lines"), tr!(TONE.0), TONE.1, tone),
        ]
    }

    /// What the rows of the surface say, for tests and scripts: what is chosen, and whether the two rows under the choice have the look of what does nothing.
    pub(super) fn describe_sheet(&self) -> String {
        // Both pieces of the line end with their newline: `words_test` does not count a literal that ends with one among the English outside `tr!` (a line of a dump for the
        // scripts is no text that a person reads), and the words of the dimmed form must not be counted either.
        let mut line = format!("  pane surface: {}, lines {} tone {}\n", self.config.pane_surface.word(), self.config.sheet_lines.word(), self.config.sheet_line_tone.word());
        if !self.config.pane_surface.is_sheet() {
            line.truncate(line.len() - 1);
            line.push_str(" (dimmed: the panes are cards)\n");
        }
        line
    }
}
