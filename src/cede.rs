//! What a window knows of its pane being held by another window at another size (build108, t4; the hunt line b492). Two windows look at one pane:
//! the pane has ONE size, the one the window that asked last has (`server_sizes.rs`), and the other is shown the pane as it is, by a picture. That
//! window used to put the grid back at the size of its own space at once and say that size again, which took the pane back from the first one,
//! and the first did the same: the width of the program changed under both, and the lines were torn. Now the server does not take the same words
//! again from a window that does not hold the pane, and this window has to learn that it was not taken.
//!
//! When a picture of the pane puts the grid at a size that is not the one this window asked for, the window leaves the grid as the picture has it
//! (no flicker of widths), says its size once more and asks for a picture beside it (an `Attach` that says no size). The picture that comes back is
//! the answer: of the size asked for, the pane was given to this window (the grid is that size and nothing is held); of another size, another
//! window holds it, the grid follows the pane, nothing more is said, and the view shows a note with a click that takes the pane
//! (`Terminal::take_size`). A grid that differs with no picture to explain it (it was resized by hand, or by a restore that came in before) is put
//! back at once, as it always was. Nothing here reads a clock: what is counted is the pictures that were put in (`Sink::restores`), so that a
//! test, or a window that is stopped for a while, comes to the same.

/// What `Terminal::set_size` is to do when the grid is not the size that the window asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// No picture explains the difference: put the grid at the size asked for and say it again, as a window alone with its pane always did.
    Flip,
    /// A picture of another size put the grid there: say the size again with a request for a picture, and leave the grid as it is.
    Ask,
    /// The size was said again and the answer is not here yet: do nothing.
    Wait,
    /// Another window holds the pane at this size: leave the grid as the pane has it.
    Follow,
}

/// The state of one window's pane.
#[derive(Default, Debug)]
pub struct Cede {
    /// The size (columns, rows) that the pane has while another window holds it, none while it is the size this window asked for.
    held: Option<(usize, usize)>,
    /// How many pictures had been put in when this window said its size again: a picture that comes after that is the answer.
    asked_at: Option<u64>,
    /// How many pictures had been put in when the grid was last looked at: a grid that differs is explained by a picture when more have come.
    seen: u64,
}

impl Cede {
    /// The size that another window holds the pane at, when one does.
    pub fn held(&self) -> Option<(usize, usize)> {
        self.held
    }

    /// The grid is the size that was asked for, `pictures` having been put in so far. Takes the note away when the pane has come to the size of
    /// this window, and says whether there was one. While the answer to a size that was said again is still to come the grid has that size only
    /// because it was put there, so it is not looked at as an answer.
    pub fn fits(&mut self, pictures: u64) -> bool {
        self.seen = pictures;
        match self.asked_at {
            Some(at) if pictures <= at => false,
            _ => {
                self.asked_at = None;
                self.held.take().is_some()
            }
        }
    }

    /// The grid is not the size that was asked for, in a window whose own space did not change: `pictures` have been put in so far and `grid`
    /// is the size the grid has.
    pub fn differs(&mut self, pictures: u64, grid: (usize, usize)) -> Step {
        let explained = pictures > self.seen;
        self.seen = pictures;
        match (self.held, self.asked_at) {
            // Held already: the grid follows the pane, which the window that holds it may move again.
            (Some(_), _) => {
                self.held = Some(grid);
                Step::Follow
            }
            // The size was said again and a picture came after it, of another size: the pane was not given to this window.
            (None, Some(at)) if pictures > at => {
                self.held = Some(grid);
                self.asked_at = None;
                Step::Follow
            }
            (None, Some(_)) => Step::Wait,
            (None, None) if explained => {
                self.asked_at = Some(pictures);
                Step::Ask
            }
            (None, None) => Step::Flip,
        }
    }

    /// Back to nothing known: the window's own space changed (it asks a new size and the server takes it), it took the pane by the note's click,
    /// or its connection was made again.
    pub fn reset(&mut self, pictures: u64) {
        *self = Cede { seen: pictures, ..Cede::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_that_no_picture_moved_is_put_back_at_once_as_it_always_was() {
        let mut cede = Cede::default();
        assert_eq!(cede.differs(0, (80, 24)), Step::Flip, "nothing came in: somebody resized the grid by hand");
        assert_eq!(cede.differs(0, (80, 24)), Step::Flip, "and again, while it stays so");
        assert_eq!(cede.held(), None);
        // Pictures that came in a long while ago are not an explanation of a grid that is looked at later.
        assert!(!cede.fits(7));
        assert_eq!(cede.differs(7, (80, 24)), Step::Flip);
    }

    #[test]
    fn a_picture_of_another_size_is_asked_about_once_and_the_grid_stays_as_the_picture_has_it() {
        let mut cede = Cede::default();
        assert!(!cede.fits(3));
        assert_eq!(cede.differs(4, (80, 24)), Step::Ask, "a picture came in and the grid is not the size asked for");
        assert_eq!(cede.differs(4, (80, 24)), Step::Wait, "the answer is not here: nothing more is said, frame after frame");
        assert_eq!(cede.differs(4, (80, 24)), Step::Wait);
        assert_eq!(cede.held(), None, "nothing is known yet, so no note");
    }

    #[test]
    fn an_answer_of_another_size_means_the_pane_is_held_and_the_grid_follows_it_wherever_it_goes() {
        let mut cede = Cede::default();
        assert_eq!(cede.differs(1, (80, 24)), Step::Ask);
        assert_eq!(cede.differs(2, (80, 24)), Step::Follow, "the picture that came after the ask is of another size");
        assert_eq!(cede.held(), Some((80, 24)));
        assert_eq!(cede.differs(3, (90, 28)), Step::Follow, "the other window moves the pane: the grid follows, in silence");
        assert_eq!(cede.held(), Some((90, 28)));
        assert_eq!(cede.differs(3, (90, 28)), Step::Follow, "and a frame that sees the same again is the same");
    }

    #[test]
    fn an_answer_of_the_size_asked_for_means_the_pane_was_given_and_there_is_nothing_to_say() {
        let mut cede = Cede::default();
        assert_eq!(cede.differs(1, (80, 24)), Step::Ask);
        // The grid is the wanted size as long as no picture has come: that is not an answer.
        assert!(!cede.fits(1));
        assert_eq!(cede.differs(1, (80, 24)), Step::Wait, "the wait goes on after a frame that found the grid at the size asked for");
        // The picture came, of the size asked for.
        assert!(!cede.fits(2));
        assert_eq!(cede.held(), None);
        assert_eq!(cede.differs(2, (80, 24)), Step::Flip, "and the next difference with no picture begins from the beginning");
    }

    #[test]
    fn the_pane_coming_to_the_size_asked_for_takes_the_note_away_once() {
        let mut cede = Cede::default();
        cede.differs(1, (80, 24));
        cede.differs(2, (80, 24));
        assert!(cede.held().is_some());
        assert!(cede.fits(3), "a picture put the grid at the size this window asked for: there was a note, and it goes");
        assert_eq!(cede.held(), None);
        assert!(!cede.fits(3), "and it is not taken away twice");
        assert_eq!(cede.differs(4, (80, 24)), Step::Ask, "and a window that is moved again begins from the beginning");
    }

    #[test]
    fn a_reset_forgets_the_hold_and_the_ask_and_an_old_picture_is_no_explanation_after_it() {
        let mut cede = Cede::default();
        cede.differs(1, (80, 24));
        cede.differs(2, (80, 24));
        cede.reset(2);
        assert_eq!(cede.held(), None);
        assert_eq!(cede.differs(2, (80, 24)), Step::Flip, "the pictures that came before the reset explain nothing after it");
        let mut cede = Cede::default();
        cede.differs(1, (80, 24));
        cede.reset(1);
        assert_eq!(cede.differs(1, (80, 24)), Step::Flip, "a wait for an answer is over too");
    }

    #[test]
    fn two_pictures_between_two_frames_are_one_explanation_and_the_answer_must_be_after_the_ask() {
        let mut cede = Cede::default();
        // Two pictures came between the frames: one explanation, one ask.
        assert_eq!(cede.differs(5, (60, 20)), Step::Ask);
        // One of them was in fact the answer? No: the answer is a picture after the ask, and the count is the same.
        assert_eq!(cede.differs(5, (60, 20)), Step::Wait);
        assert_eq!(cede.differs(6, (70, 22)), Step::Follow);
        assert_eq!(cede.held(), Some((70, 22)));
    }
}
