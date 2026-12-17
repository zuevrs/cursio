//! The field of the message that a person puts together in a spoken conversation (`call_strip.rs`): one text area in the card of the strip, under its head.
//!
//! The words are the conversation's (`voice::turns::Message`: what was said, typed and pasted, in one text) and this only follows them. What the person does in the field (a letter, a paste, a
//! cut, the caret, letters that an input method has marked) is told at once as `CallPanelEvent::Edited`; what the conversation puts into the message (the last words of a talk) is written into the
//! field before the next frame, with the caret where the conversation says it is. Nothing here sends: Return and the Send button ask, and the conversation answers.
//!
//! The Thread's own field is another field with its own keyboard: the words in it, the files that wait with them and the messages that are queued are neither read nor touched here, and the
//! keys that its box takes (the paste of a picture, Escape, the history) are not heard from this one.

use super::{ask_card, thread_card, *};
use crate::call_panel::{CallPanelEvent, What};
use crate::design::Form;
use crate::theme::HOVER_STEP;
use crate::voice::turns::Phase;
use crate::whole_letters::WholeLetters as _;

/// The most lines that the field grows to before its words scroll inside it: as many as the field of a question has.
const MOST_LINES: usize = ask_card::FIELD_LINES;

/// The field, and what the conversation was last told of it.
pub(super) struct CallField {
    state: Entity<TextareaState>,
    /// The words of the field, the caret in them (bytes) and whether letters are marked, as the conversation was last told: nothing is told twice.
    told: (String, usize, bool),
    /// Whether the words may be changed now: a message whose conversation stands still is shown and not written in (it can still be selected and copied).
    open: bool,
    _changes: Subscription,
    _keys: Subscription,
}

impl CallField {
    pub(super) fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        let state = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, MOST_LINES).submit_on_enter(true).placeholder(tr!("Type your message\u{2026}")));
        // Every change of the field is read where it ends, once the field has had the whole of it: a step of an input method, a paste and a cut are each one change.
        let changes = cx.observe_in(&state, window, |this, _, window, cx| this.call_field_changed(window, cx));
        let keys = cx.subscribe_in(&state, window, |this, state, event: &InputEvent, window, cx| match event {
            // Return sends; Shift and Return begin another line. Where the settings send with Command and Return, Return begins a line and Command and Return sends, as in the Thread's field.
            InputEvent::PressEnter { shift: false, secondary } => {
                if !*secondary && this.send_choice().with == crate::config::SendWith::CommandReturn {
                    state.update(cx, |input, cx| input.replace("\n", window, cx));
                } else {
                    this.call_field_send(window, cx);
                }
            }
            // The keyboard left the field in the middle of a composition: the letters stay in it as they are, and are told as the words they are.
            InputEvent::Blur => this.call_field_changed(window, cx),
            _ => {}
        });
        CallField { state, told: (String::new(), 0, false), open: true, _changes: changes, _keys: keys }
    }

    /// The field, as the strip draws it: the words in a lit band, as the one row for words of a question stands on its card (`ask_card::other_row`), let out over the column by the padding of
    /// the band less the padding of the text area, so that the words begin where the words of the head do and the band is what marks the place to write.
    pub(super) fn element(&self, theme: Theme, cx: &mut Context<ChatView>) -> AnyElement {
        let state = &self.state;
        let words = div()
            .whole_letters_of(state)
            // A paste of files, and of words with hidden characters, is made of words here (`call_field_pastes`); the key is heard before the field has it.
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.call_field_pastes(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Escape leaves the field for the Thread's own, and is neither the stop of the agent nor the end of the conversation (`call_field_leaves`).
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.call_field_leaves(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The text area sets what it lets through from its own element at every frame, so a message that stands still is made read-only here and nowhere else.
            .child(
                Textarea::new(state)
                    .xsmall()
                    .appearance(false)
                    .bordered(false)
                    .readonly(!self.open)
                    .text_size(px(thread_card::FIGURE))
                    .line_height(px(ask_card::LINE_HEIGHT)),
            );
        // A press anywhere in the band, not only on a letter, puts the keyboard in the field.
        let focus = state.clone();
        let band = div()
            .id("call-field-band")
            .min_w_0()
            .mx(px(-ask_card::ROW_PAD))
            .px(px(ask_card::ROW_PAD - ask_card::FIELD_PAD))
            .py(px(ask_card::ROW_PAD))
            .shaped(Form::Chip)
            .bg(ask_card::lit(theme, HOVER_STEP))
            .cursor_text()
            .on_click(move |_, window, cx| focus.update(cx, |input, cx| input.focus(window, cx)))
            .child(words);
        crate::probe::named(band, || "call-field".to_string()).into_any_element()
    }
}

impl ChatView {
    /// What the field holds, told to the conversation when it is not what the conversation was last told.
    pub(super) fn call_field_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.call_field.as_mut() else { return };
        let state = field.state.clone();
        let (text, caret) = {
            let input = state.read(cx);
            (input.value(), input.cursor())
        };
        let composing = state.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some();
        if text.as_ref() == field.told.0.as_str() && caret == field.told.1 && composing == field.told.2 {
            return;
        }
        field.told = (text.to_string(), caret, composing);
        cx.emit(ChatEvent::Call(CallPanelEvent::Edited { text: text.to_string(), caret, composing }));
    }

    /// Return in the field, or a press on Send: what the field holds is told first, so that what goes is what the person sees, and then the conversation is asked to send it.
    pub(super) fn call_field_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.call_field_changed(window, cx);
        cx.emit(ChatEvent::Call(CallPanelEvent::Send));
    }

    /// The field follows the conversation before the strip is drawn: it is made when a message begins and taken away when the message is over, and what the conversation holds that the field does
    /// not (the last words of a talk, a message that came back) is written into it. What the person typed is never written over: the conversation was told it at once.
    pub(super) fn call_field_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { snapshot }) => snapshot.message.clone().map(|text| (text, snapshot.message_caret, snapshot.phase == Phase::Editing)),
            _ => None,
        };
        let Some((text, caret, open)) = held else {
            if self.call.is_none() {
                self.call_focus_pending = false;
            }
            if let Some(field) = self.call_field.take() {
                // The keyboard goes back to the Thread's field where nothing is written there: a Return that is still going down must not send words that the person has not looked at again.
                if gpui_kit::Focusable::focus_handle(&field.state, cx).is_focused(window) && !self.has_draft(cx) {
                    window.focus(&self.focus, cx);
                }
            }
            return;
        };
        if self.call_field.is_none() {
            self.call_field = Some(CallField::new(window, cx));
        }
        let Some(field) = self.call_field.as_mut() else { return };
        let state = field.state.clone();
        field.open = open;
        let shown = state.read(cx).value();
        if shown.as_ref() != text.as_str() && shown.as_ref() == field.told.0.as_str() {
            state.update(cx, |input, cx| {
                input.set_value(text.clone(), window, cx);
                input.set_selected_range(caret..caret, cx);
            });
            field.told = (text, caret, false);
        }
        // An input method that let go of its letters without a word is read again: the conversation holds the words of a composition back until it is over.
        let marked = field.told.2;
        if open && std::mem::take(&mut self.call_focus_pending) {
            state.update(cx, |input, cx| input.focus(window, cx));
        }
        if marked {
            self.call_field_changed(window, cx);
        }
    }

    /// Whether the keyboard is in the field.
    pub(super) fn call_field_has_the_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.call_field.as_ref().is_some_and(|field| gpui_kit::Focusable::focus_handle(&field.state, cx).is_focused(window))
    }

    /// Words typed as an input method would type them (`ChatView::type_text`: a script, a test) while the keyboard is in the field of the message: they are its words, as a stroke's would be, and
    /// the Thread's own field is not written. A field that stands still takes none, and the words are not the Thread's either. Whether the field had the keyboard.
    pub(super) fn call_field_type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.call_field.as_ref() else { return false };
        let (state, open) = (field.state.clone(), field.open);
        if !gpui_kit::Focusable::focus_handle(&state, cx).is_focused(window) {
            return false;
        }
        if open {
            let text = text.to_string();
            state.update(cx, |input, cx| input.replace(text, window, cx));
        }
        true
    }

    /// Escape in the field: the keyboard goes to the Thread's own field and the message stays as it is. Letters that an input method has marked are the input method's to take back first.
    pub(super) fn call_field_leaves(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.call_field_has_the_keyboard(window, cx) {
            return false;
        }
        let Some(field) = self.call_field.as_ref() else { return false };
        if field.state.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some() {
            return false;
        }
        window.focus(&self.focus, cx);
        true
    }

    /// A paste in the field, where it is not the field's own: files that were copied in the Finder are their paths in the words, as a paste of them is in the Thread's field, and words that carry hidden
    /// characters go in without them (`graphemes::without_tags`). Nothing is attached and nothing is folded into a chip over the Thread's field: the message is words. Whether the key was this one's.
    fn call_field_pastes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.call_field.as_ref() else { return false };
        if !field.open {
            return false;
        }
        let state = field.state.clone();
        let Some(item) = cx.read_from_clipboard() else { return false };
        let words = match paths_on(&item) {
            Some(paths) => path_words(&paths),
            None => {
                let Some(copied) = item.text() else { return false };
                let (clean, gone) = crate::graphemes::without_tags(&copied);
                if gone == 0 {
                    return false;
                }
                clean.into_owned()
            }
        };
        state.update(cx, |input, cx| input.replace(words, window, cx));
        true
    }

    /// What the field of the message holds, for a test to read.
    #[cfg(test)]
    pub fn call_field_text(&self, cx: &App) -> Option<String> {
        self.call_field.as_ref().map(|field| field.state.read(cx).value().to_string())
    }

    /// The field of the message, for a test that writes in it as a person does.
    #[cfg(test)]
    pub(super) fn call_field_state(&self) -> Option<Entity<TextareaState>> {
        self.call_field.as_ref().map(|field| field.state.clone())
    }
}
