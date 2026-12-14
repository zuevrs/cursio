//! The shells of this PC as ways to open a new tab (b2507): a row `New Tab: SHELL` of the palette for each (`Entry::shell`) and a line of the menu of the `+` beside the profiles
//! (`closed-menu-shell-N`). A pick opens a Terminal tab in the folder of the pane in front that runs the shell: the program and its words as `terminal_command` runs its own
//! (`Spawn.program`, so no shell reads them), named by `os_shell::profile` as any pane of that program is. `terminal_command` stays what New Terminal starts, and the login shell
//! where it says nothing; these are the way to ask for a shell that it does not name. The window of another computer lists none: the shells there are that computer's.

use super::*;
use crate::os_shell::list::ListedShell;

#[cfg(test)]
thread_local! {
    /// The shells that a test says its PC has (a window is one thread, so one say for each test): none unless it says, so that what the PC under the tests has is no line of any
    /// menu or row of any palette.
    static SHELLS_ARE: std::cell::RefCell<Vec<ListedShell>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The shells that this PC has: what `os_shell::list` finds, and in a test only what the test says (`ShellsOnThisPc`).
fn installed() -> Vec<ListedShell> {
    #[cfg(test)]
    {
        SHELLS_ARE.with(|shells| shells.borrow().clone())
    }
    #[cfg(not(test))]
    {
        crate::os_shell::list::installed()
    }
}

/// A test that holds this has these shells on its PC, until it is dropped.
#[cfg(test)]
pub(super) struct ShellsOnThisPc;

#[cfg(test)]
impl ShellsOnThisPc {
    pub(super) fn new(shells: Vec<ListedShell>) -> ShellsOnThisPc {
        SHELLS_ARE.with(|are| *are.borrow_mut() = shells);
        ShellsOnThisPc
    }
}

#[cfg(test)]
impl Drop for ShellsOnThisPc {
    fn drop(&mut self) {
        SHELLS_ARE.with(|are| are.borrow_mut().clear());
    }
}

impl Workspace {
    /// The shells that a new tab can open in: those of this PC, looked for now. A window on another computer lists none.
    pub(super) fn shells_here(&self) -> Vec<ListedShell> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let mut shells = installed();
        // A new Terminal runs the program that `terminal_command` names where it names one, so no shell of the list is the one that a new tab starts with then: none says it is the default.
        if !self.config.terminal_command.trim().is_empty() {
            for shell in &mut shells {
                shell.default = false;
            }
        }
        shells
    }

    /// A shell of the palette or of the menu of the plus was picked: a new Terminal tab that runs it, in the folder of the pane in front. A list can be a while old: a program that is
    /// gone since it was made is said in a line of the window and no tab is made of it (never a dead pane, as `terminal_program` has it).
    pub(super) fn open_shell_tab(&mut self, shell: &ListedShell, window: &mut Window, cx: &mut Context<Self>) {
        if !shell.program.is_file() {
            self.notice(tr_f!("{name} was not found at {place}, so no tab was opened", name = shell.name.as_str(), place = shell.place()), true, cx);
            return;
        }
        let cwd = self.current_directory(cx);
        let words = shell.words_in(cwd.as_deref());
        self.open_tab_with_program(cwd, None, Some(words), window, cx);
    }
}
