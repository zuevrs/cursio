//! A command that the agent put in the background, kept for the Thread after its call, its turn and a Stop (`VendorAcpQuirks::background_command`). Droid, Hermes Agent, Grok, Gemini CLI and Devin were seen to leave
//! such a command running 45 seconds after `session/cancel`, and with the turn over no call is open to say so: the note belongs to the session, as the background tasks of the apps that keep a list of them do.
//!
//! The agent says it in the words of the call that began the command (the card reads them) or, for Grok, in a notice of its own. What the engine keeps is a row of the roster, as it keeps a background task that an
//! adapter told (`async_task_spawned`): a row of the kind `shell` that runs apart from its turn, which the tray draws under the programs with the command's words and no Stop (none of the five said that it takes
//! one). It is no helper: the rail is told nothing and the Thread draws no card for it, and a turn that leaves it is finished and not done for now, as it was before the row existed (`Subagent::wakes_nobody`).
//!
//! WHEN IT GOES: when the agent says its end (Grok's notice); when the end that follows a Stop found commands to end, for the cards that end them, and the Thread says that the command was ended (`command_end.rs`);
//! when a look at the processes finds a program of the command's name left running, which the tray lists as the program it is, with its own Stop and its time, and says better than this row does
//! (`background_covered`); when the agent said the number of the process (Droid, Gemini CLI) and a look at the processes no longer has it (`background_gone`); when the next turn begins, for a card that gives up what it cannot see the end of (`background_given_up`: Hermes Agent), as stopped and with a note that the command is not known to run; or when the agent's program ends, as the window closes every row that
//! nothing can end any longer. What is told again makes no second row, and a start that comes after the end does not bring the command back. What a session says again as it is loaded is history, and makes none.

use super::*;

/// How long a command's row stands before a look at the processes may end it for not having the command's process: a look that was taken just before the process began is no word of its end.
const GONE_AFTER: Duration = Duration::from_secs(3);

/// How many letters of a command its row keeps: the window cuts it to a line of the tray, and a roster of more than `osc::REPORT_LIMIT` bytes is dropped whole.
const MOST_COMMAND: usize = 200;

/// Whether `row` is a command in the background that this module kept and that still runs as far as anything has said.
fn is_background(row: &plan::Subagent) -> bool {
    row.wakes_nobody && row.detached && row.task_type.as_deref() == Some("shell") && !row.status.is_over()
}

impl Engine {
    /// A telling of a call: whether it says, in the words of the card of this agent, that a command went to the background. Only a command's call is asked about (a file that holds the words is no command).
    pub(super) fn learn_background(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.chat.on || self.is_replaying() {
            return;
        }
        let Some(call) = text(update, "toolCallId") else { return };
        let found = {
            let Some(card) = self.vendor() else { return };
            let Some((kind, words)) = self.transcript.call_words(call) else { return };
            if kind != "execute" {
                return;
            }
            card.acp_quirks.background_command(&words, update)
        };
        let Some(found) = found else { return };
        let id = found.task.unwrap_or_else(|| call.to_string());
        if self.background_begins(&id, &found.command, out)
            && let Some(pid) = found.pid
        {
            self.background_pids.push((id, pid, self.now));
        }
    }

    /// A command in the background, or its end, said in a notice of the agent's own (`VendorRpcAction::BackgroundTask`). The end of a command that was never seen to begin comes to nothing, and what is over stays over.
    /// The row ends as the notice says the command ended: completed, failed where it left with an error or a signal, stopped where it was killed on purpose.
    pub(super) fn background_told(&mut self, id: &str, command: Option<&str>, ended: Option<plan::AgentStatus>, out: &mut Vec<Out>) {
        if self.is_replaying() {
            return;
        }
        let Some(how) = ended else {
            self.background_begins(id, command.unwrap_or_default(), out);
            return;
        };
        let at_work = self.chat.roster.agents().iter().any(|row| row.id == id && !row.status.is_over());
        if at_work && self.background_over(id, how) {
            self.tell_roster(out);
        }
    }

    /// The row of a command that began. One that is there already (told again by the call and by a notice) stays as it is, and so does one that is over: a late word of the start does not begin it again. Whether
    /// the row is new.
    fn background_begins(&mut self, id: &str, command: &str, out: &mut Vec<Out>) -> bool {
        if id.trim().is_empty() || self.chat.roster.agents().iter().any(|row| row.id == id) {
            return false;
        }
        let words = cut(command, MOST_COMMAND);
        let row = plan::Subagent {
            id: id.to_string(),
            agent: "shell".to_string(),
            description: words.clone(),
            task: words,
            status: plan::AgentStatus::Running,
            detached: true,
            task_type: Some("shell".to_string()),
            wakes_nobody: true,
            ..plan::Subagent::default()
        };
        if self.chat.roster.told_by_task("", vec![row]) {
            self.tell_roster(out);
        }
        true
    }

    /// The row `id` is over, as `how` says: completed where the agent said the end or another row lists the program, stopped where the Thread ended the command. Whether the roster changed.
    fn background_over(&mut self, id: &str, how: plan::AgentStatus) -> bool {
        self.chat.roster.told_by_task("", vec![plan::Subagent { id: id.to_string(), status: how, ..plan::Subagent::default() }])
    }

    /// The end that follows a Stop found commands to end and the Thread said that the command was ended (`command_end.rs`): the commands in the background that the agent had said went on are among what was ended, as
    /// far as anything says, and their rows are over, stopped and not completed, since nobody said that they completed.
    pub(super) fn background_stopped(&mut self, out: &mut Vec<Out>) {
        let at_work: Vec<String> = self.chat.roster.agents().iter().filter(|row| is_background(row)).map(|row| row.id.clone()).collect();
        let mut changed = false;
        for id in at_work {
            changed |= self.background_over(&id, plan::AgentStatus::Aborted);
        }
        if changed {
            self.tell_roster(out);
        }
    }

    /// A look at the processes has told the tray its programs: a command in the background whose program is among them is the one that the tray lists now, with its own time and its own Stop, so its row of this kind
    /// steps aside. A command whose program no look finds (it has left the agent's own tree) keeps its row, which is all there is to say of it.
    pub(super) fn background_covered(&mut self, out: &mut Vec<Out>) {
        let left = self.tray.listed(self.now);
        if left.is_empty() {
            return;
        }
        let covered: Vec<String> = self
            .chat
            .roster
            .agents()
            .iter()
            .filter(|row| is_background(row))
            .filter(|row| left.iter().any(|program| names_the_program(&row.description, &program.name)))
            .map(|row| row.id.clone())
            .collect();
        let mut changed = false;
        for id in covered {
            changed |= self.background_over(&id, plan::AgentStatus::Completed);
        }
        if changed {
            self.tell_roster(out);
        }
    }

    /// A turn begins. For a card that gives up the commands that its agent put in the background (`background_given_up_note`: Hermes Agent starts them outside its own tree and says nothing of their end), the rows that an earlier
    /// turn left standing, whose program no look has listed (`background_covered` takes those away as completed), are over: stopped and never completed, for nobody said that they ended, and the Thread says in the card's words that
    /// they are not known to run. A row that the turn itself makes comes after this. Nothing for any other card.
    pub(super) fn background_given_up(&mut self, out: &mut Vec<Out>) {
        let left = self.tray.listed(self.now);
        let standing: Vec<(String, String)> = self
            .chat
            .roster
            .agents()
            .iter()
            .filter(|row| is_background(row))
            .filter(|row| !left.iter().any(|program| names_the_program(&row.description, &program.name)))
            .map(|row| (row.id.clone(), row.description.clone()))
            .collect();
        if standing.is_empty() {
            return;
        }
        let commands: Vec<&str> = standing.iter().map(|(_, command)| command.as_str()).collect();
        let Some(note) = self.vendor().and_then(|card| card.acp_quirks.background_given_up_note(&commands)) else {
            return;
        };
        for (id, _) in &standing {
            self.background_over(id, plan::AgentStatus::Aborted);
        }
        self.tell_roster(out);
        self.window(out, chat::Event::Note { text: note.clone(), bad: false });
        let shown = self.look.dim(&format!("  {note}"));
        self.line(out, Block::Tool, &shown);
    }

    /// A look at the processes under the agent that has not the process that the agent said a command went to: the command is over, for the agent says no end of it (Droid: `Background process started (PID: N)`, Gemini CLI: `Command moved to background (PID: N)`, and
    /// no frame after either), and a row that stood for ever would keep the Thread awake and the Manager looking at it. Completed and not stopped, as a command that ended by itself is. Only a look that came `GONE_AFTER`
    /// after the row was made counts, and never one that was cut short (`running::MOST_SEEN`), whose list had no room for the process. A row that names no process (the other agents') is never ended here: its
    /// program may run where no look reaches (Hermes Agent starts commands outside the agent's tree).
    pub(super) fn background_gone(&mut self, seen: &[crate::running::Seen], out: &mut Vec<Out>) {
        let rows: Vec<String> = self.chat.roster.agents().iter().filter(|row| is_background(row)).map(|row| row.id.clone()).collect();
        self.background_pids.retain(|(id, ..)| rows.contains(id));
        if self.background_pids.is_empty() || seen.len() >= crate::running::MOST_SEEN {
            return;
        }
        let now = self.now;
        let gone: Vec<String> = self
            .background_pids
            .iter()
            .filter(|(_, pid, since)| now.saturating_sub(*since) >= GONE_AFTER && !seen.iter().any(|process| process.pid == *pid))
            .map(|(id, ..)| id.clone())
            .collect();
        let mut changed = false;
        for id in &gone {
            changed |= self.background_over(id, plan::AgentStatus::Completed);
        }
        self.background_pids.retain(|(id, ..)| !gone.contains(id));
        if changed {
            self.tell_roster(out);
        }
    }

    /// The roster as it stands, told to the window.
    pub(super) fn tell_roster(&mut self, out: &mut Vec<Out>) {
        let items = self.chat.roster.agents().to_vec();
        self.window(out, chat::Event::Subagents { items });
    }
}

/// The program that a word of a command or a name stands for: the word without the marks of quoting round it and without the folders before it, in lower case. Nothing for a word that is only marks.
fn program_of(word: &str) -> String {
    let bare = word.trim_matches(|ch: char| matches!(ch, '"' | '\'' | '`' | '(' | ')' | ';' | '&'));
    bare.rsplit(['/', '\\']).next().unwrap_or(bare).to_ascii_lowercase()
}

/// Whether `command` runs the program that a look called `name` (`running::name_of`: the program, and for a runner what it was told to run): the name's own first word is one of the words of the command, so that
/// `server.js` is the program of `node ./dist/server.js` and `npm` of `npm run dev`. Words that are only marks name nothing.
fn names_the_program(command: &str, name: &str) -> bool {
    let wanted = program_of(name.split_whitespace().next().unwrap_or_default());
    !wanted.is_empty() && command.split_whitespace().map(program_of).any(|word| word == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_named_by_one_of_the_words_of_the_command_that_ran_it() {
        assert!(names_the_program("python3 -c \"import time; time.sleep(91)\"", "python3"));
        assert!(names_the_program("npm run dev", "npm run dev"));
        assert!(names_the_program("node ./dist/server.js --port 3000", "server.js"));
        assert!(names_the_program("(sleep 91 &)", "sleep"));
        assert!(names_the_program("/usr/bin/env FOO=1 /opt/app/Server", "server"));
        assert!(!names_the_program("python3 -c pass", "node"));
        assert!(!names_the_program("python3 -c pass", ""));
        assert!(!names_the_program("", "python3"));
        assert!(!names_the_program("&& ;", "&"), "words that are only marks name no program");
    }
}
