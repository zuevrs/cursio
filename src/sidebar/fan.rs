//! The marks of a tab in the list at the side, with no window in it: one card for each pane, standing in a line and overlapping, spread apart only while files are carried over them (nothing moves
//! under the pointer or the keys), so that any pane can be picked at once. The window draws them (`workspace/tab_fan.rs`); this is where
//! they stand and which panes they stand for.

use super::PaneMark;
use crate::mark::stack;

/// How big the card of a pane's mark is: a square of 22 points, the one that the row of 35 holds with air round it.
pub const MARK: f32 = 22.0;

/// How far each card stands from the one before it at rest: 15 points, so that 7 of its 22 lie under the card before it and every card shows more than a third of itself.
pub const REST_STEP: f32 = 15.0;

/// And while the fan is open, for files that are carried over the row: 25 points, three of air between two cards, so that a file can be put on any one of them.
pub const OPEN_STEP: f32 = 25.0;

/// The room between the cards and the title: the cards are a column of their own and the title begins after them, so it goes over by what the fan opens by (the column is as wide as
/// the cards lie, `width`) and never has a card over a letter of it.
pub const GAP: f32 = 10.0;

/// The place every card of a row's fan takes: a square of `MARK` that lies over the card before it, so it has the rim that the cards of a stack have.
pub fn card_place() -> crate::widgets::Place {
    crate::widgets::Place { w: MARK, h: MARK, corner: crate::design::Form::of_side(MARK).corner(), depth: 0, lifted: true, in_stack: true }
}

/// The distance between two neighbouring cards when the fan is `open` of the way (0 is at rest, 1 is spread).
pub fn step(open: f32) -> f32 {
    REST_STEP + (OPEN_STEP - REST_STEP) * open.clamp(0.0, 1.0)
}

/// Where the left edge of the card in `slot` (0 is the first) stands, from the left edge of the cards, when the fan is `open` of the way.
pub fn left(slot: usize, open: f32) -> f32 {
    step(open) * slot as f32
}

/// How wide the cards of `count` marks are all together when the fan is `open` of the way. No card has no width.
pub fn width(count: usize, open: f32) -> f32 {
    if count == 0 { 0.0 } else { MARK + step(open) * (count - 1) as f32 }
}

/// How wide the column of the marks is for a whole list, whose rows hold `panes` panes each: the widest pile that any row draws at rest, and never narrower than one card. The titles of
/// all the rows begin after it, so a tab of one pane and a stack have their titles and the lines under them in one column.
pub fn common_width(panes: impl IntoIterator<Item = usize>) -> f32 {
    panes.into_iter().map(|panes| width(cards(panes.max(1)), 0.0)).fold(MARK, f32::max)
}

/// How many cards a tab of `panes` panes is told by: one for each pane, up to what `tab_icon_count` says and what the list has room for (`stack::shown`); the panes that have no card are
/// said by the quiet `+N` after the title (`stack::more_words`).
pub fn cards(panes: usize) -> usize {
    stack::shown(stack::LIST, panes)
}

/// Which panes the cards stand for, as places in `marks`, in the order of the tab: the first `room` of them, except that the pane that speaks for the tab and the pane that has the
/// keyboard always have a card, so that what asks for the person is never behind a `+N`; the last card that nobody needs gives its place to each. Nothing moves among the cards that
/// stay: a pane keeps its order whatever the keyboard does.
pub fn shown(marks: &[PaneMark], room: usize) -> Vec<usize> {
    let room = room.max(1);
    if marks.len() <= room {
        return (0..marks.len()).collect();
    }
    let needed: Vec<usize> = marks.iter().enumerate().filter(|(_, mark)| mark.lead || mark.focused).map(|(at, _)| at).collect();
    let mut kept: Vec<usize> = (0..room).collect();
    for want in needed.iter().copied() {
        if kept.contains(&want) {
            continue;
        }
        if let Some(slot) = kept.iter().rposition(|at| !needed.contains(at)) {
            kept[slot] = want;
        }
    }
    kept.sort_unstable();
    kept
}

/// The pane that a key of the arrows brings the keyboard to, among the panes `panes` that have a card, in their order: the next one (`forward`) or the one before, starting from the pane
/// `from` that has it now (the first for a start that is none of them), and stopping at the end that it is at. None where no pane has a card.
pub fn stepped(panes: &[u32], from: Option<u32>, forward: bool) -> Option<u32> {
    let last = panes.len().checked_sub(1)?;
    let at = from.and_then(|pane| panes.iter().position(|shown| *shown == pane));
    let next = match (at, forward) {
        (Some(at), true) => (at + 1).min(last),
        (Some(at), false) => at.saturating_sub(1),
        (None, _) => 0,
    };
    panes.get(next).copied()
}
