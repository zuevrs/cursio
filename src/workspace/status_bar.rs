//! The status bar of a Thread (`show_status_bar`, b3559) is what its head says of where it works: the folder and the branch, with the door to the Branch view. The switch of the
//! settings is read where the head is drawn, so it comes and goes with the switch and needs no restart.

use super::*;

/// Whether the head of a pane says where it is and its branch: a Terminal pane always does; a Thread unless the person turned the status bar off.
fn says_where(shows_chat: bool, status_bar: bool) -> bool {
    !shows_chat || status_bar
}

impl Workspace {
    /// `says_where`, with the switch of the settings read where the head is drawn.
    pub(super) fn head_says_where(&self, shows_chat: bool) -> bool {
        says_where(shows_chat, self.config.show_status_bar)
    }
}

#[cfg(test)]
mod tests {
    use super::says_where;

    #[test]
    fn a_threads_head_follows_the_switch_and_a_terminals_head_never_does() {
        assert!(says_where(true, true) && !says_where(true, false), "a Thread says where it is unless the bar is off");
        assert!(says_where(false, true) && says_where(false, false), "a Terminal pane says it whatever the switch says");
    }
}
