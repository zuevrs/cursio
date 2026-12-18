//! The commands that act on the tab or the pane in front and so do nothing in a window with no tab, the window that is left when the last tab is closed. The palette of such a window does not
//! list them: a row that its press does not answer is drawn for nothing. The keys of the same acts are not heard by that window either, each with its reason (`empty_window::NOT_HEARD`). A command
//! that stands in the list or not for another reason has its own arm in the list of the window (`Workspace::palette_entries`) and is not named here.
use super::Command;

impl Command {
    /// It acts on the tab or the pane in front, and with none it does nothing.
    pub(crate) fn needs_a_tab(self) -> bool {
        matches!(
            self,
            Command::CloseTab
                | Command::RenameTab
                | Command::SplitRight
                | Command::SplitDown
                | Command::SplitBestFit
                | Command::SplitLeft
                | Command::SplitUp
                | Command::NextTab
                | Command::PreviousTab
                | Command::ShowAllTabs
                | Command::EqualizePanes
                | Command::NextAttention
                | Command::FindNext
                | Command::FindPrevious
                | Command::ClearScreen
                | Command::AskAgent
                | Command::QuoteTerminal
                | Command::ExplainShortcut
                | Command::GlanceAtHeads
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_acts_on_the_tab_in_front_is_named_and_what_a_window_with_no_tab_can_do_is_not() {
        for command in [Command::CloseTab, Command::SplitRight, Command::NextTab, Command::ShowAllTabs, Command::ClearScreen] {
            assert!(command.needs_a_tab(), "{command:?} acts on the tab in front");
        }
        // What the window with no tab is for: a new Thread or Terminal, the settings, the updates, the projects.
        for command in [Command::NewTab, Command::NewTerminal, Command::OpenSettings, Command::OpenSubscriptions, Command::CheckForUpdates, Command::Projects] {
            assert!(!command.needs_a_tab(), "{command:?} does something with no tab");
        }
    }
}
