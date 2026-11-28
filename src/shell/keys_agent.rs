//! The dialog of moving in hands the rest of the keys to the person's own agent: the dialog and what is under it are put away, so that the pane is
//! what is seen, and this Mac's window starts the agent in a new pane at the right of the one the person was in. What the agent is given is
//! `import::keys_agent`; the pane is `Workspace::start_keys_agent`.

use super::*;

impl Shell {
    pub(super) fn hand_keys_to_agent(&mut self, command: &str, brief: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_import(window, cx);
        // The sheet or the welcome that the dialog was opened over are put away too: the pane is the point. The settings window, if it asked for the dialog, stays where it is and the
        // first window comes forward.
        self.close_customize(window, cx);
        window.activate_window();
        if self.welcome.is_some() {
            self.close_welcome(window, cx);
        }
        // The config that the agent edits is this Mac's, so the pane is this Mac's too, whatever computer the window shows.
        if self.active != 0 {
            self.select(0, window, cx);
        }
        let local = self.local();
        if let Err(why) = local.update(cx, |workspace, cx| workspace.start_keys_agent(command, brief, window, cx)) {
            local.update(cx, |workspace, cx| workspace.say_here(why, true, cx));
        }
    }

    /// The dialog has no agent to give the keys to, and points at where agents are set up: the dialog is put away and the welcome, which is
    /// Set Up Agents in the palette, opens.
    pub(super) fn set_up_agents_from_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_import(window, cx);
        self.open_welcome(window, cx);
    }
}
