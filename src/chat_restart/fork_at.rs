//! Going back to before a message by forking the agent's own session, for the agents whose bridge forks a session at one message of it (`SessionFacts::fork_at_a_message`: Claude Code
//! and Codex, `_meta.jetbrains.air.fork` of `session/fork`): the Thread goes on in a branch that has the real history up to the cut, where the other agents are told a brief of it in a new session.
//! The rows keep no id of a message, so the message is named by its text and by how many messages of the agent up to it have that very text, which is what the bridges take in place of an id
//! (`acp::ForkPoint`). Nothing here touches a window, so the headless session server compiles it too.

use crate::acp::ForkPoint;
use crate::chat::{ChatLog, Item};
use sha2::{Digest as _, Sha256};

/// The SHA-256 of the words of a message, as 64 lower-case hex digits: what the bridges call the fingerprint of a message.
pub fn fingerprint(words: &str) -> String {
    Sha256::digest(words.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The message of the agent that a fork keeping `log.items[..keep]` and nothing after them is made at: the last thing that the agent said before the cut, and which of the messages with those very
/// words it is. None where the Thread has no such message: nothing was answered before the cut (it is the first turn that is taken back), the last answer before it is blank, or it is another
/// agent's (a Thread that went on with this agent after another: the session that is forked is this agent's own and has none of what the first one said), or it is one that the session was only told in a brief
/// (a Thread that a fork from a summary began: `ChatLog::brief_rows`).
pub fn point(log: &ChatLog, keep: usize) -> Option<ForkPoint> {
    let rows = &log.items[..keep.min(log.items.len())];
    let (_, words) = last_own_answer(log, keep)?;
    // The bridge counts the equal messages of the branch up to the message and with it, from the first: so does this, over the words that the session holds itself.
    let occurrence = rows.iter().enumerate().filter(|(ix, item)| matches!(item, Item::Said(other) if other == words) && is_own_row(log, *ix)).count();
    Some(ForkPoint { fingerprint: fingerprint(words), occurrence })
}

/// Whether the row `at` is a word of the session that the Thread is with now: said by the agent that it is with, and not one of the rows that a fork from a summary put in for the agent to be told in a brief
/// (`ChatLog::brief_rows`), which stand in the window and not in the session.
fn is_own_row(log: &ChatLog, at: usize) -> bool {
    at >= log.brief_rows && log.author_of(at).trim() == log.who.trim()
}

/// The last answer before the cut that a fork at a message can be made at: the session's own, and not blank (`point` has the rest of what it says of when there is none).
fn last_own_answer(log: &ChatLog, keep: usize) -> Option<(usize, &String)> {
    let rows = &log.items[..keep.min(log.items.len())];
    let at = rows.iter().rposition(|item| matches!(item, Item::Said(_)))?;
    let Item::Said(words) = &rows[at] else { return None };
    (!words.trim().is_empty() && is_own_row(log, at)).then_some((at, words))
}

/// Whether `point` would name a message at the cut `keep`: the same asking without the hash, for the strip under every message that is drawn.
pub fn has_point(log: &ChatLog, keep: usize) -> bool {
    last_own_answer(log, keep).is_some()
}

/// Whether the session that the Thread is with now holds the Thread up to the cut `keep` word for word: the last answer before the cut is the agent's own, or nothing was answered before it. A Thread that
/// went on with this agent after another has the other's answers above (`ChatLog::voices`), and one that a fork from a summary began has the answers that its session was told (`ChatLog::brief_rows`); the session is a
/// new one that was told them in a brief, so a fork of all of it is not the history that the rows show.
pub fn is_own_history(log: &ChatLog, keep: usize) -> bool {
    let rows = &log.items[..keep.min(log.items.len())];
    rows.iter().rposition(|item| matches!(item, Item::Said(words) if !words.trim().is_empty())).is_none_or(|at| is_own_row(log, at))
}

/// Whether the Thread shows words of an agent other than the one it is with now. The session of this agent counts the messages that it was told (`Input::Truncate { keep }` names a row), so a row of such
/// a Thread is not a place in it, and the agent's own taking back to an earlier message would be made at another one.
pub fn went_on_after_another(log: &ChatLog) -> bool {
    log.voices.iter().any(|(_, name)| name.trim() != log.who.trim())
}

/// The line that runs a Thread, `command`, changed to fork the session `id` at `point` (`--fork ID --fork-point HASH:N`) in place of whatever it did with a session before it (go back to one with
/// `--resume`, or fork another with `--fork`): the words that Cursio puts before the `--` that begins the agent (its tools, its folders, its name) stay as they are. None for a line that is not a
/// chat of Cursio's, and for an id that no agent writes (a word that begins with a dash would be taken for an option, a space for two words).
pub fn line(command: &str, id: &str, point: &ForkPoint) -> Option<String> {
    if id.starts_with('-') || !crate::acp::usable_id(id) {
        return None;
    }
    let at = command.find(" -- ")?;
    let (head, agent) = command.split_at(at);
    if !head.split_whitespace().any(|word| word == "acp") {
        return None;
    }
    let mut head = head.to_string();
    for flag in ["--resume", "--fork", "--fork-point"] {
        let needle = format!(" {flag} ");
        while let Some(start) = head.find(&needle) {
            let after = start + needle.len();
            let end = head[after..].find(' ').map_or(head.len(), |gap| after + gap);
            head.replace_range(start..end, "");
        }
    }
    Some(format!("{head} --fork {id} --fork-point {}{agent}", point.flag_word()))
}
