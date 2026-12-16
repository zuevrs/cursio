//! A line of text to type into: the palette's query, the search box. The
//! editing is the library's (`InputState`: the caret and a selection that
//! the mouse and Shift make, copy, cut and paste, undo, any keyboard layout,
//! dead keys and compositions); `Field` is what the rest of Cursio holds.
//! It keeps what is said, tells when that changes, and says where the
//! keyboard is.

use crate::whole_letters::WholeLetters as _;
use crate::theme::Theme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use gpui_kit::component::input::{Input, InputEvent, InputState, Paste};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AppContext as _, Context, Entity, EntityInputHandler as _, EventEmitter, FocusHandle, Focusable as _,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window, div, };

pub enum FieldEvent {
    /// The text is different.
    Changed,
}

impl EventEmitter<FieldEvent> for Field {}

/// What a list under the line does with the keys that it takes from the line (`list_keys`): it is told the key in the words of `controls::step` (`home`, `end`, `pageup`, `pagedown`) and says
/// whether it used the key up.
type ListKeys = Rc<dyn Fn(&'static str, &mut Window, &mut gpui_kit::App) -> bool>;

/// The view of a line of text. The keys that edit are the library's; the rest
/// (enter, escape, the arrows up and down, tab) are left to whoever holds the
/// field: the keymap does not give them to the editor (see `app::bind_keys`).
pub struct Field {
    /// Where the keyboard is when it is in the field.
    pub focus: FocusHandle,
    input: Entity<InputState>,
    /// Whether the line hides what it holds (`secret`): a paste of it keeps every letter and loses only its line breaks (`pasted`).
    secret: bool,
    /// What is said, as the last change left it, so that it can be read
    /// without a window and as a string slice.
    text: String,
    theme: Theme,
    font_size: f32,
    /// The rest of the word that is being typed, drawn dimmed after the caret while the caret stands at the end of the text (`set_ghost`); Right takes it (`take_ghost`).
    ghost: Option<SharedString>,
    /// Whether letters were marked in the line when it last told of a step. Shared with the listener of the keys (`_keys`), which asks the line nothing while it is false.
    composing: Rc<Cell<bool>>,
    /// The list that stands under the line, where it has one (`list_keys`). Shared with the listener of the keys (`_keys`).
    list_keys: Rc<RefCell<Option<ListKeys>>>,
    _changes: Subscription,
    /// The line is drawn again when the caret moves, so that the dimmed rest goes where the caret is anywhere but at the end of the text.
    _caret: Subscription,
    /// The keys are heard before they are dealt with, so that letters that an input method let go of with no change told are read first (`settle`).
    _keys: Subscription,
}

impl Field {
    pub fn new(
        placeholder: impl Into<SharedString>,
        theme: Theme,
        font_size: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Field::made(placeholder.into(), false, theme, font_size, window, cx)
    }

    /// A line for a secret (a passphrase, a password): it shows a dot for each letter, and what is in it is kept out of the clipboard (the library's
    /// masked input: Copy and Cut do nothing in it).
    pub fn secret(
        placeholder: impl Into<SharedString>,
        theme: Theme,
        font_size: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Field::made(placeholder.into(), true, theme, font_size, window, cx)
    }

    fn made(placeholder: SharedString, masked: bool, theme: Theme, font_size: f32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked));
        let focus = input.focus_handle(cx);
        // A line that loses the keyboard in the middle of a composition keeps the letters that were marked (the library does not tell of that as a change), so what is said is read again then too.
        let changes = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change | InputEvent::Blur) {
                this.changed(cx);
            }
        });
        // Whether letters were marked in the line when it last told of a step: every step of a composition draws the line again, and the end of one that the system lets go of does not.
        let composing = Rc::new(Cell::new(false));
        let caret = {
            let composing = composing.clone();
            cx.observe_in(&input, window, move |_, input, window, cx| {
                composing.set(input.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some());
                cx.notify();
            })
        };
        // A composition that the system lets go of (a switch of input source, a click away) tells nobody either: the line is read again when the next key comes (`settle`). Nothing is asked of
        // the line by a key while no composition was seen in it.
        let list_keys: Rc<RefCell<Option<ListKeys>>> = Rc::new(RefCell::new(None));
        let keys = {
            let (this, composing, list_keys, focus) = (cx.weak_entity(), composing.clone(), list_keys.clone(), focus.clone());
            cx.intercept_keystrokes(move |event, window, cx| {
                if composing.get() {
                    this.update(cx, |field, cx| field.settle(window, cx)).ok();
                    return;
                }
                // The line binds the chords of the start and the end of its text, which a list under it takes for its ends: they are asked for before the bindings are, as the palette does for Home and End.
                let taken = list_keys.borrow().clone();
                if let Some(take) = taken
                    && focus.is_focused(window)
                    && let Some(key) = crate::controls::list_key(&event.keystroke.key, &event.keystroke.modifiers)
                    && take(key, window, cx)
                {
                    cx.stop_propagation();
                }
            })
        };
        // A line that is let go while it has the keyboard is not left in the window as the place of it (`keyboard_let_go`): every line of text of the window is covered here.
        crate::keyboard_let_go::forget_when_let_go(window, cx, |field: &Field, window, _| field.focus.is_focused(window));
        Field {
            focus,
            input,
            secret: masked,
            text: String::new(),
            theme,
            font_size,
            ghost: None,
            composing,
            list_keys,
            _changes: changes,
            _caret: caret,
            _keys: keys,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// A list stands under the line and takes the keys that the line has no use for (`controls::list_key`): the chord of the start and the end of the text (Control and Home or End, Command and Up
    /// or Down on a Mac) for the ends of the list, and PageUp and PageDown for its pages. `take` is asked while the line has the keyboard, and the key is the list's when it says it used it up; with
    /// nothing in the list it says no, and the line has the key as it always had. Home and End stay the line's own.
    pub fn list_keys(&mut self, take: impl Fn(&'static str, &mut Window, &mut gpui_kit::App) -> bool + 'static) {
        *self.list_keys.borrow_mut() = Some(Rc::new(take));
    }

    /// What was said is read again; whoever listens is told if it is different.
    fn changed(&mut self, cx: &mut Context<Self>) {
        let now = self.input.read(cx).value();
        if now.as_ref() != self.text {
            self.text = now.to_string();
            cx.emit(FieldEvent::Changed);
        }
        cx.notify();
    }

    /// A composition that the system let go of (`unmarkText`: a switch of input source, a click away) leaves its letters in the line as the text they are, and the library tells nobody.
    /// The line is read again when a key comes after, before the key is dealt with, so that whoever holds the line has the letters when the key asks for them. Not while a composition goes
    /// on: its letters are not what the line says before a word is picked.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) || self.marked(window, cx) {
            return;
        }
        self.composing.set(false);
        if self.input.read(cx).value().as_ref() != self.text {
            self.changed(cx);
        }
    }

    /// Whether the input method has letters marked in the line: they are in it, and are not yet what it says.
    fn marked(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.input.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
    }

    /// What the field says while it is empty.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = placeholder.into();
        self.input
            .update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        cx.notify();
    }

    /// Empties the field, saying so to whoever listens.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text.is_empty() {
            self.input.update(cx, |input, cx| input.set_value("", window, cx));
            self.text.clear();
            cx.emit(FieldEvent::Changed);
        }
        cx.notify();
    }

    /// Empties the field so that Command Z brings the words back: for the Escape of a form, which is one press and not always meant. `clear` forgets what could be undone together with the
    /// words, which is right where a field is reused for something else.
    pub fn erase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text.is_empty() {
            self.input.update(cx, |input, cx| input.replace_all("", window, cx));
            self.changed(cx);
        }
        cx.notify();
    }

    /// Puts text in before anyone is listening: no change is announced.
    pub fn preset(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = clean(text);
        self.input
            .update(cx, |input, cx| input.set_value(text.clone(), window, cx));
        self.text = text;
        cx.notify();
    }

    /// A paste is a line (`pasted`): the library's own paste of a line takes out the line feed and leaves the carriage return of a Windows line end in the text, and it runs the lines of a page
    /// together into one word. Whether this key was this one's: words with no line break in them are the library's own paste, and a paste of nothing but breaks changes nothing.
    fn paste_line(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(words) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return false;
        };
        let line = pasted(&words, self.secret);
        if line == words {
            return false;
        }
        if !line.is_empty() {
            self.input.update(cx, |input, cx| input.replace(line, window, cx));
            self.changed(cx);
        }
        true
    }

    /// Where the caret stands, as a byte place in `text()` (the end of what is selected, when something is): what a reply that is put aside is brought back with (`restore`).
    pub fn caret(&self, cx: &gpui_kit::App) -> usize {
        self.input.read(cx).cursor().min(self.text.len())
    }

    /// Puts `text` back with the caret at the byte place `caret`, as it stood when the words were put aside: a place inside a letter is the edge before it. The change is told as any is, and
    /// what could be undone is forgotten with the words that were there, as `clear` has it. The keyboard is not taken: whoever holds the line decides where it is.
    pub fn restore(&mut self, text: &str, caret: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = clean(text);
        let caret = crate::graphemes::head_bytes(&text, caret.min(text.len())).len();
        self.input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.set_selected_range(caret..caret, cx);
        });
        self.changed(cx);
    }

    /// Selects the text, so that typing replaces it.
    pub fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.select_all(window, cx));
        cx.notify();
    }

    /// Types text, as the input method would deliver it: where the caret is,
    /// or over what is selected.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = clean(text);
        if !text.is_empty() {
            self.input
                .update(cx, |input, cx| input.replace(text, window, cx));
            self.changed(cx);
        }
        cx.notify();
    }

    /// Whether the caret stands at the end of the text with nothing selected: where what is typed goes on, and where the dimmed rest of a word is offered.
    pub fn caret_at_end(&self, cx: &gpui_kit::App) -> bool {
        let range = self.input.read(cx).selected_range();
        range.start == range.end && range.end >= self.text.len()
    }

    /// The rest of the word that is being typed is offered, dimmed, after the caret; `None` takes it away. Nothing is drawn while the caret is not at the end of the text.
    pub fn set_ghost(&mut self, tail: Option<String>, cx: &mut Context<Self>) {
        let tail = tail.filter(|tail| !tail.is_empty()).map(SharedString::from);
        if self.ghost != tail {
            self.ghost = tail;
            cx.notify();
        }
    }

    /// The rest of the word that is offered, where it is drawn and where it can be taken: with the caret at the end of the text, and while no letters are marked. Marked letters are in the
    /// line and not yet in its text, which the rest is drawn after, so it would lie over them.
    fn ghost_now(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<SharedString> {
        let tail = self.ghost.clone().filter(|_| self.caret_at_end(cx))?;
        (!self.marked(window, cx)).then_some(tail)
    }

    /// The offered rest of the word is typed, as if it had been by hand: the change is told as any is. True when there was one to take (the caret at the end of the text, nothing selected, no letters marked).
    pub fn take_ghost(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tail) = self.ghost_now(window, cx) else {
            return false;
        };
        self.ghost = None;
        self.input.update(cx, |input, cx| input.replace(tail, window, cx));
        self.changed(cx);
        true
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// The theme the field draws in, for a test that asks whether it was told of a new scheme (b304).
    #[cfg(test)]
    pub fn theme(&self) -> Theme {
        self.theme
    }
}

/// Line breaks and other control characters are not part of a single line.
fn clean(text: &str) -> String {
    text.chars()
        .map(|ch| if ch == '\n' || ch == '\r' || ch == '\t' { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect()
}

/// What a paste puts into a line: each run of line breaks (`\r\n`, `\n`, `\r`) is one space, and a break at either end of the words is none, because a copied line comes with its end. A secret has
/// none of its breaks and nothing in their place, as a space would be a letter of it. Words with no break in them come back as they were.
pub(crate) fn pasted(text: &str, secret: bool) -> String {
    let is_break = |ch: char| ch == '\r' || ch == '\n';
    if secret {
        return text.chars().filter(|ch| !is_break(*ch)).collect();
    }
    text.split(is_break).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let size = px(self.font_size);
        let ghost = self.ghost_now(window, cx);
        div()
            .relative()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .w_full()
            .h(px(self.font_size * 1.6))
            .text_size(size)
            .text_color(theme.text)
            .key_context("Field")
            // The paste of a line with breaks in it is made one line before the library's own paste would keep what it leaves (`paste_line`).
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.paste_line(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Backspace, Delete, Left and Right take a whole letter where it is made of several chars (`whole_letters`).
            .whole_letters_of_line(&self.input)
            .child(
                Input::new(&self.input)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .px_0()
                    .py_0()
                    .text_size(size),
            )
            // The rest of a word that is offered: the typed text over again, unseen, so that the rest stands exactly where the caret is, and then the rest in the faint ink.
            .when_some(ghost, |line, tail| {
                line.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .child(div().text_color(gpui_kit::transparent_black()).child(SharedString::from(self.text.clone())))
                        .child(div().text_color(theme.text_faint).child(tail)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn a_line_has_no_breaks() {
        assert_eq!(clean("a\nb\r\nc\td\u{7}"), "a b  c d");
        assert_eq!(clean("x\ny"), "x y");
        assert_eq!(clean("\u{7}"), "");
    }

    #[test]
    fn characters_of_any_width_are_kept() {
        assert_eq!(clean("aпривет→"), "aпривет→");
        assert_eq!(clean("日本語 text"), "日本語 text");
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;

#[cfg(all(test, feature = "offscreen"))]
mod composition_tests;

#[cfg(all(test, feature = "offscreen"))]
mod paste_tests;
#[cfg(all(test, feature = "offscreen"))]
mod restore_tests;
