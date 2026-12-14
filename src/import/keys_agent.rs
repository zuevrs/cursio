//! What a person's own agent is given to finish moving the keys in: the brief. It says what Cursio read of the key files of the old terminals, in
//! the words of `[keys]` (their key, what it does there, Cursio's command and the word to write), the keys that have no command and why, where the
//! config is, how a key is written there, and what the agent may and may not do. It is a pure function of what was read, so a test pins it and the
//! dialog can show it whole before anything is sent; and the line that starts the agent with it is here too, as text.
//!
//! The agent that gets it is the person's own: the dialog starts it as a click on its card does, in a pane of its own, and the person reads and
//! answers it there. Nothing here runs a program; the one thing written is the file that a long brief goes by (`line_for`).

use super::keys_cli::Block;
use std::path::Path;

/// An agent that can be asked to finish the job: the name the dialog shows, and the line that starts its own screen, which the dialog hands back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentChoice {
    pub title: String,
    pub command: String,
}

/// The most rows that the brief holds in its tables, over all the terminals together: it is the agent's first message, and a person's own keys
/// are a few dozen. The rest are counted, and the agent is told to read the files.
pub(crate) const MOST_ROWS: usize = 100;

/// A text on one line: a control character (a newline in a path) is a space.
fn plain(text: &str) -> String {
    text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect()
}

/// The brief. `config_file` is the settings file that the agent edits and `prefix` its `keymap_prefix` where the person has one.
pub fn brief(blocks: &[Block], config_file: &Path, prefix: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(
        "I moved to Cursio, an agentic development environment for coding agents, and I want the keys I used in my old terminal to work there. \
         Cursio read the key files that my old terminals left and made the lists below. Please finish this in Cursio's settings file.\n\n",
    );
    out.push_str(&format!("Cursio's settings file: {}\n", plain(&config_file.display().to_string())));
    out.push_str("Cursio reads it again when it is saved. If the file is not there yet, create it with only the lines you add.\n");
    match prefix {
        Some(prefix) => out.push_str(&format!("It sets keymap_prefix = \"{}\" already, so a key after the prefix follows that one.\n", plain(prefix))),
        None => out.push_str("It has no keymap_prefix yet.\n"),
    }
    out.push_str("\nHow the keys are written there:\n");
    out.push_str("- The file has a [keys] table: one line for each command of Cursio's, named by its id, with the keys that run it, for example: new-tab = [\"cmd-t\", \"ctrl-alt-t\"]\n");
    out.push_str("- A line REPLACES the keys Cursio gives that command, so write the keys the command has as well when they should stay. Settings, Keyboard lists every command with its keys.\n");
    out.push_str("- A key is its modifiers and its key joined with dashes, in this order: ctrl, alt, cmd, shift. For example cmd-shift-p, ctrl-alt-left, cmd-1.\n");
    out.push_str("- A key that comes after the prefix key is written as prefix c. The prefix key itself is the line keymap_prefix = \"ctrl-a\" above the tables.\n");

    let mut room = MOST_ROWS;
    let mut unlisted = 0usize;
    for block in blocks {
        out.push_str(&format!("\nFrom {} ({}):\n", block.source.title(), plain(&block.path.display().to_string())));
        let read = match &block.read {
            Ok(read) => read,
            Err(problem) => {
                out.push_str(&format!("This file could not be read: {}\n", plain(problem)));
                continue;
            }
        };
        if read.plans.is_empty() {
            out.push_str("It has no keys that Cursio can read.\n");
        }
        if let Some(plan) = &read.prefix {
            match (&plan.word, &plan.why) {
                (Some(word), _) => out.push_str(&format!("Its prefix key is {}: in Cursio that is keymap_prefix = \"{word}\".\n", plan.found.key)),
                (None, why) => out.push_str(&format!("Its prefix key is {}, which Cursio cannot have as a prefix: {}\n", plan.found.key, plain(why.as_deref().unwrap_or_default()))),
            }
        }
        let mapped: Vec<_> = read.plans.iter().filter(|plan| plan.is_mapped()).collect();
        let left: Vec<_> = read.plans.iter().filter(|plan| !plan.is_mapped()).collect();
        if !mapped.is_empty() {
            out.push_str("Keys that have a command in Cursio (their key | what it does there | Cursio's command | the word to write):\n");
            for plan in mapped {
                if room == 0 {
                    unlisted += 1;
                    continue;
                }
                room -= 1;
                out.push_str(&format!("  {} | {} | {} | {}\n", plan.found.key, plan.found.does, plan.ours.unwrap_or_default(), plan.line.as_deref().unwrap_or_default()));
            }
        }
        if !left.is_empty() {
            out.push_str("Keys that have no command in Cursio (their key | what it does there | why):\n");
            for plan in left {
                if room == 0 {
                    unlisted += 1;
                    continue;
                }
                room -= 1;
                out.push_str(&format!("  {} | {} | {}\n", plan.found.key, plan.found.does, plain(plan.why.as_deref().unwrap_or_default())));
            }
        }
        for note in &read.notes {
            out.push_str(&format!("Note: {}\n", plain(note)));
        }
    }
    if unlisted > 0 {
        out.push_str(&format!("\n{unlisted} more keys are in the files above and are not listed here: read the files.\n"));
    }

    out.push_str("\nWhat I ask of you:\n");
    out.push_str("1. Read the settings file first. Keep every line that is there: what I set already is mine, and a command that has a line in [keys] stays as it is.\n");
    out.push_str("2. Write only lines of the [keys] table (and keymap_prefix, only when a key after a prefix needs one). Change nothing else in the file.\n");
    out.push_str("3. For the keys that have a command, write the lines the list gives. For a key that has none, write a line only if it clearly matches a command of Cursio's, and tell me which and why; if you are not sure, leave it out.\n");
    out.push_str("4. Show me the whole file as it would be before you save it, and wait for my answer.\n");
    out.push_str("5. After you save, tell me which keys you left out, and why.\n");
    out
}

/// The line typed in a fresh shell to start `command` (an agent's own screen, as the list of agents has it) with `brief` as its first message: the
/// agent takes it as its first message when it starts, so nothing is typed into a screen that has no prompt yet. None where the agent has no way to
/// take a first message on its command line. The brief is spelled for sh, which is the shell of a Mac, of a Linux and of a Computer that the window talks to.
pub fn start_line(command: &str, brief: &str) -> Option<String> {
    start_line_in(crate::os_shell::Dialect::Posix, command, brief)
}

/// `start_line` for the shell of this `dialect`: the brief is one word of that shell (`handoff::word_in`), where `start_line` spells it for sh and a PowerShell that is typed it reads a
/// `'` of the brief as the end of the word. None as well where that shell has no spelling of the brief: it has line breaks, which are keys to the line editor of PowerShell and of `cmd`.
pub fn start_line_in(dialect: crate::os_shell::Dialect, command: &str, brief: &str) -> Option<String> {
    let program = crate::agents::binary_of(command)?;
    let name = Path::new(program).file_name()?.to_str()?;
    let flag = crate::agents::first_words_flag(name)?;
    Some(format!("{command} {flag}{}", crate::handoff::word_in(dialect, brief)?))
}

/// The line that starts `command` with `brief` as its first message: the brief typed as it is when that line is short enough to be typed, and a line
/// that reads it from a file written in `dir` when it is not (`handoff::typed_or_from_file`: a file only its owner reads, which the line removes as the
/// shell reads it, written for `shell`, the one that will read the line; one that has no such line is typed the brief whole). None where the agent takes
/// no first message on its command line.
pub fn line_for(command: &str, brief: &str, dir: &Path, now: u64, shell: &str) -> Option<String> {
    let typed = start_line_in(crate::os_shell::dialect_of(Path::new(shell)), command, brief)?;
    Some(crate::handoff::typed_or_from_file(command, typed, brief, "moving in", dir, now, shell))
}

/// Whether `command` can be given the brief as its first message.
pub fn takes_a_brief(command: &str) -> bool {
    start_line(command, "x").is_some()
}

/// `agents` with the ones that were used last first. `last` is the ids of the agents as the projects used them, the latest first (an id is the
/// catalogue's: the slug of the agent's name); an agent that was never used keeps the place it had, after them.
pub fn last_used_first(mut agents: Vec<AgentChoice>, last: &[String]) -> Vec<AgentChoice> {
    agents.sort_by_key(|agent| {
        let id = crate::catalogue::slug(&agent.title);
        last.iter().position(|used| *used == id).unwrap_or(usize::MAX)
    });
    agents
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod dialect_tests;
