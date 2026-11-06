//! How narrow a Thread is, said once (`build158_thread_narrow_rules`, from the study `research34`).
//!
//! The head, the bar and the foot of a Thread fold well down to 200 points (`slots`, `foot_row`), and below that nothing had a rule: the start
//! screen, the words in the field and the row over it each kept whatever room they happened to have, and at 140 points (the narrowest pane the layout
//! makes, `layout::MIN_PANE`) the door of the agent left the pane and the words of the field were cut in the middle of a letter. A part that has
//! to change for a narrow Thread asks `class` and nothing else: the numbers are here and in no other file, so that a Thread is never Small for the
//! field's words and Medium for its margin.
//!
//! The width is the PANE's, the one the layout hands out (`MIN_PANE`) and the study's pictures are counted by (`golden_chat_footer_row_200` is a pane
//! of 226 points, `golden_chat_footer_row_300` one of 326). A Thread is `AROUND` narrower than its pane, and a part that only has the Thread's own
//! width, as the last frame drew it (`Marks::pane_span`), asks `class_of_thread`. It is never the window's: a window may hold a rail, a list of
//! tabs and other panes beside the pane.

use super::*;

/// The narrowest pane that is `Wide`. MonoCode and Zeron keep 420 points for their chat, and from 420 the empty Thread's row over the field is one
/// line (the study's table, `tables.md` 4.1). A `Wide` Thread is as the Thread always was.
pub(super) const WIDE_FROM: f32 = 420.0;
/// The narrowest pane that is `Medium` (`golden_chat_footer_row_300` is of this class and is right as it is). Under it the Thread says
/// less: the words of the field, the branch of the row over it.
pub(super) const MEDIUM_FROM: f32 = 280.0;
/// The narrowest pane that is `Small`. The bar of the field is 160 points wide by itself (`slots`) and the pane keeps 26 round the Thread
/// (`AROUND`), so a Thread in a pane under this has no room to work: it gives up (a later item of the pack).
pub(super) const SMALL_FROM: f32 = 200.0;
/// What a pane keeps round a Thread, in points: its border (1 at each side) and the 12 that its body keeps at each side of a Thread
/// (`pane_view`: `side`, 12 for a Thread and the terminal's own padding for a terminal).
pub(super) const AROUND: f32 = 26.0;

/// How much room a Thread has, from the most to the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Class {
    /// A pane under 200 points: the Thread cannot work in it and gives up.
    Tiny,
    /// A pane of 200 to 279 points: the Thread works, with the fewest words.
    Small,
    /// A pane of 280 to 419 points: the Thread as it always was, with fewer words in the field.
    Medium,
    /// A pane of 420 points and over: the Thread as it always was.
    Wide,
}

/// The class of a pane `width` points wide (design points: the width as the window measured it, taken through `scale::design`).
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

/// The class of the pane that holds a Thread `width` points wide: the pane is `AROUND` wider than the Thread that stands in it.
pub(super) fn class_of_thread(width: f32) -> Class {
    class(width + AROUND)
}

/// How far the column of a Thread stands from the edge of the Thread at each side, in points: the field, the rows of the list, what is over the field
/// and what hangs under it. `S4` (16) as it always stood where the Thread has room, and `S2` (8) in a Small pane, where 16 at each side is a fifth of the
/// 174 to 253 points that the Thread has and what the words, the code and the table of an answer need most. A Tiny Thread gives up and draws no column, so
/// its margin is of no use; it has the Small one, so that the class is the only thing that is asked.
pub(super) fn margin(class: Class) -> f32 {
    match class {
        Class::Wide | Class::Medium => S4,
        Class::Small | Class::Tiny => S2,
    }
}

/// What a part of the one-line row (`one_line`) is kept clear of the parts before it by, over the gap between them: the layout rounds a name's width up
/// to a whole point and the measure that the choice is made on is the text system's, so a part that fits by less than this is left out, never kept to have its
/// last letter cut by a fraction.
pub(super) const ONE_LINE_SAFETY: f32 = 1.0;

/// Which of the parts of the one line over the field of an empty Thread in a Small pane (`newroom::room_row`) stand in it, for a line `room` points wide
/// (b972). `widths` are the parts as they are drawn whole, in the order that they matter, the agent first, which is the one door in the row; `gap` is what
/// stands between two parts. The first part stands whatever its width: where the line is shorter than it the line cuts its name, for there is nothing that
/// it could give way to. Each of the others stands only where it fits whole beside the parts that stand before it, and where one does not it and every part
/// after it are left out, so that a part never stands where one that matters more is not there. A name is read whole or is not there: with the parts left to
/// shrink together a Thread of 174 points showed `a…` and `Claud…`, which said nothing. A wider line never has fewer of the parts than a narrower one (b996): when a
/// part that did not fit was left out and the next was tried, the place came in at some width and sent out the folder that a narrower line had kept.
pub(super) fn one_line(room: f32, gap: f32, widths: &[f32]) -> Vec<bool> {
    let mut used = 0.0;
    let mut out = false;
    widths
        .iter()
        .enumerate()
        .map(|(at, wide)| {
            let next = if at == 0 { *wide } else { used + gap + *wide };
            let kept = !out && (at == 0 || next + ONE_LINE_SAFETY <= room);
            if kept {
                used = next;
            } else {
                out = true;
            }
            kept
        })
        .collect()
}

/// Which of the parts of the row over the field stand in a Thread `thread` points wide, where that Thread is `Small` or narrower (`one_line` for the line that
/// the column leaves it: the Thread's width less the margin at each side). It is the one place that says it, for the row (`newroom::room_row`) and for the
/// test that walks the widths and holds that a wider Thread never has fewer of the parts than a narrower one (b996).
pub(super) fn row_parts(thread: f32, gap: f32, widths: &[f32]) -> Vec<bool> {
    one_line(thread - 2.0 * margin(class_of_thread(thread)), gap, widths)
}

impl ChatView {
    /// The margin of this Thread's column in the last frame (`margin` of `narrow_class`).
    pub(super) fn column_margin(&self) -> f32 {
        margin(self.narrow_class())
    }

    /// How wide this Thread was in the last frame, in points of the design; none before a frame has measured it.
    pub(super) fn thread_width(&self) -> Option<f32> {
        self.rest.marks.pane_span().map(|(left, right)| crate::scale::design(right - left))
    }

    /// The class of this Thread's pane in the last frame. A Thread that no frame has measured yet is `Wide`: it is drawn as it always was in the first
    /// frame, and narrows from the second (as the strip of `history_rail` does), so that a wide Thread never shows itself narrow for one frame.
    pub(super) fn narrow_class(&self) -> Class {
        self.thread_width().map_or(Class::Wide, class_of_thread)
    }
}
