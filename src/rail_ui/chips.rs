//! The facts under the head as ONE quiet line (`build_rail_card_inside_one_look`, his A992a): where the agent is, for how long, what its Thread runs on and, last, what the
//! session cost, in the quiet ink with a middle dot between them, the way `agent_row` says the same facts under the name of an agent in every other panel. They were four
//! chips of one weight (`design58_rail_modern_look`, way A): a chip is a box, a box is the look of something to press, and none of the four is pressed in the card (the cost
//! has a tip, nothing has a press), so a person could not tell what SAYS from what DOES. What is pressed stays a button (the foot, the arrows of the rows); what only says is words.
//! Which facts stand when the card is narrow is decided here, as a pure function of the words and the room, so that a test can say it: the effort of the model goes first, then
//! the guess, the seat, the computer and the folder; the age and the cost never go, the cost is never cut, and the model, the one fact that is cut, is cut at a word and never
//! in the middle of one.

use super::*;
use crate::rail::{Fact, FactsLine};

/// A letter of the line's type (`agent_row::PLACE_SIZE`, 11 points, regular) is about this wide, in points; a fact is as wide as its letters. The estimate is a little over
/// what the letters take, so that a line that fits by it fits.
pub(super) const LETTER: f32 = 5.8;
/// The room on each side of the dot between two facts (`design::XS`).
pub(super) const GAP: f32 = design::XS;
/// The width of the middle dot itself at that size, in points.
pub(super) const DOT: f32 = 3.0;
/// The fewest letters of the model that are worth a place in the line: below that the model goes, and the age and the cost are what is left.
pub(super) const MODEL_LEAST: usize = 8;
/// What the model's effort is joined to its name by, in the line of facts (`deepseek-official \u{b7} high`).
const JOINT: &str = " \u{b7} ";
/// Where a name may be cut: at a space or at a hyphen (`OpenCode Go/Qwen3.7 Plus`, `deepseek-official`).
const BREAKS: [char; 2] = [' ', '-'];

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

/// The model's name and its effort apart: what comes before the joint and what comes after it.
fn split(text: &str) -> (&str, Option<&str>) {
    match text.split_once(JOINT) {
        Some((name, effort)) => (name, Some(effort)),
        None => (text, None),
    }
}

/// The model with no effort: what comes before the joint.
pub(super) fn bare_model(text: &str) -> &str {
    split(text).0
}

/// The model's name taken back to its last whole word where it was cut in the middle of one. `chat_options::short` cuts a long name at 22 letters and ends it with an
/// ellipsis (`OpenCode Go/Qwen3.7 P…`), so a name that ends in one is taken back to the last space or hyphen before the cut and keeps its ellipsis (`OpenCode Go/Qwen3.7…`).
/// A name with no ellipsis was not cut and is given back whole, and a cut name with no break in it has no whole word to stop at and is given back as it is.
pub(super) fn whole_words(name: &str) -> String {
    match name.strip_suffix('\u{2026}') {
        Some(body) => match body.rfind(BREAKS) {
            Some(at) if at > 0 => format!("{}\u{2026}", body[..at].trim_end()),
            _ => name.to_string(),
        },
        None => name.to_string(),
    }
}

/// The name cut to `letters` letters at the most, at a word: the whole words that fit, then an ellipsis. None where fewer than `MODEL_LEAST` letters of whole words fit.
pub(super) fn fit_words(name: &str, letters: usize) -> Option<String> {
    if name.chars().count() <= letters {
        return Some(name.to_string());
    }
    let body = name.strip_suffix('\u{2026}').unwrap_or(name);
    // One letter of the room is the ellipsis's. The head ends at a whole grapheme (`graphemes::head`); it ends at a whole word where the next letter of the name is a break,
    // and else the cut goes back to the last break inside it.
    let head = crate::graphemes::head(body, letters.saturating_sub(1));
    let end = if body[head.len()..].starts_with(BREAKS) { head.len() } else { head.rfind(BREAKS)? };
    let kept = body[..end].trim_end();
    (kept.chars().count() >= MODEL_LEAST).then(|| format!("{kept}\u{2026}"))
}

/// What the line needs for these facts: each whole and the dot between every two.
fn need(parts: &[Part]) -> f32 {
    parts.iter().map(|part| width(&part.text)).sum::<f32>() + between() * parts.len().saturating_sub(1) as f32
}

/// The facts of `line` that stand in a line `room` points wide, in the order of the line, the cost last.
///
/// 1. Every part of the line is a fact, whole; the model is taken back to a whole word where it arrived cut in the middle of one (`whole_words`).
/// 2. Where they do not fit, the model loses its effort (`deepseek-official \u{b7} high` is `deepseek-official`).
/// 3. Then the facts go one at a time until they fit: what the card guessed from the screen, the seat, the computer, the folder.
/// 4. The age and the cost are never taken. What is left, the model and the age and the cost, is the line; where even that does not fit the model is cut at a word to what is
///    left of the room, and where it would keep fewer than `MODEL_LEAST` letters it goes.
pub(super) fn plan(line: &FactsLine, room: f32) -> Vec<Part> {
    let mut parts: Vec<Part> = line.parts.iter().zip(&line.facts).map(|(text, fact)| Part { fact: *fact, text: text.clone() }).collect();
    parts.extend(line.cost.iter().map(|cost| Part { fact: Fact::Cost, text: cost.clone() }));
    for part in parts.iter_mut().filter(|part| part.fact == Fact::Model) {
        let (name, effort) = split(&part.text);
        part.text = match effort {
            Some(effort) => format!("{}{JOINT}{effort}", whole_words(name)),
            None => whole_words(name),
        };
    }
    if need(&parts) <= room {
        return parts;
    }
    for part in parts.iter_mut().filter(|part| part.fact == Fact::Model) {
        part.text = bare_model(&part.text).to_string();
    }
    if need(&parts) <= room {
        return parts;
    }
    for fact in [Fact::Guess, Fact::Seat, Fact::Machine, Fact::Folder] {
        parts.retain(|part| part.fact != fact);
        if need(&parts) <= room {
            return parts;
        }
    }
    // What is left of the room once the others and the dot before the model are paid for.
    let others: Vec<Part> = parts.iter().filter(|part| part.fact != Fact::Model).cloned().collect();
    let left = room - need(&others) - if others.is_empty() { 0.0 } else { between() };
    let letters = (left / LETTER).floor().max(0.0) as usize;
    for part in parts.iter_mut().filter(|part| part.fact == Fact::Model) {
        if let Some(cut) = fit_words(&part.text, letters) {
            part.text = cut;
        }
    }
    parts.retain(|part| part.fact != Fact::Model || width(&part.text) <= left + 0.5);
    parts
}

/// The dot between two facts: the middle dot in the faintest ink, with `GAP` of room on each side.
fn dot(theme: &Theme) -> gpui_kit::Div {
    div().flex_none().px(px(GAP)).text_color(theme.text_faint).child("\u{b7}")
}

/// The line of facts, as `plan` says them: one line of `rail::FACTS` in the second size of the cards' second line (`agent_row::PLACE_SIZE`), `text_dim`, a dot between the facts,
/// the model the one fact that gives way, the cost with its tip and its name for the scripts. Each fact is named for its place in the line (`rail-card-fact-0` ...), so that a
/// window test reads their order.
pub(super) fn line(parts: &[Part], theme: Theme) -> gpui_kit::Div {
    let row = div()
        .w_full()
        .h(px(rail::FACTS as f32))
        .flex_none()
        .overflow_hidden()
        .flex()
        .items_center()
        .text_size(px(agent_row::PLACE_SIZE))
        .line_height(px(rail::FACTS as f32))
        .text_color(theme.text_dim);
    let row = parts.iter().enumerate().fold(row, |row, (ix, part)| {
        let row = if ix > 0 { row.child(dot(&theme)) } else { row };
        let words = || div().child(SharedString::from(part.text.clone()));
        let named = |piece: gpui_kit::Div| crate::probe::named(piece, move || format!("rail-card-fact-{ix}"));
        match part.fact {
            // The one that gives way: it takes what is left and ends in an ellipsis where the estimate of its width was short.
            Fact::Model => row.child(named(words().flex_shrink_1().min_w_0().truncate())),
            // The cost is last, is never cut and says what it is as its tip.
            Fact::Cost => row.child(crate::probe::named(
                words().id("rail-card-facts-cost").flex_none().tooltip(widgets::tip(tr!("Session cost"), None, None, theme)),
                || "rail-card-facts-cost".into(),
            )),
            _ => row.child(named(words().flex_none())),
        }
    });
    crate::probe::named(row, || "rail-card-facts".into())
}
