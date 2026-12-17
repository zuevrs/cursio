//! The keys of a field that go by one letter take a whole letter. Backspace, Delete, Left and Right (and Control-H, D, B and F, which are the same keys) step by one `char` in the
//! editing library, so a family of emoji took five presses and two of them did nothing that could be seen (the joiner between two members is drawn as nothing), a flag left half of itself
//! drawn as a letter in a box, and a skin tone came off alone. Every Mac text field goes by whole letters. The key is let go on to the field's own handler in every case but one, so what the
//! field does with it (the undo's steps, the scroll, a selection that is taken) stays what it was: the letter is selected first where it is made of several chars, and Backspace and Delete
//! take what is selected as they always do. Left and Right put the caret where the letter ends, and the field does not move it again. Shift with Left or Right moves the end of a selection by
//! the field's own step, which stops inside a letter, so the key is sent again in the same turn of the window until the end stands between two letters. Where the letter is one char (every letter of
//! nearly every text, Russian included), where something is selected, or where an input method is making up a word, nothing here acts and the field's own key does all of it.
//!
//! A selection that the mouse drags is made whole when the button is let go. The library takes the offset of a drag from a place on the screen, where no key of ours stands in the way, so a press, a
//! drag or a Shift-click can end inside a letter that is drawn in several pieces (an accent that has a place of its own, a family of emoji where the font has no picture of the family). The press is
//! noted when it comes down on the element that holds the field, and when the button is let go, in that element or away from it, what is selected is widened to whole letters (`whole_selection`), once
//! the field has had the same event: an end inside a letter goes out to the edge of the letter that is away from the rest, and a caret inside one goes to where the letter begins. The pieces are
//! drawn as they were while the button is down.
//!
//! A double click goes by whole words in the same way. The editing library counts the letters of the Latin and the Cyrillic alphabets as the letters of a word and nothing else, so a double
//! click on a Greek, Hebrew, Arabic or Armenian word took one letter of it. The field's own click runs first and takes what it knows; the same press then widens that to the whole word
//! (`word_around`) where the letters on both sides are the letters of a script that puts spaces between its words, and leaves it alone everywhere else.

use gpui_kit::base::actions::{SelectLeft, SelectRight};
use gpui_kit::component::input::{Backspace, Delete, InputState, MoveLeft, MoveRight, TextareaState};
use gpui_kit::{Action, App, Entity, EntityId, EntityInputHandler as _, Global, InteractiveElement, MouseButton, MouseDownEvent, MouseUpEvent, Window};
use std::collections::HashSet;
use std::ops::Range;
use unicode_segmentation::GraphemeCursor;

/// The fields that a left button went down on and has not been let go of yet, by the id of the field's state. A press and its release are two events of the window, many frames apart, and the
/// view that draws the field makes its elements again in between, so what the press found cannot stay in a closure of the element.
#[derive(Default)]
struct Pressed(HashSet<EntityId>);

impl Global for Pressed {}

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
            /// The second press of a double click, when the field has taken the word at the pointer: the word is widened where the field's own click knew only a part of it.
            fn widen(state: &Entity<$state>, event: &MouseDownEvent, cx: &mut App) {
                if event.click_count != 2 {
                    return;
                }
                let (text, taken) = {
                    let field = state.read(cx);
                    (field.value(), field.selected_range())
                };
                if let Some(word) = word_around(&text, &taken) {
                    state.update(cx, |field, cx| field.set_selected_range(word, cx));
                }
            }
            /// The left button came down on the element that holds the field: the field's own handler has placed the caret or begun a drag, the press is noted for the release, and a double click is widened.
            fn pressed(state: &Entity<$state>, event: &MouseDownEvent, cx: &mut App) {
                cx.default_global::<Pressed>().0.insert(state.entity_id());
                widen(state, event, cx);
            }
            /// The left button was let go, in the element that holds the field or away from it. Where the press was on this element, what the mouse selected is made whole once the field has had the same
            /// event (its own handler of a button let go runs first, and the auto-scroll of a drag is stopped by then).
            fn let_go(state: &Entity<$state>, window: &mut Window, cx: &mut App) {
                if !cx.default_global::<Pressed>().0.remove(&state.entity_id()) {
                    return;
                }
                let state = state.clone();
                window.defer(cx, move |window, cx| {
                    if state.update(cx, |field, cx| field.marked_text_range(window, cx)).is_some() {
                        return;
                    }
                    let (text, selected) = {
                        let field = state.read(cx);
                        (field.value(), field.selected_range())
                    };
                    if let Some(whole) = whole_selection(&text, &selected) {
                        state.update(cx, |field, cx| field.set_selected_range(whole, cx));
                    }
                });
            }
            /// The key that moves an end of the selection (Shift with Left or Right): the field's own key runs after this one and goes by one `char`, so it may stop inside a letter. Once it has run, and the end
            /// that it moved stands inside a letter, the same key is sent again in this turn of the window, until the end stands between two letters. A key that moved nothing is not sent again, so a field
            /// that holds the end where it is (a folded place, a word being made up) is never asked for ever.
            fn extend(state: &Entity<$state>, key: Box<dyn Action>, window: &mut Window, cx: &mut App) {
                if state.update(cx, |field, cx| field.marked_text_range(window, cx)).is_some() {
                    return;
                }
                let before = state.read(cx).cursor();
                let state = state.clone();
                window.defer(cx, move |window, cx| {
                    let (text, end) = {
                        let field = state.read(cx);
                        (field.value(), field.cursor())
                    };
                    if end != before && inside_a_letter(&text, end) {
                        window.dispatch_action(key, cx);
                    }
                });
            }
            let (back, forward, left, right, select_left, select_right, down) = (state.clone(), state.clone(), state.clone(), state.clone(), state.clone(), state.clone(), state.clone());
            let (up, up_away) = (state.clone(), state.clone());
            element
                .capture_action(move |_: &Backspace, window, cx| take(&back, true, window, cx))
                .capture_action(move |_: &Delete, window, cx| take(&forward, false, window, cx))
                .capture_action(move |_: &MoveLeft, window, cx| step(&left, true, window, cx))
                .capture_action(move |_: &MoveRight, window, cx| step(&right, false, window, cx))
                .capture_action(move |key: &SelectLeft, window, cx| extend(&select_left, key.boxed_clone(), window, cx))
                .capture_action(move |key: &SelectRight, window, cx| extend(&select_right, key.boxed_clone(), window, cx))
                // The bubbling phase runs the field's own handler, which is deeper in the element tree, first.
                .on_mouse_down(MouseButton::Left, move |event, _, cx| pressed(&down, event, cx))
                // A button let go over the element is heard in the capturing phase here, and one let go away from it by the second; either way the work is deferred past the field's own handler.
                .capture_any_mouse_up(move |event: &MouseUpEvent, window, cx| {
                    if event.button == MouseButton::Left {
                        let_go(&up, window, cx);
                    }
                })
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| let_go(&up_away, window, cx))
        }
    };
}

whole_letters_for!(of_text_area, TextareaState);
whole_letters_for!(of_line, InputState);

/// Where the cluster that ends at byte `at` of `text` begins: the place that Backspace and Left go back to, `0` at the start of the text. A place inside a cluster goes back to where that cluster
/// begins, and one inside a char to the char before it. It reads the cluster and no more of the text (a flag looks back to the start of its run of flag letters, a family to its first member), so a
/// key in a text of twenty megabytes costs what one in a short text costs.
pub(crate) fn edge_before(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    if at == 0 {
        return 0;
    }
    GraphemeCursor::new(at, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or_else(|| text[..at].char_indices().next_back().map_or(0, |(start, _)| start))
}

/// Where the cluster that begins at byte `at` of `text` ends: the place that Delete and Right go on to, the end of the text at its end. A place inside a cluster goes on to where that cluster ends,
/// and one inside a char to the char after it. Where it cannot tell, it is one char on, so a key never stands still.
pub(crate) fn edge_after(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    if at == text.len() {
        return at;
    }
    GraphemeCursor::new(at, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or_else(|| at + text[at..].chars().next().map_or(0, char::len_utf8))
}

/// Whether byte `at` of `text` stands between the chars of one letter (a family, a flag, an emoji and its skin tone, a letter and its accent), where a caret or an end of a selection is never drawn.
/// The start and the end of the text are between letters, and a place that is no char boundary is inside one.
fn inside_a_letter(text: &str, at: usize) -> bool {
    if at == 0 || at >= text.len() {
        return false;
    }
    if !text.is_char_boundary(at) {
        return true;
    }
    GraphemeCursor::new(at, text.len(), true).is_boundary(text, 0).is_ok_and(|boundary| !boundary)
}

/// The letter next to the caret at byte `caret` of `text`, behind it (`back`) or in front of it, when it is made of more than one char: the bytes that it takes. A family of emoji, a flag, an emoji
/// with a skin tone and a letter with an accent of its own are such letters, and a key that goes by one `char` takes a part of each and leaves the rest. `None` when the letter is one char, which that
/// key takes whole already, and where there is no letter on that side.
fn whole_letter(text: &str, caret: usize, back: bool) -> Option<Range<usize>> {
    let letter = if back { edge_before(text, caret)..caret } else { caret..edge_after(text, caret) };
    text.get(letter.clone())?.chars().nth(1).is_some().then_some(letter)
}

/// A char of a word: a letter or a digit of a script that puts spaces between its words, an underscore, a mark that sits on a letter (what the editing library knows of Latin accents, and the
/// joiners that Persian and the scripts of India write inside a word). A letter of a script that runs on without spaces (Chinese, Japanese, Thai, Lao, Tibetan, Myanmar, Khmer) is not one: a
/// double click there takes the one letter that it took before, and not the whole line up to the next stop.
fn in_a_word(c: char) -> bool {
    let runs_on = matches!(
        c,
        '\u{0E00}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' | '\u{2E80}'..='\u{312F}' | '\u{31C0}'..='\u{9FFF}' | '\u{A000}'..='\u{A4CF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF66}'..='\u{FF9F}' | '\u{20000}'..='\u{3FFFF}'
    );
    (c == '_' || c.is_alphanumeric() || matches!(c, '\u{0300}'..='\u{036F}' | '\u{200C}' | '\u{200D}')) && !runs_on
}

/// The word that the field's own double click took (`taken`, bytes of `text`), widened to the whole run of letters that it stands in: `None` where it took no letter, where the word is no longer
/// than what was taken (every Latin and Cyrillic word, which the field knows), and where there is nothing taken. What the field took is never made smaller.
fn word_around(text: &str, taken: &Range<usize>) -> Option<Range<usize>> {
    if taken.is_empty() || !text.get(taken.start..)?.chars().next().is_some_and(in_a_word) {
        return None;
    }
    let start = text[..taken.start].char_indices().rev().take_while(|&(_, c)| in_a_word(c)).last().map_or(taken.start, |(at, _)| at);
    let end = taken.start + text[taken.start..].char_indices().find(|&(_, c)| !in_a_word(c)).map_or(text.len() - taken.start, |(at, _)| at);
    let word = start.min(taken.start)..end.max(taken.end);
    (word != *taken).then_some(word)
}

/// What the mouse selected (`selected`, bytes of `text`), made of whole letters: `None` where each end stands between two letters already. An end that stands inside a letter goes out to the edge
/// of that letter which is away from the rest of the selection, so that a letter is taken whole and none is left in half; a caret (nothing selected) that stands inside a letter goes to where
/// that letter begins, which is the edge that a place inside a letter is nearest to, since the library takes the offset of a click from the glyph that is closest to it.
fn whole_selection(text: &str, selected: &Range<usize>) -> Option<Range<usize>> {
    let whole = if selected.is_empty() {
        let at = if inside_a_letter(text, selected.start) { edge_before(text, selected.start) } else { selected.start };
        at..at
    } else {
        let start = if inside_a_letter(text, selected.start) { edge_before(text, selected.start) } else { selected.start };
        let end = if inside_a_letter(text, selected.end) { edge_after(text, selected.end) } else { selected.end };
        start..end
    };
    (whole != *selected).then_some(whole)
}

#[cfg(test)]
mod every_field_tests;
#[cfg(test)]
mod whole_letter_tests;
#[cfg(test)]
mod whole_word_tests;
#[cfg(test)]
mod whole_selection_tests;
