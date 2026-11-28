//! Tests only: the screen of a terminal that a test makes by hand, which fifteen files each wrote again for themselves.

use alacritty_terminal::grid::Dimensions;

/// A screen of `.0` columns and `.1` rows with no history of its own, for `Term::new`.
pub struct Size(pub usize, pub usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}
