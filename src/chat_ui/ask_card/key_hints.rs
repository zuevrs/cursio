//! The keys that the buttons of an ask say (`b2060`, N04). Escape, Return and Tab were always the card's, and no button said so. Now `Reject` and
//! `Skip` wear `Esc`, the button that sends wears `↵`, and so does the button of a permission that Return presses, each in the quiet cap of the
//! Thread's tips (`thread_card::key_hint`).
//!
//! A cap is drawn only where the key does what it says, while the keyboard is in the card or in its field (a key that is pressed elsewhere is
//! the message's). Escape is the card's `Skip`, and the `Reject` of a permission when the agent offers a refusal: both are `Act::Skip` and
//! `Act::Reject`, which `ask_act` answers by one and the same arm, so both buttons say it, always. Return sends what is picked or written, and
//! the button that sends says it, whether it can send or not (a button that cannot is dim, cap and all, so the row does not move when it can).
//! Return presses a button of a permission only once the keyboard has been used in the card (`permit_press`: a Return that was meant for the
//! field, pressed as the card came up, never lets a command run), so that cap is on the button that the keyboard's ring is round, and on none
//! before that: a cap that said Return before it did would make a press of it that does nothing. Shift and Return is the key of `Always allow`
//! wherever the ring is (`permit_always`, b3605), so that button says it under the same rule, and says plain Return instead where the ring is on it.

use super::*;

/// A key that a button of the foot says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Esc,
    Return,
    ShiftReturn,
}

impl Key {
    /// What the cap writes: the word of Escape, and the sign that the palette's footer writes Return with. Shift and Return is the Mac's two signs, and on a PC the key map's own words for
    /// the chord (`Shift+Enter`), as the palette's footer says its chords.
    pub(crate) fn cap(self) -> &'static str {
        match self {
            Key::Esc => tr!("Esc"),
            Key::Return => "\u{21b5}",
            Key::ShiftReturn => crate::keymap::live::chord_or("\u{21e7}\u{21b5}", "shift-enter"),
        }
    }

    /// What a script calls the cap: `chat-key-ask-ID-esc`. The name does not begin with the card's own (`chat-ask-ID-`), whose boxes are a family that does not
    /// overlap: a cap stands inside its button.
    fn slug(self) -> &'static str {
        match self {
            Key::Esc => "esc",
            Key::Return => "return",
            Key::ShiftReturn => "shift-return",
        }
    }
}

/// What a cap stands on: the button's own fill decides what the cap is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Under {
    /// The filled button, in the text's colour.
    Primary,
    /// The button that is a step lit over the card.
    Quiet,
    /// The button that is a word until it is pointed at.
    Ghost,
}

/// The key that the button of `act` says, in the card of `spec` at `draft`. `keyed` is whether the keyboard is in the card and has been used there (the
/// ring is drawn).
pub(crate) fn key_of(act: Act, spec: &Spec, draft: &Draft, keyed: bool) -> Option<Key> {
    match act {
        // The card that asks to sign in has no button that gives it up (its way out is Escape alone), so no button says it.
        Act::Skip => (!spec.sign_in).then_some(Key::Esc),
        Act::Reject => Some(Key::Esc),
        Act::Send => Some(Key::Return),
        // Return presses the button that the keyboard is on (`permit_press`), so it is that button that says it, and the others do not.
        Act::Allow => {
            let on = draft.cursor.and_then(|at| spec.permit_acts().get(at).copied());
            (keyed && on == Some(act)).then_some(Key::Return)
        }
        // `Always allow` has a key of its own wherever the ring is (`permit_always`), and says Return where the ring is on it, since that is what presses it then.
        Act::Always => {
            let on = draft.cursor.and_then(|at| spec.permit_acts().get(at).copied());
            keyed.then_some(if on == Some(act) { Key::Return } else { Key::ShiftReturn })
        }
        _ => None,
    }
}

/// How much room a cap takes on a button, at most: its own box and the gap before it, in points (`Esc` on `Reject` is the widest of the three that are one sign or a short word).
const CAP_ROOM: f32 = 44.0;
/// What each sign of a cap beyond the third adds to its room: the words of a PC's chord are longer than a Mac's two signs.
const CAP_SIGN: f32 = 6.5;

/// How much room a cap that writes `cap` takes on a button: `CAP_ROOM`, and a little more for each sign beyond three.
pub(super) fn room_for(cap: &str) -> f32 {
    CAP_ROOM + CAP_SIGN * cap.chars().count().saturating_sub(3) as f32
}

/// Whether the buttons of a permission may say their keys: the line of `across` points (none before a frame has measured it: they may) still holds the buttons with a
/// cap each, `always` being the label of `Always allow` where there is one and `others` the labels of Reject and Allow. The words of the buttons were chosen first, as they
/// always were; a card too narrow for the caps beside them has no caps and its buttons are the plain ones, in the line they were in.
pub(super) fn fit(always: Option<&str>, others: &[&str], across: Option<f32>) -> bool {
    let Some(across) = across else { return true };
    let always_room = if always.is_some() { room_for(Key::ShiftReturn.cap()) } else { 0.0 };
    always_words::in_one_line(always, others, across - CAP_ROOM * others.len() as f32 - always_room)
}

/// The ink and the fill of the cap of a button. A cap is words, so its ink is read at 4.5 to 1 on its fill (`legible_on`): the faintest grey of a dark look
/// does not reach it on a step lit of the card.
pub(crate) fn cap_colours(theme: Theme, under: Under) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    match under {
        // On the primary button the cap is filled with the step that the button's own pressed state is (`design::pressable`: towards the words where
        // they have a good deal to spare, away from them where they have not), and its ink is the button's own: whatever the button says is read on it.
        Under::Primary => {
            let primary = design::primary(&theme);
            (primary.ink, design::pressable(primary.fill, primary.ink).1)
        }
        // On the quiet button (a step lit, and three steps when it is pointed at and pressed) the cap is lit beyond those, and on a button that is a
        // word it is the step of a row's letter.
        Under::Quiet => faint_on(theme, lit(theme, SELECTED_STEP + PRESSED_STEP)),
        Under::Ghost => faint_on(theme, lit(theme, SELECTED_STEP)),
    }
}

/// The faint grey of a look on `fill`, moved towards the text only as far as it takes to read there, and the fill.
fn faint_on(theme: Theme, fill: gpui_kit::Hsla) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (legible_on(over(theme.text_faint, fill), fill, theme), fill)
}

/// How much of itself a cap keeps on a button that cannot be pressed now: the button is dimmed by the controls' own rule and the cap goes with it.
const OFF_OPACITY: f32 = 0.45;

/// The cap of `key` on a button of the card of ask `id`, for a script to find as `chat-key-ask-ID-esc` or `chat-key-ask-ID-return`.
pub(super) fn cap(key: Key, id: u64, under: Under, theme: Theme, off: bool) -> AnyElement {
    let (ink, fill) = cap_colours(theme, under);
    let cap = thread_card::key_hint(key.cap(), ink, fill).when(off, |cap| cap.opacity(OFF_OPACITY));
    named(cap, move || format!("chat-key-ask-{id}-{}", key.slug())).into_any_element()
}
