//! How narrow a Thread is, said once (`build158_thread_narrow_rules`, from the study `research34`).
//!
//! The head, the bar and the foot of a Thread fold well down to 200 points (`slots`, `foot_row`), and below that nothing had a rule: the start
//! screen, the words in the field and the row over it each kept whatever room they happened to have, and at 140 points (the narrowest pane the layout
//! makes, `layout::MIN_PANE`) the door of the agent left the pane and the words of the field were cut in the middle of a letter. A part that has
//! to change for a narrow Thread asks `class` and nothing else: the numbers are here and in no other file, so that a Thread is never Small for the
//! field's words and Medium for its margin.
//!
//! The width is the Thread's own, as the last frame drew it (`Marks::pane_span`): the pane's body less the 12 points that a Thread keeps at each side,
//! which is the width that the pictures are named by (`golden_chat_footer_row_200` is a window of 250 points). It is not the window's: a window may
//! hold a rail, a list of tabs and other panes beside it.

use super::*;

/// The narrowest Thread that is `Wide`. MonoCode and Zeron keep 420 points for their chat, and from 420 the empty Thread's row over the field is one
/// line (the study's table, `tables.md` 4.1). A `Wide` Thread is as the Thread always was.
pub(super) const WIDE_FROM: f32 = 420.0;
/// The narrowest Thread that is `Medium` (`golden_chat_footer_row_300` is of this class and is right as it is). Under it the Thread says
/// less: the words of the field, the branch of the row over it.
pub(super) const MEDIUM_FROM: f32 = 280.0;
/// The narrowest Thread that is `Small`. The bar of the field is 160 points wide by itself (`slots`) and the column keeps about 48 points of
/// margins, so a Thread under this has no room to work: it gives up (a later item of the pack).
pub(super) const SMALL_FROM: f32 = 200.0;

/// How much room a Thread has, from the most to the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Class {
    /// Under 200 points: the Thread cannot work in it and gives up.
    Tiny,
    /// 200 to 279 points: the Thread works, with the fewest words.
    Small,
    /// 280 to 419 points: the Thread as it always was, with fewer words in the field.
    Medium,
    /// 420 points and over: the Thread as it always was.
    Wide,
}

/// The class of a Thread `width` points wide (design points: the width as the window measured it, taken through `scale::design`).
pub(super) fn class(width: f32) -> Class {
    if width >= WIDE_FROM {
        Class::Wide
    } else if width >= MEDIUM_FROM {
        Class::Medium
    } else if width >= SMALL_FROM {
        Class::Small
    } else {
        Class::Tiny
    }
}

impl ChatView {
    /// The class of this Thread in the last frame. A Thread that no frame has measured yet is `Wide`: it is drawn as it always was in the first
    /// frame, and narrows from the second (as the strip of `history_rail` does), so that a wide Thread never shows itself narrow for one frame.
    pub(super) fn narrow_class(&self) -> Class {
        self.rest.marks.pane_span().map_or(Class::Wide, |(left, right)| class(crate::scale::design(right - left)))
    }
}
