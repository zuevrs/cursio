//! Where an agent opens when the door that opens it names no form, on the window's side (`agents::opens_in`, the row `Opens as` of the agent's page in Settings and its key `open_in`).
//! One answer, asked by every door that starts an agent for a person: the tiles of the new tab's page, the rows of the palette, a session that is gone back to, a hit of the one search.
//! A Thread is what an agent opens as where nothing is said. Where its person said the Terminal, the agent's own screen is typed into a shell, as the palette has always typed it,
//! and a tile that was pressed for it makes no Thread first. A door that names a form keeps it: `New Terminal`, `Open in Terminal` and `cursio agent start --terminal` are the
//! Terminal whatever is said here, and `New Thread`, `Open as Thread` and a Manager's helper are the Thread.

use super::*;

impl Workspace {
    /// The line that starts each agent's own screen on this Mac, by the agent's name: the agents as the palette lists them (`agents::available`, the programs that are here), each in its
    /// Terminal form where it has one. Nothing for the window of a Computer: what an agent there is made of is not known from here.
    pub(super) fn screen_lines(&self) -> Vec<(String, String)> {
        if self.machine.is_some() {
            return Vec::new();
        }
        agents::available(&self.candidates, &self.found, true)
            .into_iter()
            .filter_map(|agent| agent.line_in(Form::Terminal).map(|line| (agent.name.clone(), line.to_string())))
            .collect()
    }

    /// The line that starts `name` in its own screen, where it has one that can be started here (`screen_lines`).
    pub(super) fn screen_line_of(&self, name: &str) -> Option<String> {
        self.screen_lines().into_iter().find(|(own, _)| agents::same_agent(own, name)).map(|(_, line)| line)
    }

    /// Whether `name` opens in its own screen at a door that names no form: its person said the Terminal (`agents::opens_in`) and the screen can be started here. Where it cannot (the
    /// program is not here, dsh has no `tui` profile, the window is a Computer's) the agent opens as a Thread, which is what the choice cannot be refused into.
    pub(super) fn opens_in_terminal(&self, name: &str) -> bool {
        agents::opens_in(&self.config, name) == Form::Terminal && self.screen_line_of(name).is_some()
    }

    /// The line that opens `name` in its own screen at a door that asks for `form` (`Some`, a door that names one) or leaves it to the person's choice (`None`). None where the form is
    /// the Thread, or the agent has no screen to open here.
    pub(super) fn screen_line_for(&self, name: &str, form: Option<Form>) -> Option<String> {
        let wants_screen = match form {
            Some(form) => form == Form::Terminal,
            None => agents::opens_in(&self.config, name) == Form::Terminal,
        };
        wants_screen.then(|| self.screen_line_of(name)).flatten()
    }

    /// Whether a session of the one search goes back as a Thread: the Thread where the agent has one for it, unless its person chose the Terminal for the agent and the session has a screen
    /// to go back to; `other` (⌥↵) asks for the form that is not that one, where there is one (`session_as_thread`).
    pub(super) fn session_goes_as_thread(&self, past: &crate::sessions::Past, other: bool) -> bool {
        let thread = past.product.resume_as_chat(&past.id).is_some();
        let local = self.machine.is_none();
        let screen = past.product.has_screen(local) && past.product.resume(&past.id).is_some();
        // The window of a Computer keeps the Thread as the usual form: the choice is for the agents of this Mac.
        let choice = if local { agents::opens_in(&self.config, past.product.name()) } else { Form::Chat };
        session_as_thread(thread, screen, choice, other)
    }
}

/// `session_goes_as_thread` from its facts: whether the agent has a Thread for the session (`thread`), a screen to go back to it in (`screen`), the form its person chose (`choice`), and whether the
/// other form than the usual one was asked for (`other`). Asked for a form that does not exist for the session, the answer is the form that does.
fn session_as_thread(thread: bool, screen: bool, choice: Form, other: bool) -> bool {
    let by_choice = thread && !(screen && choice == Form::Terminal);
    if other { thread && !by_choice } else { by_choice }
}

#[cfg(test)]
#[path = "opens_in_tests.rs"]
mod opens_in_tests;
