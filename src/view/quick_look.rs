//! What a pane's screen names for Quick Look (`quicklook`, b3544): the rows that are drawn now, read as the lines they belong to, and whether the pane's paths are this Mac's.

use super::*;
use crate::lines;
use crate::quicklook::{self, Seen};

impl TerminalView {
    /// The files that the screen of this pane names, as it is drawn now: the rows of the screen (scrolled back or not), each logical line once however many rows it wraps over,
    /// less the row that stands for a fold, which has no text of its own. A pane of another computer, or one whose program is the way to another computer, has paths that are
    /// that computer's (`Seen::Elsewhere`), as a Command-click on one of them opens nothing either.
    pub(crate) fn quick_look_found(&self, cx: &App) -> Seen {
        let terminal = self.terminal.read(cx);
        if self.far.is_some() || terminal.process.as_deref().is_some_and(links::paths::is_a_way_to_another_computer) {
            return Seen::Elsewhere;
        }
        let term = terminal.term.lock();
        let texts: Vec<Vec<char>> = self
            .screen_line_starts(&term)
            .into_iter()
            .map(|start| {
                let mut logical = lines::Logical::default();
                lines::read_line(&term, start, &mut logical);
                logical.chars()
            })
            .collect();
        let project = terminal.cwd.as_deref().and_then(links::paths::project_of);
        quicklook::found_in(&texts, terminal.cwd.as_deref(), project.as_deref())
    }

    /// What the pointer is on, when it is on a link of this pane's screen that Quick Look can show: `at` is where the pointer is, in the window. Nothing where it is outside the pane's screen
    /// or over something in front of it that takes it (the palette, a menu, a float), and no file in a pane of another computer's (`link_under` reads a written path only where the paths are
    /// this Mac's); an address in one is a page that this Mac fetches, and is found.
    pub(crate) fn quick_look_under(&self, at: Point<Pixels>, window: &Window, cx: &App) -> Option<quicklook::Target> {
        if !self.geometry.bounds.contains(&at) || self.pointer_covered(at, window) {
            return None;
        }
        quicklook::target_of(&self.link_under(at, cx)?)
    }

    /// The rows where the logical lines of the screen that is drawn now begin: one for each line however many rows it wraps over, in the order they are drawn, less the row that
    /// stands for a fold, which has no text of its own. What Quick Look reads, and what the list of the links on the screen is made from (`screen_links`).
    pub(crate) fn screen_line_starts<T: alacritty_terminal::event::EventListener>(&self, term: &Term<T>) -> Vec<Line> {
        let offset = term.grid().display_offset() as i32;
        let mut starts: Vec<Line> = Vec::new();
        for row in 0..alacritty_terminal::grid::Dimensions::screen_lines(term.grid()) {
            if self.fold.as_ref().is_some_and(|screen| matches!(screen.rows.get(row), Some(Shown::More(_)))) {
                continue;
            }
            let start = lines::line_start(term, Line(self.line_on_row(row, offset)));
            if !starts.contains(&start) {
                starts.push(start);
            }
        }
        starts
    }
}
