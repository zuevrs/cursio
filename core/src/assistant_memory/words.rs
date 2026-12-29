//! How the words of a decision, and the place they came from, are made fit to be kept.
//!
//! The words of a decision are handed to an agent later, so they are held to what a person can read and check: plain text, in the one Unicode form, with no control character in it (a line
//! break is the only one that stays) and nothing that takes no room or turns the text round. The hidden tag characters are the reason: a sentence made of them cannot be seen and can be read
//! by a model, so words that have them are refused whole, never cleaned, and the person says them again. A name that cannot be kept is refused and never cut, so that two long wordings are not
//! made one by a cut at the same place.

use super::Fault;
use super::record::{Reach, Source};
use crate::assistants::names;
use crate::graphemes;

/// The most letters (clusters of them, as a person counts) in the words of one decision. It is what a hand-off carries of one record (`handoff::recall::MOST_LETTERS`): a rule that is cut is no rule, so
/// a longer one is not kept at all.
pub const MOST_TEXT: usize = 400;
/// The most bytes of words that are looked at at all: what is longer is refused whole, so that words of any size cost no more than this to refuse.
const MOST_TEXT_BYTES: usize = 8 * 1024;
/// The most letters in the name of a Thread that is kept to show where a decision came from.
const MOST_TITLE: usize = 80;
/// The longest name, in bytes, of a conversation and of a task.
const MOST_THREAD: usize = 200;
const MOST_TASK: usize = 64;
/// The highest number of a message that is kept.
const MOST_MESSAGE: u32 = 1_000_000;

fn plain_only() -> Fault {
    Fault::Text("the words have to be plain text: no tab or other control character, and nothing that cannot be seen".to_string())
}

/// Whether `text` has a character in it that is not for the eye: one that takes no room or turns the text round, a soft hyphen, or a tag.
fn has_hidden(text: &str) -> bool {
    text.contains('\u{ad}') || graphemes::without_tags(text).1 > 0 || graphemes::without_unseen_keeping_joiners(text) != text
}

/// `raw` as the words of a decision, or why they cannot be: the lines trimmed, a run of blank lines one blank line, nothing before or after them.
pub fn clean(raw: &str) -> Result<String, Fault> {
    if raw.len() > MOST_TEXT_BYTES {
        return Err(Fault::Text(format!("the words have more than {MOST_TEXT} letters")));
    }
    let form = crate::fold::form(raw);
    let mut lines: Vec<String> = Vec::new();
    for line in form.split(['\n', '\r', '\u{2028}', '\u{2029}']) {
        let line = line.replace('\t', " ");
        let line = line.trim();
        if line.chars().any(char::is_control) {
            return Err(plain_only());
        }
        if line.is_empty() {
            if lines.last().is_some_and(|last| !last.is_empty()) {
                lines.push(String::new());
            }
        } else {
            lines.push(line.to_string());
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines.is_empty() {
        return Err(Fault::Text("a decision needs words".to_string()));
    }
    let text = lines.join("\n");
    if has_hidden(&text) {
        return Err(plain_only());
    }
    if graphemes::clusters(&text).filter(|(_, cluster)| *cluster != "\n").count() > MOST_TEXT {
        return Err(Fault::Text(format!("the words have more than {MOST_TEXT} letters")));
    }
    // A hand-off counts what it carries as letters of one line, which is more than the clusters of a script that joins letters, and a line break between two lines is a space there.
    if !crate::handoff::recall::fits(&text) {
        return Err(Fault::Text(format!("the words have more than {MOST_TEXT} letters once they are on one line")));
    }
    // Reject the whole decision before deduplication or history can retain it.
    // Check lines separately too, since delivery can add indentation.
    check_credentials(&text)?;
    Ok(text)
}

fn check_credentials(text: &str) -> Result<(), Fault> {
    if sensitive(text) {
        return Err(Fault::Text(tr!("Remove credentials before saving this decision.").to_string()));
    }
    Ok(())
}

pub(super) fn sensitive(text: &str) -> bool {
    crate::report::redact(text) != text || (text.contains('\n') && text.lines().any(|line| crate::report::redact(line) != line))
}

/// What makes two wordings the same decision: the words, made small and in the one form, with every run of white space one space.
pub fn key(text: &str) -> String {
    crate::fold::lower(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// An agent by the key of its card, however it was said (`Claude Code`, `claude-code`): the one word of it that never changes. A word that this build has no card for is kept as it is.
pub fn agent_key(raw: &str) -> Result<String, Fault> {
    let agent = names::line(raw, "agent", false)?;
    check_credentials(&agent)?;
    Ok(crate::vendors::by_key(&agent).map_or(agent, |id| id.spec().key.to_string()))
}

/// A word that names something of an agent's or of a task's, as it may be kept: made of the characters that such names are made of, none first that a command line takes for a flag, and no
/// longer than `most` bytes.
fn word(raw: &str, what: &str, most: usize) -> Result<String, Fault> {
    let text = raw.trim();
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '@' | '+' | '=');
    if text.is_empty() || text.len() > most || text.starts_with(['-', '.']) || !text.chars().all(allowed) {
        return Err(Fault::Text(format!("{what} is not a name that can be kept: letters, digits and - _ . : @ + = only, up to {most} long, none empty")));
    }
    check_credentials(text)?;
    Ok(text.to_string())
}

/// The name of a Thread as a person reads it: one line, nothing in it that cannot be seen, and cut at a whole letter. It is shown and never used to find anything.
fn title(raw: &str) -> String {
    let (without_tags, _) = graphemes::without_tags(raw);
    let seen = graphemes::without_unseen_keeping_joiners(&without_tags);
    let flat: String = seen.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|ch| !ch.is_control()).collect();
    // A Thread title may be taken from its first message. Check before
    // truncating a credential and again after flattening hidden characters.
    if sensitive(raw) || sensitive(&flat) {
        return String::new();
    }
    graphemes::head(&flat, MOST_TITLE).to_string()
}

/// `raw` as a place that a decision came from, or why it cannot be kept.
pub fn clean_source(raw: Source) -> Result<Source, Fault> {
    let Source { host, agent, thread, message, task, title: name, at } = raw;
    let host = names::line(&host, "Computer's name", true)?;
    let agent = agent_key(&agent)?;
    check_credentials(&host)?;
    let thread = word(&thread, "the Thread", MOST_THREAD)?;
    let task = task.map(|task| word(&task, "the task", MOST_TASK)).transpose()?;
    if message.is_some_and(|number| number == 0 || number > MOST_MESSAGE) {
        return Err(Fault::Text("a message is numbered from 1".to_string()));
    }
    Ok(Source { host, agent, thread, message, task, title: title(&name), at })
}

/// `raw` as a reach that may be kept.
pub fn clean_reach(raw: Reach) -> Result<Reach, Fault> {
    match raw {
        Reach::Project => Ok(Reach::Project),
        Reach::Agent { agent } => Ok(Reach::Agent { agent: agent_key(&agent)? }),
    }
}
