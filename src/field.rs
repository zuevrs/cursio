//! A line of text to type into: the palette's query, the search box. The
//! editing is `LineEdit`; `Field` is its view, wired to the platform's input
//! method so that any keyboard layout, dead keys and compositions work.

use crate::theme::Theme;
use gpui_kit::{
    App, Bounds, Context, Element, ElementId, ElementInputHandler, Entity, EventEmitter,
    FocusHandle, GlobalElementId, InspectorElementId, InteractiveElement, IntoElement,
    KeyDownEvent, Keystroke, LayoutId, ParentElement, Pixels, Render, SharedString, Style,
    Styled, UTF16Selection, Window, div, px, relative,
};
use std::ops::Range;

/// One line of text and the caret in it.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    /// Byte offset of the caret, always on a character boundary.
    caret: usize,
    /// The whole text is selected: what is typed or deleted next replaces it,
    /// and a move of the caret just ends the selection.
    selected: bool,
}

impl LineEdit {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn before(&self) -> &str {
        &self.text[..self.caret]
    }

    pub fn after(&self) -> &str {
        &self.text[self.caret..]
    }

    /// Replaces everything; the caret goes to the end.
    pub fn set(&mut self, text: &str) {
        self.text = clean(text);
        self.caret = self.text.len();
        self.selected = false;
    }

    pub fn select_all(&mut self) {
        self.selected = !self.text.is_empty();
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Removes the selected text, which is all of it.
    fn clear_selected(&mut self) -> bool {
        let had = !self.text.is_empty();
        self.text.clear();
        self.caret = 0;
        self.selected = false;
        had
    }

    /// Types at the caret. Line breaks and other control characters are not
    /// part of a single line.
    pub fn insert(&mut self, text: &str) -> bool {
        let text = clean(text);
        if text.is_empty() {
            return false;
        }
        if self.selected {
            self.clear_selected();
        }
        self.text.insert_str(self.caret, &text);
        self.caret += text.len();
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.selected {
            return self.clear_selected();
        }
        let Some(previous) = self.before().chars().next_back() else {
            return false;
        };
        let start = self.caret - previous.len_utf8();
        self.text.replace_range(start..self.caret, "");
        self.caret = start;
        true
    }

    pub fn delete(&mut self) -> bool {
        if self.selected {
            return self.clear_selected();
        }
        let Some(next) = self.after().chars().next() else {
            return false;
        };
        self.text
            .replace_range(self.caret..self.caret + next.len_utf8(), "");
        true
    }

    pub fn left(&mut self) {
        if self.selected {
            return self.home();
        }
        if let Some(previous) = self.before().chars().next_back() {
            self.caret -= previous.len_utf8();
        }
    }

    pub fn right(&mut self) {
        if self.selected {
            return self.end();
        }
        if let Some(next) = self.after().chars().next() {
            self.caret += next.len_utf8();
        }
    }

    pub fn home(&mut self) {
        self.selected = false;
        self.caret = 0;
    }

    pub fn end(&mut self) {
        self.selected = false;
        self.caret = self.text.len();
    }

    /// Where the word before the caret begins.
    fn word_start(&self) -> usize {
        let before = self.before();
        let trimmed = before.trim_end();
        match trimmed.rfind(char::is_whitespace) {
            Some(at) => at + trimmed[at..].chars().next().map_or(1, char::len_utf8),
            None => 0,
        }
    }

    /// Where the word after the caret ends.
    fn word_end(&self) -> usize {
        let after = self.after();
        let skipped = after.len() - after.trim_start().len();
        let rest = &after[skipped..];
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        self.caret + skipped + word
    }

    pub fn word_left(&mut self) {
        if self.selected {
            return self.home();
        }
        self.caret = self.word_start();
    }

    pub fn word_right(&mut self) {
        if self.selected {
            return self.end();
        }
        self.caret = self.word_end();
    }

    pub fn delete_word_back(&mut self) -> bool {
        if self.selected {
            return self.clear_selected();
        }
        let start = self.word_start();
        if start == self.caret {
            return false;
        }
        self.text.replace_range(start..self.caret, "");
        self.caret = start;
        true
    }

    pub fn delete_to_start(&mut self) -> bool {
        if self.selected {
            return self.clear_selected();
        }
        if self.caret == 0 {
            return false;
        }
        self.text.replace_range(..self.caret, "");
        self.caret = 0;
        true
    }

    pub fn delete_to_end(&mut self) -> bool {
        if self.selected {
            return self.clear_selected();
        }
        if self.caret == self.text.len() {
            return false;
        }
        self.text.truncate(self.caret);
        true
    }

    /// Applies a keystroke if it is an editing key. `Some(true)` means the
    /// text changed, `Some(false)` that only the caret moved or nothing could
    /// be done; `None` that this is not a key for editing.
    pub fn key(&mut self, keystroke: &Keystroke) -> Option<bool> {
        let m = &keystroke.modifiers;
        let key = keystroke.key.as_str();
        match (key, m.platform, m.alt, m.control, m.shift) {
            ("backspace", true, _, _, _) => Some(self.delete_to_start()),
            ("backspace", false, true, _, _) => Some(self.delete_word_back()),
            ("backspace", false, false, true, _) => Some(self.delete_word_back()),
            ("backspace", ..) => Some(self.backspace()),
            ("delete", ..) => Some(self.delete()),
            ("left", true, ..) => {
                self.home();
                Some(false)
            }
            ("right", true, ..) => {
                self.end();
                Some(false)
            }
            ("left", false, true, ..) => {
                self.word_left();
                Some(false)
            }
            ("right", false, true, ..) => {
                self.word_right();
                Some(false)
            }
            ("left", ..) => {
                self.left();
                Some(false)
            }
            ("right", ..) => {
                self.right();
                Some(false)
            }
            ("home", ..) => {
                self.home();
                Some(false)
            }
            ("end", ..) => {
                self.end();
                Some(false)
            }
            ("a", false, false, true, false) => {
                self.home();
                Some(false)
            }
            ("e", false, false, true, false) => {
                self.end();
                Some(false)
            }
            ("b", false, false, true, false) => {
                self.left();
                Some(false)
            }
            ("f", false, false, true, false) => {
                self.right();
                Some(false)
            }
            ("u", false, false, true, false) => Some(self.delete_to_start()),
            ("k", false, false, true, false) => Some(self.delete_to_end()),
            ("w", false, false, true, false) => Some(self.delete_word_back()),
            ("d", false, false, true, false) => Some(self.delete()),
            ("h", false, false, true, false) => Some(self.backspace()),
            _ => None,
        }
    }
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|ch| if ch == '\n' || ch == '\r' || ch == '\t' { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect()
}

pub enum FieldEvent {
    /// The text is different.
    Changed,
}

impl EventEmitter<FieldEvent> for Field {}

/// The view of a `LineEdit`. It takes the keys that edit; the rest (enter,
/// escape, the arrows up and down) bubble up to whoever holds the field.
pub struct Field {
    pub focus: FocusHandle,
    edit: LineEdit,
    placeholder: SharedString,
    theme: Theme,
    font_size: f32,
    /// Text an input method is composing and has not committed yet.
    marked: Option<String>,
}

impl Field {
    pub fn new(
        placeholder: impl Into<SharedString>,
        theme: Theme,
        font_size: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        Field {
            focus: cx.focus_handle(),
            edit: LineEdit::default(),
            placeholder: placeholder.into(),
            theme,
            font_size,
            marked: None,
        }
    }

    pub fn text(&self) -> &str {
        self.edit.text()
    }

    /// What the field says while it is empty.
    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// Empties the field, saying so to whoever listens.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if !self.edit.is_empty() {
            self.edit.set("");
            self.marked = None;
            cx.emit(FieldEvent::Changed);
        }
        cx.notify();
    }

    /// Puts text in before anyone is listening: no change is announced.
    pub fn preset(&mut self, text: &str) {
        self.edit.set(text);
        self.marked = None;
    }

    /// Selects the text, so that typing replaces it.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.edit.select_all();
        cx.notify();
    }

    /// Types text, as the input method would deliver it.
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.marked = None;
        if self.edit.insert(text) {
            cx.emit(FieldEvent::Changed);
        }
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        // While an input method composes, its keys are its own.
        if self.marked.is_some() {
            return;
        }
        let modifiers = &keystroke.modifiers;
        if modifiers.platform && !modifiers.control && !modifiers.alt && keystroke.key == "a" {
            self.edit.select_all();
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if modifiers.platform && !modifiers.control && !modifiers.alt && keystroke.key == "v" {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                if self.edit.insert(&text) {
                    cx.emit(FieldEvent::Changed);
                }
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        if let Some(changed) = self.edit.key(keystroke) {
            if changed {
                cx.emit(FieldEvent::Changed);
            }
            cx.notify();
            cx.stop_propagation();
        }
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // A field the keyboard is not in has no caret: the keys are for
        // something else (the rail's card, which answers with them).
        let focused = self.focus.is_focused(window);
        let size = px(self.font_size);
        let caret = div()
            .w(px(1.5))
            .h(px(self.font_size * 1.25))
            .flex_none()
            .rounded_full()
            .bg(if focused { theme.accent } else { gpui_kit::transparent_black() });
        let mut row = div()
            .relative()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(size)
            .text_color(theme.text)
            .key_context("Field")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down));

        if self.edit.is_empty() && self.marked.is_none() {
            row = row.child(caret).child(
                div()
                    .ml(px(1.0))
                    .text_color(theme.text_faint)
                    .child(self.placeholder.clone()),
            );
        } else if self.edit.is_selected() && self.marked.is_none() {
            row = row.child(
                div()
                    .rounded(px(3.0))
                    .bg(theme.accent.opacity(0.28))
                    .child(SharedString::from(self.edit.text().to_string())),
            );
        } else {
            row = row.child(SharedString::from(self.edit.before().to_string()));
            if let Some(marked) = &self.marked {
                row = row.child(
                    div()
                        .underline()
                        .child(SharedString::from(marked.clone())),
                );
            }
            row = row
                .child(caret)
                .child(SharedString::from(self.edit.after().to_string()));
        }
        row.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(InputRegion {
                    field: cx.entity(),
                    focus: self.focus.clone(),
                }),
        )
    }
}

/// Covers the field and tells the window that typing goes there.
struct InputRegion {
    field: Entity<Field>,
    focus: FocusHandle,
}

impl IntoElement for InputRegion {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for InputRegion {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.handle_input(
            &self.focus,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );
    }
}

impl gpui_kit::EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|text| 0..text.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.marked.take().is_some() {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_text(text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked = (!text.is_empty()).then(|| text.to_owned());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element_bounds: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // The candidate window of an input method appears under the caret.
        let before = self.edit.before();
        let width = if before.is_empty() {
            px(0.0)
        } else {
            let style = window.text_style();
            let run = style.to_run(before.len());
            window
                .text_system()
                .shape_line(
                    SharedString::from(before.to_string()),
                    px(self.font_size),
                    &[run],
                    None,
                )
                .width
        };
        Some(Bounds::new(
            gpui_kit::point(element_bounds.origin.x + width, element_bounds.origin.y),
            gpui_kit::size(px(1.0), element_bounds.size.height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _: gpui_kit::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> LineEdit {
        let mut edit = LineEdit::default();
        edit.insert(text);
        edit
    }

    #[test]
    fn typing_goes_at_the_caret() {
        let mut edit = typed("helo");
        edit.left();
        edit.insert("l");
        assert_eq!(edit.text(), "hello");
        assert_eq!(edit.before(), "hell");
        assert_eq!(edit.after(), "o");
    }

    #[test]
    fn characters_of_any_width_are_one_step() {
        let mut edit = typed("aпривет→");
        edit.left();
        assert_eq!(edit.after(), "→");
        edit.left();
        assert_eq!(edit.after(), "т→");
        assert!(edit.backspace());
        assert_eq!(edit.text(), "aпривт→");
        assert!(edit.delete());
        assert_eq!(edit.text(), "aприв→");
        assert!(edit.delete());
        assert_eq!(edit.text(), "aприв");
        assert!(!edit.delete());
    }

    #[test]
    fn words_are_taken_whole() {
        let mut edit = typed("split right  now");
        edit.word_left();
        assert_eq!(edit.after(), "now");
        edit.word_left();
        assert_eq!(edit.after(), "right  now");
        edit.word_right();
        assert_eq!(edit.before(), "split right");
        assert!(edit.delete_word_back());
        assert_eq!(edit.text(), "split   now");
        assert!(edit.delete_to_start());
        assert_eq!(edit.text(), "  now");
        edit.end();
        assert!(!edit.delete_to_end());
    }

    #[test]
    fn a_line_has_no_breaks() {
        let mut edit = LineEdit::default();
        edit.insert("a\nb\r\nc\td\u{7}");
        assert_eq!(edit.text(), "a b  c d");
        edit.set("x\ny");
        assert_eq!(edit.text(), "x y");
        assert_eq!(edit.after(), "");
    }

    #[test]
    fn selected_text_is_replaced_by_what_comes_next() {
        let mut edit = typed("old query");
        edit.select_all();
        assert!(edit.is_selected());
        assert!(edit.insert("new"));
        assert_eq!(edit.text(), "new");
        assert!(!edit.is_selected());

        // Deleting clears it all.
        edit.select_all();
        assert!(edit.backspace());
        assert!(edit.is_empty());

        // Moving the caret ends the selection where the arrow points.
        let mut edit = typed("abc");
        edit.select_all();
        edit.left();
        assert!(!edit.is_selected());
        assert_eq!(edit.after(), "abc");
        edit.select_all();
        edit.right();
        assert_eq!(edit.before(), "abc");

        // Nothing to select in an empty line, and setting text ends it.
        let mut edit = LineEdit::default();
        edit.select_all();
        assert!(!edit.is_selected());
        let mut edit = typed("x");
        edit.select_all();
        edit.set("y");
        assert!(!edit.is_selected());

        // Typing nothing leaves the selection alone.
        let mut edit = typed("keep");
        edit.select_all();
        assert!(!edit.insert("\u{7}"));
        assert_eq!(edit.text(), "keep");
        assert!(edit.is_selected());
    }

    #[test]
    fn keys_that_edit_are_recognised() {
        let mut edit = typed("abc");
        let press = |text: &str| Keystroke::parse(text).unwrap();
        assert_eq!(edit.key(&press("backspace")), Some(true));
        assert_eq!(edit.text(), "ab");
        assert_eq!(edit.key(&press("left")), Some(false));
        assert_eq!(edit.key(&press("ctrl-a")), Some(false));
        assert_eq!(edit.key(&press("delete")), Some(true));
        assert_eq!(edit.text(), "b");
        assert_eq!(edit.key(&press("enter")), None);
        assert_eq!(edit.key(&press("escape")), None);
        assert_eq!(edit.key(&press("cmd-t")), None);
        assert_eq!(edit.key(&press("down")), None);
    }
}
