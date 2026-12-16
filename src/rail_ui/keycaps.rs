//! The keys of a card as caps on the things they press (`design58_rail_modern_look`, way A): `R` in the reply field, `E` beside the button that marks it seen, the
//! number of each answer on its row and `Esc` at the foot once a key was pressed in the card. It was ONE line of words under the field (`r reply \u{b7} e
//! seen`); what each key does is now read where the thing is, and the line is gone. What a card answers to is the same as it was.

use super::*;
use crate::menu::Kind as MenuKind;

/// The key that puts the cursor in the reply field.
pub(super) const REPLY: &str = "R";
/// The key that marks what the agent did as seen.
pub(super) const SEEN: &str = "E";
/// The key that closes the card, and takes back an answer that is held.
pub(super) const ESC: &str = "Esc";
/// How many answers have a key of their own: the digits `1` to `9`.
pub(super) const DIGITS: usize = 9;
/// How much of the text's ink a cap's ground has over the ground it stands on: a step that is seen on a field, on a button and on a row alike.
pub(super) const CAP_SHARE: f32 = 0.12;

/// How the rows of the answers are keyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answers {
    /// The card offers no answers.
    None,
    /// Each row has its number, `1` to this many.
    Numbers(usize),
    /// A question that wants a letter: the first row is `Y` and the second `N`.
    YesNo,
}

/// The caps a card wears, from what is on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Caps {
    /// On the reply field: the key that puts the cursor in it. A card that asks for a choice has none (its answers are what the keys are for), unless the
    /// choice is a prompt for words.
    pub reply: Option<&'static str>,
    /// Beside the button that marks what the agent did as seen: only a card that is done or has failed has one.
    pub seen: Option<&'static str>,
    /// On the rows of the answers.
    pub answers: Answers,
    /// `Esc` at the foot: only once a key was pressed in the card, a card that a pointer opened has no keys yet.
    pub esc: bool,
}

/// The caps of `card`, `keyed` being whether a key was pressed in it.
pub(super) fn caps_of(card: &Card, keyed: bool) -> Caps {
    let (reply, answers) = match &card.menu {
        Some(menu) => match (menu.kind, menu.options.len()) {
            (MenuKind::Text | MenuKind::OfferedOrWords, many) => (Some(REPLY), Answers::Numbers(many.min(DIGITS))),
            (MenuKind::YesNo, _) => (None, Answers::YesNo),
            (_, many) => (None, Answers::Numbers(many.min(DIGITS))),
        },
        None => (Some(REPLY), Answers::None),
    };
    let seen = matches!(card.agent.look, Look::Done | Look::Error).then_some(SEEN);
    Caps { reply, seen, answers, esc: keyed }
}

/// The cap of the answer in row `ix` of a menu keyed like `answers`, when that row has one.
pub(super) fn answer_key(answers: Answers, ix: usize) -> Option<String> {
    match answers {
        Answers::None => None,
        Answers::Numbers(count) => (ix < count).then(|| (ix + 1).to_string()),
        Answers::YesNo => Some(if ix == 0 { "Y" } else { "N" }.to_string()),
    }
}

/// The ground of a cap that stands on `ground`: a step of the text's ink over it, so that the cap is seen on a field, on a button and on a row alike.
pub(super) fn cap_ground(ground: Hsla, theme: &Theme) -> Hsla {
    crate::theme::mix(ground, theme.text, CAP_SHARE)
}

/// A cap on a thing filled with `ground`: the key in the faint ink on `cap_ground`.
pub(super) fn cap(key: &str, ground: Hsla, theme: &Theme) -> gpui_kit::Div {
    crate::controls::key_cap_over(key.to_string(), theme.text_faint, cap_ground(ground, theme))
}
