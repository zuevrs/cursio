//! The summary that carries a Thread on into a new session (`build55_carry_on_summary`).
//!
//! When a session cannot be gone back to (its agent fails `session/load`, its own file is gone) or the account that it ran on has to
//! change, the person's only way on was to start over and tell it all again. This makes what they would have told, with no model: the
//! first message, the newest few, the agent's last answer, the files that were changed, what is still open in the plan and the last
//! error, in plain words under one line that says what the text is. The window puts it in the field of a new session of the same agent,
//! NOT sent: the person reads it, edits it and presses Send.
//!
//! It is made out of the rows of a Thread (`of_rows`) or out of the brief that an agent's own session file gives (`of_brief`: a session
//! that failed to load has no row to read, and its file is what is left). It never holds a tool's raw output, a picture, a path outside
//! the project's folder or anything that the secret filter of the hooks (`report::redact`) would hide, and it is never longer than
//! `MOST` characters. Nothing here touches a window.

use crate::acp::StepStatus;
use crate::chat::{ChatLog, How, Item};
use crate::handoff::{Brief, Builder, Origin};
use std::path::Path;

/// The most a summary may say, in characters: the bound of a hand-off brief, so that the two are read by one measure.
pub const MOST: usize = crate::handoff::DEFAULT_LIMIT;

/// The words on the hairline over a new session, under what stays of the old one.
pub const EARLIER_SESSION: &str = tr_const!("Earlier session");

/// The last line of a summary: it asks the agent to go on from where the earlier session stopped.
pub const CARRY_ON: &str = "Carry on from where it stopped.";

/// How many files are named, however many were changed.
pub const MOST_FILES: usize = 30;

/// How many of the person's messages after the first are kept: the newest ones.
const LAST_MESSAGES: usize = 3;

/// The longest name of a file that is said, in characters; a longer one is not a name that a person could use.
const MOST_NAME: usize = 120;

/// The longest name of an agent that is said, in characters.
const MOST_NAME_OF_AGENT: usize = 60;

/// How much of an error is read: the plain words of it are the first sentence.
const MOST_KEPT_ERROR: usize = 2_000;

/// What a summary is made of, before it is put in words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The agent of the earlier session, as it is called ("Claude Code"); nothing where it is not known.
    pub agent: String,
    /// The first thing the person asked: what the work is for.
    pub first: String,
    /// What the person asked after it, the oldest first: the newest few of them.
    pub later: Vec<String>,
    /// How many messages the person sent in all, which says how many are left out between the first and the newest.
    pub asks: usize,
    /// The first part of what the agent said last.
    pub answer: String,
    /// The files that were changed, by their names inside the folder, in the order they were first touched.
    pub files: Vec<String>,
    /// The steps of the plan that are not done, as the plan has them, and whether each is the one at work.
    pub open: Vec<(StepStatus, String)>,
    /// The last error, in the plain words that the Thread shows it in.
    pub error: String,
}

/// How much of each part a summary keeps. A summary that is too long is made again with the next of these, which keeps less.
struct Level {
    first: usize,
    message: usize,
    messages: usize,
    answer: usize,
    files: usize,
    steps: usize,
    error: usize,
}

const LEVELS: [Level; 5] = [
    Level { first: 1_200, message: 500, messages: LAST_MESSAGES, answer: 1_500, files: MOST_FILES, steps: 12, error: 300 },
    Level { first: 800, message: 300, messages: LAST_MESSAGES, answer: 1_000, files: 20, steps: 8, error: 240 },
    Level { first: 500, message: 200, messages: 2, answer: 600, files: 10, steps: 6, error: 160 },
    Level { first: 300, message: 120, messages: 1, answer: 300, files: 5, steps: 4, error: 120 },
    Level { first: 160, message: 80, messages: 0, answer: 160, files: 0, steps: 3, error: 80 },
];

// ---- what is known ---------------------------------------------------------------------------------------------------------------

/// The facts of a Thread's rows: what the person asked, what the agent said last, the files that its tools changed (inside `folder`), the
/// plan as it stood and the error that the newest turn ended in. The brief that the hand-off makes is what reads the rows (it keeps each
/// text within a bound and takes the secrets out of it), so a Thread's summary and a hand-off say the same things of one Thread.
pub fn facts_of_rows(items: &[Item], agent: &str, folder: &Path) -> Facts {
    let mut builder = Builder::new();
    for item in items {
        builder.push(item);
    }
    let brief = builder.finish(origin_of(agent, folder), &[]);
    facts_of_brief(&brief, last_error(items).as_deref())
}

/// The facts of a brief (`Brief::from` makes one of rows, `handoff::read_file` of an agent's file) and the last error, where there is one.
pub fn facts_of_brief(brief: &Brief, error: Option<&str>) -> Facts {
    let later: Vec<String> = brief.asked.iter().skip(1).cloned().collect();
    // The brief keeps the first and the last five; the newest few of those are what is said.
    let later = later[later.len().saturating_sub(LAST_MESSAGES)..].to_vec();
    Facts {
        agent: one_line(&brief.origin.product, MOST_NAME_OF_AGENT),
        first: brief.goal.clone(),
        later,
        asks: brief.asks,
        answer: brief.last.clone(),
        files: brief.touched.iter().filter(|name| is_a_name_inside(name)).cloned().collect(),
        open: brief.plan.iter().filter(|step| step.status != StepStatus::Done).map(|step| (step.status, step.what.clone())).collect(),
        error: error.map(|words| crate::report::redact(&one_line(words, MOST_KEPT_ERROR))).unwrap_or_default(),
    }
}

fn origin_of(agent: &str, folder: &Path) -> Origin {
    Origin { product: agent.to_string(), session: None, folder: folder.to_string_lossy().into_owned(), branch: None }
}

/// What the newest turn ended in, when it ended in a failure: the words of the line that ends a failed turn, else the last note of the
/// program that is a failure (what the window said of a press that it could not carry out is not what went wrong), in the plain words
/// that the Thread shows it in. An error of a turn before the newest is over, and is not carried.
fn last_error(items: &[Item]) -> Option<String> {
    let since = items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).unwrap_or(0);
    let turn = &items[since..];
    let ended = turn.iter().rev().find_map(|item| match item {
        Item::Footer { how: How::Failed, words, .. } if !words.trim().is_empty() => Some(words.as_str()),
        _ => None,
    });
    let said = || {
        turn.iter().rev().find_map(|item| match item {
            Item::Note { text, bad: true } if !text.trim().is_empty() && !crate::chat_states::is_refusal(text) => Some(text.as_str()),
            _ => None,
        })
    };
    let raw = ended.or_else(said)?;
    // A very long error is read for its first words only: the plain words are the first sentence of it.
    let line = crate::chat_states::plain_error(crate::graphemes::head(raw, MOST_KEPT_ERROR)).line;
    Some(line).filter(|line| !line.trim().is_empty())
}

/// Whether a name is one that the summary may say: a path inside the folder (the brief writes the ones that are inside as relative to the
/// folder, so what still begins at the root of the disk or at the home folder is outside it), not one that reaches out by `..`, and not
/// one that the secret filter of the hooks would change (a key in the name of a file).
fn is_a_name_inside(name: &str) -> bool {
    let name = name.trim();
    let outside = name.starts_with(['/', '~', '\\']) || name.split(['/', '\\']).any(|part| part == "..");
    // A name with a line break in it would break the list of names for the field, though `lines` does not see this one.
    let breaks = name.contains(['\u{2028}', '\u{2029}']);
    !name.is_empty() && !outside && !breaks && crate::report::redact(name) == name
}

// ---- what is said ----------------------------------------------------------------------------------------------------------------

/// The summary of a Thread's rows, or none where the person said nothing in it (there is nothing to carry on from).
pub fn of_rows(items: &[Item], agent: &str, folder: &Path) -> Option<String> {
    summary_of(&facts_of_rows(items, agent, folder))
}

/// The summary of a brief, or none where the person asked nothing in it.
pub fn of_brief(brief: &Brief, error: Option<&str>) -> Option<String> {
    summary_of(&facts_of_brief(brief, error))
}

/// The facts as words, in at most `MOST` characters, or none where the person asked nothing: a session in which nothing was said has no
/// work to carry on, and the door that offers the summary is not shown for it.
pub fn summary_of(facts: &Facts) -> Option<String> {
    if facts.first.trim().is_empty() {
        return None;
    }
    for level in &LEVELS {
        let text = crate::report::redact(&render(facts, level));
        if text.chars().count() <= MOST {
            return Some(text);
        }
    }
    // Not even the least fits (a name of an agent that is a page long): the head of the least, cut at a paragraph.
    let text = crate::report::redact(&render(facts, &LEVELS[LEVELS.len() - 1]));
    Some(cut_whole(&text, MOST).0)
}

/// The one line that says what the text is, and whom it is from.
fn head_line(agent: &str) -> String {
    let whom = if agent.is_empty() { "an earlier session".to_string() } else { format!("an earlier session with {agent}") };
    format!("This is a summary of {whom}, not the session itself: look at the files yourself before you rely on it.")
}

/// Every line of a text as a quotation: what the person or the agent wrote cannot then be taken for a heading of the summary.
fn quoted(text: &str) -> String {
    // A line and a paragraph separator break a line for the field though `lines` does not see them: they are made line breaks here.
    text.replace(['\u{2028}', '\u{2029}'], "\n").lines().map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// What is left out of a list, as the end of its last line: `and 10 more files`.
fn more(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("and 1 more {one}") } else { format!("and {n} more {many}") }
}

/// A text as ONE short line of words: every control character and every line break is a blank, runs of blanks are one, and it is cut whole
/// at `most`. What an agent calls itself and what an error says are not trusted to be one line, or to be free of what a terminal acts on.
fn one_line(text: &str, most: usize) -> String {
    let spaced: String = text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    short(&spaced.split_whitespace().collect::<Vec<_>>().join(" "), most)
}

fn render(facts: &Facts, level: &Level) -> String {
    let mut out = head_line(&facts.agent);
    out.push_str("\n\nFirst message:\n");
    out.push_str(&quoted(&cut_whole(facts.first.trim(), level.first).0));
    let later = facts.later.len().min(level.messages);
    if later > 0 {
        let between = facts.asks.saturating_sub(1 + later);
        out.push_str("\n\nLater messages, the newest last:\n");
        if between > 0 {
            out.push_str(&format!("({} in between left out)\n", count(between, "message", "messages")));
        }
        let shown: Vec<String> = facts.later[facts.later.len() - later..].iter().map(|text| quoted(&cut_whole(text.trim(), level.message).0)).collect();
        out.push_str(&shown.join("\n\n"));
    }
    if !facts.answer.trim().is_empty() {
        let agent = facts.agent.trim();
        out.push_str(&format!("\n\nThe last thing {} said:\n", if agent.is_empty() { "the agent" } else { agent }));
        out.push_str(&quoted(&cut_whole(facts.answer.trim(), level.answer).0));
    }
    if !facts.files.is_empty() && level.files > 0 {
        let wanted = facts.files.len().min(level.files);
        out.push_str(&format!("\n\nFiles changed ({}):\n", facts.files.len()));
        for name in &facts.files[..wanted] {
            out.push_str(&format!("- {}\n", short(name, MOST_NAME)));
        }
        if facts.files.len() > wanted {
            out.push_str(&format!("- {}\n", more(facts.files.len() - wanted, "file", "files")));
        }
        out.truncate(out.trim_end().len());
    }
    if !facts.open.is_empty() {
        out.push_str("\n\nStill open in the plan:\n");
        for (status, step) in facts.open.iter().take(level.steps) {
            let mark = if *status == StepStatus::Doing { "[~]" } else { "[ ]" };
            let note = if *status == StepStatus::Doing { " (in progress)" } else { "" };
            out.push_str(&format!("- {mark} {}{note}\n", one_line(step, 160)));
        }
        if facts.open.len() > level.steps {
            out.push_str(&format!("- {}\n", more(facts.open.len() - level.steps, "step", "steps")));
        }
        out.truncate(out.trim_end().len());
    }
    if !facts.error.trim().is_empty() {
        out.push_str("\n\nThe last error:\n");
        out.push_str(&quoted(&cut_whole(facts.error.trim(), level.error).0));
    }
    // What the person gets when they press Send without a word of their own: the agent is asked to go on, not left with news and no ask.
    out.push_str("\n\n");
    out.push_str(CARRY_ON);
    out
}

/// The start of a text that is no more than `most` characters, with a mark where it was cut, never inside a cluster (`graphemes`).
fn short(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(text, most.saturating_sub(1)).trim_end())
}

/// The start of a text that is no more than `most` characters, cut as whole as it can be: at the last paragraph, else the last sentence,
/// else the last word that the cut leaves, and always between whole clusters (`graphemes`), with a mark where it was cut. A cut that
/// would leave less than a third of what is allowed is not worth a tidy end, and is made at the word or the letter. Whether it was cut.
fn cut_whole(text: &str, most: usize) -> (String, bool) {
    if text.chars().count() <= most {
        return (text.to_string(), false);
    }
    let head = crate::graphemes::head(text, most.saturating_sub(1));
    let worth = head.len() / 3;
    let paragraph = head.rfind("\n\n").filter(|at| *at >= worth);
    let sentence = || {
        let ends = [". ", "! ", "? ", ".\n", "!\n", "?\n"];
        ends.iter().filter_map(|end| head.rfind(end)).max().map(|at| at + 1).filter(|at| *at >= worth)
    };
    let word = || head.rfind(char::is_whitespace).filter(|at| *at >= worth);
    let at = paragraph.or_else(sentence).or_else(word).unwrap_or(head.len());
    // The places above are ends of ASCII marks, so they are edges of clusters unless a mark was joined to one: never trust, look.
    let at = if is_edge(head, at) { at } else { head.len() };
    (format!("{}\u{2026}", head[..at].trim_end()), true)
}

/// Whether `at` is where a cluster of `text` ends.
fn is_edge(text: &str, at: usize) -> bool {
    use unicode_segmentation::UnicodeSegmentation;
    at <= text.len() && text.is_char_boundary(at) && (at == text.len() || text.grapheme_indices(true).any(|(start, _)| start == at))
}

// ---- when it is offered ----------------------------------------------------------------------------------------------------------

/// How many turns of the Thread are over: those that ended in a line of their own (`Item::Footer`), and those that an agent told again
/// when a session was gone back to, which have no such line (`ChatLog::history`).
pub fn finished_turns(log: &ChatLog) -> usize {
    let footers = log.items.iter().filter(|item| matches!(item, Item::Footer { .. })).count();
    let told_again = log.items[..log.history.min(log.items.len())].iter().filter(|item| matches!(item, Item::User { queued: false, .. })).count();
    footers + told_again
}

/// Whether a Thread offers `Continue from a summary` in the palette: one turn is over at the least, and either nothing is at work now
/// (a turn that goes on would be cut off by the new session, and its words are not yet the end of it) with no ask that waits for an
/// answer, or the agent has hung up (`over`: nothing is at work in a Thread whose agent is gone, whatever its last turn was doing).
pub fn offered(log: &ChatLog) -> bool {
    (log.over || (log.working.is_none() && log.asked().is_none())) && finished_turns(log) > 0
}

/// What stays above the new session, from the rows of the old one: the person's messages, the agent's answers and the line of each turn that
/// ended well, and then the line that marks it as the earlier one (`EARLIER_SESSION`). A turn that ended in a failure keeps no line of its
/// end, so that the new Thread does not offer to try it again (`ChatLog::retry` reads the last such line). Nothing at all where there is
/// nothing to mark: the hairline is for rows that are there.
pub fn kept_rows(items: &[Item]) -> Vec<Item> {
    let mut kept: Vec<Item> = items
        .iter()
        .filter(|item| matches!(item, Item::User { queued: false, .. } | Item::Said(_) | Item::Footer { how: How::Fine, .. }))
        .cloned()
        .collect();
    if !kept.is_empty() {
        kept.push(Item::Note { text: tr!(EARLIER_SESSION).to_string(), bad: false });
    }
    kept
}

#[cfg(test)]
mod tests;
