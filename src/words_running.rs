//! The words of what runs and what works, said once (`build157`, the study `research34`).
//!
//! `running` meant five things in the window: an agent that works, the tool it runs, a process in a pane, a subagent and a pull request's
//! check; and a process had three names, `Programs`, `Processes` and `Running`. The rule is one sentence: an AGENT works (it is Working, it
//! Needs you, it is Done) and a PROCESS runs (it is called a process, and the state of its row is Running). This file holds the words that
//! follow from it and the few that are made from a count, so that a place of the window asks for them here and writes none of its own;
//! `tests` reads the files of the window and fails for a place that does. `Running` stays where it says that a pull request's check runs or
//! the tool that an agent is using at this moment: those are not the processes of a pane.

/// What a process is called in the window, and how a Stop that was asked of it is worded. The words of a Stop are the program's own, told by
/// what it did (`running::StopState`), and the window does not guess them.
pub(crate) struct Processes {
    /// What a line, a title or a label that names them says: the menu line `Processes · 2`, the card of a tab `Processes: 2 / 3`.
    pub(crate) name: &'static str,
    one: &'static str,
    many: &'static str,
    /// What the card of a pane's processes and the tooltip of the word in its head say.
    pub(crate) in_this_pane: &'static str,
    /// The press that asks a process to end.
    pub(crate) stop: &'static str,
    /// The press, on the row of a command that has run in the foreground for a while, that ends that command and goes no further (`b2047`).
    pub(crate) stop_command: &'static str,
    /// What a row says of a process that was asked to stop a moment ago and is still there.
    pub(crate) asked: &'static str,
    /// What a row says of a process that is there still after the wait, and the press that ends it with no more asking.
    pub(crate) still_running: &'static str,
    pub(crate) stop_anyway: &'static str,
    /// The press after a signal that could not be sent.
    pub(crate) try_again: &'static str,
    /// The words before the reason that a signal could not be sent (`did_not_stop`).
    did_not_stop: &'static str,
    /// What a row of the tray calls a program whose name is nothing but space.
    pub(crate) unnamed: &'static str,
}

impl Processes {
    /// A count of them as the head of a pane says it: `1 process`, `3 processes`.
    pub(crate) fn count(&self, n: usize) -> String {
        format!("{n} {}", if n == 1 { self.one } else { self.many })
    }

    /// What a row says when the signal could not be sent: the program's reason, in a person's words, after the colon; no colon where there is none.
    pub(crate) fn did_not_stop(&self, why: &str) -> String {
        if why.is_empty() { self.did_not_stop.to_string() } else { format!("{}: {why}", self.did_not_stop) }
    }

    /// The line of the tray after its last row, where more programs run than it has rows for: `and 3 more`.
    pub(crate) fn and_more(&self, n: usize) -> String {
        format!("and {n} more")
    }
}

pub(crate) const PROCESSES: Processes = Processes {
    name: "Processes",
    one: "process",
    many: "processes",
    in_this_pane: "Processes in this pane",
    stop: "Stop",
    stop_command: tr_const!("Stop command"),
    asked: "Asked to stop",
    still_running: "Still running",
    stop_anyway: "Stop anyway",
    try_again: "Try again",
    did_not_stop: "It did not stop",
    unnamed: "Unnamed process",
};

/// What an agent that works is called: the word that its state says, and the lines that count the agents that do.
pub(crate) struct AgentsWorking {
    /// The state of an agent that is at its turn: what the live pill of a Thread says, and the Board's column.
    pub(crate) working: &'static str,
    /// What a list of agents is called when it counts them.
    pub(crate) name: &'static str,
}

impl AgentsWorking {
    /// How many of a group are at their turn, as the tooltip of a folded group of tabs says it: `2 working`.
    pub(crate) fn count(&self, n: usize) -> String {
        format!("{n} {}", self.working.to_lowercase())
    }

    /// The roster of the Agents card: `Agents 1 of 2 working`.
    pub(crate) fn roster(&self, working: usize, total: usize) -> String {
        format!("{} {working} of {total} {}", self.name, self.working.to_lowercase())
    }

    /// The head of the rail card's list of helpers: `Agents · 2 working`, or `Agents · 3 done` when none is.
    pub(crate) fn helpers_head(&self, total: usize, working: usize) -> String {
        match working {
            0 => format!("{} \u{b7} {total} done", self.name),
            n => format!("{} \u{b7} {}", self.name, self.count(n)),
        }
    }
}

pub(crate) const AGENTS_WORKING: AgentsWorking = AgentsWorking { working: "Working", name: "Agents" };

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words_test::{literals, not_read, ui_sources, without_test_items};
    use std::collections::BTreeMap;

    /// How a phrase is looked for in the text of a literal.
    #[derive(Clone, Copy, Debug)]
    enum Find {
        /// As the whole text of the literal.
        Whole,
        /// Anywhere in it.
        Part,
    }

    /// The phrases that only this file may write, each with what a place asks for instead: the old words of the five meanings of `running`, and the
    /// words that the table owns. `} at work` is a COUNT of agents or tools that say `n at work`; a sentence that says an agent is at work (`X is at
    /// work. Stop it first`) is the prose of another feature and is not what the study retired.
    const OURS: &[(&str, Find, &str)] = &[
        ("} at work", Find::Part, "`AGENTS_WORKING.count`: an agent is Working"),
        ("Programs in this pane", Find::Part, "`PROCESSES.in_this_pane`"),
        ("Running in this pane", Find::Part, "`PROCESSES.in_this_pane`"),
        ("Programs: {", Find::Part, "`PROCESSES.name`"),
        ("Subagents {", Find::Part, "`AGENTS_WORKING.roster`"),
        ("{} running", Find::Whole, "`PROCESSES.count`"),
        ("Asked to stop", Find::Part, "`PROCESSES.asked`"),
        ("Still running", Find::Part, "`PROCESSES.still_running`"),
        ("Stop anyway", Find::Part, "`PROCESSES.stop_anyway`"),
        ("Stop command", Find::Part, "`PROCESSES.stop_command`"),
        ("It did not stop:", Find::Part, "`PROCESSES.did_not_stop`"),
        ("Force quit", Find::Part, "`PROCESSES.stop_anyway`"),
        ("Did not stop", Find::Whole, "`PROCESSES.still_running`"),
    ];

    /// Where a phrase of `OURS` is still written by a place that has not been mended: the file, the phrase, how many literals say it, and why it
    /// stays. A row goes when its place is mended, and a row that is no longer true fails, so that the list only shrinks.
    const OWED: &[(&str, &str, usize, &str)] = &[
        ("src/settings_ui/teach_page.rs", "} at work", 1, "the Settings sentence `Each agent may have up to six agents at work, one level down` (fix92 chose its words and pinned them in `caps_words`): a count inside a sentence of another feature, told in the report"),
        ("src/chat_ui/turn.rs", "} at work", 1, "the status line of a group of tool calls (`explore \u{b7} 3 calls, 1 at work`) counts calls and not agents, and is not one of the study's places"),
    ];

    fn says(text: &str, phrase: &str, find: Find) -> bool {
        match find {
            Find::Whole => text == phrase,
            Find::Part => text.contains(phrase),
        }
    }

    /// For each file of the window and phrase of `OURS`, how many of the literals that a person may read say it. A literal inside `#[cfg(test)]`
    /// is what a test checks, not what the window says.
    fn written() -> BTreeMap<(String, &'static str), usize> {
        let mut found = BTreeMap::new();
        for (file, source) in ui_sources() {
            if file == "src/words_running.rs" {
                continue;
            }
            let source = without_test_items(&source);
            for lit in literals(&source) {
                if not_read(&lit) {
                    continue;
                }
                for (phrase, find, _) in OURS {
                    if says(&lit.text, phrase, *find) {
                        *found.entry((file.clone(), *phrase)).or_insert(0) += 1;
                    }
                }
            }
        }
        found
    }

    #[test]
    fn no_place_has_its_own_word() {
        let mut said = written();
        let mut wrong = Vec::new();
        for (file, phrase, count, why) in OWED {
            match said.remove(&(file.to_string(), *phrase)) {
                Some(now) if now == *count => {}
                Some(now) => wrong.push(format!("{file} says `{phrase}` {now} times and OWED says {count} ({why}): a row that is not true is mended to the new fact")),
                None => wrong.push(format!("{file} no longer says `{phrase}`: take its row out of OWED ({why})")),
            }
        }
        for ((file, phrase), count) in said {
            let instead = OURS.iter().find(|(ours, _, _)| *ours == phrase).map_or("", |(_, _, instead)| *instead);
            wrong.push(format!("{file} writes `{phrase}` {count} times: ask {instead} of src/words_running.rs"));
        }
        assert!(wrong.is_empty(), "the words of what runs and what works are the table's:\n{}", wrong.join("\n"));
    }

    #[test]
    fn the_table_counts_and_words_a_stop() {
        assert_eq!(PROCESSES.count(1), "1 process");
        assert_eq!(PROCESSES.count(3), "3 processes");
        assert_eq!(PROCESSES.did_not_stop("not allowed"), "It did not stop: not allowed");
        assert_eq!(PROCESSES.did_not_stop(""), "It did not stop", "a reason of nothing leaves no colon hanging");
        assert_eq!(PROCESSES.and_more(3), "and 3 more");
        assert_eq!(AGENTS_WORKING.count(2), "2 working");
        assert_eq!(AGENTS_WORKING.roster(1, 2), "Agents 1 of 2 working");
        assert_eq!(AGENTS_WORKING.helpers_head(3, 2), "Agents \u{b7} 2 working");
        assert_eq!(AGENTS_WORKING.helpers_head(3, 0), "Agents \u{b7} 3 done");
    }
}
