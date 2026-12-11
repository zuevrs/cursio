//! The block of the Terminal page that says which program a new Terminal pane runs (build104, t5; the key `terminal_command`): a field, `Use`,
//! `Clear`, and one line that says what a new Terminal pane does with the text as it is. Empty is the login shell. What is typed is written as it
//! is, trimmed (`Pick::TerminalCommand`); whether it can run is told by the line and decided again each time a pane is asked for
//! (`terminal_command.rs`).

use super::*;
use std::path::Path;

/// What the search of Settings is matched against for the block, beside its title.
pub(super) const TERMINAL_COMMAND_WORDS: &str =
    "terminal command program shell login shell start new terminal pane run instead default fish nushell tmux zsh bash command line";

impl SettingsView {
    /// The block: its title, the field with its two buttons, and the line under them (which says what a new pane runs, so the title carries no line of its own).
    pub(super) fn terminal_command_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let field = self.text_box("terminal-command-field", &self.terminal_command, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(tr!("Terminal command"), ""))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(field)
                    .child(named(
                        widgets::button("terminal-command-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_terminal_command(window, cx))),
                        || "terminal-command-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("terminal-command-clear", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_terminal_command(window, cx))),
                        || "terminal-command-clear".to_string(),
                    )),
            )
            .child(
                div()
                    .px(px(controls::MD))
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(self.terminal_command_words())),
            )
    }

    /// What a new Terminal pane does with the setting as it is now, in one line: the login shell, the program it runs, or why it cannot and what
    /// starts instead.
    pub(super) fn terminal_command_words(&self) -> String {
        let text = self.config.terminal_command.trim();
        if text.is_empty() {
            return tr!("Empty: a new Terminal pane runs your login shell.").to_string();
        }
        let home = crate::procinfo::home();
        let home = home.as_deref().and_then(Path::to_str);
        match crate::terminal_command::prepare(text, home, None, &crate::agents::search_dirs()) {
            Ok(Some(words)) => {
                let program = Path::new(&words[0]).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| words[0].clone());
                let line = std::iter::once(program).chain(words.iter().skip(1).cloned()).collect::<Vec<_>>().join(" ");
                let clean: String = line.chars().filter(|letter| !letter.is_control()).collect();
                let head = crate::graphemes::head(&clean, 60);
                tr_f!("A new Terminal pane runs {}{}.", head, if head.len() < clean.len() { "\u{2026}" } else { "" })
            }
            Ok(None) => tr!("Empty: a new Terminal pane runs your login shell.").to_string(),
            Err(why) => format!("{}.", why.words()),
        }
    }

    /// What was typed is the program of a new Terminal pane.
    pub(super) fn use_terminal_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.terminal_command.read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::TerminalCommand(typed), cx);
    }

    /// Back to the login shell.
    pub(super) fn clear_terminal_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_command.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::TerminalCommand(String::new()), cx);
    }

    /// Types into the field of the terminal command, in place of what was there.
    pub fn type_terminal_command(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_command.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}
