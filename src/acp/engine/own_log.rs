//! An agent that fails a request to its provider and says so only in its own log (`fix182_threads_real_runs`, t1, b721).
//!
//! OpenCode's free model was at its usage limit on 2026-11-03. The agent wrote `ERROR ... stream error ... session.id=ses_x
//! error.error=AI_APICallError: Free usage limit reached. ...` to its log and sent its client nothing: no update, no error, not the end of
//! the turn (50 s of silence on the wire, and 6 minutes in a Thread by hand). The Thread said `Working` for as long as a person stayed.
//!
//! What the engine does about it, for an agent whose card gives the facts of its log (`VendorAcpQuirks::own_log`, `vendors::own_log`):
//! while a turn has had no word from the agent for `QUIET_BEFORE`, it looks, every `LOOK_EVERY`, at the end of the newest log files of the
//! agent. A line counts when it is an error of the provider as the card describes it, names THIS session, and is not older than the second the
//! prompt went out: then the turn ends as a failure in the agent's own words (one plain sentence, its link kept), the agent is asked to give
//! the turn up (`session/cancel`), and the window shows the failure card with its two ways out (`chat_states`).
//!
//! What the reader may do and may not: it reads, and never writes; it looks at no more than `MOST_FILES` files, each written since the turn
//! began, and at no more than the last `TAIL` bytes of each; it skips a link and anything that is not a plain file (a pipe that is named
//! `x.log` would hold the engine's thread); the words that it takes are made inert (`wire::inert`), have their secrets masked
//! (`report::redact`) and are cut at `MOST_WORDS`, and nothing else of the file is kept or said. It looks only while the agent is quiet and
//! nobody is being asked, so a turn that works is never read about.

use super::*;
use crate::vendors::own_log::{OwnLog, told};
use std::io::{Read, Seek, SeekFrom};
use std::time::{SystemTime, UNIX_EPOCH};

/// How long a turn must have been without a word from the agent before its log is looked at. A turn that works says something every few
/// seconds (a thought, a call of a tool); one that has been quiet this long is either at a long step or at the failure this is for.
const QUIET_BEFORE: Duration = Duration::from_secs(20);

/// How long between two looks while the quiet goes on: a look is a listing of a folder and one read of up to `TAIL` bytes.
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// How many log files are read at most: the newest that were written since the turn began (an agent keeps one for each run).
const MOST_FILES: usize = 3;

/// How many names of a folder are looked at, however many files it holds (the agent never rotates its logs away: one for each run, for months).
const MOST_LISTED: usize = 2048;

/// How much of the END of a file is read.
const TAIL: u64 = 256 * 1024;

/// A file that was last written this many seconds before the turn began is of no turn of ours (a clock that ticks to the second, and a file
/// system that rounds a time).
const SLACK_SECS: i64 = 2;

/// How long the agent's words are in the failure, in letters. A provider's sentence and its link are a few hundred.
const MOST_WORDS: usize = 600;

/// What the engine keeps to look at the agent's own log.
#[derive(Default)]
pub(super) struct Own {
    /// The second, in Unix time, that the prompt of the turn at work went out: a line of the log that is older is of an earlier turn. None
    /// before the first prompt, and once this turn was told as failed.
    began: Option<i64>,
    /// When the agent last said or did anything in this turn, by the engine's clock.
    heard: Duration,
    /// When the log was last looked at, by the engine's clock.
    looked: Option<Duration>,
    /// The folders to look in where a test named them; the card's where it did not.
    #[cfg(test)]
    folders: Option<Vec<PathBuf>>,
}

impl Engine {
    /// The prompt of a turn went to the agent: its quiet is counted from now, and an error that the log already had is of an earlier turn.
    pub(super) fn own_log_sent(&mut self) {
        self.own_log.began = Some(unix_secs(SystemTime::now()));
        self.own_log.heard = self.now;
        self.own_log.looked = None;
    }

    /// The agent said or did something in the turn (what `note_what_agent_did` counts): its protocol is not silent.
    pub(super) fn own_log_heard(&mut self, message: &Message) {
        if matches!(self.phase, Phase::Turn(_)) && retry::is_work(message) {
            self.own_log.heard = self.now;
        }
    }

    /// Looks at the agent's own log when the turn has been quiet, and ends the turn with the agent's words when they are there.
    pub(super) fn own_log_tick(&mut self, out: &mut Vec<Out>) {
        let Some(began) = self.own_log.began.filter(|_| matches!(self.phase, Phase::Turn(_))) else { return };
        let Some(card) = self.vendor() else { return };
        let Some(facts) = card.acp_quirks.own_log() else { return };
        // A person who is asked, a Stop that is on its way and a failed turn that waits for its next try are not the agent's silence.
        if !self.asks.is_empty() || self.cancelling.is_some() || self.again.waiting.is_some() {
            return;
        }
        if self.now.saturating_sub(self.own_log.heard) < QUIET_BEFORE {
            return;
        }
        if self.own_log.looked.is_some_and(|at| self.now.saturating_sub(at) < LOOK_EVERY) {
            return;
        }
        self.own_log.looked = Some(self.now);
        let Some(session) = self.session.clone() else { return };
        let Some(words) = failure_since(facts, &self.own_log_folders(facts), &session, began) else { return };
        // Nothing is looked for again in this turn. The agent hangs on the request that was refused: it is asked to give the turn up, so that the
        // next message is not queued behind it, and the Thread's turn ends now. What the agent answers to the old prompt, if it ever does, is
        // the answer of a turn that is over, and is let go of (`answered`).
        self.own_log.began = None;
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
        let who = card.display_name;
        self.again.finish();
        self.turn_ended(Err(Failure { code: INTERNAL_ERROR, message: told(who, &words), data: None }), out);
    }

    /// The folders that hold the agent's log: where the agent's data folder was moved to, when the process says so, and the card's own under
    /// the person's home. Both are looked in, for a guess at which one the agent follows is not worth the silence of a wrong one.
    fn own_log_folders(&self, facts: &OwnLog) -> Vec<PathBuf> {
        #[cfg(test)]
        if let Some(folders) = &self.own_log.folders {
            return folders.clone();
        }
        let moved = facts.moved_by.and_then(|(variable, _)| std::env::var(variable).ok());
        folders_of(facts, crate::procinfo::home().as_deref(), moved.as_deref())
    }

    /// Where a test says the agent's log is, in a folder of its own.
    #[cfg(test)]
    pub(crate) fn own_log_in(&mut self, folders: Vec<PathBuf>) {
        self.own_log.folders = Some(folders);
    }
}

/// The folders that hold an agent's log for a person with this `home`, where the agent's data folder is moved (`moved_by`) to `moved`: the moved
/// one first, then the card's own under the home. A variable that is empty moves nothing.
pub(in crate::acp) fn folders_of(facts: &OwnLog, home: Option<&Path>, moved: Option<&str>) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let (Some((_, under)), Some(root)) = (facts.moved_by, moved.map(str::trim).filter(|root| !root.is_empty())) {
        folders.push(Path::new(root).join(under));
    }
    if let Some(home) = home {
        let own = home.join(facts.folder);
        if !folders.contains(&own) {
            folders.push(own);
        }
    }
    folders
}

fn unix_secs(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// What the agent's own log says went wrong with its provider for `session`, at or after `since` (Unix seconds): the agent's words of the
/// newest such line of the newest files that were written since, and none where there is no line like that or no such folder.
pub(in crate::acp) fn failure_since(facts: &OwnLog, folders: &[PathBuf], session: &str, since: i64) -> Option<String> {
    if session.is_empty() {
        return None;
    }
    let written_since = UNIX_EPOCH + Duration::from_secs(since.saturating_sub(SLACK_SECS).max(0) as u64);
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for folder in folders {
        let Ok(read) = std::fs::read_dir(folder) else { continue };
        for entry in read.take(MOST_LISTED).flatten() {
            if !entry.file_name().to_string_lossy().ends_with(facts.ends) {
                continue;
            }
            // The entry's own facts, not the target's: a link is left alone, and so is a pipe, a socket and a folder.
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            match meta.modified() {
                Ok(modified) if modified >= written_since => files.push((modified, entry.path())),
                _ => {}
            }
        }
    }
    files.sort_by(|a, b| b.cmp(a));
    files.truncate(MOST_FILES);
    files.iter().find_map(|(_, path)| failure_in_text(facts, &tail_of(path)?, session, since))
}

/// The last `TAIL` bytes of a file, from the first whole line on; none for a file that cannot be read.
fn tail_of(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let from = len.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    // A read that began inside a line does not begin with a whole one.
    let whole = if from > 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { &text };
    Some(whole.to_string())
}

/// The words of the newest line of `text` (a log, oldest first) that tells of a failure of the provider for `session` and is not older than `since`.
pub(in crate::acp) fn failure_in_text(facts: &OwnLog, text: &str, session: &str, since: i64) -> Option<String> {
    text.lines().rev().find_map(|line| failure_in_line(facts, line, session, since))
}

/// What one line of the agent's log tells of a failure of its provider for `session`, at or after `since`: the agent's own words, cleaned. None
/// for a line that is not an error of the kind the card names, that names another session (or none), that is older, or that has no words.
pub(in crate::acp) fn failure_in_line(facts: &OwnLog, line: &str, session: &str, since: i64) -> Option<String> {
    if line.split_whitespace().next()? != facts.level || !facts.says.iter().all(|phrase| line.contains(phrase)) {
        return None;
    }
    if crate::limits::rfc3339(line.split_whitespace().nth(facts.time_word)?)? < since {
        return None;
    }
    if !names_session(facts, line, session) {
        return None;
    }
    cleaned(facts, words_after(facts, line)?)
}

/// Whether the line says `key=session` for one of the keys that the card names (a quote or a comma around the value is not part of it).
fn names_session(facts: &OwnLog, line: &str, session: &str) -> bool {
    line.split_whitespace().any(|word| {
        word.split_once('=').is_some_and(|(key, value)| facts.session_keys.contains(&key) && value.trim_matches(['"', '\'', ',', ';', ')', '}', ']']) == session)
    })
}

/// The part of the line that follows the first of the card's keys that it has, up to where the next `key=` begins (or its end). The key stands
/// after a space: `error.error=` is not found inside `last.error.error=`.
fn words_after<'a>(facts: &OwnLog, line: &'a str) -> Option<&'a str> {
    facts.words_keys.iter().find_map(|key| {
        let mut from = 0;
        while let Some(found) = line[from..].find(key) {
            let at = from + found;
            if line[..at].chars().next_back().is_none_or(char::is_whitespace) {
                return Some(until_next_key(&line[at + key.len()..]));
            }
            from = at + key.len();
        }
        None
    })
}

/// `rest` up to the space before the next `name=` (a name begins with a letter or `_`; a link's `?a=b` has no space before it).
fn until_next_key(rest: &str) -> &str {
    for (at, ch) in rest.char_indices() {
        if !ch.is_whitespace() {
            continue;
        }
        let after = &rest[at + ch.len_utf8()..];
        let name = after.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.')).count();
        if name > 0 && after.as_bytes().get(name) == Some(&b'=') && !after.as_bytes()[0].is_ascii_digit() {
            return &rest[..at];
        }
    }
    rest
}

/// The agent's words made fit to be told: inert, with the secrets masked, in one line, without the name of the error's class that the agent's
/// log puts in front (`AI_APICallError: `) and without the message that its logger puts at the end of a line (`stream error`), cut whole at
/// `MOST_WORDS`. None where nothing is left.
fn cleaned(facts: &OwnLog, words: &str) -> Option<String> {
    let plain = inert(words);
    // What is looked at is a little more than what is kept, so that a key that stands at the bound is whole to the redaction before the cut.
    let looked_at = crate::graphemes::head(&plain, MOST_WORDS * 4);
    let masked = crate::report::redact(looked_at);
    let mut words = masked.split_whitespace().collect::<Vec<_>>().join(" ");
    for phrase in facts.says {
        if let Some(head) = words.strip_suffix(phrase) {
            words = head.trim_end().to_string();
        }
    }
    if let Some((class, rest)) = words.split_once(": ")
        && is_class_name(class)
    {
        words = rest.trim().to_string();
    } else if words.strip_suffix(':').is_some_and(is_class_name) {
        // A class name and nothing after it is no words.
        words.clear();
    }
    (!words.is_empty()).then(|| crate::graphemes::head(&words, MOST_WORDS).to_string())
}

/// Whether `word` is the name of an error's class, as a log writes it before the error's own words: letters, digits, `_` and `.`, ending in
/// `Error` or `Exception`.
fn is_class_name(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= 48
        && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.'))
        && (word.ends_with("Error") || word.ends_with("Exception"))
}
