//! The block of the Agents page's fold `More` that holds the person's own instructions (b2751; the key `custom_instructions`): one text, up to
//! `config::CUSTOM_INSTRUCTIONS_MOST` letters, that every agent is told besides its own words (`acp::system_paragraph`: in the system prompt of the
//! agents that take it, as a note with the first message for the others). It is a text area, a count under it, `Use` and `Reset`. What is typed is written
//! when the keyboard leaves the text area and when `Use` is pressed (Return begins a new line here, so it cannot be the key), trimmed
//! (`Pick::CustomInstructions`); an empty text takes the key out, and no agent is told anything of the kind.

use super::*;
use crate::config::CUSTOM_INSTRUCTIONS_MOST;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};

/// What a search lists the block as, and the title it has.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS: &str = tr_const!("Custom instructions");

/// What the search of Settings is matched against for the block, beside its title.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS_WORDS: &str =
    "custom instructions system prompt rules preferences tell agents every agent always style language answer reply tone claude codex note first message text";

/// What the block says of itself, under its title: what the text is, whom it goes to, and the most it may be. The number is the one that the field keeps
/// (`CUSTOM_INSTRUCTIONS_MOST`); a test holds the two together.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS_ABOUT: &str = tr_const!(
    "Added to what every agent is told, up to 4,000 characters. Claude Code and Codex take it with their instructions; the others get it as a note with your first message. Empty: nothing is added."
);

/// What the text area says while it is empty: the limit is in the field too, and a test holds the number to `CUSTOM_INSTRUCTIONS_MOST`.
pub(in crate::settings_ui) const CUSTOM_INSTRUCTIONS_PLACEHOLDER: &str = tr_const!("For example: Answer in French. Keep replies short. (up to 4,000 characters)");

/// How tall the text area is: five lines to begin with, and it grows to twelve before it scrolls.
const LINES: (usize, usize) = (5, 12);

/// The state of the text area, made once with the view: it listens for what is typed, and for the keyboard leaving.
pub(in crate::settings_ui) fn new_field(config: &Config, window: &mut Window, cx: &mut Context<SettingsView>) -> (Entity<TextareaState>, Subscription) {
    let state = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(LINES.0, LINES.1).submit_on_enter(false).placeholder(tr!(CUSTOM_INSTRUCTIONS_PLACEHOLDER)));
    state.update(cx, |state, cx| state.set_value(config.custom_instructions.clone(), window, cx));
    let listening = cx.subscribe_in(&state, window, |this: &mut SettingsView, _, event: &InputEvent, window, cx| match event {
        InputEvent::Change => this.instructions_changed(window, cx),
        // The keyboard went out of the text area: what was typed is kept, as `Use` keeps it.
        InputEvent::Blur => this.save_custom_instructions(cx),
        _ => {}
    });
    (state, listening)
}

impl SettingsView {
    /// The block: its title and sentence, the text area, and under it the count with `Use` and `Reset`.
    pub(super) fn custom_instructions_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let focus = Focusable::focus_handle(&self.instructions, cx);
        let state = if focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let well = named(
            controls::field_well(&theme, state)
                .id("custom-instructions-field")
                .h_auto()
                .items_start()
                .py(px(controls::SM))
                .relative()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().child(Textarea::new(&self.instructions).xsmall().appearance(false).bordered(false).text_size(px(12.5)).line_height(px(18.0)))),
            || "custom-instructions-field".to_string(),
        );
        let count_ink = if self.custom_instructions_used(cx) >= CUSTOM_INSTRUCTIONS_MOST { theme.danger } else { theme.text_dim };
        let count = named(
            div().flex_1().px(px(controls::MD)).text_size(px(12.0)).text_color(count_ink).child(SharedString::from(self.custom_instructions_count_words(cx))),
            || "custom-instructions-count".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(tr!(CUSTOM_INSTRUCTIONS), tr!(CUSTOM_INSTRUCTIONS_ABOUT)))
            .child(well)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(count)
                    .child(named(
                        widgets::button("custom-instructions-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_custom_instructions(window, cx))),
                        || "custom-instructions-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("custom-instructions-clear", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_custom_instructions(window, cx))),
                        || "custom-instructions-clear".to_string(),
                    )),
            )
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
        let text = self.instructions.read(cx).value().to_string();
        if text.chars().count() > CUSTOM_INSTRUCTIONS_MOST {
            let kept = crate::graphemes::head(&text, CUSTOM_INSTRUCTIONS_MOST).to_string();
            self.instructions.update(cx, |state, cx| state.set_value(kept, window, cx));
        }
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
        self.save_custom_instructions(cx);
        window.focus(&self.focus, cx);
    }

    /// `Reset`: no instructions.
    pub(super) fn clear_custom_instructions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.instructions.update(cx, |state, cx| state.set_value(String::new(), window, cx));
        window.focus(&self.focus, cx);
        if !config::instructions_of(&self.config.custom_instructions).is_empty() {
            self.pick(Pick::CustomInstructions(String::new()), cx);
        }
        cx.notify();
    }

    /// Types into the text area, in place of what was there, and tells what listens as typing does. Only the window tests type into it: no script step
    /// names this field, so it is not built into the app (a method nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_custom_instructions(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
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
