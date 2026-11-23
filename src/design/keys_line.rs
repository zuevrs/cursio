//! The line of keys at the foot of a list that is chosen from, said once: `↑↓ choose · ↵ take · esc close`.
//!
//! Five lists said their keys in five ways: the completions under a terminal's cursor ("choose   take   esc close"), the `/` and `@` menu over a
//! Thread's field ("to choose · Enter or Tab to take it · Esc to leave it"), the files picked for the next message ("pick · add to prompt · esc
//! back"), the palette ("select") and the card of the rail ("reply · seen · close"), each in a size of its own and with a line above it or none.
//! This is the one table of what an act is called and the one line that says it. A key stands before its word, an act is parted from the next by a
//! point, and ONE word names an act wherever it is said: `choose` moves the pick, `take` takes what is picked, `reply` answers, `close` ends the
//! list. The line is 11 on 14 in the faint ink, with one hairline above it, 6 over and under its words and 12 at the sides.
//!
//! The palette draws its keys as caps (there a key is the thing being told) and the rail's card says them in a caption of its own size under the
//! field; both take their words from here.

use super::{HALF, MD, Tone, divider};
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{Div, FontFallbacks, ParentElement, Styled, div};

/// A key (or keys) and the word of the act it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub keys: &'static str,
    pub word: &'static str,
}

/// The size of the words of the line, and the height of one line of them.
pub const SIZE: f32 = 11.0;
pub const LINE: f32 = 14.0;
/// The room over and under the words, and at their sides (`design::HALF` and `design::MD`).
pub const PAD_Y: f32 = HALF;
pub const PAD_X: f32 = MD;
/// How tall the whole line stands: its hairline, and the words with their room.
pub const HEIGHT: f32 = 1.0 + PAD_Y * 2.0 + LINE;
/// What parts one act from the next: a point with a space on each side.
pub const SEPARATOR: &str = " \u{b7} ";

/// The keys themselves: the arrows, Enter, Enter or Tab, and Escape.
pub const UP_DOWN: &str = "\u{2191}\u{2193}";
pub const ENTER: &str = "\u{21b5}";
pub const ENTER_OR_TAB: &str = "\u{21b5} \u{21e5}";
pub const ESC: &str = "esc";

/// The acts, each with the one word that names it. `choose` moves the pick up and down; `take` takes what is picked (Enter, and Tab where Tab takes
/// it too); `close` ends a list that was over something and leaves what is under it as it was; `back` leaves a mode that took the place of
/// another view and goes to it.
pub const CHOOSE: Key = Key { keys: UP_DOWN, word: "choose" };
pub const TAKE: Key = Key { keys: ENTER, word: "take" };
pub const TAKE_WITH_TAB: Key = Key { keys: ENTER_OR_TAB, word: "take" };
pub const CLOSE: Key = Key { keys: ESC, word: "close" };
pub const BACK: Key = Key { keys: ESC, word: "back" };
/// What Enter does while files are picked for the next message: it is not `take`, it puts the file's name in the field.
pub const ADD_TO_PROMPT: Key = Key { keys: ENTER, word: "add to prompt" };
/// What Escape does on the rail's card: it takes back an answer that is held, and dismisses a send that failed (the card's other keys are caps on the things they press, `rail_ui/keycaps.rs`).
pub const TAKE_BACK: Key = Key { keys: ESC, word: "take it back" };
pub const DISMISS: Key = Key { keys: ESC, word: "dismiss" };

/// The keys of the completions under a terminal's cursor.
pub const COMPLETIONS: &[Key] = &[CHOOSE, TAKE, CLOSE];
/// The keys of the `/` and `@` menu over a Thread's field.
pub const OFFERS: &[Key] = &[CHOOSE, TAKE_WITH_TAB, CLOSE];
/// The keys of the file picking that stands over the tree of the Files panel.
pub const FILES: &[Key] = &[CHOOSE, ADD_TO_PROMPT, BACK];
/// The keys of the list of agents that something is to be sent to one of (its rows also take the digit that stands at their right).
pub const PICK: &[Key] = &[CHOOSE, TAKE, CLOSE];

/// The words of a line: each act as its key and its word, parted by a point.
pub fn words(acts: &[Key]) -> String {
    acts.iter().map(|act| format!("{} {}", act.keys, act.word)).collect::<Vec<_>>().join(SEPARATOR)
}

/// `element` with the families that this machine draws the signs of keys from as the fallbacks of its text (`os_fonts::key_sign_families`).
pub fn key_signs<E: Styled>(element: E) -> E {
    key_signs_from(element, crate::os_fonts::key_sign_families(crate::os_fonts::here()))
}

/// `key_signs` for the families it is given: none is the element as it was.
pub fn key_signs_from<E: Styled>(mut element: E, families: &[&str]) -> E {
    if !families.is_empty() {
        element.text_style().font_fallbacks = Some(FontFallbacks::from_fonts(families.iter().map(|family| (*family).to_string()).collect()));
    }
    element
}

/// The line at the foot of a list: one hairline over a row that is `SIZE` on `LINE` in the faint ink, with `PAD_Y` over and under it and `PAD_X` at the
/// sides. `row` puts into the row what it says: the words, and what stands at their right (the count of a list, a button).
pub fn foot(theme: &Theme, on: Tone, row: impl FnOnce(Div) -> Div) -> Div {
    let line = div()
        .flex_none()
        .w_full()
        .px(px(PAD_X))
        .py(px(PAD_Y))
        .flex()
        .items_center()
        .gap(px(PAD_X))
        .text_size(px(SIZE))
        .line_height(px(LINE))
        .text_color(theme.text_faint);
    div().flex_none().w_full().flex().flex_col().child(divider(theme, on)).child(row(key_signs(line)))
}

#[cfg(test)]
#[path = "keys_line_tests.rs"]
mod tests;
