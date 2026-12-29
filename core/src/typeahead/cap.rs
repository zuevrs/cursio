//! Where the key cap that names the key goes, in cells.
//!
//! Until a suggestion has been taken with a key, the grey text is followed by a small key cap with an arrow in it and the
//! word `accept`, drawn as the window draws keys elsewhere (a cap of its own tone, the faintest ink). The text is shorter
//! than the room, and a prompt on the right may stand in it, so what is drawn beside the text has to fit in the same room
//! or give way: the word goes first, and then the cap.

use super::words;

/// How many cells the cap is wide: the arrow, with half a cell of room on each side.
pub const CAP_CELLS: usize = 2;

/// Where the cap and the word are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    /// The first cell of the cap.
    pub col: usize,
    /// The first cell of the word, when all of it fits.
    pub word: Option<usize>,
}

impl Cap {
    /// The cell after the last that is drawn in.
    pub fn end(&self) -> usize {
        match self.word {
            Some(word) => word + words::ACCEPT.chars().count(),
            None => self.col + CAP_CELLS,
        }
    }
}

/// The cap for grey text that ends at cell `end`, where the free room ends at cell `limit`: two cells after the text, so
/// that it is not read as a part of it, then the word after a cell of its own. `None` when not even the cap fits.
pub fn place(end: usize, limit: usize) -> Option<Cap> {
    let col = end + 2;
    if col + CAP_CELLS > limit {
        return None;
    }
    let word = col + CAP_CELLS + 1;
    Some(Cap { col, word: (word + words::ACCEPT.chars().count() <= limit).then_some(word) })
}
