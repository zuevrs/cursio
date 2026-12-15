//! The Program Status Protocol (OSC 7501, revision 0.4 of 2026-10-10, Rex's): a program says what it does (`idle`, `working`, `done`,
//! `blocked` on the person, `error`) and why, in one sequence that any terminal may read: `ESC ] 7501 ; state=blocked:kind=permission:msg=...
//! ST`. Claude Code, omp and Codex speak it today, and a program may say it without asking whether the terminal hears it.
//!
//! This file is the READER and nothing else: bytes in, a typed report out (or the probe `?`, or nothing), under every rule of the spec's
//! tables: the syntax, the set of bytes a value may hold, the limits, and what is skipped (a malformed pair) against what is discarded whole
//! (a limit broken, base64 that does not decode, a control character in the text). It holds no state and touches nothing; the records of a
//! pane are in `program_status/records.rs`, what the rail is told of them in `program_status/voice.rs`, and the pane that carries them is the
//! server's (`server_program_status.rs`).
//!
//! Everything in a report is a stranger's text, from a program that already controls the screen. `msg` and `title` come out of `parse` as
//! the program wrote them, and `shown` is the one way a text of a report is made fit to be put in front of a person: it takes out what shows
//! nothing and turns a line round (the nine of "Trojan Source", the zero-width marks, the tag characters that a model reads and a person does
//! not), makes it one line and cuts it between whole clusters. No text of a report is markup, typed into anything, or sent to a model.

use crate::graphemes;

/// The whole sequence, from the escape that begins it to the terminator that ends it (the largest legal report is under 3300).
pub const MAX_SEQUENCE: usize = 4096;
/// What stands before the body of a sequence: `ESC ] 7501 ;`.
const FRAME: usize = 2 + 4 + 1;
/// A key, in bytes.
pub const MAX_KEY: usize = 16;
/// `msg`, as it is written (base64) and as it is once decoded.
pub const MAX_MSG_WIRE: usize = 2732;
pub const MAX_MSG: usize = 2048;
/// `title`, the same two ways.
pub const MAX_TITLE_WIRE: usize = 256;
pub const MAX_TITLE: usize = 192;
/// `app`, in bytes.
pub const MAX_APP: usize = 32;
/// `id`: all of it, one segment of it, and how many segments.
pub const MAX_ID: usize = 128;
pub const MAX_SEGMENT: usize = 32;
pub const MAX_LEVELS: usize = 8;

/// What a terminal that takes the protocol answers to `OSC 7501 ; ? ST`: that it does, and which states and kinds it takes (the five and the
/// three, which are what an answer with no lists would mean as well). It holds nothing of any report: it is the one thing a terminal writes back.
pub const PROBE_REPLY: &str = "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

/// How a program says it stands. `Clear` is no state: it takes records away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// At rest, waiting for the next instruction.
    Idle,
    /// Running.
    Working,
    /// Finished a piece of work, and the result is not yet seen.
    Done,
    /// Cannot go on until the person acts.
    Blocked,
    /// Failed and stopped.
    Error,
    /// Removes the addressed record and every record beneath it; with no id, every record.
    Clear,
}

impl State {
    fn of(word: &[u8]) -> Option<State> {
        Some(match word {
            b"idle" => State::Idle,
            b"working" => State::Working,
            b"done" => State::Done,
            b"blocked" => State::Blocked,
            b"error" => State::Error,
            b"clear" => State::Clear,
            _ => return None,
        })
    }
}

/// What a blocked program waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An approval to do something.
    Permission,
    /// An answer, typed.
    Question,
    /// A login, a token or a credential.
    Auth,
}

impl Kind {
    fn of(word: &[u8]) -> Option<Kind> {
        Some(match word {
            b"permission" => Kind::Permission,
            b"question" => Kind::Question,
            b"auth" => Kind::Auth,
            _ => return None,
        })
    }
}

/// The name of a record: segments of `[A-Za-z0-9_.+-]` (1 to 32 bytes each) joined by `/`, at most eight of them and 128 bytes in all. The
/// root has none. A record may stand under another that was never said (`build/test` with no `build`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(String);

impl Id {
    /// The id that `text` says, or none when it breaks the grammar or a limit (and the report that said it is ignored, never read as the root's).
    pub fn new(text: &[u8]) -> Option<Id> {
        if text.is_empty() || text.len() > MAX_ID {
            return None;
        }
        let mut levels = 0;
        for segment in text.split(|&byte| byte == b'/') {
            levels += 1;
            let fits = (1..=MAX_SEGMENT).contains(&segment.len())
                && segment.iter().all(|&byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'+' | b'-'));
            if !fits || levels > MAX_LEVELS {
                return None;
            }
        }
        // Every byte is one of the ASCII ones above.
        String::from_utf8(text.to_vec()).ok().map(Id)
    }

    #[cfg(test)]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The ids above this one, the nearest first: `a/b/c` stands under `a/b` and then `a`. The root is above all of them and has no id. Nothing shows
    /// an app yet, which is what asks for the ids above, so only the tests do.
    #[cfg(test)]
    pub fn ancestors(&self) -> impl Iterator<Item = &str> {
        let text = self.0.as_str();
        text.rmatch_indices('/').map(move |(at, _)| &text[..at])
    }

    /// Whether this id is `other` or stands beneath it.
    pub fn is_at_or_under(&self, other: &Id) -> bool {
        self.0 == other.0 || (self.0.len() > other.0.len() && self.0.starts_with(other.0.as_str()) && self.0.as_bytes()[other.0.len()] == b'/')
    }
}

/// What a report said, once every pair is read. A key that is missing is missing: a report replaces its record whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub state: State,
    /// None is the root.
    pub id: Option<Id>,
    /// Only with `Blocked`.
    pub kind: Option<Kind>,
    /// Only with `Working` or `Blocked`; none is indeterminate.
    pub progress: Option<u8>,
    /// A stable name for the program (`cargo`, `claude-code`), not a label.
    pub app: Option<String>,
    /// The record's short label, as written (not yet made fit to be shown: `shown`).
    pub title: Option<String>,
    /// One line of what it does, waits for or finished, as written (see `shown`).
    pub msg: Option<String>,
}

/// What the bytes after `7501;` were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Report(Report),
    /// `?`: a program asks whether the terminal takes the protocol.
    Probe,
    /// Nothing that can be used: skipped without a trace.
    Ignore,
}

/// Whether `body` (what follows `7501;`) is the probe.
pub fn is_probe(body: &[u8]) -> bool {
    body.trim_ascii() == b"?"
}

/// Reads what follows `7501;` in a sequence that ends in a terminator of `terminator` bytes (1 for a bell, 2 for `ESC \`; the limit is of the
/// whole sequence). A report that breaks a limit, whose base64 does not decode or whose decoded text has a control character is discarded
/// whole; so is one with no state, an unknown state, or an id that breaks the grammar. A pair that is malformed is skipped and the rest read.
pub fn parse(body: &[u8], terminator: usize) -> Parsed {
    if FRAME + body.len() + terminator > MAX_SEQUENCE {
        return Parsed::Ignore;
    }
    if is_probe(body) {
        return Parsed::Probe;
    }
    read(body.trim_ascii()).map_or(Parsed::Ignore, Parsed::Report)
}

/// Every pair is checked before anything is made of them; the last of a key that is said twice is the one that counts.
fn read(body: &[u8]) -> Option<Report> {
    let (mut state, mut kind, mut progress) = (None, None, None);
    let (mut id, mut app, mut title, mut msg) = (None, None, None, None);
    for pair in body.split(|&byte| byte == b':') {
        let Some(at) = pair.iter().position(|&byte| byte == b'=') else {
            continue;
        };
        let (key, value) = (pair[..at].trim_ascii(), pair[at + 1..].trim_ascii());
        if key.len() > MAX_KEY {
            return None;
        }
        // Not a key of this protocol: the pair is skipped.
        if key.is_empty() || !key.iter().all(u8::is_ascii_lowercase) {
            continue;
        }
        // A byte in the value that no value has: the pair is skipped. Except an id: the program meant a record of its own, and it is not told
        // of in the root's (the spec: a bad id is ignored and never falls back to the root).
        if !value.iter().all(|&byte| in_value_set(byte)) {
            if key == b"id" {
                return None;
            }
            continue;
        }
        match key {
            b"state" => state = Some(value),
            b"id" => id = Some(Id::new(value)?),
            b"kind" => kind = Some(value),
            b"progress" => progress = Some(value),
            b"app" => {
                if value.len() > MAX_APP {
                    return None;
                }
                app = Some(value);
            }
            b"msg" => msg = Some(text(value, MAX_MSG_WIRE, MAX_MSG)?),
            b"title" => title = Some(text(value, MAX_TITLE_WIRE, MAX_TITLE)?),
            _ => {}
        }
    }
    let state = State::of(state?)?;
    if state == State::Clear {
        return Some(Report { state, id, kind: None, progress: None, app: None, title: None, msg: None });
    }
    Some(Report {
        state,
        id,
        kind: kind.and_then(Kind::of).filter(|_| state == State::Blocked),
        progress: progress.and_then(percent).filter(|_| matches!(state, State::Working | State::Blocked)),
        app: app.filter(|app| is_app(app)).map(|app| String::from_utf8_lossy(app).into_owned()),
        title: title.filter(|text| !text.is_empty()),
        msg: msg.filter(|text| !text.is_empty()),
    })
}

/// The bytes a value may hold: `[A-Za-z0-9_.,+/=-]`.
fn in_value_set(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b',' | b'+' | b'/' | b'=' | b'-')
}

fn is_app(app: &[u8]) -> bool {
    !app.is_empty() && app.iter().all(|&byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'+' | b'-'))
}

/// An integer from 0 to 100; anything else is none.
fn percent(value: &[u8]) -> Option<u8> {
    if value.is_empty() || value.len() > 9 || !value.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number: u32 = std::str::from_utf8(value).ok()?.parse().ok()?;
    u8::try_from(number).ok().filter(|number| *number <= 100)
}

/// The text of `msg` or `title`: its size as written is checked before it is decoded, then the size decoded, then that it is UTF-8 and that no
/// control character is in it (U+0000 to U+001F, U+007F, U+0080 to U+009F: so no line end and no tab). None discards the whole report.
fn text(value: &[u8], most_wire: usize, most: usize) -> Option<String> {
    if value.len() > most_wire {
        return None;
    }
    let bytes = unbase64(value)?;
    if bytes.len() > most {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    (!text.chars().any(char::is_control)).then_some(text)
}

/// Standard base64, the padding left out or whole: `=` only at the end, and what makes the last four. Bits that are left over in the last
/// digit are not looked at, as most decoders do not.
fn unbase64(wire: &[u8]) -> Option<Vec<u8>> {
    let end = wire.iter().position(|&byte| byte == b'=').unwrap_or(wire.len());
    let (digits, padding) = wire.split_at(end);
    if padding.len() > 2 || padding.iter().any(|&byte| byte != b'=') || digits.len() % 4 == 1 {
        return None;
    }
    if !padding.is_empty() && (digits.len() + padding.len()) % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0u32);
    for &digit in digits {
        let value = match digit {
            b'A'..=b'Z' => digit - b'A',
            b'a'..=b'z' => digit - b'a' + 26,
            b'0'..=b'9' => digit - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Characters that show nothing and only shape the text around them: the ones that turn a line round or hide a stretch (`graphemes::is_unseen`),
/// the soft hyphen, the joiner of graphemes, the fillers of Hangul, Khmer and Mongolian, the format marks of the block from U+2060, the
/// interlinear marks, the musical ones, every tag character (`graphemes::is_tag`) and what follows the tags up to U+E0FFF (the variation selectors
/// of that plane), which a model reads and a person does not.
fn is_invisible(ch: char) -> bool {
    graphemes::is_unseen(ch)
        || graphemes::is_tag(ch)
        || matches!(
            ch,
            '\u{ad}'
                | '\u{34f}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{2060}'..='\u{206f}'
                | '\u{3164}'
                | '\u{ffa0}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0080}'..='\u{e0fff}'
        )
}

/// A text of a report made fit to be put in front of a person, outside the grid: without what shows nothing and turns a line round, as ONE line
/// (the blanks of any kind are one space, a control character is a space), and cut to `most` characters between whole clusters with an ellipsis
/// at the cut. A text that says nothing is empty.
pub fn shown(text: &str, most: usize) -> String {
    let flat: String = text.chars().filter(|ch| !is_invisible(*ch)).map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= most {
        return flat;
    }
    if most == 0 {
        return String::new();
    }
    let mut cut = graphemes::head(&flat, most - 1).trim_end().to_string();
    cut.push('\u{2026}');
    cut
}

mod pace;
pub use pace::Asked;
mod records;
pub use records::{Event, Look, Records};
mod voice;
pub use voice::{Gist, Rail, Source, Told, Voice};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod records_tests;
#[cfg(test)]
mod pace_tests;
#[cfg(test)]
mod voice_tests;
