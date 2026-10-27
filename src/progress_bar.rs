//! The picture of what a program says of its progress (`progress.rs`): one bar, two points high, along the foot of its pane's head, the way a
//! loading bar lies under a tab. It lies over the last two points of the head and takes no room, it says nothing in words (the words are the
//! percent that the rows of the rail and of the sidebar put beside how a tab stands), and a program that says nothing has none of it.

use crate::progress::{self, Shown, State};
use crate::theme::Theme;
use crate::{probe, widgets};
use crate::scale::px;
use gpui_kit::{Div, Hsla, ParentElement as _, Styled as _, div, relative};
use std::time::Duration;

/// What the bar is called to a script and to the tests: one for each pane.
pub fn name(pane: u32) -> String {
    format!("pane-progress-{pane}")
}

/// The colour of the bar: the accent for a program that goes on, `danger` for one that failed and `waiting` for one that is held up. It is a
/// fill, the colour of a shape; the words beside it (a row's percent) have the ink of their row and never one of these.
pub fn tone(state: State, theme: &Theme) -> Hsla {
    match state {
        // accent: transient — the bar of a program that reports, only while it does
        State::Normal | State::Indeterminate => theme.accent,
        State::Error => theme.danger,
        State::Paused | State::Remove => theme.waiting,
    }
}

/// The bar of a program that is `shown`, `since` its state began: from the start of the head as far as its number says, or the short segment
/// that stands in one of its seven places. Where motion is not wanted (`widgets::moves`) the segment keeps its first place.
pub fn bar(shown: Shown, since: Duration, pane: u32, theme: &Theme) -> Div {
    let step = if widgets::moves() { progress::step_at(since) } else { 0 };
    let (from, length) = progress::span(shown, step);
    probe::named(
        div().absolute().bottom_0().left(relative(from)).w(relative(length)).h(px(progress::THICK)).bg(tone(shown.state, theme)),
        move || name(pane),
    )
}
