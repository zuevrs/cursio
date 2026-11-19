//! How wide the column of a Thread is and whether the long lines of code wrap, as the two rows of the settings say (`thread_width`, `wrap_code`). The rows of the list are
//! drawn by functions that know no view, so the two choices are two numbers of the window's thread (a window is one thread): taken up when a Thread is made, and again when the
//! settings change, by the Thread that is told (`set_column_look`), which measures its rows again.

use super::*;
use crate::config::ThreadWidth;
use std::cell::Cell;

/// What `narrow` is: a column of about ninety letters of the prose to a line, a little less than the one that it has always been.
const NARROW: f32 = 640.0;
/// What `wide` is: no cap. The column is as wide as the pane, and a width that no pane reaches stands for that, so that every place that holds a width to the column needs
/// no case of its own.
const NO_CAP: f32 = 100_000.0;

thread_local! {
    /// The step of the width that the settings chose.
    static WIDTH: Cell<ThreadWidth> = const { Cell::new(ThreadWidth::Normal) };
    /// Whether the lines of code, of a diff and of what a command printed wrap, in place of scrolling along or being cut.
    static WRAP: Cell<bool> = const { Cell::new(false) };
}

/// How wide a step of the width is, in points.
pub(super) fn cap_of(width: ThreadWidth) -> f32 {
    match width {
        ThreadWidth::Narrow => NARROW,
        ThreadWidth::Normal => COLUMN,
        ThreadWidth::Wide => NO_CAP,
    }
}

/// The widest the column of the conversation is, in points: `COLUMN` unless the settings chose another step.
pub(super) fn column_cap() -> f32 {
    cap_of(WIDTH.with(Cell::get))
}

/// The room that is taken for the column's where no frame has measured a pane yet: the column that it has always been, held to the cap that was chosen.
pub(super) fn column_guess() -> f32 {
    COLUMN.min(column_cap())
}

/// Whether long lines of code, of a diff and of what a command printed wrap to the next line.
pub(super) fn wrap_lines() -> bool {
    WRAP.with(Cell::get)
}

/// The two choices, taken up as the window's own.
pub(super) fn take(width: ThreadWidth, wrap: bool) {
    WIDTH.with(|seen| seen.set(width));
    WRAP.with(|seen| seen.set(wrap));
}

/// What the config says of the two when a Thread is made, taken up as the window's own.
pub(super) fn of_the_thread() -> (ThreadWidth, bool) {
    let config = config_of_the_thread();
    let look = (config.thread_width(), config.wrap_code());
    take(look.0, look.1);
    look
}

impl ChatView {
    /// The two rows of the settings about how the lines of a Thread are set (`Config::thread_width`, `Config::wrap_code`), as a Thread that is open takes them up: the
    /// column is as wide as the step says and the long lines wrap or do not, with no restart, and the list stays where the reader stands. Every row is laid out by the
    /// width of the column and by how its lines are set, and the list keeps the height that it measured, so every row is measured again.
    pub fn set_column_look(&mut self, width: ThreadWidth, wrap: bool, cx: &mut Context<Self>) {
        take(width, wrap);
        if self.column_look == (width, wrap) {
            return;
        }
        self.column_look = (width, wrap);
        let rows = self.list.read(cx).item_count();
        self.list.update(cx, |list, cx| {
            list.remeasure_items(0..rows, cx);
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_a_narrower_column_the_one_it_always_was_and_no_cap() {
        assert!(cap_of(ThreadWidth::Narrow) < cap_of(ThreadWidth::Normal));
        assert_eq!(cap_of(ThreadWidth::Normal), COLUMN, "the step that nothing chooses is the width that it has always had");
        assert!(cap_of(ThreadWidth::Wide) > 10.0 * COLUMN, "no pane is as wide");
    }

    #[test]
    fn a_thread_that_is_made_takes_what_the_config_says_and_a_guess_never_passes_the_column() {
        let look = of_the_thread();
        assert_eq!(look, (ThreadWidth::Normal, false), "a test's config says nothing");
        assert_eq!((column_cap(), wrap_lines()), (COLUMN, false));
        take(ThreadWidth::Wide, true);
        assert_eq!((column_cap(), column_guess(), wrap_lines()), (cap_of(ThreadWidth::Wide), COLUMN, true));
        take(ThreadWidth::Narrow, false);
        assert_eq!(column_guess(), cap_of(ThreadWidth::Narrow), "a guess is held to the cap that was chosen");
        take(ThreadWidth::Normal, false);
    }
}
