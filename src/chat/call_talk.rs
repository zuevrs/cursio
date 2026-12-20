//! The words of a spoken call that the Thread's list leaves out while a line stands for them.
//!
//! What a call said is the Thread's own rows. They stay in the log whole and in order, and a Thread that is told again from its session has every one as the session tells it: nothing here takes a row
//! out of the conversation. What the list SHOWS of them is another matter. While the conversation is on, its strip is the one line that says it (`chat_ui::call_strip`), with the phrases behind the
//! picture of lines; once it has ended, the line that it left (`call_note`) is, with the button that brings the phrases back among the rows. So the phrases are left out of the list while one of those
//! stands for them, and only the phrases: a message of the person's that the call handed over, and the agent's last words to it where they are short talk. What the agent did, asked, was refused or
//! failed at, what the person typed or wrote while the call went, a message that waits for its turn, and anything that is not known for certain to be of the call stay among the rows as they were.
//!
//! The answer is a list of row numbers, read from the log each time and kept nowhere, so that it is true of the rows as they are and goes where they go.

use super::{ChatLog, How, Item, call_note};

/// The longest answer, in letters, that is left out of the list as talk. What is said aloud is said in a breath; an answer that runs longer than that is something to read, and the person came for it.
const MOST_TALK: usize = 600;

impl ChatLog {
    /// The numbers of the rows that a line stands for, from the first: each message that a known call handed over and the agent took, and the agent's short answer to it. `live` is the call whose strip
    /// stands over the Thread now, and the words of such a call are left out for as long as it does. A call that ended has its words left out only where the line that it left is in the Thread and says
    /// by the name of a row where the call's words begin (`call_start_of`): a call that left no such line, or one that cannot say it, is left as it was. A message that came after that line (the agent
    /// may tell a message late) is not among them. `shown` are the calls whose words the person asked to see among the rows: they are never left out.
    pub(crate) fn call_talk(&self, live: Option<u64>, shown: &[u64]) -> Vec<usize> {
        // Nothing is asked of the rows where no call is known to have said a message, or none stands over them and none left a line.
        if self.spoken_in.is_empty() || (live.is_none() && self.call_starts.is_empty()) {
            return Vec::new();
        }
        // The messages that a call is known to have said and that the agent has taken, by row. A message that waits for its turn is not a message of the call's yet.
        let mut said: Vec<(usize, u64)> = self
            .spoken_in
            .iter()
            .filter_map(|&(name, call)| Some((self.items.place_of(name)?, call)))
            .filter(|&(at, _)| matches!(self.items.get(at), Some(Item::User { queued: false, .. })))
            .collect();
        said.sort_unstable();
        // The lines that stand for a call, each with the row that ends what it stands for: the strip of the call that is on stands for all of it, and the line that a call left stands for what came before it.
        let mut lines: Vec<(u64, usize)> = live.map(|call| (call, usize::MAX)).into_iter().collect();
        for &(note, _) in &self.call_starts {
            let Some(end) = self.items.place_of(note) else { continue };
            // The line is the call's own only where it says which row the call's words begin at, and that row is a message that a call said.
            let Some(first) = self.call_start_of(end) else { continue };
            let ends_a_call = matches!(self.items.get(end), Some(Item::Note { text, bad: false }) if call_note::read(text).is_some_and(|ended| ended.messages > 0));
            let said_by = said.iter().find(|(at, _)| *at == first).map(|&(_, call)| call);
            if let (true, Some(call)) = (ends_a_call, said_by) {
                lines.push((call, end));
            }
        }
        let mut talk: Vec<usize> = Vec::new();
        for &(at, call) in &said {
            if shown.contains(&call) || !lines.iter().any(|&(line, end)| line == call && at < end) {
                continue;
            }
            talk.push(at);
            talk.extend(self.short_answer_to(at));
        }
        talk.sort_unstable();
        talk.dedup();
        talk
    }

    /// The call that said the message at row `at`, where the Thread knows it (`keep_spoken_in`).
    pub(crate) fn call_of_row(&self, at: usize) -> Option<u64> {
        let name = self.items.id_of(at)?;
        self.spoken_in.iter().find(|(kept, _)| *kept == name).map(|&(_, call)| call)
    }

    /// The call whose words the row at `at` is among, whether it is the message that the call said or the agent's answer to it: the call of the nearest message of the person's at or before it.
    pub(crate) fn call_of_talk(&self, at: usize) -> Option<u64> {
        (0..=at).rev().find_map(|row| matches!(self.items.get(row)?, Item::User { .. }).then(|| self.call_of_row(row))).flatten()
    }

    /// The agent's answer to the message at row `at`, where it is only talk: the last words of the turn that the message began, when that turn ended well and nothing but the end of it stands after those
    /// words. The first end of a turn that comes after the message is the end of its turn, and what the agent says after that, by itself, is no answer to it. Where the person wrote something else
    /// before the turn ended, or the agent went on to work, asked, failed or was stopped after those words, or the turn is still at work, whose words these are or whether they are the last is not for
    /// certain, and none is given.
    fn short_answer_to(&self, at: usize) -> Option<usize> {
        let mut last: Option<usize> = None;
        for next in at + 1..self.items.len() {
            match self.items.get(next)? {
                Item::User { .. } => return None,
                Item::Said(words) => {
                    if !words.trim().is_empty() {
                        last = Some(next);
                    }
                }
                Item::Footer { how, .. } => return last.filter(|&row| *how == How::Fine && self.is_short_talk(row)),
                Item::Checkpoint { .. } | Item::Git(_) => {}
                Item::Note { text, bad: false } if call_note::read(text).is_none() => {}
                // Work, a plan, a question, a failure, a report, or the line that a call left: the words before it were not the last of the turn.
                _ => last = None,
            }
        }
        None
    }

    /// Whether the words at row `row` are talk and no more: no longer than what is said in a breath, and no block of code, table or heading, which are things to read and not to hear.
    fn is_short_talk(&self, row: usize) -> bool {
        let Some(Item::Said(words)) = self.items.get(row) else { return false };
        words.len() <= MOST_TALK * 4
            && words.chars().count() <= MOST_TALK
            && !words.contains("```")
            && !words.lines().any(|line| matches!(line.trim_start().chars().next(), Some('|' | '#')))
    }
}
