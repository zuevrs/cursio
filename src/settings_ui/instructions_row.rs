//! The row of the Agents page that holds the person's own instructions (b2751; the key `custom_instructions`): one text, up to
//! `config::CUSTOM_INSTRUCTIONS_MOST` letters, that every agent is told besides its own words (`acp::system_paragraph`: in the system prompt of the
//! agents that take it, as a note with the first message for the others). It is a text area, its count as the line under the name, and `Use` and `Reset` inside the area. What is typed is written
//! when the keyboard leaves the text area and when `Use` is pressed (Return begins a new line here, so it cannot be the key), trimmed
//! (`Pick::CustomInstructions`); an empty text takes the key out, and no agent is told anything of the kind.

use super::*;
use crate::config::CUSTOM_INSTRUCTIONS_MOST;
use gpui_kit::component::input::{InputEvent, TextareaState};

/// What a search lists the row as, and the title it has.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS: &str = tr_const!("Custom instructions");

/// What the search of Settings is matched against for the row, beside its title.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS_WORDS: &str =
    "custom instructions system prompt rules preferences tell agents every agent always style language answer reply tone claude codex note first message text";

/// What the text area says while it is empty: the limit is in the field too, and a test holds the number to `CUSTOM_INSTRUCTIONS_MOST`.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS_PLACEHOLDER: &str = tr_const!("For example: Answer in French.\nKeep replies short.");

/// The name of its `Reset`, which the scripts press and the question `Sure? Reset it` is kept by.
const RESET: &str = "custom-instructions-clear";

/// How tall the text area is: five lines to begin with, and it grows to twelve before it scrolls.
const LINES: (usize, usize) = (5, 12);

/// The state of the text area, made once with the view: it listens for what is typed, and for the keyboard leaving.
pub(in crate::settings_ui) fn new_field(config: &Config, window: &mut Window, cx: &mut Context<SettingsView>) -> (Entity<TextareaState>, Subscription) {
    let state = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(LINES.0, LINES.1).submit_on_enter(false).placeholder(tr!(CUSTOM_INSTRUCTIONS_PLACEHOLDER)));
    // It starts with what a window before left in the draft (`typed_kept.rs`), where that is not what the file says.
    let words = typed_kept::start_with(typed_kept::Area::Instructions, &config.custom_instructions);
    state.update(cx, |state, cx| state.set_value(words, window, cx));
    let listening = cx.subscribe_in(&state, window, |this: &mut SettingsView, _, event: &InputEvent, window, cx| match event {
        InputEvent::Change => this.instructions_changed(window, cx),
        // The keyboard went out of the text area: what was typed is kept, as `Use` keeps it.
        InputEvent::Blur => this.save_custom_instructions(cx),
        _ => {}
    });
    (state, listening)
}

impl SettingsView {
    /// The row: its name, how many letters of the most the text holds as the line under it, and under them the text area with `Reset` and `Use` inside it at the top right. It stands in the
    /// card of the page's other rows.
    pub(super) fn custom_instructions_row(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let (reset, asked) = self.reset_face(RESET);
        let acts = vec![
            self.form_act(RESET, reset, form::Act::Reset, asked, Self::clear_custom_instructions, cx),
            self.form_act("custom-instructions-use", tr!("Use"), form::Act::Use, self.instructions_owed(cx).is_some(), Self::use_custom_instructions, cx),
        ];
        let well = self.form_area("custom-instructions-field", &self.instructions, acts, window, cx);
        let count_ink = if self.custom_instructions_used(cx) >= CUSTOM_INSTRUCTIONS_MOST { theme.danger } else { theme.text_dim };
        // The count is the line under the name: it is what a person has to look at while the text grows, and it says what the limit is.
        let count = Some((self.custom_instructions_count_words(cx), count_ink));
        words_named(self.field_row(tr!(CUSTOM_INSTRUCTIONS), count, CUSTOM_INSTRUCTIONS_WORDS, well), "custom-instructions-count")
    }

    /// How many letters the text area holds now.
    pub(super) fn custom_instructions_used(&self, cx: &gpui_kit::App) -> usize {
        self.instructions.read(cx).value().chars().count()
    }

    /// The count under the text area, as it is drawn: how many letters of the most.
    pub(super) fn custom_instructions_count_words(&self, cx: &gpui_kit::App) -> String {
        count_words(self.custom_instructions_used(cx))
    }

    /// Whether the keyboard is in the text area (a key that it is typed with is not the page's).
    pub(super) fn in_custom_instructions(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        Focusable::focus_handle(&self.instructions, cx).is_focused(window)
    }

    /// What was typed is more than the field keeps: it is cut at the last whole letter within the most (`graphemes::head`), and the count is drawn again.
    fn instructions_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_kept();
        let text = self.instructions.read(cx).value().to_string();
        if text.chars().count() > CUSTOM_INSTRUCTIONS_MOST {
            let kept = crate::graphemes::head(&text, CUSTOM_INSTRUCTIONS_MOST).to_string();
            self.instructions.update(cx, |state, cx| state.set_value(kept, window, cx));
        }
        self.typed_kept_later(cx);
        cx.notify();
    }

    /// The pick that what is typed comes to, where it is not what the file says already: the one `Use` makes (`typed_picks` asks for it when the window goes).
    pub(super) fn instructions_owed(&self, cx: &gpui_kit::App) -> Option<Pick> {
        let typed = config::instructions_of(&self.instructions.read(cx).value());
        (typed != config::instructions_of(&self.config.custom_instructions)).then_some(Pick::CustomInstructions(typed))
    }

    /// What was typed is written, where it is not what the file says already.
    fn save_custom_instructions(&mut self, cx: &mut Context<Self>) {
        if let Some(pick) = self.instructions_owed(cx) {
            self.pick(pick, cx);
        }
    }

    /// `Use`: what was typed is the person's instructions; the keyboard goes back to the page.
    pub(super) fn use_custom_instructions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_kept();
        self.save_custom_instructions(cx);
        window.focus(&self.focus, cx);
    }

    /// `Reset`: no instructions. The first press asks (`Sure? Reset it`), and the press after it does this: the words that are typed and the words that the file keeps go together.
    pub(super) fn clear_custom_instructions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (typed, kept) = (self.instructions.read(cx).value().to_string(), self.config.custom_instructions.clone());
        if !self.reset_goes(RESET, &typed, &kept, cx) {
            return;
        }
        self.instructions.update(cx, |state, cx| state.set_value(String::new(), window, cx));
        window.focus(&self.focus, cx);
        if !config::instructions_of(&self.config.custom_instructions).is_empty() {
            self.pick(Pick::CustomInstructions(String::new()), cx);
        }
        cx.notify();
    }

    /// Types into the text area, in place of what was there, and tells what listens as typing does (`settingstyping` reaches it when it has the keyboard, `typing.rs`).
    pub(in crate::settings_ui) fn type_custom_instructions(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A text area is typed in where it is seen: its fold is open.
        self.open_more();
        self.instructions.update(cx, |state, cx| {
            state.set_value(String::new(), window, cx);
            state.replace(text.to_string(), window, cx);
        });
        self.instructions_changed(window, cx);
    }
}

/// The count under the text area: how many letters of the most, each with its thousands told apart (`diff::thousands`, the one way a count is written).
fn count_words(used: usize) -> String {
    tr_f!("{used} of {most}", used = crate::diff::thousands(used), most = crate::diff::thousands(CUSTOM_INSTRUCTIONS_MOST))
}

/// The count of the text that the file holds, which is the line the search's copy of the row says before anything is typed.
pub(super) fn count_words_of(text: &str) -> String {
    count_words(text.chars().count())
}
