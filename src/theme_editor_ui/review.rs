//! The sheet as the review of a theme of VS Code that was chosen on `Import theme`. The fields hold the colours of the look that the file made (the five wells and the sixteen of the
//! terminal, `import::vscode`), the name is the file's, the window wears them as it wears what is typed, and over the fields stands what the file gave and what it did not: how many of
//! the twenty-one colours it said, the colours it has that a look has no place for, the rules for code that a look does not hold, and the files it names that were not opened. Nothing is
//! written: Save keeps the look under the name in the field (a new look, as any copy is), and every way out puts the window back, after the question that is asked wherever something was changed.

use super::*;
use crate::import::vscode::{Reading as Made, Report};

/// How many groups of unused colours the report names; the rest are counted in the line.
const GROUPS_NAMED: usize = 6;

/// What the review tells, in lines: the first is what came, and each of the others is told only when the file has something of it.
pub(super) fn lines(report: &Report) -> Vec<String> {
    let mut out = vec![tr_f!("Colors read from the file: {taken} of 21", taken = report.taken.len())];
    let laid = report.taken.iter().filter(|taken| taken.laid).count();
    if laid > 0 {
        out.push(tr_f!("See-through colors laid over the background: {laid}", laid = laid));
    }
    if !report.filled.is_empty() {
        out.push(tr_f!("Not in the file, so filled in: {filled}", filled = report.filled.len()));
    }
    if report.left_keys > 0 {
        let mut groups: Vec<String> = report.left.iter().take(GROUPS_NAMED).map(|group| format!("{} {}", group.name, group.count)).collect();
        if report.left.len() > GROUPS_NAMED {
            groups.push("\u{2026}".to_string());
        }
        out.push(tr_f!("Colors of the file with no place here: {left} ({groups})", left = report.left_keys, groups = groups.join(", ")));
    }
    let rules = report.syntax_rules + report.semantic_rules;
    if rules > 0 {
        out.push(tr_f!("Rules that color code by its syntax, not used: {rules}", rules = rules));
    }
    if !report.not_followed.is_empty() {
        out.push(tr_f!("Named in the file and not opened: {names}", names = report.not_followed.join("; ")));
    }
    if !report.unreadable.is_empty() {
        out.push(tr_f!("Not read as colors: {keys}", keys = report.unreadable.join(", ")));
    }
    out
}

impl ThemeEditorView {
    /// The sheet over `base` with the colours and the name of a theme of VS Code in it. It is a new look and never one that is changed where it stands. The shell asks the window to wear the
    /// colours (`preview`) once the sheet is its own.
    pub fn review(base: Scheme, reading: Made, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self::new(base, false, theme, window, cx);
        view.take_in(&reading, window, cx);
        view
    }

    /// What the window is to wear for the colours as they stand: what `ThemeEditorEvent::Preview` carries.
    pub fn preview(&self) -> Scheme {
        self.draft.preview()
    }

    /// The fields say what the file made of its colours, and the draft with them; the lines of the report are kept to be drawn.
    fn take_in(&mut self, reading: &Made, window: &mut Window, cx: &mut Context<Self>) {
        let look = &reading.look;
        // accent: own-colour — show the imported scheme's actual swatch in the editor
        for (well, colour) in [(Well::Background, look.bg), (Well::Text, look.fg), (Well::Accent, look.accent), (Well::Cursor, look.cursor), (Well::Selection, look.selection)] {
            self.draft.set_text(well, &import::hex(colour));
            self.show_text(Slot::Well(well), window, cx);
        }
        for (at, colour) in look.ansi.iter().enumerate() {
            self.draft.set_slot_text(Slot::Ansi(at), &import::hex(*colour));
        }
        let name = self.free_name(&look.name);
        self.draft.set_name(&name);
        self.name.update(cx, |field, cx| field.preset(&name, window, cx));
        self.shown = self.draft.preview();
        self.review_lines = lines(&reading.report);
        cx.notify();
    }

    /// The name that the file gave, or, where a look has it already, that name and the first number from 2 that no look has: a look that is brought in is never refused for its name.
    fn free_name(&self, given: &str) -> String {
        let clean = edit::clean_name(given);
        let taken = |name: &str| self.others.iter().any(|(_, other)| edit::same_name(other, name));
        if !taken(&clean) {
            return clean;
        }
        let stem = crate::graphemes::head(&clean, edit::MOST_LETTERS - 4).trim_end().to_string();
        (2..).map(|number| format!("{stem} {number}")).find(|name| !taken(name)).unwrap_or(clean)
    }

    /// The lines of the report, in the quiet colour, over the rows of the colours; the first one in the colour of the text. Nothing when the sheet is not a review.
    pub(super) fn review_block(&self) -> Option<Div> {
        let (first, rest) = self.review_lines.split_first()?;
        let theme = self.theme;
        Some(
            div()
                .flex_none()
                .pb(px(controls::MD))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(div().text_color(theme.text).child(SharedString::from(first.clone())))
                .children(rest.iter().map(|line| div().child(SharedString::from(line.clone())))),
        )
    }
}
