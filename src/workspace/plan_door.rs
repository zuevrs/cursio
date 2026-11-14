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
        let who = if who.is_empty() { "This agent".to_string() } else { who };
        let Some(command) = command else {
            self.say_why(from, format!("{who} cannot be started again here"), true, cx);
            return;
        };
        if !self.folder_is_there(cwd.as_deref(), cx) {
            return;
        }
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
