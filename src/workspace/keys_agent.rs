//! The door that the dialog of moving in opens to the person's own agent: which agents can be given the brief of the keys, and the pane that one
//! starts in. What the brief says and the line that starts the agent are `import::keys_agent`; this is only what the window knows: which agents
//! are installed here, which was used last, and where the new pane goes.

use super::*;
use crate::import::keys_agent::{self, AgentChoice};

impl Workspace {
    /// The agents that can be handed the brief, the one used last first: the ones that are installed here, in their own screen, and that take a
    /// first message when they start (an agent that cannot is not offered, and nothing is typed into a screen that has no prompt yet).
    pub fn keys_agents(&self) -> Vec<AgentChoice> {
        let mut out: Vec<AgentChoice> = Vec::new();
        for agent in agents::available(&self.candidates, &self.found, self.machine.is_none()) {
            let forms = [Some(agent.command.as_str()), agent.twin.as_deref()];
            let Some(command) = forms.iter().flatten().find(|command| agents::form_of(command) == Form::Terminal && keys_agent::takes_a_brief(command)) else {
                continue;
            };
            let title = agents::plain(&agent.name).to_string();
            if out.iter().any(|one| one.title == title) {
                continue;
            }
            out.push(AgentChoice { title, command: command.to_string() });
        }
        let last: Vec<String> = self.projects.agents.saved().into_iter().map(|(_, agent)| agent).collect();
        keys_agent::last_used_first(out, &last)
    }

    /// Starts `command` (an agent's own screen) in a new pane to the right of the one the person is in, with `brief` as its first message, as a
    /// click on its card would start it. The pane starts in the config's own folder where that is there, so that an agent that is let into the
    /// folder it starts in can read and write the file it was asked about. A window with no tab gets the agent in a tab. The brief is long, so
    /// it goes to the agent by a file that Cursio writes (`keys_agent::line_for`), and the shell is typed a line of a hundred bytes, written for the
    /// shell that reads it; a shell that has no line to read a file with is typed the brief whole, and the person is told so (b913). A window of a Computer
    /// types it whole, because a file on this Mac is not there for a shell on another one.
    pub fn start_keys_agent(&mut self, command: &str, brief: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let shell = crate::pty::shell_name();
        let line = if self.machine.is_none() {
            keys_agent::line_for(command, brief, &crate::config::data_dir().join("briefs"), crate::asked::unix_now(), &shell)
        } else {
            keys_agent::start_line(command, brief)
        };
        let Some(line) = line else {
            // The agent takes a brief, and the shell has no spelling of it (PowerShell and `cmd` read a line break as a key): that is the shell's, and the agent is not blamed for it.
            return Err(if keys_agent::takes_a_brief(command) {
                tr!("This shell cannot take a message of several lines as its first one, so the agent cannot be handed this").to_string()
            } else {
                tr!("That agent does not take a first message when it starts, so it cannot be handed this").to_string()
            });
        };
        let whole = self.machine.is_none() && crate::handoff::went_whole_for_the_shell(line.len(), &shell, brief);
        let folder = crate::config::config_path().parent().map(Path::to_path_buf).filter(|dir| dir.is_dir());
        let input = Some(format!("{line}\r"));
        if self.tabs.is_empty() {
            self.open_tab(folder, input, window, cx);
        } else if self.split_into(Axis::Columns, folder, input, window, cx).is_none() {
            // No room beside the pane in front: the line says so (`split_into_program`), and nothing was typed.
            return Ok(());
        }
        if whole {
            let who = crate::agents::binary_of(command).unwrap_or(tr!("the agent"));
            self.say_here(crate::handoff::typed_whole_words(&shell, who), false, cx);
        }
        Ok(())
    }
}
