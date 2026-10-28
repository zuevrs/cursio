//! What a press on a button of a banner asks of the window. The system tells the app which banner was pressed and which button
//! (`notify::Notifier::respond` checks it is one of ours and still on show) and this turns it into a `Command` that the shell does:
//! the pure half, with no window in it, so that what a button may ask is a table that tests read.
//!
//! The banners themselves are told by `shell/asking.rs`; a script cannot press a banner of the system, so it calls the same function the
//! system's callback calls (`Shell::banner_pressed`, the script step `banner`).

use crate::notify::{self, Action, Response};

/// What the window is asked to do for a press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// The pane that the banner is about comes to the front, and the window with it: what a click on the banner does (`Shell::reveal_pane`).
    Open { machine: Option<String>, pane: u32 },
}

impl Command {
    /// The command for a response. None for a banner whose name is no pane's, and for a button that the window has no command for.
    pub(crate) fn of(response: &Response) -> Option<Command> {
        let (machine, pane) = notify::untag(&response.tag)?;
        match response.action {
            Action::Open => Some(Command::Open { machine, pane }),
            // No banner offers these yet: the window cannot answer for one (`Notifier::ask` is told no line to allow).
            Action::Allow | Action::Deny => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(tag: &str, action: Action) -> Response {
        Response { tag: tag.to_string(), action, ask_id: None, said: None }
    }

    #[test]
    fn a_press_of_open_brings_the_pane_that_the_name_of_the_banner_is_about() {
        assert_eq!(Command::of(&pressed("cursio::7#1790000000123", Action::Open)), Some(Command::Open { machine: None, pane: 7 }));
        assert_eq!(
            Command::of(&pressed("cursio:devbox:12#5", Action::Open)),
            Some(Command::Open { machine: Some("devbox".to_string()), pane: 12 })
        );
        // The name of an ask is the queue's id after `cursio:`, and says the same.
        assert_eq!(Command::of(&pressed("cursio:devbox:3#9", Action::Open)), Some(Command::Open { machine: Some("devbox".to_string()), pane: 3 }));
    }

    #[test]
    fn a_banner_that_is_no_pane_s_asks_nothing() {
        assert_eq!(Command::of(&pressed("other:1", Action::Open)), None);
        assert_eq!(Command::of(&pressed("cursio:x:y", Action::Open)), None);
        assert_eq!(Command::of(&pressed("", Action::Open)), None);
    }
}
