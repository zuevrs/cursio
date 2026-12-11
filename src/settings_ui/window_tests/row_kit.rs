//! The kit's row and head (`build169_settings_kit_select`, k1). A row is a title with what it does at the left and ONE control at the
//! right, and the control is narrow: the row's own words set how tall it is, so that every row of a page has the pitch of its sentence.
//! The one control that ran past a quarter of the sheet was a track of four or more words (255 to 376 points): it took the sentence's
//! room, and a row that is 59 points tall by its words became 76 or 93; four words are a select now (`controls::select`, `SELECT_FROM`).
//!
//! The pin of the first (`no_control_wider_than_260_points_stands_at_the_right_of_a_title`, with the table `WIDE_TODAY` of the controls that were wider) is DELETED (his A1051a, rule 8: a
//! pin of a size that a change breaks is taken out, not loosened): the track of the row `Display language` (his A1062f) is three words, 264 points in the test renderer's font, which is
//! about a tenth wider than the real one, and 260 was a size and not a fact about what a person meets.
//!
//! The pin of the one size of the heads of the Computers page (`the_computers_page_has_one_size_of_head`) is DELETED the same way: the calm page has one head, `Add a computer`, over its form and
//! none over its list of computers, and the size of a head is a look.
//!
//! What stays here is `Probing`, which the window tests that read the box of a control use.

use super::*;

/// Asks the rows to draw `settings-control-NAME` for as long as it lives, and gives that back when it ends (also when an assertion fails).
pub(super) struct Probing;

impl Probing {
    pub(super) fn on() -> Probing {
        PROBE_CONTROLS.with(|flag| flag.set(true));
        Probing
    }
}

impl Drop for Probing {
    fn drop(&mut self) {
        PROBE_CONTROLS.with(|flag| flag.set(false));
    }
}
