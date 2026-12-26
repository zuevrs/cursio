//! The line that starts a side: the Thread's own command with everything that could give a side more than reading taken out, and what makes it a
//! side put in (`--fork`, `--side`, `--approve ask`, `--tools none`).
//!
//! It is made from the line that the Thread was started with (`Terminal::chat_command`), so that the same program, the same adapter and the same
//! words of the agent start the side. What is kept of Cursio's own words is a short list, and every other word is dropped: a word that a later
//! version of `cursio acp` learns is then left out of a side until somebody reads it here. What is kept of the agent's own words is all of them
//! but the ones its card says raise it above reading (`vendors::power`): a Thread that was started with `--dangerously-skip-permissions` is a
//! Thread, and its side does not start so.

use crate::vendors::VendorSpec;
use crate::vendors::power::{Level, PowerWord};
use crate::vendors::side::SideWay;

/// Cursio's own words that a side keeps, and whether each has a value after it: where the agent is signed in, the folder it works in, and the name of
/// the agent (`--name`: the side says the same words as its Thread, whatever its adapter says of itself, `fix176_thread_across_agents`, t6).
const KEPT: [(&str, bool); 5] = [("--name", true), ("--cwd", true), ("--auth", true), ("--omp-rpc", false), ("--no-color", false)];

/// A line as its words, each as it was written (quotes and all), cut where the shell would cut it: at a space that no quote and no backslash holds;
/// and whether a quote was left open at its end (a line that the shell would wait on).
fn split(line: &str) -> (Vec<String>, bool) {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            word.push(ch);
            escaped = false;
            continue;
        }
        match (quote, ch) {
            // A backslash holds the next letter whole, outside quotes and inside double ones (inside single ones it is only a backslash).
            (None | Some('"'), '\\') => {
                word.push(ch);
                escaped = true;
            }
            (Some(open), _) if ch == open => {
                word.push(ch);
                quote = None;
            }
            (Some(_), _) => word.push(ch),
            (None, '"' | '\'') => {
                word.push(ch);
                quote = Some(ch);
            }
            (None, _) if ch.is_whitespace() => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            (None, _) => word.push(ch),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    (words, quote.is_some() || escaped)
}

/// The words of a line, each as it was written.
pub(super) fn tokens(line: &str) -> Vec<String> {
    split(line).0
}

/// A word without the quotes that were written round it, to be compared with the words of a card.
pub(super) fn plain(word: &str) -> String {
    for quote in ['"', '\''] {
        if let Some(inner) = word.strip_prefix(quote).and_then(|rest| rest.strip_suffix(quote)) {
            return inner.to_string();
        }
    }
    word.to_string()
}

/// Whether the word at `at` of `words` gives this option of the card: the flag alone, the flag and its value as the next word, with an `=`, or
/// (for a short option) attached.
fn gives(word: &PowerWord, words: &[String], at: usize) -> Option<usize> {
    let given = &words[at];
    for flag in word.flags {
        match word.value {
            None if given == flag => return Some(1),
            None => {}
            Some(value) => {
                if given == flag && words.get(at + 1).is_some_and(|next| next == value) {
                    return Some(2);
                }
                if given.strip_prefix(flag).and_then(|tail| tail.strip_prefix('=')) == Some(value) {
                    return Some(1);
                }
                if !flag.starts_with("--") && given.strip_prefix(flag) == Some(value) {
                    return Some(1);
                }
            }
        }
    }
    None
}

/// The words of an agent without the ones its card says raise it above reading, each with the value it was given.
fn without_raising_words(words: Vec<String>, card: &VendorSpec) -> Vec<String> {
    let raising: Vec<&PowerWord> = card.power.words.iter().filter(|word| word.level.above(Level::Safe)).collect();
    let unquoted: Vec<String> = words.iter().map(|word| plain(word)).collect();
    let mut dropped = vec![false; words.len()];
    for at in 0..words.len() {
        for word in &raising {
            if let Some(count) = gives(word, &unquoted, at) {
                dropped[at..(at + count).min(words.len())].iter_mut().for_each(|gone| *gone = true);
            }
        }
    }
    words.into_iter().zip(dropped).filter_map(|(word, gone)| (!gone).then_some(word)).collect()
}

/// What starts a side of the Thread that was started with `command`, in the fork of `session`, held to the way that `way` names; none where the
/// line cannot be made safely (no command that is a chat, no ` -- `, a session that is not an id that can be typed, or a line that still asks
/// for more than reading after everything is taken out).
pub(crate) fn start_line(command: Option<&str>, session: &str, way: &SideWay, card: &VendorSpec) -> Option<String> {
    if session.is_empty() || !crate::sessions::valid_session_id(session) {
        return None;
    }
    built(command?, Some(session), way, card)
}

/// What starts a side that is no fork of a session but a session of its own that is new (a review by another agent, `chat_ui::reviewer`): the line `command`
/// that starts the agent as a Thread (the catalogue's own), made the same way as a side's and held to the same way, with no `--fork`. What it needs to know it is
/// told by the window once it is up; it has nothing of any Thread's session.
pub(crate) fn fresh_line(command: &str, way: &SideWay, card: &VendorSpec) -> Option<String> {
    built(command, None, way, card)
}

/// Puts the card's flags after the agent's words. A flag that is followed by a word that is no flag is one with a value: the Thread's own `--flag value` and `--flag=value` are taken out and the pair is put once;
/// any other is put once.
fn put_flags(agent: &mut Vec<String>, flags: &[&str]) {
    let mut at = 0;
    while at < flags.len() {
        let flag = flags[at];
        match flags.get(at + 1).filter(|next| !next.starts_with('-')) {
            Some(value) => {
                drop_valued(agent, flag);
                agent.push(flag.to_string());
                agent.push((*value).to_string());
                at += 2;
            }
            None => {
                if !agent.iter().any(|word| word == flag) {
                    agent.push(flag.to_string());
                }
                at += 1;
            }
        }
    }
}

/// The agent's words without `flag value` and `flag=value`; a flag that is followed by a flag of its own had no value, and the next flag stays.
fn drop_valued(agent: &mut Vec<String>, flag: &str) {
    let own = format!("{flag}=");
    let mut kept = Vec::with_capacity(agent.len());
    let mut words = std::mem::take(agent).into_iter().peekable();
    while let Some(word) = words.next() {
        let spelled = plain(&word);
        if spelled == flag {
            let _ = words.next_if(|next| !plain(next).starts_with('-'));
        } else if !spelled.starts_with(&own) {
            kept.push(word);
        }
    }
    *agent = kept;
}

/// The one way both lines are made: Cursio's own words that are kept, what makes it a side, and the agent's own words without the ones that raise it.
fn built(command: &str, session: Option<&str>, way: &SideWay, card: &VendorSpec) -> Option<String> {
    // The line of the Thread, as it would be started fresh: an old `--resume` or `--fork` among Cursio's words is gone.
    let fresh = crate::agents::fresh_chat_command(command)?;
    let at = fresh.find(" -- ")?;
    let (head, head_open) = split(&fresh[..at]);
    let (agent, agent_open) = split(&fresh[at + 4..]);
    // A quote that is never closed is a line that the shell waits on: no side is made of it.
    if head_open || agent_open {
        return None;
    }
    let acp = head.iter().position(|word| plain(word) == "acp")?;
    let mut line: Vec<String> = head[..=acp].to_vec();
    let mut rest = head[acp + 1..].iter();
    while let Some(word) = rest.next() {
        let name = plain(word);
        match KEPT.iter().find(|(kept, _)| *kept == name) {
            Some((_, true)) => {
                line.push(word.clone());
                let value = rest.next()?;
                line.push(value.clone());
            }
            Some((_, false)) => line.push(word.clone()),
            // Every other word is dropped, and the ones that take a value take it with them; the rest (`--thoughts`, `--once`) take none.
            None if ["--approve", "--tools", "--prompt", "--resume", "--fork", "--side", "--model", "--effort", "--mode"].contains(&name.as_str()) => {
                rest.next();
            }
            None => {}
        }
    }
    for word in ["--approve", "ask", "--tools", "none"] {
        line.push(word.to_string());
    }
    if let Some(session) = session {
        line.push("--fork".to_string());
        line.push(session.to_string());
    }
    line.push("--side".to_string());
    line.push(format!("{}={}", way.setting, way.value));
    line.push("--".to_string());
    let mut agent = without_raising_words(agent, card);
    // An agent that has a program of its own for the protocol that a side is held by (pi's adapter, and its `--mode rpc`) is started as that program, by the card's own word for the swap; the
    // words of any other line are not touched.
    let spelled: Vec<String> = agent.iter().map(|word| plain(word)).collect();
    if let Some(own) = crate::vendors::pi::rpc_start(&spelled, crate::vendors::pi::Route::Rpc) {
        agent = own;
    }
    // What holds an agent to reading where it has no mode that does (`SideWay::flags`): after its own words. A flag with a value is there once, with the card's value in place of the Thread's own.
    put_flags(&mut agent, way.flags);
    line.extend(agent);
    let line = line.join(" ");
    // The check that does not depend on the above: what the start words of this line ask for is no more than reading.
    matches!(crate::vendors::power::asked_by(&line), Level::Safe | Level::Unknown).then_some(line)
}
