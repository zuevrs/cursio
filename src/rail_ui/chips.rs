//! The facts under the head as chips (`design58_rail_modern_look`, way A): where the agent is, for how long, what its Thread runs on and, last, what the
//! session cost, each a quiet chip on ONE row (it was one line of words with a middle dot between them). Which chips stay when the card is narrow is
//! decided here, as a pure function of the words and the room, so that a test can say it: the effort of the model goes first, then the guess, the seat,
//! the computer and the folder, then the model itself; the age and the cost never go, and the cost is never cut.

use super::*;
use crate::rail::{Fact, FactsLine};

/// A letter of the chips' type (11 points, medium) is about this wide, in points; a chip is as wide as its letters and its two paddings.
pub(super) const LETTER: f32 = 5.8;
/// The padding of a chip at each side, in points.
pub(super) const PAD_X: f32 = 6.0;
/// Between two chips (`design::XS`).
pub(super) const GAP: f32 = design::XS;
/// The fewest letters of the model that are worth a chip: below that the model goes, and the age and the cost are what is left.
pub(super) const MODEL_LEAST: usize = 8;
/// What the model's effort is joined to its name by, in the line of facts (`deepseek-official \u{b7} high`).
const JOINT: &str = " \u{b7} ";

/// One chip: what it is, which says how it gives way, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    pub fact: Fact,
    pub text: String,
}

/// How wide a chip is that has this many letters.
pub(super) fn width_of(letters: usize) -> f32 {
    letters as f32 * LETTER + 2.0 * PAD_X
}

/// How wide a chip with these words is.
pub(super) fn width(text: &str) -> f32 {
    width_of(text.chars().count())
}

/// The model with no effort: what comes before the joint.
fn bare_model(text: &str) -> &str {
    text.split(JOINT).next().unwrap_or(text)
}

/// What the row needs for these chips: each chip whole, the gaps between them, and for the model `model` letters at the most (the row clips it).
fn need(chips: &[Chip], model: usize) -> f32 {
    let wide = |chip: &Chip| if chip.fact == Fact::Model { width_of(chip.text.chars().count().min(model)) } else { width(&chip.text) };
    chips.iter().map(wide).sum::<f32>() + GAP * chips.len().saturating_sub(1) as f32
}

/// The chips of `line` that stand in a row `room` points wide, in the order of the line, the cost last.
///
/// 1. Every part of the line is a chip, whole.
/// 2. Where they do not fit, the model loses its effort (`deepseek-official \u{b7} high` is `deepseek-official`).
/// 3. Then the chips go one at a time until they fit: what the card guessed from the screen, the seat, the computer, the folder.
/// 4. The age and the cost are never taken. What is left, the model whole and the age and the cost, is the row; where even that does not fit the model
///    is clipped by the row (it is the one chip that may shrink), and where it would keep fewer than `MODEL_LEAST` letters it goes.
pub(super) fn plan(line: &FactsLine, room: f32) -> Vec<Chip> {
    let mut chips: Vec<Chip> = line.parts.iter().zip(&line.facts).map(|(text, fact)| Chip { fact: *fact, text: text.clone() }).collect();
    chips.extend(line.cost.iter().map(|cost| Chip { fact: Fact::Cost, text: cost.clone() }));
    let whole = usize::MAX;
    if need(&chips, whole) <= room {
        return chips;
    }
    for chip in chips.iter_mut().filter(|chip| chip.fact == Fact::Model) {
        chip.text = bare_model(&chip.text).to_string();
    }
    if need(&chips, whole) <= room {
        return chips;
    }
    for fact in [Fact::Guess, Fact::Seat, Fact::Machine, Fact::Folder] {
        chips.retain(|chip| chip.fact != fact);
        if need(&chips, whole) <= room {
            return chips;
        }
    }
    if need(&chips, MODEL_LEAST) > room {
        chips.retain(|chip| chip.fact != Fact::Model);
    }
    chips
}

/// The row of chips, as `plan` says them: one line of `rail::CHIPS`, the model the one chip that gives way, the cost with its tip and its name for the scripts.
pub(super) fn row(chips: &[Chip], theme: Theme) -> gpui_kit::Div {
    let ground = design::selected(&theme, Tone::Floating);
    let body = |chip: &Chip| {
        div()
            .h(px(rail::CHIPS as f32 - 2.0))
            .px(px(PAD_X))
            .flex()
            .items_center()
            .rounded(px(design::R_SMALL))
            .bg(ground)
            .text_size(px(11.0))
            .line_height(px(rail::CHIPS as f32 - 2.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text_dim)
            .child(SharedString::from(chip.text.clone()))
    };
    let row = div().w_full().h(px(rail::CHIPS as f32)).flex_none().overflow_hidden().flex().items_center().gap(px(GAP));
    let row = chips.iter().enumerate().fold(row, |row, (ix, chip)| {
        // Each chip is named for its place in the row (`rail-card-chip-0` ...), so that a window test reads their order.
        let named = |chip: gpui_kit::Div| crate::probe::named(chip, move || format!("rail-card-chip-{ix}"));
        match chip.fact {
            // The one that gives way: it takes what is left and ends in an ellipsis.
            Fact::Model => row.child(named(body(chip).flex_shrink_1().min_w_0().truncate())),
            // The cost is last, is never cut and says what it is as its tip.
            Fact::Cost => row.child(crate::probe::named(
                body(chip).id("rail-card-facts-cost").flex_none().tooltip(widgets::tip("Session cost", None, None, theme)),
                || "rail-card-facts-cost".into(),
            )),
            _ => row.child(named(body(chip).flex_none())),
        }
    });
    crate::probe::named(row, || "rail-card-facts".into())
}
