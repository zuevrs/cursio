//! What the one quiet `Always allow` of a permission says on its button and in its tip. Where the window's own `Always allow` is the one (it is the window
//! that remembers a kind of call for the session) the button says what it will remember, in the few words that the card has for it: ``Always allow `cargo
//! test` this session``, `Always allow edits inside the project this session`; the tip then says what the button does not (how it is taken back). Where
//! those words would not fit with the other two buttons in the card's one line, the button says how long it lasts and nothing else, `Always allow this
//! session`, and the tip says what it covers; where not even that fits, or the card does not know its width yet, the button is the plain `Always allow` and the
//! tip says it all, as it always did. The agent's own `Always allow` has the agent's words for a tip, and is never given a label that it did not say.

use super::{Always, BUTTON_PAD, shell_words};
use crate::design::card as anatomy;
use crate::graphemes;
use unicode_segmentation::UnicodeSegmentation as _;

/// The words of the button where nothing is said of what it covers.
pub(super) const PLAIN: &str = tr_const!("Always allow");

/// The words of the button where what it covers does not fit beside the others but how long it lasts does: the window remembers the kind of call for the session, whatever the kind is.
pub(super) const SESSION: &str = tr_const!("Always allow this session");
/// `SESSION` for the ask of a shell command, where the buttons say what will happen (`shell_words`).
pub(super) const RUN_SESSION: &str = tr_const!("Always run this session");

/// How long the words of what is covered may be before they are cut (a program with a long name), in letters.
const MOST_COVERED: usize = 30;

/// How wide a letter of a button of the foot is at most, in points: the words are 12.5 points in the medium weight, and the ones that a command is
/// made of (a backquote, a hyphen, a capital) are wider than the middle of the alphabet. A few points too much gives the plain button a little
/// earlier than it was needed; too little would wrap `Always allow` under the others, which is what the layout does for a button that does not fit
/// in the line (`permit_buttons`) and is no harm either.
const LETTER: f32 = 6.6;

/// What the tip says when the label has said what is covered: the one thing that the label has not.
const TAKEN_BACK: &str = tr_const!("Press Allowing under the field to be asked again.");

/// The label and the tip of the button.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Words {
    pub label: String,
    pub tip: String,
}

/// The words of the button of `always`, in a card whose inside is `across` points wide (none before a frame has measured it), with the buttons
/// whose labels are `others` in its line.
pub(super) fn words(always: &Always, others: &[&str], across: Option<f32>) -> Words {
    words_as(false, always, others, across)
}

/// `words` for the ask of a shell command where `run` (`shell_words`): its buttons say what will happen, so the quiet one is `Always run`, and ``Always run `cargo test` this
/// session`` where it says what it covers. The room that the words have, what is cut and the tip are the same as for any other ask.
pub(super) fn words_as(run: bool, always: &Always, others: &[&str], across: Option<f32>) -> Words {
    let plain = Words { label: if run { tr!(shell_words::ALWAYS_RUN) } else { tr!(PLAIN) }.to_string(), tip: always.scope.clone() };
    let (Some(covers), Some(across)) = (always.covers.as_deref(), across) else {
        return plain;
    };
    let covers = cut_covered(covers);
    let label = if run { tr_f!("Always run {covers} this session", covers = covers) } else { tr_f!("Always allow {covers} this session", covers = covers) };
    if one_line(&label, others, across) {
        return Words { label, tip: tr!(TAKEN_BACK).to_string() };
    }
    // What it covers does not fit, and how long it lasts is the one thing that the plain button leaves to the tip: it is said on the button, and the tip says what it covers.
    let session = if run { tr!(RUN_SESSION) } else { tr!(SESSION) };
    if one_line(session, others, across) { Words { label: session.to_string(), tip: always.scope.clone() } } else { plain }
}

/// What a button of the foot with this label is wide, at most: its letters and the fill that goes beyond them at each side.
fn button_width(label: &str) -> f32 {
    label.graphemes(true).count() as f32 * LETTER + 2.0 * BUTTON_PAD
}

/// `covered` in at most `MOST_COVERED` letters: cut at a whole grapheme with a mark where, inside the backquotes that a command has so that they
/// are still two.
fn cut_covered(covered: &str) -> String {
    let (open, inner, close) = match covered.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')) {
        Some(inner) => ("`", inner, "`"),
        None => ("", covered, ""),
    };
    let head = graphemes::head(inner, MOST_COVERED);
    if head.len() == inner.len() { covered.to_string() } else { format!("{open}{head}\u{2026}{close}") }
}

/// Whether the three buttons are in one line of `across` points: the label, the others, and the `GAP` between each.
fn one_line(label: &str, others: &[&str], across: f32) -> bool {
    in_one_line(Some(label), others, across)
}

/// Whether the buttons are in one line of `across` points: the label of `Always allow` where the line has one, the others, and the `GAP` between each.
pub(super) fn in_one_line(always: Option<&str>, others: &[&str], across: f32) -> bool {
    let buttons = always.into_iter().chain(others.iter().copied()).collect::<Vec<_>>();
    let widths: f32 = buttons.iter().map(|label| button_width(label)).sum();
    widths + anatomy::GAP * buttons.len().saturating_sub(1) as f32 <= across
}
