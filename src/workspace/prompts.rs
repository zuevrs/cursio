//! The prompts of the library in the window: "Insert Prompt..." lists them and types the one that is picked where the
//! keyboard is, and "Save Selection as Prompt..." keeps what is selected as one.
//!
//! Both ask for lines of text in the palette (`Palette::asking`), one question at a time, and the window keeps nothing
//! of its own between one question and the next: what the answers so far are travels in the question (`Flow`).

use super::*;
use crate::library::{self, Library, Prompt};
use crate::palette::{Ask, Entry, Palette};
use std::collections::BTreeMap;

/// What a question carries to its answer.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Flow {
    /// The prompt being filled in.
    name: String,
    /// The variables still to ask for, the first one being asked.
    left: Vec<String>,
    values: BTreeMap<String, String>,
    /// The text that is being kept as a prompt.
    text: String,
}

impl Workspace {
    /// The prompts of the library, as a list to filter by what is typed.
    pub(super) fn open_prompts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let listing = Library::current().prompts();
        let nothing = match listing.problems.first() {
            Some(problem) => format!("The prompts of the library could not be read: {problem}"),
            None => "The library has no prompts yet. Select some text and run Save Selection as Prompt, or add one in Settings > Library."
                .to_string(),
        };
        let entries = listing.items.iter().map(|prompt| Entry::prompt(&prompt.name, &prompt.description, &prompt.asks())).collect();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::prompts(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A prompt was picked: each variable it has is asked for, a line each, and then it is typed.
    pub(super) fn use_prompt(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        match Library::current().prompt(name) {
            Ok(prompt) => {
                let flow = Flow { name: prompt.name.clone(), left: prompt.asks(), ..Flow::default() };
                self.next_question(flow, window, cx);
            }
            Err(why) => self.say_here(why, true, cx),
        }
    }

    fn next_question(&mut self, flow: Flow, window: &mut Window, cx: &mut Context<Self>) {
        let Some(variable) = flow.left.first() else {
            match Library::current().render_prompt(&flow.name, &flow.values) {
                Ok(text) => self.insert_text(&text, window, cx),
                Err(why) => self.say_here(why, true, cx),
            }
            return;
        };
        let hint = format!(
            "What goes in {{{{{variable}}}}} of \u{201c}{}\u{201d}? Type it and press Enter; Esc leaves the prompt.",
            flow.name
        );
        self.ask_line("prompt-variable", &flow, hint, String::new(), window, cx);
    }

    fn ask_line(&mut self, what: &'static str, flow: &Flow, hint: String, preset: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what, state: serde_json::to_string(flow).unwrap_or_default(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A line that was asked for has been answered.
    pub(super) fn answered(&mut self, what: &'static str, state: String, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if what == "tmux-socket" {
            self.tmux_socket_named(text);
            return;
        }
        let Ok(mut flow) = serde_json::from_str::<Flow>(&state) else { return };
        match what {
            "prompt-variable" if !flow.left.is_empty() => {
                let variable = flow.left.remove(0);
                flow.values.insert(variable, text);
                self.next_question(flow, window, cx);
            }
            "prompt-name" => self.save_prompt_as(flow, text.trim().to_string(), window, cx),
            _ => {}
        }
    }

    /// Types text where the keyboard is, and presses no Enter: into the composer of a chat, after what is written there, or
    /// as a paste into the terminal of the pane. Lines that a terminal would run one by one are not typed there.
    pub(super) fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        if let Some(chat) = chat {
            chat.update(cx, |chat, cx| chat.add_text(text, window, cx));
            self.focus_current(window, cx);
            return;
        }
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if is_multiline(text) && !self.keeps_pastes(id, cx) {
            self.say_here(
                "This prompt has more than one line, and the program in this pane would run each line as it came. Put the keyboard in a \
                 chat, or in a program that takes a paste as one piece."
                    .to_string(),
                true,
                cx,
            );
            return;
        }
        let Some(terminal) = self.focused_pane().map(|pane| pane.terminal.clone()) else { return };
        terminal.update(cx, |terminal, _| terminal.paste(text));
        self.focus_current(window, cx);
    }

    /// What is selected is asked a name for, and kept in the library as a prompt.
    pub(super) fn save_selection_as_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.selection_text(cx).map(|text| text.trim_matches(['\n', '\r']).to_string()).filter(|text| !text.trim().is_empty());
        let Some(text) = selected else {
            self.say_here(ask::NOTHING_SELECTED.to_string(), true, cx);
            return;
        };
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let suggestion = library::sanitize_name(&library::first_line(&text));
        let hint = "Name the prompt: lowercase letters, digits and -. Enter keeps it in the library, Esc leaves it.".to_string();
        self.ask_line("prompt-name", &Flow { text, ..Flow::default() }, hint, suggestion, window, cx);
    }

    fn save_prompt_as(&mut self, flow: Flow, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let mut prompt = Prompt::new(&name, "", &flow.text);
        prompt.description = library::first_line(&prompt.body);
        match Library::current().add_prompt(&prompt, false) {
            Ok(()) => self.say_here(format!("Kept as the prompt {name}: Insert Prompt finds it."), false, cx),
            // Asked again, with what is wrong said where the question was.
            Err(why) => {
                let hint = format!("{why}. Name the prompt again, or press Esc to leave it.");
                self.ask_line("prompt-name", &flow, hint, name, window, cx);
            }
        }
    }
}

/// Whether `text` has a line break (`\n` or `\r`) that a terminal without bracketed paste would run as Enter.
fn is_multiline(text: &str) -> bool {
    text.contains('\n') || text.contains('\r')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_newline_and_carriage_return_count_as_more_than_one_line() {
        assert!(!is_multiline("echo hello"));
        assert!(is_multiline("echo a\necho b"));
        assert!(is_multiline("echo a\recho b"));
        assert!(is_multiline("echo a\r\necho b"));
    }
}
