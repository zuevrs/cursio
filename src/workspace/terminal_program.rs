//! The program of a new Terminal pane (build104, t5): what the setting `terminal_command` says, looked at BEFORE the pane is asked for, so that a text
//! that cannot run is never a dead pane: it is the login shell and one line that says why (`terminal_command::Why`). Only `new_terminal_tab` asks (the
//! key ⌥⌘T, the `+` menu's Terminal line, the empty window's Terminal button, and New Tab where `new_tab` says `terminal`, which is also the tab
//! that a window puts back when its last tab is closed and it stays up): a pane of an agent, a Thread, a split, a restored tab and a tab that another
//! door opens are the login shell, as before.

use super::*;

impl Workspace {
    /// The program and its words that a new Terminal pane runs, or none for the login shell. A window on another computer has none: that computer's
    /// own server starts its panes, and the program was looked for on this Mac.
    pub(super) fn terminal_program(&mut self, cwd: Option<&Path>, cx: &mut Context<Self>) -> Option<Vec<String>> {
        if self.machine.is_some() {
            return None;
        }
        let home = crate::procinfo::home();
        let home = home.as_deref().and_then(Path::to_str);
        match crate::terminal_command::prepare(&self.config.terminal_command, home, cwd, &crate::agents::search_dirs_within()) {
            Ok(program) => program,
            Err(why) => {
                self.notice_error(why.words(), cx);
                None
            }
        }
    }
}
