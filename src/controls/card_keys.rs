//! Who takes the keyboard when a card comes up by itself, and who a Return belongs to: ONE rule for every card that the program puts up while a person may be writing (the permission
//! of an agent, the question of a plugin, the question of ssh).
//!
//! A person typing in a field does not see a card come up. The keys that follow, and above all the Return that sends what was written, are meant for the field, and a card that took
//! them would be answered by them: a secret that is half a message, a question of an agent that is dropped with `Not now` and nobody the wiser. So:
//!
//! - A card does not take the keyboard from a field that has it and holds words. It takes it from a field with nothing in it, and from anywhere else when it must have it (a card that stands over
//!   the window: `Moment::Arrives { modal }`).
//! - A Return answers a card only once the keyboard was used in it (a key that is its own, a click), and never as a key that is held down: the repeat of a Return that began before the card did.
//! - A Tab, with no other key, is meant for the card wherever the keyboard is, and gives it the keyboard: that is no decision, so each card has its own listener for it (`tab_taken`).

use crate::keyboard_let_go;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Window};

/// Where the keyboard is while a card is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    /// In a field that holds words: the person is writing.
    Writing,
    /// In a field with nothing in it.
    EmptyField,
    /// Somewhere that is no field: a terminal, a list, nothing at all.
    Elsewhere,
    /// In the card, and whether a key of the card's own, or a click, has been used there since it came up.
    Card { used: bool },
}

/// A moment at which a card may take what happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// The card comes up. `modal` is for a card that stands over the window and has nowhere else to ask from, so that it takes a keyboard that is in no field.
    Arrives { modal: bool },
    /// A Return, and whether it is the repeat of a key that is held down.
    Return { held: bool },
}

/// Whether the card takes `moment` while the keyboard is `keyboard`; when it does not, it is whoever has the keyboard that takes it, and a Return that nobody takes answers nothing.
pub fn card_takes(keyboard: Keyboard, moment: Moment) -> bool {
    match (moment, keyboard) {
        (Moment::Arrives { .. }, Keyboard::Writing) => false,
        (Moment::Arrives { modal }, Keyboard::Elsewhere) => modal,
        (Moment::Arrives { .. }, Keyboard::EmptyField | Keyboard::Card { .. }) => true,
        (Moment::Return { held }, Keyboard::Card { used }) => used && !held,
        (Moment::Return { .. }, _) => false,
    }
}

/// Where the keyboard is in `window`, outside the card that is about to come up: in a field (the library knows the one that has it), and whether that field holds words. A window that
/// cannot be asked (`keyboard_let_go::can_be_asked`) has the keyboard nowhere.
pub fn keyboard_now(window: &mut Window, cx: &mut App) -> Keyboard {
    if !keyboard_let_go::can_be_asked(window, cx) {
        return Keyboard::Elsewhere;
    }
    match window.focused_input(cx) {
        Some(field) if field.value(cx).trim().is_empty() => Keyboard::EmptyField,
        Some(_) => Keyboard::Writing,
        None => Keyboard::Elsewhere,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_comes_up_leaves_a_field_that_holds_words_the_keyboard_and_takes_one_that_has_none() {
        for modal in [false, true] {
            let arrives = Moment::Arrives { modal };
            assert!(!card_takes(Keyboard::Writing, arrives), "words are being written: the keyboard stays (modal {modal})");
            assert!(card_takes(Keyboard::EmptyField, arrives), "nothing is written: the card has the keyboard (modal {modal})");
            assert!(card_takes(Keyboard::Card { used: false }, arrives), "a card that had the keyboard hands it to the next card (modal {modal})");
            assert!(card_takes(Keyboard::Card { used: true }, arrives), "used or not (modal {modal})");
        }
        assert!(!card_takes(Keyboard::Elsewhere, Moment::Arrives { modal: false }), "a card that docks beside a field leaves a keyboard that is elsewhere");
        assert!(card_takes(Keyboard::Elsewhere, Moment::Arrives { modal: true }), "a card over the window has nowhere else to ask from");
    }

    #[test]
    fn a_return_answers_a_card_only_once_the_card_was_used_and_never_as_a_repeat() {
        for held in [false, true] {
            let press = Moment::Return { held };
            for keyboard in [Keyboard::Writing, Keyboard::EmptyField, Keyboard::Elsewhere] {
                assert!(!card_takes(keyboard, press), "a Return with the keyboard in {keyboard:?} is that place's, held {held}");
            }
            assert!(!card_takes(Keyboard::Card { used: false }, press), "a card that was not used yet answers nothing, held {held}");
        }
        assert!(card_takes(Keyboard::Card { used: true }, Moment::Return { held: false }), "a used card is answered by a press");
        assert!(!card_takes(Keyboard::Card { used: true }, Moment::Return { held: true }), "and not by a key that is held down");
    }
}
