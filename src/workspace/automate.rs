//! `Make an automation…` in the menu of a message of a Thread: what the Thread is (its folder, the program of its agent, the Computer it runs on) is read here, where the window knows it, and the settings are
//! asked to open the form of a new Automation with the draft that the words make (`schedule_make::sketch`), or, where an Automation that starts an agent, of this Thread's folder and Computer, already has the name that
//! the words make, the form that changes THAT one (`SettingsView::show_schedule_sketch`, which knows the Automations): the Thread then gives it nothing, so the agent that the rule asks is not put over by the Thread's,
//! and a time that the words say and that cannot be laid over it is told by the form and asked before Save, never left out in silence. One that starts a command has no place for the words, so it is left as it is and
//! the message is drafted as a new Automation. The words are the person's own message
//! and are read as untrusted text: they never name the folder, the agent or the Computer. Nothing is written, scheduled or started by this: the form is saved by the person, and a form that is put away leaves
//! nothing behind.

use super::*;
use crate::schedule_make::sketch::{self, Origin};

impl Workspace {
    /// The line was pressed on a message of the Thread in `pane`: the form of a new Automation is asked for, drafted from `words` (or the change of the Automation that has the name that they make).
    pub(super) fn automate_from_message(&mut self, pane: PaneId, words: &str, cx: &mut Context<Self>) {
        self.note_focus(pane, cx);
        let origin = self.automation_origin(pane, cx);
        cx.emit(WorkspaceEvent::ScheduleDraft(Box::new(sketch::of(words, origin))));
    }

    /// What the Thread in `pane` is, as far as an Automation made from one of its messages goes: the folder it works in (as a form says a folder, and as it stands on its own Computer where it is on
    /// another one), the program that its agent's card starts, and the Computer. A Thread that says none of these leaves the form to ask.
    pub(super) fn automation_origin(&self, pane: PaneId, cx: &gpui_kit::App) -> Origin {
        let Some(held) = self.panes.get(&pane) else { return Origin::default() };
        let terminal = held.terminal.read(cx);
        let (agent, folder) = match terminal.chat() {
            Some(log) => (crate::vendors::by_name(&log.who).map(|vendor| vendor.spec().tui_binary.to_string()), terminal.cwd.clone().or_else(|| log.folder())),
            None => (None, terminal.cwd.clone()),
        };
        // A folder of another Computer is a place there: the home folder of this one says nothing of it, so it is never written as `~/…`.
        let folder = folder.map(|dir| match &self.machine {
            Some(_) => dir.display().to_string(),
            None => crate::projects::shown(&dir, crate::procinfo::home().as_deref()),
        });
        Origin { folder, agent, computer: self.machine.clone() }
    }
}
