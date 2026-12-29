//! An agent's own bookkeeping is no row of a Thread.
//!
//! An agent's program says things that are not said to the person: the facts of a device (`xd://: unmounted mcp__hindsight_diagnose`), what a hook
//! echoes (`hook:PostToolUse exit=0 duration_ms=12`), a body of JSON, a path with a query string, an id. They reach the log as a note that is no
//! complaint, or as a thought of one bracketed line (the way a status of an extension is worded), and a row of them in a Thread is noise that a
//! person has to read past. This is the one place that decides which lines they are, and it decides by FORM and by CHANNEL, never by what one
//! agent or one message says:
//!
//! - FORM: a line is MACHINE SPEECH when most of its tokens are machine-shaped (`TOKEN_FORMS`: an address with a scheme, a path, a name with `__` or `::`,
//!   `key=value`, a hash or an id, an identifier with an underscore, a pair of names joined by a colon, the punctuation of JSON), or when it is the fact
//!   of a device (`LINE_FORMS`), and in both cases it has no sentence in it: a run of `CLAUSE` plain words reads as a clause, and a line that has one
//!   is said to a person, whatever else stands in it. One shape is the speaker's own label and so no sentence either: the roster of an agent's tool commands
//!   (`Tool commands: removed mcp__a_x`, omp 19.1.0 and later, `is_tool_roster`).
//! - CHANNEL: what the agent flagged as an error (`bad`) is never read here, and a plain note that comes right after one is that failure's detail
//!   (`chat_states::failure_of`, the card of an ended Thread), so it is left alone as well. Every maker that passes an agent's text through ends in the
//!   one place that asks (`ChatLog::apply`), so no maker has a rule of its own: only the agent's own flag lets such a line speak.
//!
//! A line of machine speech is not a row, is never an error, and is KEPT: it is filed in a small file of the session (`quiet-lines/<session>.log` in
//! Cursio's own folder, the newest lines within `MOST_BYTES`), and `cursio doctor --session AGENT ID` prints what it holds, so nothing that an agent
//! said is lost, and nobody has to read it in the Thread. The lines wait in the log until the agent has said which session it is.
//!
//! The tables are the topics (each row says what it stands for): `quiet_tests` has a row for each of them with a neighbour of the same family, and a
//! table of lines that are machine speech and lines that are not.

use super::{ChatLog, Item};
use std::path::{Path, PathBuf};

/// How many plain words in a row read as a clause: a line that has such a run is said to a person.
const CLAUSE: usize = 3;
/// How much of a line is read: a line that is longer is judged by its first part.
const READ_BYTES: usize = 16 * 1024;
/// How many notes before the one that is asked about may be the details of a failure: a technical line and what the program printed.
const DETAIL_NOTES: usize = 4;

/// One shape that a piece of machine speech has, and what it stands for.
pub(super) struct Form {
    /// What the shape stands for, in words.
    pub(super) stands_for: &'static str,
    /// Whether a token (for a `TOKEN_FORMS` row) or a line (for a `LINE_FORMS` row) has the shape.
    pub(super) is: fn(&str) -> bool,
}

/// The shapes of one token of machine speech. A token is machine-shaped when any row says so.
pub(super) const TOKEN_FORMS: &[Form] = &[
    Form { stands_for: "an address with a scheme: `xd://`, a web address with a path and a query, `file:///tmp/x`", is: is_address },
    Form { stands_for: "a path, with a root, a drive, two folders or a file's ending in it, or an address with a query string", is: is_path },
    Form { stands_for: "a name with `__` or `::` in it: `mcp__a_b`, `std::io::Error`", is: is_namespaced },
    Form { stands_for: "a setting: `key=value`, `--flag=value`", is: is_setting },
    Form { stands_for: "a hash or an id: a digest of hex digits, a uuid, a long token of letters and digits", is: is_hash },
    Form { stands_for: "an identifier with an underscore and no space: `request_id`, `req_011abc`", is: is_identifier },
    Form { stands_for: "two names joined by a colon: `PostToolUse:Write`", is: is_event_name },
    Form { stands_for: "the punctuation of JSON: `{`, `}`, `\"key\":`, `\"a\",`", is: is_json },
];

/// The shapes of a whole line of machine speech, that the majority of its tokens would not tell.
pub(super) const LINE_FORMS: &[Form] = &[Form {
    stands_for: "the fact of a device: `<scheme>://: <verb> <names>` for every internal scheme that omp's dialect knows (`xd`, `proc`, `skill`, `memory`, ...)",
    is: is_device_fact,
}];

// ---- the shapes of a token -----------------------------------------------------------------------------------------------------------

/// What a sentence puts in front of a word: a bracket, a quote.
const OPENERS: [char; 6] = ['(', '<', '[', '"', '\'', '`'];

fn is_address(token: &str) -> bool {
    let token = token.trim_start_matches(OPENERS);
    let Some(at) = token.find("://") else { return false };
    let scheme = &token[..at];
    scheme.starts_with(|ch: char| ch.is_ascii_alphabetic()) && scheme.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-'))
}

/// A `?` that is followed by `name=value` or `name&name`: the query string of an address or a path.
fn has_query(token: &str) -> bool {
    token.split_once('?').is_some_and(|(before, after)| !before.is_empty() && (after.contains('=') || after.contains('&')))
}

fn is_path(token: &str) -> bool {
    let token = token.trim_start_matches(OPENERS).trim_end_matches([',', ';', ')', '>', ']', '"', '\'', '`', '.', ':', '!']);
    if token.chars().filter(|ch| ch.is_alphanumeric()).count() < 2 {
        return false;
    }
    let separators = token.chars().filter(|ch| matches!(ch, '/' | '\\')).count();
    if separators == 0 {
        return has_query(token);
    }
    let bytes = token.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'/' | b'\\');
    let marked = ["~/", "~\\", "./", ".\\", "../", "..\\"].iter().any(|start| token.starts_with(start));
    let rooted = token.starts_with('/') && token.chars().nth(1).is_some_and(|ch| ch.is_alphanumeric() || matches!(ch, '.' | '_' | '~' | '-'));
    let last = token.rsplit(['/', '\\']).next().unwrap_or_default();
    let last = last.split(['?', '#']).next().unwrap_or_default();
    // A file's ending: a short run of letters and digits with a letter in it after a stem (`lib.rs`, `index.html`); a version (`1.1`) is none.
    let ending = last.rsplit_once('.').is_some_and(|(stem, ending)| {
        !stem.is_empty() && (1..=5).contains(&ending.len()) && ending.chars().all(|ch| ch.is_ascii_alphanumeric()) && ending.chars().any(|ch| ch.is_ascii_alphabetic())
    });
    drive || marked || rooted || separators >= 2 || ending || has_query(token)
}

fn is_namespaced(token: &str) -> bool {
    let core = token.trim_matches(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == ':'));
    if core.chars().filter(|ch| ch.is_alphanumeric()).count() < 2 {
        return false;
    }
    let colons = core.contains("::") && core.split("::").all(|part| part.starts_with(|ch: char| ch.is_alphanumeric() || ch == '_'));
    core.contains("__") || colons
}

fn is_setting(token: &str) -> bool {
    let Some((key, _)) = token.split_once('=') else { return false };
    let key = key.trim_start_matches(['(', '[', '{', '"', '\'', '-']);
    key.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_') && key.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-'))
}

fn is_hash(token: &str) -> bool {
    let core = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
    let hex = |part: &str| part.chars().all(|ch| ch.is_ascii_hexdigit());
    let digit = core.chars().any(|ch| ch.is_ascii_digit());
    let uuid = core.len() == 36 && core.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && core.split('-').all(hex);
    let digest = core.len() >= 8 && hex(core) && digit && core.chars().any(|ch| ch.is_ascii_alphabetic());
    let opaque = core.len() >= 20
        && core.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        && digit
        && core.chars().any(|ch| ch.is_ascii_uppercase())
        && core.chars().any(|ch| ch.is_ascii_lowercase());
    uuid || digest || opaque
}

fn is_identifier(token: &str) -> bool {
    let core = token.trim_matches(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'));
    core.len() >= 3
        && core.contains('_')
        && core.chars().any(|ch| ch.is_ascii_alphabetic())
        && core.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-'))
}

fn is_event_name(token: &str) -> bool {
    let core = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
    let Some((head, tail)) = core.split_once(':') else { return false };
    let name = |part: &str| part.len() >= 2 && part.starts_with(|ch: char| ch.is_ascii_alphabetic()) && part.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-'));
    name(head) && name(tail)
}

fn is_json(token: &str) -> bool {
    let brackets = token.chars().any(|ch| matches!(ch, '{' | '}' | '[' | ']'));
    if brackets && token.chars().all(|ch| matches!(ch, '{' | '}' | '[' | ']' | ',' | ':' | '"')) {
        return true;
    }
    // A quote that a mark of JSON touches: `"key":`, `"a",`, `{"`, `"}`.
    token.chars().zip(token.chars().skip(1)).any(|(a, b)| (a == '"' && matches!(b, ':' | ',' | '}' | ']')) || (matches!(a, '{' | '[' | ',' | ':') && b == '"'))
}

/// What the first row of `TOKEN_FORMS` that has the token's shape stands for, and none for a token that is no machine speech.
pub(super) fn token_form(token: &str) -> Option<&'static str> {
    TOKEN_FORMS.iter().find(|form| (form.is)(token)).map(|form| form.stands_for)
}

// ---- the shapes of a line ------------------------------------------------------------------------------------------------------------

/// Whether `scheme` is one of the internal schemes that omp's dialect knows: its table is the one place that lists them.
fn is_known_scheme(scheme: &str) -> bool {
    crate::acp::is_omp_uri(&format!("{scheme}://x"))
}

/// `<scheme>://: <verb> <names>`: what a device says of itself, with its address as the label of the line, then a verb and at least one name. The verb and
/// the names are not read: the device is the speaker, and a line that has a sentence in it is not this one (`is_machine_speech` asks that first). A label
/// with a verb alone (`xd://: mounted`) has nothing named in it to be a fact of, and stays what it was said.
fn is_device_fact(line: &str) -> bool {
    let mut tokens = line.split_whitespace();
    let Some(label) = tokens.next() else { return false };
    label.strip_suffix("://:").is_some_and(is_known_scheme) && tokens.nth(1).is_some()
}

/// `Tool commands: added <names>; removed <names>`: the roster of an agent's tool commands, which omp 19.1.0 and later word where 19.0.0 said the same of its
/// devices (a real omp's `notice` of the source `toolCommands`, 2026-11-25). The label is the speaker, as a device's address is, so the plain words of `Tool
/// commands: removed` are no sentence; what follows the label is one or two parts, each `added` or `removed` and then names with no space in them, so a sentence
/// that only begins with the label (`Tool commands: added the new ones and removed the old`) is a person's. Names that are MCP tools mounting are read
/// before this (`mounts::read`) and make the note of the servers.
fn is_tool_roster(line: &str) -> bool {
    let Some(parts) = line.strip_prefix(super::mounts::COMMANDS) else { return false };
    parts.split(';').count() <= 2
        && parts.split(';').all(|part| {
            let part = part.trim();
            part.strip_prefix("added ").or_else(|| part.strip_prefix("removed ")).is_some_and(|names| names.split(',').all(|name| !name.trim().is_empty() && !name.trim().contains(char::is_whitespace)))
        })
}

// ---- the decision --------------------------------------------------------------------------------------------------------------------

/// Whether a token is a plain word: letters, with an apostrophe or a hyphen inside, and no shape of machine speech.
fn is_plain_word(token: &str) -> bool {
    let core = token.trim_matches(|ch: char| !ch.is_alphanumeric());
    core.chars().any(char::is_alphabetic) && core.chars().all(|ch| ch.is_alphabetic() || matches!(ch, '\'' | '\u{2019}' | '-')) && token_form(token).is_none()
}

/// Whether a letter belongs to a script that is written with no spaces between words: a token of three of them is a clause by itself.
fn is_unspaced(ch: char) -> bool {
    matches!(ch as u32, 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

/// Whether the line has a sentence in it: a run of `CLAUSE` plain words, or a token of a script with no spaces that is that long.
fn has_sentence(line: &str) -> bool {
    let mut run = 0;
    for token in line.split_whitespace() {
        if token.chars().filter(|ch| is_unspaced(*ch)).count() >= CLAUSE {
            return true;
        }
        if is_plain_word(token) {
            run += 1;
            if run >= CLAUSE {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

/// Whether more than half of the tokens of the line are machine-shaped.
fn mostly_machine(line: &str) -> bool {
    let (machine, all) = line.split_whitespace().fold((0, 0), |(machine, all), token| (machine + usize::from(token_form(token).is_some()), all + 1));
    machine * 2 > all
}

/// The line without the brackets that a status of an extension is worded in (`[key: words]`), when they stand round the whole of it.
fn unbracketed(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('[').and_then(|inner| inner.strip_suffix(']')).map_or(text, str::trim)
}

/// Whether a line is machine speech: not said to a person, by its form alone.
pub fn is_machine_speech(text: &str) -> bool {
    let line = crate::graphemes::head_bytes(unbracketed(text), READ_BYTES);
    is_tool_roster(line) || (!has_sentence(line) && (LINE_FORMS.iter().any(|form| (form.is)(line)) || mostly_machine(line)))
}

/// The one line that a thought in brackets is, without them: what the bridge makes of a status of an extension (`\n[key: words]\n`). None for any other
/// thought, whose chunks are the agent's own thinking and are never read here.
pub(super) fn bracketed_line(text: &str) -> Option<&str> {
    let inner = text.trim().strip_prefix('[')?.strip_suffix(']')?;
    (!inner.contains('\n')).then(|| inner.trim())
}

// ---- what the log does ---------------------------------------------------------------------------------------------------------------

impl ChatLog {
    /// Whether a note that is no complaint is machine speech and no row. A note right after a failure (or after the plain notes that carry its details)
    /// is what the failure printed, and is read by the card of the failure: it stays.
    pub(super) fn is_quiet_note(&self, text: &str) -> bool {
        let after_failure = self.items.iter().rev().take_while(|item| matches!(item, Item::Note { .. })).take(DETAIL_NOTES).any(|item| matches!(item, Item::Note { bad: true, .. }));
        !after_failure && is_machine_speech(text)
    }

    /// Whether a thought is one line in brackets that is machine speech.
    pub(super) fn is_quiet_thought(&self, text: &str) -> bool {
        bracketed_line(text).is_some_and(is_machine_speech)
    }

    /// A line of machine speech is kept in the file of the session and is no row.
    pub(super) fn keep_quiet(&mut self, text: &str) {
        self.mounts.toolbox_removed(text);
        self.machine.add(line_of(text));
        self.file_quiet();
    }

    /// What was kept while another log stood for this one (the rows told behind a preview) is this log's own now.
    pub(super) fn take_in_quiet(&mut self, behind: Kept) {
        self.machine.absorb(behind);
        self.file_quiet();
    }

    /// The lines that wait go to the file of the session, when the agent has said which one it is.
    pub(super) fn file_quiet(&mut self) {
        if self.machine.waiting.is_empty() {
            return;
        }
        let Some(session) = self.session.as_deref() else { return };
        let path = folder().and_then(|folder| path_in(&folder, session).map(|path| (folder, path)));
        let Some((folder, path)) = path else {
            self.machine.waiting.clear();
            return;
        };
        let new = !path.exists();
        if new {
            let _ = std::fs::create_dir_all(&folder);
        }
        for line in std::mem::take(&mut self.machine.waiting) {
            if self.machine.written < MOST_WRITES && crate::window_log::add_within(&path, &line, MOST_BYTES).is_ok() {
                self.machine.written += 1;
            }
        }
        if new {
            prune(&folder, MOST_FILES);
        }
    }
}

/// The lines of machine speech that a log has kept and not filed yet, and how many it filed.
#[derive(Default)]
pub struct Kept {
    /// The lines that wait for a session, oldest first: at most `MOST_WAITING`, the newest.
    waiting: Vec<String>,
    /// How many lines this log gave to the file: a flood of them is counted and is no more work for the disk after `MOST_WRITES`.
    written: usize,
}

impl Kept {
    fn add(&mut self, line: String) {
        if self.waiting.len() >= MOST_WAITING {
            self.waiting.remove(0);
        }
        self.waiting.push(line);
    }

    /// What `behind` kept comes first: it was said before what this one waits with.
    pub(super) fn absorb(&mut self, behind: Kept) {
        let mut all = behind.waiting;
        all.append(&mut self.waiting);
        let from = all.len().saturating_sub(MOST_WAITING);
        self.waiting = all.split_off(from);
        self.written = self.written.max(behind.written);
    }
}

// ---- the file ------------------------------------------------------------------------------------------------------------------------

/// The most bytes of the file of a session: the older half goes where a line would take it past this (`window_log::add_within`).
pub const MOST_BYTES: usize = 32 * 1024;
/// The most lines that wait for a session: a Thread that is never told which one it is does not grow.
const MOST_WAITING: usize = 64;
/// The most lines that one log gives to a file: more than the engine lets through of one session's notes (`MOST_NOTES` of a transcript), so that a log that
/// reaches it has been flooded, and the lines that come after it are no more work for the disk.
const MOST_WRITES: usize = 4096;
/// The most files in the folder: the newest are kept, as the other folders of Cursio's own are.
pub const MOST_FILES: usize = 200;

/// Where the files are: `quiet-lines/` in Cursio's own folder. A test has no folder until it gives one (`use_test_dir`), so that the tests of one
/// process never write to the person's folder or read each other's files.
fn folder() -> Option<PathBuf> {
    #[cfg(not(any(test, test_support)))]
    {
        Some(crate::config::data_dir().join("quiet-lines"))
    }
    #[cfg(any(test, test_support))]
    {
        TEST_DIR.with(|slot| slot.borrow().clone())
    }
}

/// The file of a session, when the id is one that can be a name of a file (`sessions::valid_session_id`, and no longer than a name is).
fn path_in(folder: &Path, session: &str) -> Option<PathBuf> {
    (crate::sessions::valid_session_id(session) && session.len() <= 200).then(|| folder.join(format!("{session}.log")))
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// One line of the file: the time, two spaces, the words as one line with the secrets taken out (`report::redact`) and cut (`window_log::line_of`).
fn line_of(text: &str) -> String {
    let one = crate::report::redact(text).split_whitespace().collect::<Vec<_>>().join(" ");
    crate::window_log::line_of(unix_now(), &one)
}

/// The files beyond the newest `most`, by their time, go. A folder that cannot be read has nothing taken from it.
fn prune(folder: &Path, most: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ending| ending == "log"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    if files.len() <= most {
        return;
    }
    files.sort_by(|a, b| b.cmp(a));
    for (_, path) in files.into_iter().skip(most) {
        let _ = std::fs::remove_file(path);
    }
}

/// How many lines of machine speech the file of `session` holds, and the newest `newest` of them, oldest first, each with its time. None for a session that
/// has no file (the usual case), and for an id that is no name of a file.
pub fn kept(session: &str, newest: usize) -> Option<(usize, Vec<String>)> {
    use std::io::Read as _;
    let path = folder().and_then(|folder| path_in(&folder, session))?;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(2 * MOST_BYTES as u64).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    let from = lines.len().saturating_sub(newest);
    Some((lines.len(), lines[from..].iter().map(|line| (*line).to_string()).collect()))
}

#[cfg(any(test, test_support))]
std::thread_local! {
    static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A test that goes through `keep_quiet` and `kept` has a folder of its own for as long as the guard lives, on its own thread.
#[cfg(any(test, test_support))]
pub struct TestDirGuard {
    prev: Option<PathBuf>,
    scratch: crate::testkit::scratch::Scratch,
}

#[cfg(any(test, test_support))]
impl TestDirGuard {
    /// The folder that `kept` and `keep_quiet` use while the guard lives.
    pub fn path(&self) -> &Path {
        self.scratch.path()
    }
}

#[cfg(any(test, test_support))]
impl Drop for TestDirGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_DIR.with(|slot| *slot.borrow_mut() = prev);
    }
}

#[cfg(any(test, test_support))]
pub fn use_test_dir(label: &str) -> TestDirGuard {
    let scratch = crate::testkit::scratch::Scratch::new(label);
    let dir = scratch.create().to_path_buf();
    let prev = TEST_DIR.with(|slot| slot.replace(Some(dir)));
    TestDirGuard { prev, scratch }
}
