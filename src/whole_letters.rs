//! The keys of a field that go by one letter take a whole letter. Backspace, Delete, Left and Right (and Control-H, D, B and F, which are the same keys) step by one `char` in the
//! editing library, so a family of emoji took five presses and two of them did nothing that could be seen (the joiner between two members is drawn as nothing), a flag left half of itself
//! drawn as a letter in a box, and a skin tone came off alone. Every Mac text field goes by whole letters. The key is let go on to the field's own handler in every case but one, so what the
//! field does with it (the undo's steps, the scroll, a selection that is taken) stays what it was: the letter is selected first where it is made of several chars, and Backspace and Delete
//! take what is selected as they always do. Left and Right put the caret where the letter ends, and the field does not move it again. Where the letter is one char (every letter of
//! nearly every text, Russian included), where something is selected, or where an input method is making up a word, nothing here acts and the field's own key does all of it.

use crate::graphemes::whole_letter;
use gpui_kit::component::input::{Backspace, Delete, InputState, MoveLeft, MoveRight, TextareaState};
use gpui_kit::{App, Entity, EntityInputHandler as _, InteractiveElement, Window};
use std::ops::Range;

/// `whole_letters_of` for a text area and `whole_letters_of_line` for a line of text: the element that holds the field, so that the keys of the field are taken before the field has them
/// (`capture_action`). A view that draws a field puts this in the chain of the element that holds it.
pub trait WholeLetters: InteractiveElement + Sized {
    /// The keys of the text area `state`, which stands in this element, go by whole letters.
    fn whole_letters_of(self, state: &Entity<TextareaState>) -> Self {
        of_text_area(self, state)
    }

    /// The keys of the line `state`, which stands in this element, go by whole letters.
    fn whole_letters_of_line(self, state: &Entity<InputState>) -> Self {
        of_line(self, state)
    }
}

impl<E: InteractiveElement> WholeLetters for E {}

macro_rules! whole_letters_for {
    ($name:ident, $state:ty) => {
        fn $name<E: InteractiveElement>(element: E, state: &Entity<$state>) -> E {
            /// The letter next to the caret that is made of several chars, when nothing is selected and no word is being made up by an input method.
            fn whole(state: &Entity<$state>, back: bool, window: &mut Window, cx: &mut App) -> Option<Range<usize>> {
                let (text, caret, selected) = {
                    let field = state.read(cx);
                    (field.value(), field.cursor(), field.selected_range())
                };
                if !selected.is_empty() || state.update(cx, |field, cx| field.marked_text_range(window, cx)).is_some() {
                    return None;
                }
                whole_letter(&text, caret, back)
            }
            /// The key that takes what is behind the caret or in front of it: the letter is selected, and the field's own key takes it.
            fn take(state: &Entity<$state>, back: bool, window: &mut Window, cx: &mut App) {
                if let Some(letter) = whole(state, back, window, cx) {
                    state.update(cx, |field, cx| field.set_selected_range(letter, cx));
                }
            }
            /// The key that moves the caret over the letter: it goes to the edge of the letter, and the field's own key is not asked to move it again.
            fn step(state: &Entity<$state>, back: bool, window: &mut Window, cx: &mut App) {
                if let Some(letter) = whole(state, back, window, cx) {
                    let edge = if back { letter.start } else { letter.end };
                    state.update(cx, |field, cx| field.set_selected_range(edge..edge, cx));
                    cx.stop_propagation();
                }
            }
            let (back, forward, left, right) = (state.clone(), state.clone(), state.clone(), state.clone());
            element
                .capture_action(move |_: &Backspace, window, cx| take(&back, true, window, cx))
                .capture_action(move |_: &Delete, window, cx| take(&forward, false, window, cx))
                .capture_action(move |_: &MoveLeft, window, cx| step(&left, true, window, cx))
                .capture_action(move |_: &MoveRight, window, cx| step(&right, false, window, cx))
        }
    };
}

whole_letters_for!(of_text_area, TextareaState);
whole_letters_for!(of_line, InputState);
