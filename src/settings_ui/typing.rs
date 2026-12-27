//! Typing into the settings as a script does, where the keyboard is: the harness's `type` goes to the panes of the main window, and every field of the settings used to have a
//! step or a method of its own (or none at all: the text areas were typed into by the window tests alone). A field takes the keyboard when it is pressed (`ctl NAME`), so ONE step,
//! `settingstyping`, types into whichever one holds it, and a field that is added to the window needs nothing more than a place in `every_field`.

use super::*;

impl SettingsView {
    /// Every one-line field the window owns: what the colours walk when the theme turns and what the keyboard is looked for in. A field is added here once, and it has both.
    pub(super) fn every_field(&self) -> Vec<&Entity<Field>> {
        let mut all = vec![
            &self.program,
            &self.agent_name,
            &self.agent_command,
            &self.machine_name,
            &self.machine_host,
            &self.history_file,
            &self.terminal_command,
            &self.this_mac_name,
            &self.keys_filter,
            &self.send_words,
            &self.fallback,
            &self.root_field,
            &self.search,
            &self.own_filter,
        ];
        all.extend(self.selection.all());
        all.extend(self.fields.all());
        all.extend(self.computers.all_fields());
        all.extend(self.library.fields());
        all.push(self.customize.field());
        all.extend(self.catalogue.themed_fields());
        // The fields of the page of an agent: the model id and the program.
        all.extend(self.catalogue.texts.fields());
        all.extend(self.worktree_commands.fields());
        all.extend(self.voice_terms.fields());
        all.extend(self.voice_models.fields());
        #[cfg(target_os = "macos")]
        all.extend(self.voice_download.fields());
        all.extend(self.schedules.form.fields());
        // The Plugins page makes its fields when the page opens and keeps them: the one that installs and one for each text setting.
        all.extend(self.plugins.install_field.iter().chain(self.plugins.fields.values()));
        all.extend(self.console_field());
        all
    }

    /// Types into the field that has the keyboard (`settingstyping`), in place of what was in it, and tells what listens as typing does. A one-line field, or one of the text areas
    /// (`Custom instructions` and the two asks). False when none of them has the keyboard: a script presses the field first.
    pub fn type_in_focus(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let held = self.every_field().into_iter().find(|field| field.read(cx).focus.is_focused(window)).cloned();
        if let Some(field) = held {
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.type_text(text, window, cx);
            });
            return true;
        }
        // The step's `\n` is Return, which the panes want as a carriage return; a text area wants it as a new line.
        let lines = text.replace('\r', "\n");
        if self.in_custom_instructions(window, cx) {
            self.type_custom_instructions(&lines, window, cx);
            return true;
        }
        if let Some(ask) = ask_words::Ask::BOTH.into_iter().find(|ask| Focusable::focus_handle(self.asks.state(*ask), cx).is_focused(window)) {
            self.type_ask_words(ask, &lines, window, cx);
            return true;
        }
        false
    }
}
