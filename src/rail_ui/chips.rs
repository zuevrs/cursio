//! The place in the head's own line, after the name (it was a line of its own under the head, `build_rail_card_inside_one_look`, his A992a): where the agent is and for how long, in the quiet ink with a middle dot between the
//! facts, the way `agent_row` says the same facts under the name of an agent in every other panel. They were four chips of one weight (`design58_rail_modern_look`, way A): a chip
//! is a box, a box is the look of something to press, and none of them is pressed in the card, so a person could not tell what SAYS from what DOES. What is pressed stays a button
//! (the foot, the arrows of the rows); what only says is words. What the Thread runs on and what the session cost are not in this line (they stand in the details of the card,
//! `rail::details`): the card is about the project and the answer, and the line says which project and for how long.
//! Which facts stand when the card is narrow is decided here, as a pure function of the words and the room, so that a test can say it: what the card guessed from the screen goes
//! first, then the seat and the computer; the age never goes, and nor does the project, the folder, which is cut by the line itself at its end where it is long.

use super::*;
use crate::rail::{Fact, FactsLine};

/// A letter of the line's type (`agent_row::PLACE_SIZE`, 11 points, regular) is about this wide, in points; a fact is as wide as its letters. The estimate is a little over
/// what the letters take, so that a line that fits by it fits.
pub(super) const LETTER: f32 = 5.8;
/// The room on each side of the dot between two facts (`design::XS`).
pub(super) const GAP: f32 = design::XS;
/// The width of the middle dot itself at that size, in points.
pub(super) const DOT: f32 = 3.0;

/// One fact of the line: what it is, which says how it gives way, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub fact: Fact,
    pub text: String,
}

/// How wide a fact that has this many letters is.
pub(super) fn width_of(letters: usize) -> f32 {
    letters as f32 * LETTER
}

/// How wide a fact with these words is.
pub(super) fn width(text: &str) -> f32 {
    width_of(text.chars().count())
}

/// What stands between two facts: the dot and its room on both sides.
pub(super) fn between() -> f32 {
    DOT + 2.0 * GAP
}

/// What the line needs for these facts: each whole and the dot between every two.
fn need(parts: &[Part]) -> f32 {
    parts.iter().map(|part| width(&part.text)).sum::<f32>() + between() * parts.len().saturating_sub(1) as f32
}

/// The facts of `line` that stand in a line `room` points wide, in the order of the line.
///
/// 1. Every part of the line is a fact, whole.
/// 2. Where they do not fit, the facts go one at a time until they fit: what the card guessed from the screen, the seat, the computer.
/// 3. The folder and the age are never taken. A folder that is longer than the room it leaves is cut at its end by the line (`line`), with an ellipsis: the project is what the card
///    is about, and half of its name says more than none.
pub(super) fn plan(line: &FactsLine, room: f32) -> Vec<Part> {
    let mut parts: Vec<Part> = line.parts.iter().zip(&line.facts).map(|(text, fact)| Part { fact: *fact, text: text.clone() }).collect();
    for fact in [Fact::Guess, Fact::Seat, Fact::Machine] {
        if need(&parts) <= room {
            break;
        }
        parts.retain(|part| part.fact != fact);
    }
    parts
}

/// The dot between two facts: the middle dot in the faintest ink, with `GAP` of room on each side.
fn dot(theme: &Theme) -> gpui_kit::Div {
    div().flex_none().px(px(GAP)).text_color(theme.text_faint).child("\u{b7}")
}

/// The facts of the head, as `plan` says them, in the head's own line after the name: a middle dot that parts them from the name, then the facts in the second size of the cards' second line
/// (`agent_row::PLACE_SIZE`), `text_dim`, a dot between each two, the folder the one fact that gives way (it takes what is left and ends in an ellipsis). The run takes the room it needs and
/// gives way to the name and to what stands at the end of the line, so the line is never taller or wider than it was. Each fact is named for its place in the run (`rail-card-fact-0` ...), so
/// that a window test reads their order.
pub(super) fn line(parts: &[Part], theme: Theme) -> gpui_kit::Div {
    let row = div()
        .flex_shrink_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .text_size(px(agent_row::PLACE_SIZE))
        .line_height(px(rail::FACTS as f32))
        .text_color(theme.text_dim)
        .child(dot(&theme));
    let row = parts.iter().enumerate().fold(row, |row, (ix, part)| {
        let row = if ix > 0 { row.child(dot(&theme)) } else { row };
        let words = || div().child(SharedString::from(part.text.clone()));
        let named = |piece: gpui_kit::Div| crate::probe::named(piece, move || format!("rail-card-fact-{ix}"));
        match part.fact {
            Fact::Folder => row.child(named(words().flex_shrink_1().min_w_0().truncate())),
            _ => row.child(named(words().flex_none())),
        }
    });
    crate::probe::named(row, || "rail-card-facts".into())
}
