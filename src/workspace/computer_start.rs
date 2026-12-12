//! The start of an agent in the window of a Computer, at the door that names a tile (`start_choice`): the same choice as at the doors of this Mac (`agents::opens_in`, the row `Opens as` of the
//! agent's page in Settings), judged by the programs that the Computer says it has and not by the ones of this Mac. A Thread of Claude Code or Codex goes through an adapter, which is a
//! Node program, and a Computer may have the agent and no adapter: where the Thread is what its person chose and it cannot be started there while the agent's own screen can, the agent opens in
//! its own screen and one line says why. A door that names a form keeps it, and its Thread is then tried as it always was.

use super::*;
use crate::catalogue;

/// What a start on a Computer does.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum There {
    /// A Thread, started as it always was.
    Thread,
    /// The agent's own screen, typed into a shell there by this line; `instead` is set where the person's choice was the Thread and the Computer cannot start it.
    Screen { line: String, instead: bool },
}

/// `There` from what the door asked (`asked`: a form it names, or none), what the person chose for the agent (`chosen`) and the agent as the Computer can start it (`here`: `agents::available` for the
/// programs that the Computer has, none where it has neither form).
pub(super) fn start_there(asked: Option<Form>, chosen: Form, here: Option<&Agent>) -> There {
    let Some(agent) = here else { return There::Thread };
    match (asked.unwrap_or(chosen), agent.line_in(Form::Terminal), agent.line_in(Form::Chat)) {
        (Form::Terminal, Some(line), _) => There::Screen { line: line.to_string(), instead: false },
        (Form::Chat, Some(line), None) if asked.is_none() => There::Screen { line: line.to_string(), instead: true },
        _ => There::Thread,
    }
}

impl Workspace {
    /// How `entry` starts on the Computer of this window, which says that it has the programs `there` (`Told::found`).
    pub(super) fn start_on_computer(&self, entry: &catalogue::Entry, asked: Option<Form>, there: &HashSet<String>) -> There {
        let here = agents::available(&self.candidates, there, false).into_iter().find(|agent| agents::same_agent(&agent.name, &entry.name));
        start_there(asked, agents::opens_in(&self.config, &entry.name), here.as_ref())
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "computer_start_tests.rs"]
mod computer_start_tests;
