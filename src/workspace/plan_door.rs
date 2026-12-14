//! The new Thread that `Implement in a new Thread` opens (`chat_ui::plan_door`): a tab that is a Thread of the same agent in the same folder as the one that
//! holds the plan, with the plan in its field as words that were typed. Nothing is said to the agent, and the Thread that held the plan is left as it is.

use super::*;

impl Workspace {
    /// A new tab with a fresh Thread of the agent that the Thread in `from` is with, in its folder, and `draft` in the field of the new Thread. The words are
    /// the person's to read and change, and they go to the agent when the person sends them, not before. The Thread in `from` is not touched. Where the agent
    /// cannot be started again from what the Thread knows of it, or its folder is gone, the window says so in the Thread's own pane and no tab opens.
    pub(super) fn implement_plan_in_new_thread(&mut self, from: PaneId, draft: String, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.panes.get(&from).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            let log = terminal.chat()?;
            Some((terminal.chat_command().map(str::to_string), log.who.clone(), terminal.cwd.clone().or_else(|| log.folder())))
        });
        let Some((recorded, who, cwd)) = source else { return };
        // The line that started this Thread (the agent with the model, effort and mode it was given), and for a Thread that has none the plain start of its product.
        let command = recorded.or_else(|| self.switch_of(from, cx).and_then(|switch| switch.product.chat(None)));
        let who = if who.is_empty() { tr!("This agent").to_string() } else { who };
        let Some(command) = command else {
            self.say_why(from, tr_f!("{who} cannot be started again here", who = who), true, cx);
            return;
        };
        if !self.folder_is_there(cwd.as_deref(), cx) {
            return;
        }
        self.open_plan_thread(cwd, command, who, draft, window, cx);
    }

    /// `Implement with` another agent (the arrow beside the button, `chat_ui::plan_door::leaves`): a new tab with a Thread of the agent `agent` (its id in the catalogue) in the
    /// folder of the Thread in `from`, and `draft` in its field, unsent. The plan and the to-dos go along as the words of the draft, which is what the hand-off level `Plan & To-dos
    /// Only` carries; nothing of what was said goes. The agent of the Thread in `from` is the same act as `implement_plan_in_new_thread`. An agent that is not here, or that no
    /// row of the catalogue is, says so in the Thread's own pane (the words of a choice of an agent in the head) and no tab opens; so does a folder that is gone.
    pub(super) fn implement_plan_with_agent(&mut self, from: PaneId, agent: String, draft: String, window: &mut Window, cx: &mut Context<Self>) {
        let merged = crate::catalogue::merged(&self.config);
        let Some(entry) = merged.entries.iter().find(|entry| entry.id == agent && entry.kind == crate::catalogue::Kind::Acp).cloned() else { return };
        let source = self.panes.get(&from).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            let log = terminal.chat()?;
            Some((log.who.clone(), terminal.cwd.clone().or_else(|| log.folder())))
        });
        let Some((who, cwd)) = source else { return };
        if super::agent_switch::same_agent(&entry, &who) {
            self.implement_plan_in_new_thread(from, draft, window, cx);
            return;
        }
        if !crate::catalogue::standing(&entry, &crate::agents::search_dirs_within(), &self.found).can_start() {
            let line = entry.how_to_install.first().map(|hint| hint.command.clone());
            if let Some(line) = &line {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(line.clone()));
            }
            self.say_why(from, super::agent_switch::agent_missing_words(&entry.name, line.as_deref()), line.is_none(), cx);
            return;
        }
        if !self.folder_is_there(cwd.as_deref(), cx) {
            return;
        }
        self.open_plan_thread(cwd, entry.start_line(), entry.name.clone(), draft, window, cx);
    }

    /// The new tab that the door opens: a Thread started with `command`, as `who`, in `cwd`, with `draft` in its field as words that were typed.
    fn open_plan_thread(&mut self, cwd: Option<PathBuf>, command: String, who: String, draft: String, window: &mut Window, cx: &mut Context<Self>) {
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        self.open_tab(cwd, Some(format!("{command}\r")), window, cx);
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        // The Thread is there before the first frame, as a Thread that is started from the plus is: the pane shows a Thread that is starting its agent.
        if let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.seed_chat_meta(who, folder, cx));
        }
        self.chat_changed(pane, window, cx);
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, cx| chat.add_text(&draft, window, cx));
        }
    }
}
