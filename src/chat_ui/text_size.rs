//! How big the agent's words are in a Thread, apart from the window (`thread_text`: `small`, `normal` or `large`; Normal is what a Thread always was). The agent's own words, which are most of a Thread, are
//! set a step smaller or larger, and so are the sizes that stand on them (a heading is a multiple of the words, and a cell of a table is the size of the words); the rows are as tall as the words are.
//! What it leaves alone: the messages of the person, the code, the rows of work, the chips and the field. The rows of the list are drawn by functions that know no view, so the step is a thing of the
//! window's thread (a window is one thread), taken up when a Thread is made and again when the settings change, by the Thread that is told (`set_thread_text`), which measures its rows again.

use super::*;
use crate::config::ThreadText;
use std::cell::Cell;

thread_local! {
    /// The step of the size that the settings chose.
    static STEP: Cell<ThreadText> = const { Cell::new(ThreadText::Normal) };
}

/// How big the agent's words are in a step, in points: `PROSE` for Normal. The steps are sizes whose line (`PROSE_LINE` of them) is a whole number of points, as the line of the prose always was.
pub(super) fn size_of(step: ThreadText) -> f32 {
    match step {
        ThreadText::Small => 13.75,
        ThreadText::Normal => PROSE,
        ThreadText::Large => 17.5,
    }
}

/// The size of the agent's words now, in points.
pub(super) fn prose() -> f32 {
    size_of(STEP.with(Cell::get))
}

/// The step, taken up as the window's own.
pub(super) fn take(step: ThreadText) {
    STEP.with(|seen| seen.set(step));
}

/// What the config says when a Thread is made, taken up as the window's own.
pub(super) fn of_the_thread() -> ThreadText {
    let step = config_of_the_thread().thread_text();
    take(step);
    step
}

impl ChatView {
    /// The row `Thread text size` of the settings, as a Thread that is open takes it up: the agent's words are set a step smaller or larger with no restart, and the list stays where the reader
    /// stands. Every row is laid out by the size of its words and the list keeps the height that it measured, so every row is measured again.
    pub fn set_thread_text(&mut self, step: ThreadText, cx: &mut Context<Self>) {
        take(step);
        if self.text_step == step {
            return;
        }
        self.text_step = step;
        let rows = self.list.read(cx).item_count();
        self.list.update(cx, |list, cx| {
            list.remeasure_items(0..rows, cx);
        });
        cx.notify();
    }

    /// The step of this Thread, as the window last told it: what the tests of the window around it read. Only those tests ask: a method that nobody calls in a build without them is a fault of
    /// `clippy -D warnings`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn text_step(&self) -> ThreadText {
        self.text_step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_a_smaller_size_the_one_it_always_was_and_a_larger_and_each_has_a_whole_line() {
        assert!(size_of(ThreadText::Small) < size_of(ThreadText::Normal) && size_of(ThreadText::Normal) < size_of(ThreadText::Large));
        assert_eq!(size_of(ThreadText::Normal), PROSE, "the step that nothing chooses is the size that it has always had");
        for step in [ThreadText::Small, ThreadText::Normal, ThreadText::Large] {
            let line = size_of(step) * PROSE_LINE;
            assert_eq!(line, line.round(), "{step:?}: the line of the words is a whole number of points: {line}");
        }
    }

    #[test]
    fn a_thread_that_is_made_takes_what_the_config_says() {
        assert_eq!(of_the_thread(), ThreadText::Normal, "a test's config says nothing");
        assert_eq!(prose(), PROSE);
        take(ThreadText::Large);
        assert_eq!(prose(), size_of(ThreadText::Large));
        take(ThreadText::Normal);
    }
}
