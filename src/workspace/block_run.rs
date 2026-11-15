//! The tab that the Run button of a block of shell opens (`chat_ui::run_block`): a new Terminal tab in the folder of the Thread that holds the block, with the lines of the
//! block typed into its shell, each ended by Return. Nothing is said to the agent, and the Thread that holds the block is left as it is.

use super::*;

impl Workspace {
    /// A new Terminal tab in the folder of the Thread in `from`, with `typed` (the lines of the block, each ended by Return: `run_block::typed_lines`) typed into its shell. The
    /// Thread in `from` is not touched. Where the pane is gone or shows no Thread nothing opens, and where the folder is gone the window says so and nothing opens.
    pub(super) fn run_block_in_terminal(&mut self, from: PaneId, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.panes.get(&from).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            let log = terminal.chat()?;
            Some(terminal.cwd.clone().or_else(|| log.folder()))
        });
        let Some(cwd) = source else { return };
        if !self.folder_is_there(cwd.as_deref(), cx) {
            return;
        }
        self.open_tab(cwd, Some(typed), window, cx);
    }
}
