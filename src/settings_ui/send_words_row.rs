//! The block of the Dictation page that says which spoken words send what was dictated (b3379; the key `voice.send_words`, Cursor's `Voice Submit Keywords`): a field with the
//! words apart by commas, `Use`, `Reset`, and one line that says what is understood now. A send word that ends what was said is not typed and presses Return in its place
//! (`dictation::typing`); case, spaces and punctuation do not count. Empty is none: only the switch above it, `Press Return after the words`, presses Return.

use super::*;

/// What the search of Settings is matched against for the block, beside its title.
pub(super) const SEND_WORDS_WORDS: &str = "voice submit keywords send words submit say said spoken phrase dictation dictate return enter custom";

impl SettingsView {
    /// The block: its title, the field with its two buttons, and the line under them.
    pub(super) fn send_words_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let field = self.text_box("voice-send-words-field", &self.send_words, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(
                tr!("Words that send"),
                tr!("Said last, one of these presses Return and is not typed. Spaces and punctuation are ignored"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(field)
                    .child(named(
                        widgets::button("voice-send-words-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_send_words(window, cx))),
                        || "voice-send-words-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("voice-send-words-clear", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_send_words(window, cx))),
                        || "voice-send-words-clear".to_string(),
                    )),
            )
            .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(self.send_words_line())))
    }

    /// What is understood now, in one line under the field: none, or the words and what they do.
    pub(super) fn send_words_line(&self) -> String {
        let words = &self.config.voice.send_words;
        if words.is_empty() {
            return tr!("None: only the switch above presses Return").to_string();
        }
        tr_f!("Sends when you end with {words}; the word is not typed", words = crate::dictation::words_line(words))
    }

    /// What was typed is the list of words that send, and the field says it as it was kept: apart by a comma and a space.
    pub(super) fn use_send_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = crate::dictation::parse_words(self.send_words.read(cx).text());
        let line = crate::dictation::words_line(&words);
        self.send_words.update(cx, |field, cx| field.preset(&line, window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::DictationSendWords(words), cx);
    }

    /// Back to none.
    pub(super) fn clear_send_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send_words.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::DictationSendWords(Vec::new()), cx);
    }

    /// Types into the field of the words, in place of what was there. Only the window tests type into it: no script step names this field, so it is not built into the
    /// app (a method nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_send_words(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.send_words.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}
