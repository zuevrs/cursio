//! The questions that plugins ask the person (`ui.input`, `ui.pick`, b2918), as the window draws them.
//!
//! A question is drawn in the one search, as a line to type (`Palette::asking`) or as a list to choose from (`Palette::picking`), with the plugin's name in it so that the person knows who asks.
//! The server asks every window that said it draws questions and takes the first answer: a window that answers tells the server, and a window that the server tells the question is over
//! closes its own. Three rules stand here.
//!
//! - One question is shown at a time, as the host lets one be open (`Busy`); a question that arrives while another is shown takes the card, for the server has moved on from the old one.
//! - A card that closes with no answer (Esc, or another palette taking its place) answers `cancelled`: a question that no one can see must not wait out its timeout.
//! - What the server tells is shown as it is: it was made fit to be shown on its way in (`PromptSpec::read`), and an answer is held to what was asked on its way back (`PromptSpec::answer`).
//! - A card whose question the server ended while this window was cut off was told nothing of it (the server forgets a window with its connection, and tells the windows that are left): while a card is
//!   shown the window looks at the server now and then (`plugin_prompt_look`), and a card whose question the server does not tell again is over.

use super::*;
use crate::controls::card_keys::{self, Keyboard, Moment, card_takes};
use crate::palette::{Ask, Palette, Pick};
use crate::plugin_proto::prompt::{PromptAnswer, PromptSpec};

/// What the palette that asks for a plugin's line says it is (`PaletteEvent::Answer::what`): the number of the question travels with it.
pub(super) const WHAT: &str = "plugin-prompt";

/// How often a window that shows a question looks at which question the server has open: it asks again (`Request::PluginPrompts`), and the server tells the question that is open to a window that asks.
/// The end of a question is known at the look after the one that asked, so a card whose question is over is gone in at most twice this.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(5);

/// The question that this window shows.
pub(crate) struct Shown {
    /// The server's number for it, which the answer names.
    prompt: u64,
    /// The card that draws it: when this is not the palette that is open any more, the question has no card.
    palette: Entity<Palette>,
    /// Whether the last look asked the server which question is open, and whether the server told this one since (`plugin_prompt_look`).
    asked: bool,
    heard: bool,
    /// The looks at the server, every `LOOK_EVERY`: they end with the card.
    _look: Task<()>,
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
        // The server tells the open question again to a window that joins, to one that came back and to one that looks (`plugin_prompt_look`): the card that shows it stays as it is, and it is not over.
        if let Some(shown) = self.plugin_state.prompts.shown.as_mut().filter(|shown| shown.prompt == prompt && self.palette.as_ref() == Some(&shown.palette)) {
            shown.heard = true;
            return;
        }
        // Where the keyboard is as the card comes, before anything moves it: in the page that this card takes the place of, or in a field of the window that may hold what the person is writing. A card does not
        // take the keyboard from words that are being written (`card_keys`).
        let in_page = self.palette.as_ref().is_some_and(|page| page.read(cx).focus_handle(cx).contains_focused(window, cx));
        let keyboard = if in_page { Keyboard::Card { used: false } } else { card_keys::keyboard_now(window, cx) };
        let writing_in = window.focused(cx).filter(|_| !card_takes(keyboard, Moment::Arrives { modal: true }));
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
                    tr_f!("{plugin} asks \u{201c}{title}\u{201d}", plugin = who, title = spec.title)
                } else {
                    tr_f!("{plugin} asks \u{201c}{title}\u{201d}. Press Enter to {confirm}", plugin = who, title = spec.title, confirm = spec.confirm)
                };
                let ask = Ask { what: WHAT, state: prompt.to_string(), hint, preset: spec.value.clone() };
                let said = if spec.placeholder.is_empty() { tr_f!("{plugin}: {title}", plugin = who, title = spec.title) } else { spec.placeholder.clone() };
                let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
                palette.update(cx, |palette, cx| palette.say_placeholder(said, window, cx));
                palette
            }
            Some(list) => {
                // What the question says of itself while the field is empty is the line that it was given (`placeholder`, as a line to type has it), and the plugin's name and the title when it was given none.
                let question = if spec.placeholder.is_empty() { tr_f!("{plugin}: {title}", plugin = who, title = spec.title) } else { spec.placeholder.clone() };
                let pick = Pick {
                    question,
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
        palette.update(cx, |palette, cx| palette.came_up_by_itself(writing_in, window, cx));
        let look = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update_in(cx, |this, window, cx| this.plugin_prompt_look(prompt, window, cx)).is_err() {
                    break;
                }
            }
        });
        self.plugin_state.prompts.shown = Some(Shown { prompt, palette, asked: false, heard: false, _look: look });
    }

    /// A look at the server, `LOOK_EVERY` after the last, while the card of `prompt` is shown. The first asks which question is open; the one after it finds that the server told this one (the card stays) or
    /// that it did not: the question ended while the window was cut off, with nothing for the window to say, and the card goes the way the card of a question that the server tells is over goes (`plugin_prompt_closed`).
    fn plugin_prompt_look(&mut self, prompt: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.plugin_state.prompts.shown.as_mut().filter(|shown| shown.prompt == prompt) else {
            return;
        };
        if shown.asked && !shown.heard {
            self.plugin_prompt_closed(prompt, window, cx);
            return;
        }
        (shown.asked, shown.heard) = (true, false);
        self.plugin_prompts_declare();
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
