//! A line of text to type into: the palette's query, the search box. The
//! editing is the library's (`InputState`: the caret and a selection that
//! the mouse and Shift make, copy, cut and paste, undo, any keyboard layout,
//! dead keys and compositions); `Field` is what the rest of Cursio holds.
//! It keeps what is said, tells when that changes, and says where the
//! keyboard is.

use crate::theme::Theme;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use crate::scale::px;
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable as _, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window, div, };

pub enum FieldEvent {
    /// The text is different.
    Changed,
}

impl EventEmitter<FieldEvent> for Field {}

/// The view of a line of text. The keys that edit are the library's; the rest
/// (enter, escape, the arrows up and down, tab) are left to whoever holds the
/// field: the keymap does not give them to the editor (see `app::bind_keys`).
pub struct Field {
    /// Where the keyboard is when it is in the field.
    pub focus: FocusHandle,
    input: Entity<InputState>,
    /// What is said, as the last change left it, so that it can be read
    /// without a window and as a string slice.
    text: String,
    theme: Theme,
    font_size: f32,
    _changes: Subscription,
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
        let changes = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.changed(cx);
            }
        });
        Field {
            focus,
            input,
            text: String::new(),
            theme,
            font_size,
            _changes: changes,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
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

    /// Puts text in before anyone is listening: no change is announced.
    pub fn preset(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = clean(text);
        self.input
            .update(cx, |input, cx| input.set_value(text.clone(), window, cx));
        self.text = text;
        cx.notify();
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

impl Render for Field {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let size = px(self.font_size);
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
            .child(
                Input::new(&self.input)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .px_0()
                    .py_0()
                    .text_size(size),
            )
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
