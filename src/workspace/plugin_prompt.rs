//! The questions that plugins ask the person (`ui.input`, `ui.pick`, b2918), as the window draws them.
//!
//! A question is drawn in the one search, as a line to type (`Palette::asking`) or as a list to choose from (`Palette::picking`), with the plugin's name in it so that the person knows who asks.
//! The server asks every window that said it draws questions and takes the first answer: a window that answers tells the server, and a window that the server tells the question is over
//! closes its own. Three rules stand here.
//!
//! - One question is shown at a time, as the host lets one be open (`Busy`); a question that arrives while another is shown takes the card, for the server has moved on from the old one.
//! - A card that closes with no answer (Esc, or another palette taking its place) answers `cancelled`: a question that no one can see must not wait out its timeout.
//! - What the server tells is shown as it is: it was made fit to be shown on its way in (`PromptSpec::read`), and an answer is held to what was asked on its way back (`PromptSpec::answer`).

use super::*;
use crate::palette::{Ask, Palette, Pick};
use crate::plugin_proto::prompt::{PromptAnswer, PromptSpec};

/// What the palette that asks for a plugin's line says it is (`PaletteEvent::Answer::what`): the number of the question travels with it.
pub(super) const WHAT: &str = "plugin-prompt";

/// The question that this window shows.
pub(crate) struct Shown {
    /// The server's number for it, which the answer names.
    prompt: u64,
    /// The card that draws it: when this is not the palette that is open any more, the question has no card.
    palette: Entity<Palette>,
}

/// What the window keeps of the questions of plugins.
#[derive(Default)]
pub(crate) struct Prompts {
    shown: Option<Shown>,
    /// What this window sent the server as answers, oldest first: what a test reads, for a session has no server to ask in a window test.
    #[cfg(test)]
    pub(super) sent: Vec<(u64, PromptAnswer)>,
}

impl Prompts {
    /// The number of the question that is shown, if one is.
    #[cfg(test)]
    pub(super) fn shown_number(&self) -> Option<u64> {
        self.shown.as_ref().map(|shown| shown.prompt)
    }
}

impl Workspace {
    /// Says to the server that this window draws the questions of plugins, when the window starts to listen (a server of an older build is not told: the session sees to it).
    pub(super) fn plugin_prompts_declare(&mut self) {
        self.session.request(&Request::PluginPrompts);
    }

    /// The name that the person knows a plugin by: its own, or the word it is called by when the list does not have it yet.
    fn plugin_name_for(&self, plugin: &str) -> String {
        let name = self.plugins.iter().find(|known| known.id == plugin).map(|known| known.name.trim()).filter(|name| !name.is_empty()).unwrap_or(plugin);
        crate::graphemes::head(name, 40).to_string()
    }

    /// A plugin asks the person a question (`News::PluginPrompt`): the card is drawn over whatever was open.
    pub(super) fn plugin_prompt_told(&mut self, prompt: u64, plugin: String, spec: PromptSpec, window: &mut Window, cx: &mut Context<Self>) {
        // The server tells the open question again to a window that joins and to one that came back: the card that shows it stays as it is.
        if self.plugin_state.prompts.shown.as_ref().is_some_and(|shown| shown.prompt == prompt && self.palette.as_ref() == Some(&shown.palette)) {
            return;
        }
        // A question that took the card is the one that is open: an older one that is still shown was ended by the server, with nothing for this window to say.
        self.plugin_state.prompts.shown = None;
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let who = self.plugin_name_for(&plugin);
        let theme = self.theme;
        let palette = match &spec.pick {
            None => {
                let hint = if spec.confirm.is_empty() {
                    tr_f!("{plugin} asks \u{201c}{title}\u{201d}. Type it and press Enter; Esc leaves it.", plugin = who, title = spec.title)
                } else {
                    tr_f!("{plugin} asks \u{201c}{title}\u{201d}. Press Enter to {confirm}; Esc leaves it.", plugin = who, title = spec.title, confirm = spec.confirm)
                };
                let ask = Ask { what: WHAT, state: prompt.to_string(), hint, preset: spec.value.clone() };
                let said = if spec.placeholder.is_empty() { tr_f!("{plugin}: {title}", plugin = who, title = spec.title) } else { spec.placeholder.clone() };
                let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
                palette.update(cx, |palette, cx| palette.say_placeholder(said, window, cx));
                palette
            }
            Some(list) => {
                let pick = Pick {
                    question: tr_f!("{plugin}: {title}", plugin = who, title = spec.title),
                    nothing: tr!("Nothing to choose from. Type your own answer and press Enter.").to_string(),
                    items: list.items.clone(),
                    multiple: list.multiple,
                    allow_other: list.allow_other,
                    done: if spec.confirm.is_empty() { tr!("Done").to_string() } else { spec.confirm.clone() },
                    typed: spec.value.clone(),
                    icon_of: super::plugins::icon_of,
                };
                cx.new(|cx| Palette::picking(pick, theme, window, cx))
            }
        };
        self.show_palette(palette.clone(), window, cx);
        self.plugin_state.prompts.shown = Some(Shown { prompt, palette });
    }

    /// The server says that question `prompt` is over (`News::PluginPromptClosed`): another window answered it, it timed out or its plugin ended. The card goes, with no answer sent.
    pub(super) fn plugin_prompt_closed(&mut self, prompt: u64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.plugin_state.prompts.shown.as_ref().is_some_and(|shown| shown.prompt == prompt) {
            return;
        }
        let Some(shown) = self.plugin_state.prompts.shown.take() else {
            return;
        };
        if self.palette.as_ref() == Some(&shown.palette) {
            self.close_palette(window, cx);
        }
    }

    /// A line that was asked for was answered (`PaletteEvent::Answer`). True when it was a plugin's: the answer is sent and the card goes.
    pub(super) fn plugin_prompt_line_answered(&mut self, what: &str, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what != WHAT {
            return false;
        }
        let shown = self.plugin_state.prompts.shown.take_if(|shown| state.parse::<u64>() == Ok(shown.prompt));
        if let Some(shown) = shown {
            self.send_prompt_answer(shown.prompt, PromptAnswer::Text { value: text.to_string() });
        }
        self.close_palette(window, cx);
        true
    }

    /// The list of a plugin's question was answered (`PaletteEvent::Replied`).
    pub(super) fn plugin_prompt_replied(&mut self, answer: PromptAnswer, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(shown) = self.plugin_state.prompts.shown.take() {
            self.send_prompt_answer(shown.prompt, answer);
        }
        self.close_palette(window, cx);
    }

    /// The palette that is closing is the question's and it was not answered (Esc): the plugin is told that the person closed it.
    pub(super) fn plugin_prompt_card_closing(&mut self) {
        let ours = match (&self.plugin_state.prompts.shown, &self.palette) {
            (Some(shown), Some(open)) => shown.palette == *open,
            _ => false,
        };
        if ours && let Some(shown) = self.plugin_state.prompts.shown.take() {
            self.send_prompt_answer(shown.prompt, PromptAnswer::Cancelled);
        }
    }

    /// A palette `by` takes the place of the one that is open: when that was the question's the card has gone with no answer, and the plugin is told that it was closed.
    pub(super) fn plugin_prompt_card_displaced(&mut self, by: &Entity<Palette>) {
        let displaced = self.plugin_state.prompts.shown.as_ref().is_some_and(|shown| shown.palette != *by);
        if displaced && let Some(shown) = self.plugin_state.prompts.shown.take() {
            self.send_prompt_answer(shown.prompt, PromptAnswer::Cancelled);
        }
    }

    fn send_prompt_answer(&mut self, prompt: u64, answer: PromptAnswer) {
        #[cfg(test)]
        self.plugin_state.prompts.sent.push((prompt, answer.clone()));
        self.session.request(&Request::PluginPromptAnswer { prompt, answer });
    }
}
