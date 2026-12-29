//! An agent that fails a request to its provider and says so only in its own log (`fix182_threads_real_runs`, t1, b721).
//!
//! OpenCode's free model was at its usage limit on 2026-11-03. The agent wrote `ERROR ... stream error ... session.id=ses_x
//! error.error=AI_APICallError: Free usage limit reached. ...` to its log and sent its client nothing: no update, no error, not the end of
//! the turn (50 s of silence on the wire, and 6 minutes in a Thread by hand). The Thread said `Working` for as long as a person stayed.
//!
//! The first reader knew ONE shape of a line, written from the card and from memory. The real OpenCode 1.19.0 wrote another
//! (`timestamp=... level=ERROR ... message="stream error" ... error.error="the words"`), the reader found no failure in any line of it and the
//! Thread stood at `Working` for 240 s three times (`fix192`, b813). A card now lists every shape it has seen (`vendors::own_log::Shape`); a
//! line is read by the first that fits, and `cursio doctor --session` says when no line of the newest file fits any (`lines_seen`).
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
use crate::vendors::own_log::{OwnLog, Shape, told};
use std::borrow::Cow;
use std::io::{Read, Seek, SeekFrom};
use std::time::{SystemTime, UNIX_EPOCH};

/// How long a turn must have been without a word from the agent before its log is looked at. A turn that works says something every few
/// seconds (a thought, a call of a tool); one that has been quiet this long is either at a long step or at the failure this is for.
const QUIET_BEFORE: Duration = Duration::from_secs(20);

/// How long between two looks while the quiet goes on: a look is a listing of a folder and one read of up to `TAIL` bytes.
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// How many log files are read at most: the newest that were written since the turn began (an agent keeps one for each run).
const MOST_FILES: usize = 3;

/// How many of the newest files of the folders are kept to be looked at, however many files they hold (the agent never rotates its logs away: one for each run, for months).
const MOST_LISTED: usize = 2048;

/// How many names of one folder are walked at most, whatever order the system lists them in: the walk is bounded as the list is, and the newest of what it passes are kept.
const MOST_WALKED: usize = 1 << 16;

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
    #[cfg(any(test, test_support))]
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
        #[cfg(any(test, test_support))]
        if let Some(folders) = &self.own_log.folders {
            return folders.clone();
        }
        folders_here(facts)
    }

    /// Where a test says the agent's log is, in a folder of its own.
    #[cfg(any(test, test_support))]
    pub fn own_log_in(&mut self, folders: Vec<PathBuf>) {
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

/// The folders that hold the agent's log for the person who runs this program: `folders_of` with this computer's home and the variable of
/// the card, as the engine looks and as `cursio doctor --session` does.
pub fn folders_here(facts: &OwnLog) -> Vec<PathBuf> {
    let moved = facts.moved_by.and_then(|(variable, _)| std::env::var(variable).ok());
    folders_of(facts, crate::procinfo::home().as_deref(), moved.as_deref())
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
    let mut files = newest_files(facts, folders, Some(written_since));
    files.truncate(MOST_FILES);
    files.iter().find_map(|(_, path)| failure_in_text(facts, &tail_of(path)?, session, since))
}

/// The plain files of the card's folders whose name ends the way a log's does, written at or after `written_since` where that is given,
/// the newest first. The entry's own facts are read, not the target's: a link is left alone, and so is a pipe, a socket and a folder.
fn newest_files(facts: &OwnLog, folders: &[PathBuf], written_since: Option<SystemTime>) -> Vec<(SystemTime, PathBuf)> {
    // The newest `MOST_LISTED` of what the walk passes, in whatever order a folder lists its names: NTFS lists them by name, which for a log that is named by the start of
    // its run is the oldest first, so a cut of the listing at its first names cut the newest away (b3026). The oldest of what is kept goes when a newer one comes.
    let mut newest: std::collections::BinaryHeap<std::cmp::Reverse<(SystemTime, PathBuf)>> = std::collections::BinaryHeap::new();
    for folder in folders {
        let Ok(read) = std::fs::read_dir(folder) else { continue };
        for entry in read.take(MOST_WALKED).flatten() {
            if !entry.file_name().to_string_lossy().ends_with(facts.ends) {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            match meta.modified() {
                Ok(modified) if written_since.is_none_or(|since| modified >= since) => {
                    newest.push(std::cmp::Reverse((modified, entry.path())));
                    if newest.len() > MOST_LISTED {
                        newest.pop();
                    }
                }
                _ => {}
            }
        }
    }
    let mut files: Vec<(SystemTime, PathBuf)> = newest.into_iter().map(|std::cmp::Reverse(file)| file).collect();
    files.sort_by(|a, b| b.cmp(a));
    files
}

/// How many lines the newest log file has in its last `TAIL` bytes, and how many of them are of a shape that the card knows, at any level
/// (`cursio doctor --session`). An agent that is updated may write its log another way, and then the card's facts have rotted and no failure
/// is told: a count of lines with none of them known is how that is seen. None where there is no file to read.
pub fn lines_seen(facts: &OwnLog, folders: &[PathBuf]) -> Option<LinesSeen> {
    let (_, newest) = newest_files(facts, folders, None).into_iter().next()?;
    let text = tail_of(&newest)?;
    let mut seen = LinesSeen { total: 0, known: 0 };
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        seen.total += 1;
        seen.known += usize::from(head_of(facts, line).is_some());
    }
    Some(seen)
}

/// The count that `lines_seen` makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinesSeen {
    pub total: usize,
    pub known: usize,
}

/// The file at `path` when it is a plain file. `newest_files` looked at the entry and not at what a name stands for later: a name that was a plain
/// file when the folder was listed may be a pipe by the time it is opened, and opening a pipe for reading waits for a writer for good, with the
/// engine's own thread. So it is opened without waiting, and what it is is asked of the handle that was opened, not of the name.
fn open_plain(path: &Path) -> Option<std::fs::File> {
    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?
    };
    // A folder on Windows has no pipe in it (those are in `\\.\pipe\`), so opening the name is the thing itself there.
    #[cfg(windows)]
    let file = std::fs::File::open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

/// The last `TAIL` bytes of a file, from the first whole line on; none for a file that cannot be read.
pub(in crate::acp) fn tail_of(path: &Path) -> Option<String> {
    let mut file = open_plain(path)?;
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
/// for a line that is not an error of the kind the card names, that is of no shape the card has, that names another session (or none), that is
/// older, that is the failure of something that the turn did not ask for (`not_this`), or that has no words.
pub(in crate::acp) fn failure_in_line(facts: &OwnLog, line: &str, session: &str, since: i64) -> Option<String> {
    // The cheap look first: most lines of a log do not say that a stream failed.
    if !facts.says.iter().all(|phrase| line.contains(phrase)) {
        return None;
    }
    let head = head_of(facts, line)?;
    if head.level != facts.level || head.time < since {
        return None;
    }
    let words: Cow<str> = match head.shape {
        Shape::Bare { .. } => {
            if !names_session(facts, line, session) || line.split_whitespace().any(|word| facts.not_this.contains(&word)) {
                return None;
            }
            Cow::Borrowed(words_after(facts, line)?)
        }
        Shape::Keyed { .. } => Cow::Owned(keyed_words(facts, line, session)?),
    };
    cleaned(facts, &words)
}

/// What the first part of a line says of it: the shape of the card that it fits, its level and its time (Unix seconds).
struct Head {
    shape: Shape,
    level: String,
    time: i64,
}

/// The head of a line, read by the first of the card's shapes that the line fits. None where it fits none: it is no line of this agent's log,
/// or of a version that writes it another way.
fn head_of(facts: &OwnLog, line: &str) -> Option<Head> {
    facts.shapes.iter().find_map(|&shape| {
        let (level, time) = match shape {
            Shape::Bare { time_word } => {
                let level = line.split_whitespace().next()?;
                (level.to_string(), crate::limits::rfc3339(line.split_whitespace().nth(time_word)?)?)
            }
            Shape::Keyed { level, time } => {
                let (mut found_level, mut found_time) = (None, None);
                for (key, value) in pairs(line) {
                    if found_level.is_none() && key == level {
                        found_level = Some(value.into_owned());
                    } else if found_time.is_none() && key == time {
                        found_time = Some(crate::limits::rfc3339(&value)?);
                    }
                    if found_level.is_some() && found_time.is_some() {
                        break;
                    }
                }
                (found_level?, found_time?)
            }
        };
        Some(Head { shape, level, time })
    })
}

/// The words of a line of the keyed shape, when it names `session` by one of the card's keys, has none of the words that the card bars and has
/// one of the keys that the agent's words stand in: the value of the first such key that the line has, with its quotes taken off.
fn keyed_words(facts: &OwnLog, line: &str, session: &str) -> Option<String> {
    let parts: Vec<(&str, Cow<str>)> = pairs(line).collect();
    let named = parts.iter().any(|(key, value)| facts.session_keys.contains(key) && value == session);
    let barred = parts.iter().any(|(key, value)| facts.not_this.iter().any(|bar| bar.split_once('=').is_some_and(|(bar_key, bar_value)| bar_key == *key && bar_value == value)));
    if !named || barred {
        return None;
    }
    facts.words_keys.iter().find_map(|wanted| {
        let wanted = wanted.trim_end_matches('=');
        parts.iter().find(|(key, _)| *key == wanted).map(|(_, value)| value.to_string())
    })
}

/// The `key=value` parts of a line of the keyed shape, in the order that they stand. A value that opens with a double quote runs to the closing
/// quote (`unquoted` takes the escapes off what is between), any other value to the next space. A word with no `=` before its end is no part
/// and is passed by; a quote that is never closed runs to the end of the line, which is as far as a line of a file goes.
fn pairs(line: &str) -> impl Iterator<Item = (&str, Cow<'_, str>)> {
    let mut rest = line;
    std::iter::from_fn(move || {
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                return None;
            }
            let stop = rest.find(|ch: char| ch == '=' || ch.is_whitespace()).unwrap_or(rest.len());
            if !rest[stop..].starts_with('=') {
                rest = &rest[stop..];
                continue;
            }
            let key = &rest[..stop];
            let after = &rest[stop + 1..];
            let (value, used) = match after.strip_prefix('"') {
                Some(inside) => {
                    let (value, used) = unquoted(inside);
                    (Cow::Owned(value), 1 + used)
                }
                None => {
                    let end = after.find(char::is_whitespace).unwrap_or(after.len());
                    (Cow::Borrowed(&after[..end]), end)
                }
            };
            rest = &after[used..];
            return Some((key, value));
        }
    })
}

/// What stands inside a quoted value, which begins just after its opening quote: the words with `\"` made a quote, `\\` a backslash and
/// `\n`, `\r` and `\t` a space (a person's sentence is one line), up to the closing quote or the end of the text, and how much of the text was
/// used, the closing quote with it. Any other escape is left as it was written.
fn unquoted(inside: &str) -> (String, usize) {
    let mut words = String::new();
    let mut chars = inside.char_indices();
    while let Some((at, ch)) = chars.next() {
        match ch {
            '"' => return (words, at + 1),
            '\\' => match chars.next() {
                Some((_, '"')) => words.push('"'),
                Some((_, '\\')) => words.push('\\'),
                Some((_, 'n' | 'r' | 't')) => words.push(' '),
                Some((_, other)) => {
                    words.push('\\');
                    words.push(other);
                }
                None => words.push('\\'),
            },
            _ => words.push(ch),
        }
    }
    (words, inside.len())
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

#[cfg(test)]
mod listing_tests;
