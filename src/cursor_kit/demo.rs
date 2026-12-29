//! The little sample in the cursor's settings that shows a cursor and a trail style at work: a few lines of a terminal with a cursor on them. A press on the text moves the
//! cursor there, and a move that is a jump (to another row, or more than a few cells along its own) leaves the trail, as it does in a pane, so that what is shown
//! is what a pane does. This is the model: where the cursor is, where it came from and when, and in which style; the settings page draws it with the cursor kit's
//! own drawing.

use crate::cursor_kit::effect::TrailDuration as _;
use super::{Jump, trail};
use crate::config::TrailStyle;
use std::time::Instant;

/// The lines of the sample, as a pane shows them: a sentence of letters, a line of figures and of glyphs that are easy to mistake for one another, a line of ligatures and
/// symbols, a line that only a fallback family can draw, a line to select from, and a prompt that the cursor stands at. What each of them wears (its colours, its bold and
/// italic words, the part that is selected) is said by the page that draws them (`terminal_sample`), which counts its columns in these lines' cells.
pub const LINES: [&str; 6] = [
    "The quick brown fox jumps over 13 lazy dogs",
    "0123456789 Il1| O0o rn/m B8 S5 {}[]() 0x7f",
    "-> => != == <= >=  \u{2713} \u{25cf} \u{25b2} \u{276f} \u{250c}\u{2500}\u{2510}",
    "\u{e0b0} \u{e0a0}  \u{65e5}\u{672c}\u{8a9e}  \u{1f600}",
    "Select a few words of this line",
    "~/atlas main \u{276f} ",
];

/// How many cells wide the sample is: a little more than its longest line.
pub const COLUMNS: usize = 44;

/// The two spots that the cursor hops between when a style is chosen, so that the choice is seen at once: the end of the prompt, and the end of the figures. They are a
/// jump apart, by rows and by columns, whichever way the cursor goes.
const SPOTS: [(usize, usize); 2] = [(5, 15), (1, 42)];

/// The cursor of the sample, and the jump that is running, if one is.
#[derive(Clone, Copy, Debug)]
pub struct Demo {
    at: (usize, usize),
    /// Where the cursor jumped from, when, and in which style: none at rest and after a move that was no jump.
    jump: Option<((usize, usize), Instant, TrailStyle)>,
}

impl Default for Demo {
    fn default() -> Demo {
        Demo { at: SPOTS[0], jump: None }
    }
}

impl Demo {
    /// The cell that the cursor is on, as (row, column).
    pub fn at(&self) -> (usize, usize) {
        self.at
    }

    /// The cursor goes to `to` at `now`, in a trail of `style` if the move is a jump. A point past the end of the sample is the nearest cell in it, and a move to the cell
    /// that the cursor is on is none: the jump that is running goes on.
    pub fn go(&mut self, to: (usize, usize), now: Instant, style: TrailStyle) {
        let to = (to.0.min(LINES.len() - 1), to.1.min(COLUMNS - 1));
        if to == self.at {
            return;
        }
        let from = std::mem::replace(&mut self.at, to);
        self.jump = trail::is_jump(from, to).then_some((from, now, style));
    }

    /// The cursor goes to the other of its two spots: what a style that was just chosen does, so that it is seen at work.
    pub fn hop(&mut self, now: Instant, style: TrailStyle) {
        let to = if self.at == SPOTS[0] { SPOTS[1] } else { SPOTS[0] };
        self.go(to, now, style);
    }

    /// The jump that is running at `now`: none at rest, and none once the life of its style is over.
    pub fn running(&self, now: Instant) -> Option<Jump> {
        let (from, began, style) = self.jump?;
        let age = now.saturating_duration_since(began);
        (age < style.life()).then_some(Jump { style, from, to: self.at, age })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_sample_fits_its_columns_and_every_spot_is_on_text() {
        for line in LINES {
            assert!(unicode_width::UnicodeWidthStr::width(line) < COLUMNS, "{line:?} is wider than the sample");
        }
        for (row, column) in SPOTS {
            assert!(row < LINES.len() && column < COLUMNS, "{row},{column} is outside the sample");
        }
    }

    #[test]
    fn the_two_spots_are_a_jump_apart_both_ways() {
        assert!(trail::is_jump(SPOTS[0], SPOTS[1]) && trail::is_jump(SPOTS[1], SPOTS[0]));
    }

    #[test]
    fn a_jump_runs_for_the_life_of_its_style_and_a_short_step_leaves_none() {
        let began = Instant::now();
        let mut demo = Demo::default();
        assert!(demo.running(began).is_none(), "at rest");
        demo.go((2, 30), began, TrailStyle::Comet);
        let jump = demo.running(began + ms(10)).expect("a jump to another row runs");
        assert_eq!((jump.style, jump.from, jump.to, jump.age), (TrailStyle::Comet, SPOTS[0], (2, 30), ms(10)));
        assert!(demo.running(began + TrailStyle::Comet.life()).is_none(), "and is over at the end of its life");
        // A step of two cells along the row is no jump: it ends the one that ran, as a pane's cursor does.
        demo.go((2, 32), began + ms(50), TrailStyle::Comet);
        assert!(demo.running(began + ms(60)).is_none());
        assert_eq!(demo.at(), (2, 32));
    }

    #[test]
    fn a_point_past_the_text_is_the_nearest_cell_and_the_same_cell_again_changes_nothing() {
        let began = Instant::now();
        let mut demo = Demo::default();
        demo.go((99, 999), began, TrailStyle::Warp);
        assert_eq!(demo.at(), (LINES.len() - 1, COLUMNS - 1));
        let jump = demo.running(began).expect("it was a jump");
        demo.go((LINES.len() - 1, COLUMNS - 1), began + ms(30), TrailStyle::Frozen);
        assert_eq!(demo.running(began + ms(30)), Some(Jump { age: ms(30), ..jump }), "the jump that runs goes on, in the style it began in");
    }

    #[test]
    fn a_hop_goes_to_the_other_spot_and_back_and_each_leaves_its_trail() {
        let began = Instant::now();
        let mut demo = Demo::default();
        demo.hop(began, TrailStyle::Blaze);
        assert_eq!(demo.at(), SPOTS[1]);
        assert_eq!(demo.running(began).map(|jump| (jump.from, jump.to)), Some((SPOTS[0], SPOTS[1])));
        demo.hop(began + ms(400), TrailStyle::Blaze);
        assert_eq!(demo.at(), SPOTS[0]);
        assert_eq!(demo.running(began + ms(400)).map(|jump| (jump.from, jump.to)), Some((SPOTS[1], SPOTS[0])));
    }
}
