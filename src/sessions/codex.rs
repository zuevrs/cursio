//! The sessions of Codex: the rollout files it keeps them in, and the two places where Codex Desktop says what it calls them.
//!
//! A session is a `rollout-<time>-<id>.jsonl` under `sessions/<year>/<month>/<day>/`: a `session_meta` line first, then what was
//! said. Codex packs an old one into `rollout-<time>-<id>.jsonl.zst` (the same lines, in Zstandard frames): it is listed and read
//! as the file it was, through what its frames unpack to. Codex Desktop keeps two things more: `session_index.jsonl`, the name each
//! thread is shown by, and `state_<n>.sqlite`, whose table `threads` has that name too, the folder, and whether the thread was
//! archived (an archived one is moved to `archived_sessions/`). The files are the sessions and the other two only say more of them:
//! a thread that has no file cannot be gone back to and is not listed, and where there is no index, or no `sqlite3` to read the
//! database with, what is listed is what the files say.
//!
//! Every read here is bounded (the head of a file, a line, the index, what `sqlite3` says and how long it is given), because the
//! files are the agent's: a line of one can be the pictures that a person pasted into a message, a few bytes of a packed one can
//! unpack to gigabytes, and Codex can be writing to the database as it is read.

use super::*;
use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
use ruzstd::decoding::{BlockDecodingStrategy, FrameDecoder};
use std::io::{self, Seek, SeekFrom, Take};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

/// The most that is read of a rollout to find what was asked first in it, in bytes, whatever its lines are like: the agent's own
/// preamble comes before it, and a first message with pictures in it is a line of a few MB (2.1 MB was seen).
const MOST_READ: u64 = 8 << 20;

/// The most lines of a rollout that are looked at: what was asked first is the ninth in the files seen.
const MOST_LINES: usize = 200;

/// The most of a line that is kept to be read as JSON. A longer one is read for its beginning and its end only: what lies between
/// is let go of, unkept (a 250 MB line costs what one of this does).
const MOST_LINE: usize = 256 * 1024;

/// The same for the first line, `session_meta`, which has all that the agent was told to be in it (22 KB in the files seen).
const MOST_FIRST: usize = 1 << 20;

/// What is kept of the end of a line that was too long to keep: the words that follow pictures, and the keys that follow them
/// (the agent may write a message's keys in any order, and `role` and `type` are then after its content).
const TAIL: usize = 16 * 1024;

/// The most of `session_index.jsonl` that is read, from its end: the last entry for a thread is the one that counts.
const MOST_INDEX: u64 = 4 << 20;

/// The longest line of the index that is read; Codex Desktop's are a name and two stamps.
const MOST_INDEX_LINE: usize = 64 * 1024;

/// How long the database is given to answer, and the most it is let to say.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
const MOST_ANSWER: u64 = 16 << 20;

/// What the database said is kept this long: a window asks once for each project it lists, and each ask is a program started.
const FRESH: Duration = Duration::from_secs(20);

/// What a listing is asked for.
#[derive(Clone, Copy)]
pub(crate) struct Ask<'a> {
    /// The folders whose sessions are wanted: one that was in one of them, or in a folder inside, is. None is every folder.
    pub roots: Option<&'a [PathBuf]>,
    /// The sessions that are being written to as well (see `LIVE`): then what Codex Desktop calls them is not read either, for
    /// the one who asks is after the session that a pane is in, and not after its name.
    pub going: bool,
    /// The sessions that were put away as well.
    pub archived: bool,
    /// Only the ones that were written to within this long.
    pub within: Option<Duration>,
    /// How far the files are looked into: the newest `reach.files` by when they were last written, and none written before
    /// `reach.since` (a file that is not within reach is not opened: the thread that draws asks for the session a pane is in).
    /// Or, when `reach.only` names a session, its file and no other, wherever it is among the files.
    pub reach: Reach<'a>,
}

/// The sessions of Codex in `home` that the question asks for, as many as its files tell of: the newest `MOST_FILES` of the
/// ones kept, and of the ones put away (those only when they are asked for).
pub(crate) fn sessions(home: &Path, ask: Ask, now: SystemTime) -> Vec<Past> {
    let mut files = match ask.reach.only {
        // One session that is asked for by its id is looked for by the name of its file, and not among the newest of them.
        Some(_) => named(&home.join("sessions"), ask.reach),
        None => newest(&home.join("sessions"), &ENDS_KEPT, false),
    };
    if ask.archived {
        // Put away, a file is `rollout-...json`: the extension is not the one it had.
        files.extend(newest(&home.join("archived_sessions"), &ENDS_PUT_AWAY, true));
    }
    // What is within reach is told by when each file was last written (a stat, not a read), and the newest of those are the ones whose
    // heads are read: a file that is not within reach is not opened, and a head is up to `MOST_READ` bytes.
    let mut files: Vec<(SystemTime, PathBuf, bool)> = files
        .into_iter()
        .filter_map(|(path, put_away)| Some((std::fs::metadata(&path).and_then(|meta| meta.modified()).ok()?, path, put_away)))
        .filter(|(at, _, _)| ask.reach.takes(*at))
        .collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    files.truncate(ask.reach.files);
    let names = if ask.going || files.is_empty() { Names::default() } else { Names::of(home) };
    // A thread that Codex went on in a second file after a rewind has the files of one session, each with its id in its header: they are
    // put together here, so that the thread is one row and not two (`pieces` is how it is read).
    let mut order: Vec<String> = Vec::new();
    let mut threads: HashMap<String, Vec<Rollout>> = HashMap::new();
    let mut going: Vec<String> = Vec::new();
    for (at, path, put_away) in files {
        let ago = now.duration_since(at).unwrap_or_default();
        // Being written to: that session is going on, and so is the thread whose file it is, in whatever file it began.
        if !ask.going && written_lately(at, now) {
            going.extend(id_of(&path));
            continue;
        }
        if ask.within.is_some_and(|within| ago > within) {
            continue;
        }
        let Some(Head { id: Some(id), cwd, asked, base }) = head_of(&path) else { continue };
        if !threads.contains_key(&id) {
            order.push(id.clone());
        }
        threads.entry(id).or_default().push(Rollout { at, path, put_away, cwd, asked, goes_on: base.is_some() });
    }
    let mut found = Vec::new();
    for id in order {
        if going.contains(&id) {
            continue;
        }
        // The files of the thread, the newest first: the newest is the one that goes on.
        let files = &threads[&id];
        let newest = &files[0];
        let thread = names.threads.get(&id);
        let archived = newest.put_away || thread.is_some_and(|thread| thread.archived);
        if archived && !ask.archived {
            continue;
        }
        // The folder the file says, else the one the database has for the thread.
        let Some(cwd) = files.iter().find_map(|file| file.cwd.clone()).or_else(|| thread.and_then(|thread| thread.cwd.clone())) else { continue };
        if ask.roots.is_some_and(|roots| !within(roots, &cwd)) {
            continue;
        }
        // A name that Codex Desktop shows, then the title it keeps, then what was asked first, which is in the file that the thread began in.
        // A session that has none of them is one that nothing was asked in: it is not listed.
        let given = names.index.get(&id).cloned().or_else(|| thread.and_then(|thread| thread.title.clone()));
        // The oldest file listed may be one that the thread went on in, with its first file older than the window or past the most files: that
        // one is read for it, and what was asked in the second would be a title of something that came later.
        let began = files.last().filter(|oldest| oldest.goes_on).and_then(|oldest| began_in(&oldest.path)).and_then(|head| head.asked);
        let (title, named) = match (given, began.or_else(|| files.iter().rev().find_map(|file| file.asked.clone()))) {
            (Some(name), _) => (name, true),
            (None, Some(asked)) => (asked, false),
            (None, None) => continue,
        };
        found.push(Past { product: Product::Codex, id, title, cwd, at: newest.at, file: Some(newest.path.clone()), archived, named });
    }
    found
}

/// A file of a thread, with what its head says.
struct Rollout {
    at: SystemTime,
    path: PathBuf,
    put_away: bool,
    cwd: Option<PathBuf>,
    asked: Option<String>,
    /// Whether the file says it goes on from another file of the thread (`history_base`).
    goes_on: bool,
}

/// Every session of Codex in `home`, in whatever folder it was in, the newest first, at most `most` of them (those that Codex put
/// away only when `archived` says so).
pub(crate) fn all(home: &Path, most: usize, within: Option<Duration>, now: SystemTime, archived: bool) -> Vec<Past> {
    let mut found = sessions(home, Ask { roots: None, going: false, archived, within, reach: Reach::ALL }, now);
    found.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    found.truncate(most);
    found
}

/// How many rollouts of the sessions that Codex keeps there are (the newest `MOST_FILES` of them, as a list reaches them), counted by their names and without opening one.
pub(crate) fn count_rollouts(home: &Path) -> usize {
    newest(&home.join("sessions"), &ENDS_KEPT, false).len()
}

/// The newest rollouts under `dir`, the newest first, with `put_away` for each: those whose names end as `ends` say.
fn newest(dir: &Path, ends: &[&str], put_away: bool) -> Vec<(PathBuf, bool)> {
    let mut rollouts = Vec::new();
    collect_rollouts(dir, &mut rollouts, 0, ends);
    // The names begin with the day and the time: the last is the newest.
    rollouts.sort();
    rollouts.reverse();
    rollouts.truncate(MOST_FILES);
    rollouts.into_iter().map(|path| (path, put_away)).collect()
}

/// The rollouts under `dir` that are the session `reach` asks for, however many there are: Codex ends the name of a file with the
/// id of its session, after a dash (`rollout-2026-10-12T10-00-00-<id>.jsonl`).
fn named(dir: &Path, reach: Reach) -> Vec<(PathBuf, bool)> {
    let mut rollouts = Vec::new();
    collect_rollouts(dir, &mut rollouts, 0, &ENDS_KEPT);
    rollouts.into_iter().filter(|path| stem_of(path).is_some_and(|stem| is_of_thread(reach, stem))).map(|path| (path, false)).collect()
}

/// Whether the rollout named `stem` is a file of the session `reach` asks for: the file the thread began in, which is named after the thread
/// (`rollout-<time>-<thread>`), or one that Codex went on in after the thread was rewound, which has the rollout's own id after that
/// (`rollout-<time>-<thread>_<rollout>`).
pub(super) fn is_of_thread(reach: Reach, stem: &str) -> bool {
    reach.names(stem, &['-']) || stem.rsplit_once('_').is_some_and(|(thread, rollout)| !rollout.is_empty() && reach.names(thread, &['-']))
}

/// Every `rollout-*` file under the folder of the days, a few folders deep. What is not a regular file or a folder (a pipe, a link:
/// a link may lead round to where it began) is not followed.
fn collect_rollouts(dir: &Path, into: &mut Vec<PathBuf>, depth: usize, ends: &[&str]) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            unlisted("Codex", dir, &error);
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && depth < 3 {
            collect_rollouts(&path, into, depth + 1, ends);
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("rollout-") && ends.iter().any(|end| name.ends_with(end)) {
                into.push(path);
            }
        }
    }
}

// ---- the head of a rollout ---------------------------------------------------

/// What the first lines of a rollout say: the session's id, the folder it was in (when the file says), what was asked first, and, for a file
/// that a rewound thread went on in, the thread's first file that it goes on from (`history_base`: the thread, and how many bytes of that file are the thread's).
#[derive(Default, Serialize, Deserialize)]
struct Head {
    id: Option<String>,
    cwd: Option<PathBuf>,
    asked: Option<String>,
    base: Option<(String, u64)>,
}

/// What a rollout's first line, `session_meta`, says. None for a line that is anything else: a file that begins with it is a session.
fn header_of(line: &Line) -> Option<Head> {
    let Line::Whole(bytes) = line else { return None };
    let meta = serde_json::from_slice::<Value>(bytes).ok()?;
    if meta.get("type").and_then(Value::as_str) != Some("session_meta") {
        return None;
    }
    let payload = meta.get("payload");
    let text = |key: &str| payload.and_then(|payload| payload.get(key)).and_then(Value::as_str);
    // The base is of the same thread as the file (the id is the same in the header, in `history_base` and in the name of a file that went on).
    let base = payload.and_then(|payload| payload.get("history_base")).and_then(|base| {
        let thread = base.get("thread_id")?.as_str()?;
        let offset = base.get("end_byte_offset")?.as_u64()?;
        (text("id") == Some(thread)).then(|| (thread.to_string(), offset))
    });
    Some(Head {
        id: text("id").filter(|id| !id.is_empty()).map(str::to_string),
        cwd: text("cwd").map(PathBuf::from).filter(|cwd| cwd.is_absolute()),
        asked: None,
        base,
    })
}

/// What a rollout's head says, kept while the file is as it was (`head_index`, which is told to begin again when this says more or says it otherwise).
fn head_of(path: &Path) -> Option<Head> {
    super::head_index::cached("codex", path, || read_head_of(path))
}

fn read_head_of(path: &Path) -> Option<Head> {
    let mut head = Head::default();
    let mut header = false;
    read_lines(path, |index, line| {
        if index == 0 {
            // The session's own header, which is always the first: a file that begins with anything else is not a session.
            let Some(first) = header_of(&line) else { return false };
            (head.id, head.cwd, head.base) = (first.id, first.cwd, first.base);
            header = head.id.is_some();
            return header;
        }
        head.asked = match line {
            // A line with no `user` in it says nothing of what a user asked: it is not read as a record.
            Line::Whole(bytes) if contains(bytes, b"user") => {
                serde_json::from_slice::<Value>(bytes).ok().and_then(|line| codex_asked(&line))
            }
            Line::Whole(_) => None,
            Line::Long { first, tail } => long_asked(first, tail),
        };
        head.asked.is_none()
    })?;
    header.then_some(head)
}

/// The session a rollout is of, by the id in its first line: no more of the file is read.
pub(crate) fn confirms_piece(path: &Path, session: &str, root: &Path, continued: bool) -> bool {
    read_head_of(path).is_some_and(|head| head.id.as_deref() == Some(session)
        && head.cwd.as_deref() == Some(root) && head.base.is_some() == continued)
}

fn id_of(path: &Path) -> Option<String> {
    let mut id = None;
    read_lines(path, |_, line| {
        id = header_of(&line).and_then(|header| header.id);
        false
    })?;
    id
}

// ---- a thread that went on in a second file ----------------------------------

/// The most files that one thread is put together from.
const MOST_PIECES: usize = 8;

/// A part of what a thread is read from: a file, and how many of its first bytes are the thread's (none: all of it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub path: PathBuf,
    pub limit: Option<u64>,
}

/// What the thread whose newest file is `file` is read from, the oldest first. A thread that Codex went on in a second file after it was
/// rewound (`rollout-<time>-<thread>_<rollout>.jsonl`) is its first file up to the end of the line that the second one's `history_base`
/// names, and then the second: the rest of the first file is what the rewind took away. A file that says nothing of the kind, or whose
/// first file is gone or is not the one that it names, is read alone.
pub(crate) fn pieces(file: &Path) -> Vec<Piece> {
    let mut pieces = vec![Piece { path: file.to_path_buf(), limit: None }];
    while pieces.len() < MOST_PIECES {
        let Some(base) = base_of(&pieces[0].path) else { break };
        pieces.insert(0, base);
    }
    pieces
}

/// The file that `second` goes on from, with how much of it is the thread's: the newest file of the thread that came before `second`, whose
/// bytes end a line where `second`'s `history_base` says they do. None for a file that does not go on from another.
fn base_of(second: &Path) -> Option<Piece> {
    let stem = stem_of(second)?;
    // Only a file that is named after a rollout as well as a thread can be one that a thread went on in.
    if !stem.contains('_') {
        return None;
    }
    let (thread, offset) = history_base(second)?;
    // Codex keeps its files in `sessions/` and, once they are put away, in `archived_sessions/`, beside each other.
    let home = second.ancestors().skip(1).find(|dir| dir.file_name().is_some_and(|name| name == "sessions" || name == "archived_sessions"))?.parent()?;
    let mut named = Vec::new();
    collect_rollouts(&home.join("sessions"), &mut named, 0, &ENDS_KEPT);
    collect_rollouts(&home.join("archived_sessions"), &mut named, 0, &ENDS_PUT_AWAY);
    let reach = Reach::one(&thread);
    named.retain(|path| stem_of(path).is_some_and(|name| name < stem && is_of_thread(reach, name)));
    // The names begin with the time: the last is the newest of the files that came before this one.
    named.sort_by_key(|path| std::cmp::Reverse(stem_of(path).map(str::to_string)));
    named.into_iter().find(|path| ends_a_line(path, offset)).map(|path| Piece { path, limit: Some(offset) })
}

/// What the head of the first file of a thread says, for the file `second` that the thread went on in: none where it is the first file itself.
fn began_in(second: &Path) -> Option<Head> {
    let first = pieces(second).into_iter().next().filter(|piece| piece.path != second)?;
    head_of(&first.path)
}

/// What a file of a thread that was rewound says of the file it goes on from: the thread, and how many bytes of that file are the thread's.
fn history_base(path: &Path) -> Option<(String, u64)> {
    let mut base = None;
    read_lines(path, |_, line| {
        base = header_of(&line).and_then(|header| header.base);
        false
    })?;
    base
}

/// Whether the first `offset` bytes of the file end a line of it: it is at least so long, and the last of them is a newline. For a packed
/// file the bytes are those that it unpacks to.
fn ends_a_line(path: &Path, offset: u64) -> bool {
    let Some(last) = offset.checked_sub(1) else { return false };
    if is_packed(path) {
        return unpacked_byte(path, last) == Some(b'\n');
    }
    let Some(mut file) = open_regular(path) else { return false };
    let mut byte = [0u8];
    file.metadata().is_ok_and(|meta| meta.len() >= offset) && file.seek(SeekFrom::Start(last)).is_ok() && file.read_exact(&mut byte).is_ok() && byte[0] == b'\n'
}

/// What the user asked, in a line of a session of Codex: it says it as an
/// event, and as a message of the conversation.
fn codex_asked(line: &Value) -> Option<String> {
    let payload = line.get("payload")?;
    match (line.get("type").and_then(Value::as_str)?, payload.get("type").and_then(Value::as_str)) {
        ("event_msg", Some("user_message")) => payload.get("message").and_then(Value::as_str).and_then(title_of),
        ("response_item", Some("message")) if payload.get("role").and_then(Value::as_str) == Some("user") => payload
            .get("content")?
            .as_array()?
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

/// What the user asked, in a line too long to have been read whole: its beginning and its end are all there is, and the words
/// are in one of them (the text of a message is where the person typed it, before or after the pictures). Nothing is assumed of
/// the order of the keys: a user's message is the one that says `role` is `user` and `type` is `message` (and the record is a
/// `response_item`), wherever it says so.
fn long_asked(first: &[u8], tail: &[u8]) -> Option<String> {
    let says = |key: &str, value: &str| [first, tail].iter().any(|part| values(part, key).any(|said| said == value.as_bytes()));
    let key = if says("type", "user_message") {
        "message"
    } else if says("role", "user") && says("type", "message") && says("type", "response_item") {
        "text"
    } else {
        return None;
    };
    [first, tail].iter().flat_map(|part| values(part, key)).find_map(|raw| title_of(&unescaped(raw)?))
}

/// Whether `bytes` has `needle` in it.
fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}

/// The strings that `key` is said to be, in what is JSON as far as it goes (it may begin and end in the middle of something):
/// what is between the quotes after `"key":`, as it is written, and no more than the first `MOST_VALUE` bytes of it. A string that
/// the end cuts off is what there is of it.
fn values<'a>(bytes: &'a [u8], key: &str) -> impl Iterator<Item = &'a [u8]> + use<'a> {
    const MOST_VALUE: usize = 8 * 1024;
    let quoted = format!("\"{key}\"").into_bytes();
    let mut from = 0;
    std::iter::from_fn(move || {
        loop {
            let at = from + bytes.get(from..)?.windows(quoted.len()).position(|window| window == quoted)?;
            from = at + quoted.len();
            let blank = |byte: &u8| byte.is_ascii_whitespace();
            let rest = &bytes[from..];
            let rest = &rest[rest.iter().position(|byte| !blank(byte)).unwrap_or(rest.len())..];
            let Some(rest) = rest.strip_prefix(b":") else { continue };
            let rest = &rest[rest.iter().position(|byte| !blank(byte)).unwrap_or(rest.len())..];
            let Some(rest) = rest.strip_prefix(b"\"") else { continue };
            let (mut end, mut escaped) = (0, false);
            while end < rest.len() && end < MOST_VALUE {
                match (escaped, rest[end]) {
                    (false, b'"') => break,
                    (false, b'\\') => escaped = true,
                    _ => escaped = false,
                }
                end += 1;
            }
            return Some(&rest[..end]);
        }
    })
}

/// A string as it is written between the quotes of JSON, as the text it says. What the end of the part cut off (an escape that
/// is not all there, a letter that is half there) is let go of.
fn unescaped(raw: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(raw);
    // At most a few bytes of a cut escape (`\u12`) are let go of, one at a time.
    (0..=6).find_map(|cut| {
        let kept = text.get(..text.len().checked_sub(cut)?)?;
        serde_json::from_str::<String>(&format!("\"{kept}\"")).ok()
    })
}

/// A line of the head of a file, as much of it as is kept.
enum Line<'a> {
    /// All of it, without its newline.
    Whole(&'a [u8]),
    /// One that is longer than is kept: its beginning (a cap of it), and its end (the last `TAIL` bytes).
    Long { first: &'a [u8], tail: &'a [u8] },
}

/// The lines of the first part of a file, each handed to `each` with its number, until it says no, or there are `MOST_LINES`
/// of them, or `MOST_READ` bytes have been read, whichever is first. A line longer than `MOST_LINE` is read to its end all the
/// same (a line that a picture is in is no less a line) and not kept but for its two ends; one that does not end in what is read
/// is the one the file or the bound stops in the middle of, and is not a line (it is being written, or too long to be of use).
/// None for a file that is not a regular one or cannot be read. A packed file is read as what it unpacks to (`open_rollout`).
fn read_lines(path: &Path, each: impl FnMut(usize, Line<'_>) -> bool) -> Option<()> {
    read_lines_from(open_rollout(path)?, each)
}

/// `read_lines` of a rollout that is open already, as bytes of lines.
fn read_lines_from(source: impl Read, mut each: impl FnMut(usize, Line<'_>) -> bool) -> Option<()> {
    let mut reader = BufReader::with_capacity(64 * 1024, source.take(MOST_READ));
    let (mut line, mut tail) = (Vec::new(), Vec::new());
    for index in 0..MOST_LINES {
        let cap = if index == 0 { MOST_FIRST } else { MOST_LINE };
        line.clear();
        let read = (&mut reader).take(cap as u64 + 1).read_until(b'\n', &mut line).ok()?;
        if read == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
            if !each(index, Line::Whole(&line)) {
                break;
            }
            continue;
        }
        if read <= cap {
            break;
        }
        // Over the cap: the rest is read to its newline and let go of, but for its end.
        line.truncate(cap);
        tail.clear();
        tail.extend_from_slice(&line[cap.saturating_sub(TAIL)..]);
        loop {
            let chunk = reader.fill_buf().ok()?;
            if chunk.is_empty() {
                return Some(());
            }
            let end = chunk.iter().position(|byte| *byte == b'\n');
            tail.extend_from_slice(&chunk[..end.unwrap_or(chunk.len())]);
            if tail.len() > 2 * TAIL {
                tail.drain(..tail.len() - TAIL);
            }
            let used = end.map_or(chunk.len(), |end| end + 1);
            reader.consume(used);
            if end.is_some() {
                break;
            }
        }
        if !each(index, Line::Long { first: &line, tail: &tail[tail.len().saturating_sub(TAIL)..] }) {
            break;
        }
    }
    Some(())
}

// ---- a rollout that Codex packed ---------------------------------------------

/// How the name of a rollout ends when Codex has packed it: the lines of the file, in Zstandard frames.
const PACKED: &str = ".jsonl.zst";

/// How the names of the rollouts end in `sessions/`, and in `archived_sessions/`, where a file that was put away may have lost the `l`.
const ENDS_KEPT: [&str; 2] = [".jsonl", PACKED];
const ENDS_PUT_AWAY: [&str; 3] = [".jsonl", ".json", PACKED];

/// The widest window that a frame may ask the reader to keep. A frame holds back the last `window` bytes that it unpacked until it ends (a later
/// block may point back into them) and its header can ask for any number of them: one that asks for more than this is not read. The levels that
/// `zstd` has by default ask for 8 MB at the most.
const MOST_WINDOW: u64 = 32 << 20;

/// The most frames that are opened of one packed file. Codex packs a file in one, or in a few: more is not what it wrote, and each takes a little to open.
const MOST_FRAMES: usize = 1 << 16;

/// How much of a frame is unpacked at a time.
const STEP: usize = 64 * 1024;

/// The most that is unpacked to see where a line ends in the first file of a thread that was rewound (`ends_a_line`).
const MOST_BASE: u64 = 64 << 20;

/// Whether the file is one that Codex packed.
pub(crate) fn is_packed(path: &Path) -> bool {
    path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with(PACKED))
}

/// The name of a rollout without the end that says how it is kept (`.jsonl`; `.json` where it was put away; `.jsonl.zst` where it was packed).
fn stem_of(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    Some(name.strip_suffix(PACKED).or_else(|| name.strip_suffix(".jsonl")).or_else(|| name.strip_suffix(".json")).unwrap_or(name))
}

/// A rollout to be read as bytes of lines: the file, or, where it is packed, what it unpacks to. None for what is not a regular file.
fn open_rollout(path: &Path) -> Option<Box<dyn Read>> {
    open_rollout_within(path, MOST_READ)
}

/// The same for a reader that takes up to `most` bytes of the lines (`take(most)` is the reader's own: a packed file is not unpacked past it).
pub(crate) fn open_rollout_within(path: &Path, most: u64) -> Option<Box<dyn Read>> {
    let file = open_regular(path)?;
    if is_packed(path) {
        return Some(Box::new(unpacked(file, most, Some(path.to_path_buf()))));
    }
    Some(Box::new(file))
}

/// The last `tail` bytes of what a packed file unpacks to, and whether that is all of it. The end of a packed file is reached by unpacking all of it, so
/// where that is more than `MOST_BASE` bytes the end is not found, and there is none.
pub(crate) fn packed_tail(path: &Path, tail: u64) -> Option<(Vec<u8>, bool)> {
    let mut reader = unpacked(open_regular(path)?, MOST_BASE + 1, Some(path.to_path_buf()));
    let tail = usize::try_from(tail).ok()?;
    let (mut kept, mut chunk, mut seen) = (Vec::new(), [0u8; 64 * 1024], 0u64);
    while let Ok(read @ 1..) = reader.read(&mut chunk) {
        seen += read as u64;
        kept.extend_from_slice(&chunk[..read]);
        if kept.len() > 2 * tail {
            kept.drain(..kept.len() - tail);
        }
    }
    if seen > MOST_BASE {
        return None;
    }
    kept.drain(..kept.len().saturating_sub(tail));
    Some((kept, seen <= tail as u64))
}

/// A packed rollout, read from `source`, as far as `most` bytes of what it unpacks to and no further than those and a window's worth take: a few bytes
/// can be gigabytes, and the file is not read to its end to find that out.
fn unpacked<R: Read>(source: R, most: u64, path: Option<PathBuf>) -> Packed<BufReader<Take<R>>> {
    Packed::new(BufReader::with_capacity(64 * 1024, source.take(most.saturating_add(MOST_WINDOW))), most, path)
}

/// The byte at `at` of what a packed file unpacks to, none where it unpacks to fewer: the bytes are counted as they come and only the last is kept.
fn unpacked_byte(path: &Path, at: u64) -> Option<u8> {
    if at >= MOST_BASE {
        return None;
    }
    let mut reader = unpacked(open_regular(path)?, at + 1, Some(path.to_path_buf()));
    let (mut chunk, mut seen, mut last) = ([0u8; 16 * 1024], 0u64, None);
    while let Ok(read @ 1..) = reader.read(&mut chunk) {
        seen += read as u64;
        last = Some(chunk[read - 1]);
    }
    if seen == at + 1 { last } else { None }
}

/// What the frames of a packed file unpack to, read a piece at a time. Nothing is held but the window of the frame that is open and the piece
/// that was last unpacked. It ends where the file does, or after `most` bytes, or at a frame that cannot be unpacked: what was unpacked before it is
/// read first and is what the file says (a `.jsonl` that ends in the middle of a line is read the same way), and the reason goes to the log, once and in
/// plain words, when the reader gets to it. It is no panic and no error for the one who reads.
struct Packed<R: BufRead> {
    source: R,
    decoder: FrameDecoder,
    /// What was unpacked and is not read yet: `ready[at..]`.
    ready: Vec<u8>,
    at: usize,
    /// How many more bytes may be let out.
    room: u64,
    /// How many frames were opened.
    frames: usize,
    /// A frame is open: its blocks are being unpacked.
    inside: bool,
    ended: bool,
    /// Why it ended, where it ended at something that is not the end.
    failure: Option<io::Error>,
    /// The file, to say which it was.
    path: Option<PathBuf>,
}

impl<R: BufRead> Packed<R> {
    fn new(source: R, most: u64, path: Option<PathBuf>) -> Packed<R> {
        let mut decoder = FrameDecoder::new();
        decoder.set_max_window_size(MOST_WINDOW);
        Packed { source, decoder, ready: Vec::new(), at: 0, room: most, frames: 0, inside: false, ended: false, failure: None, path }
    }

    fn end(&mut self, failure: Option<io::Error>) {
        (self.ended, self.inside, self.failure) = (true, false, failure);
    }

    /// Unpacks the next piece into `ready`: a step of the frame that is open, or the header of the one that comes next.
    fn unpack(&mut self) {
        if !self.inside {
            // The end of the file between two frames is the end of what is packed.
            match self.source.fill_buf().map(|rest| !rest.is_empty()) {
                Ok(true) => {}
                Ok(false) => return self.end(None),
                Err(error) => return self.end(Some(error)),
            }
            if self.frames >= MOST_FRAMES {
                return self.end(None);
            }
            self.frames += 1;
            match self.decoder.reset(&mut self.source) {
                Ok(()) => self.inside = true,
                // A frame that has no lines in it, that a program may put in a file for itself: it is stepped over.
                Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame { length, .. })) => {
                    let length = u64::from(length);
                    match io::copy(&mut (&mut self.source).take(length), &mut io::sink()) {
                        Ok(skipped) if skipped == length => {}
                        Ok(_) => self.end(Some(io::Error::new(io::ErrorKind::InvalidData, ENDS_TOO_SOON))),
                        Err(error) => self.end(Some(error)),
                    }
                    return;
                }
                Err(error) => return self.end(Some(why_not_unpacked(&error))),
            }
        }
        let step = self.decoder.decode_blocks(&mut self.source, BlockDecodingStrategy::UptoBytes(STEP));
        // What was unpacked before a block that fails is let out all the same.
        let _ = self.decoder.collect_to_writer(&mut self.ready);
        match step {
            Ok(_) => self.inside = !self.decoder.is_finished(),
            Err(error) => self.end(Some(why_not_unpacked(&error))),
        }
        if self.ready.len() as u64 >= self.room {
            // The reader that asked for `most` bytes has them, and does not get as far as what came after.
            self.ready.truncate(usize::try_from(self.room).unwrap_or(usize::MAX));
            (self.room, self.ended, self.failure) = (0, true, None);
        } else {
            self.room -= self.ready.len() as u64;
        }
    }
}

impl<R: BufRead> Read for Packed<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.at < self.ready.len() {
                let read = buf.len().min(self.ready.len() - self.at);
                buf[..read].copy_from_slice(&self.ready[self.at..self.at + read]);
                self.at += read;
                return Ok(read);
            }
            if self.ended {
                // Only now that all that was unpacked has been read is it told what stopped the rest: lines that were found before it are a row.
                if let (Some(error), Some(path)) = (self.failure.take(), &self.path) {
                    unlisted("Codex", path, &error);
                }
                return Ok(0);
            }
            self.ready.clear();
            self.at = 0;
            self.unpack();
        }
    }
}

/// What a person who reads the log is told of a packed file that stops short, in the words of `io_words` (a message that is made here is kept as it is).
const NOT_PACKED: &str = "it is not packed data that Cursio can read";
const ENDS_TOO_SOON: &str = "its packed data is damaged or ends too soon";
const TOO_WIDE: &str = "its packed data asks for more room than Cursio gives to unpack it";

/// The failure of a frame, as an error whose message is words for the log (the decoder's own are the library's: `FailedToReadBlockBody(...)`).
fn why_not_unpacked(error: &FrameDecoderError) -> io::Error {
    let words = match error {
        FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::BadMagicNumber(_)) => NOT_PACKED,
        FrameDecoderError::WindowSizeTooBig { .. } => TOO_WIDE,
        _ => ENDS_TOO_SOON,
    };
    io::Error::new(io::ErrorKind::InvalidData, words)
}

// ---- what Codex Desktop calls them -------------------------------------------

/// What Codex Desktop says of its threads, by their ids.
#[derive(Default)]
struct Names {
    /// The name each is shown by (`session_index.jsonl`), in a line of words.
    index: HashMap<String, String>,
    /// What the database has for each.
    threads: Threads,
}

/// The threads of a database, by their ids.
type Threads = Arc<HashMap<String, Thread>>;

/// What the database said of its threads, by the file, and when it was asked.
type Asked = HashMap<PathBuf, (Instant, Threads)>;

/// A row of the database's table `threads`, as far as it is of use here.
struct Thread {
    /// The title it keeps, in a line of words; none when it has none that is words.
    title: Option<String>,
    cwd: Option<PathBuf>,
    archived: bool,
}

impl Names {
    fn of(home: &Path) -> Names {
        Names { index: read_index(&home.join("session_index.jsonl")), threads: threads_in(home) }
    }
}

/// A name, as a line of words and no longer than a title is; none when there are no words in it.
fn called(name: &str) -> Option<String> {
    let words = words_of(name);
    (!words.is_empty()).then(|| shorten(&words, TITLE))
}

/// The names in `session_index.jsonl` (`{"id", "thread_name", "updated_at"}` a line): the last for an id is the one. A line that is
/// not that is let go of. The end of the file is what is read when it is long.
fn read_index(path: &Path) -> HashMap<String, String> {
    let mut names = HashMap::new();
    let Some(mut file) = open_regular(path) else { return names };
    let len = file.metadata().map_or(0, |meta| meta.len());
    let cut = len > MOST_INDEX;
    if cut && file.seek(SeekFrom::Start(len - MOST_INDEX)).is_err() {
        return names;
    }
    let mut bytes = Vec::new();
    if file.take(MOST_INDEX).read_to_end(&mut bytes).is_err() {
        return names;
    }
    // Where the read began in the middle of a line, that line is not one.
    for line in bytes.split(|byte| *byte == b'\n').skip(usize::from(cut)).filter(|line| line.len() <= MOST_INDEX_LINE) {
        let Ok(entry) = serde_json::from_slice::<Value>(line) else { continue };
        let (Some(id), Some(name)) =
            (entry.get("id").and_then(Value::as_str), entry.get("thread_name").and_then(Value::as_str).and_then(called))
        else {
            continue;
        };
        names.insert(id.to_string(), name);
    }
    names
}

/// The threads in the newest database of Codex Desktop in `home` (`state_<n>.sqlite`, the highest `n`), read by `sqlite3` when
/// there is one to run: none where it is not, and where anything at all goes wrong. What was read is kept for `FRESH`, failing
/// or not (a program that is not given its answer in time is not asked again for each project).
fn threads_in(home: &Path) -> Threads {
    static KNOWN: OnceLock<Mutex<Asked>> = OnceLock::new();
    let known = KNOWN.get_or_init(Mutex::default);
    let Some(file) = newest_database(home) else { return Arc::default() };
    if let Ok(known) = known.lock()
        && let Some((when, threads)) = known.get(&file)
        && when.elapsed() < FRESH
    {
        return Arc::clone(threads);
    }
    let threads = Arc::new(read_threads(&file).unwrap_or_default());
    if let Ok(mut known) = known.lock() {
        if known.len() >= 16 {
            known.clear();
        }
        known.insert(file, (Instant::now(), Arc::clone(&threads)));
    }
    threads
}

/// `state_<n>.sqlite` of the highest `n` in `home`, if it is a file.
fn newest_database(home: &Path) -> Option<PathBuf> {
    std::fs::read_dir(home)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let number = name.strip_prefix("state_")?.strip_suffix(".sqlite")?;
            Some((number.parse::<u64>().ok()?, entry.path()))
        })
        .max()
        .map(|(_, path)| path)
}

/// What a thread of the database is asked for: its id and name, its folder, and whether it was put away. A title is cut short in
/// the query, so that a thread whose first message was a book says no more than one that was a word.
const QUERY: &str = "select id, substr(title, 1, 400) as title, cwd, archived from threads";

fn read_threads(file: &Path) -> Option<HashMap<String, Thread>> {
    let answer = ask_database(file)?;
    // A database with no rows says nothing at all.
    if answer.iter().all(u8::is_ascii_whitespace) {
        return Some(HashMap::new());
    }
    let rows: Vec<Value> = serde_json::from_slice(&answer).ok()?;
    Some(
        rows.iter()
            .filter_map(|row| {
                let id = row.get("id").and_then(Value::as_str).filter(|id| !id.is_empty())?;
                let thread = Thread {
                    title: row.get("title").and_then(Value::as_str).and_then(title_of),
                    cwd: row.get("cwd").and_then(Value::as_str).map(PathBuf::from).filter(|cwd| cwd.is_absolute()),
                    archived: row.get("archived").is_some_and(|flag| flag.as_i64().map_or(flag.as_bool() == Some(true), |number| number != 0)),
                };
                Some((id.to_string(), thread))
            })
            .collect(),
    )
}

/// What `sqlite3` says to `QUERY` of the database, as JSON, if it says it within `ANSWER_WITHIN`. The database is opened to be read
/// and only that: Codex may have it open (in WAL mode, which a reader does not disturb). The program is run with the file as an
/// argument of its own and no shell.
fn ask_database(file: &Path) -> Option<Vec<u8>> {
    let mut command = crate::os_exec::command(crate::agents::on_path("sqlite3"));
    command.args(["-readonly", "-json"]).arg(file).arg(QUERY);
    run_within(command, ANSWER_WITHIN)
}

/// What a program says when it ends well within `within`, and no more than `MOST_ANSWER` of it; none when it fails, or does not end
/// in time (it is ended), or cannot be run. It has nothing to read and its errors are nobody's.
pub(crate) fn run_within(mut command: Command, within: Duration) -> Option<Vec<u8>> {
    // The program leads a group of its own, so that what it started goes with it when it is ended: a wrapper (a shell that does not
    // hand over to its last command, a script that runs the real program) would else leave that one holding the pipe, and the read
    // below would wait for it to end by itself.
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = crate::os_process::own_group(&mut command).spawn().ok()?;
    let pid = child.id() as crate::os_process::Pid;
    let mut out = child.stdout.take()?;
    // Read as it comes, so that a program that says a lot is not left waiting for room in the pipe while the clock runs.
    let reader = std::thread::spawn(move || {
        let mut said = Vec::new();
        let _ = (&mut out).take(MOST_ANSWER).read_to_end(&mut said);
        said
    });
    let ends = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < ends => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                // Signals the group of the program that was just started, which is not yet waited for, so its number is its own.
                let _ = crate::os_process::kill_hard_group(pid);
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let said = reader.join().ok()?;
    status.filter(|status| status.success()).map(|_| said)
}

// A session that Codex packed, listed and read as the file it was; one that cannot be unpacked; one that is large.
#[cfg(test)]
#[path = "codex_packed_tests.rs"]
mod packed_tests;

#[cfg(test)]
mod tests {
    use super::super::codex_fixture::{self as fx, Fixture, PROJECT, PUT_AWAY, SESSIONS, Shape};
    use super::*;
    use serde_json::json;
    #[cfg(unix)]
    use std::io::Write;

    fn ids(found: &[Past]) -> Vec<&str> {
        found.iter().map(|past| past.id.as_str()).collect()
    }

    fn by_id<'a>(found: &'a [Past], id: &str) -> &'a Past {
        found.iter().find(|past| past.id == id).unwrap_or_else(|| panic!("{id} is not listed: {:?}", ids(found)))
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-codexs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A rollout of lines, written `days` days before now.
    fn rollout(home: &Path, name: &str, lines: &[String], now: SystemTime) -> PathBuf {
        let path = home.join("sessions/2026/09/20").join(format!("rollout-2026-09-20T10-00-00-{name}.jsonl"));
        fx::put(&path, lines, Duration::from_secs(3 * 86_400), now);
        path
    }

    /// A file that was written to three days before `now`: after it was changed, which is when it was last written to.
    #[cfg(unix)]
    fn aged(path: &Path, now: SystemTime) {
        File::options().write(true).open(path).unwrap().set_modified(now - Duration::from_secs(3 * 86_400)).unwrap();
    }

    /// The `session_meta` line of a rollout, with `pad` bytes of the agent's instructions in it.
    fn header(id: &str, folder: &str, pad: usize) -> String {
        let payload = json!({"id": id, "cwd": folder, "base_instructions": fx::filler(pad)});
        format!(r#"{{"ordinal":0,"payload":{payload},"timestamp":"2026-09-20T10:00:00.000Z","type":"session_meta"}}"#)
    }

    // ---- (a) a first message of two megabytes ----

    #[test]
    fn a_first_message_of_two_megabytes_is_listed_with_the_words_it_begins_with() {
        let fixture = Fixture::new("big");
        let found = earlier(Path::new(PROJECT), &fixture.homes(), 50, fixture.now);
        let big = by_id(&found, "a4");
        assert_eq!((big.title.as_str(), big.cwd.as_path(), big.named), ("sort the pictures by colour", Path::new(PROJECT), false));
        assert!(std::fs::metadata(big.file.as_ref().unwrap()).unwrap().len() > 2_000_000);
    }

    #[test]
    fn the_words_of_a_long_message_are_found_in_either_order_of_the_keys_and_before_or_after_the_pictures() {
        let dir = folder("orders");
        let now = SystemTime::now();
        let meta = |id: &str| header(id, PROJECT, 100);
        for (id, shape, words_last, asked) in [
            ("alpha-first", Shape::New, false, "alphabetical keys, words first"),
            ("alpha-last", Shape::New, true, "alphabetical keys, words after the pictures"),
            ("natural-first", Shape::Old, false, "the keys as the agent names them, words first"),
            ("natural-last", Shape::Old, true, "the keys as the agent names them, words after"),
        ] {
            let words = fx::words(shape, "input_text", asked);
            let pictures = vec![fx::picture(shape, 900_000), fx::picture(shape, 900_000)];
            let parts = if words_last { [pictures, vec![words]].concat() } else { [vec![words], pictures].concat() };
            let environment = fx::words(shape, "input_text", "<environment_context>x</environment_context>");
            // The line of the environment is first: it is words, and is not what was asked.
            let lines = [meta(id), fx::said(shape, 1, "user", vec![environment]), fx::said(shape, 2, "user", parts)];
            rollout(&dir, id, &lines, now);
        }
        let found = all_codex(&dir, 10, None, now);
        let titles: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        let mut want = vec![
            ("alpha-first", "alphabetical keys, words first"),
            ("alpha-last", "alphabetical keys, words after the pictures"),
            ("natural-first", "the keys as the agent names them, words first"),
            ("natural-last", "the keys as the agent names them, words after"),
        ];
        let mut titles = titles;
        titles.sort();
        want.sort();
        assert_eq!(titles, want);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_line_is_a_users_message_only_when_it_says_so_and_what_is_between_its_ends_is_not_read() {
        let user = br#"{"ordinal":8,"payload":{"content":[{"text":"sweep the yard","type":"input_text"},{"image_url":"data:image/png;base64,AAAA"#;
        let end = br#"BBBB"}],"role":"user","type":"message"},"timestamp":"t","type":"response_item"}"#;
        assert_eq!(long_asked(user, end).as_deref(), Some("sweep the yard"));
        // An assistant's long answer, and a tool's long output that has the words in it, are not what was asked.
        let said = br#"{"payload":{"content":[{"text":"the yard is swept","type":"output_text"}],"role":"assistant","type":"message"},"type":"response_item"}"#;
        assert_eq!(long_asked(said, b""), None);
        let tool = br#"{"payload":{"output":"{\"role\":\"user\"} \"text\":\"x\"","type":"function_call_output"},"type":"response_item"}"#;
        assert_eq!(long_asked(tool, b""), None);
        // What a person typed after the pictures is in the end; what the agent put before it is not a title.
        let before = br#"{"payload":{"content":[{"text":"<environment_context>","type":"input_text"},{"image_url":"data:AAAA"#;
        let after = br#""},{"text":"  clean the gutters\nand the roof","type":"input_text"}],"role":"user","type":"message"},"type":"response_item"}"#;
        assert_eq!(long_asked(before, after).as_deref(), Some("clean the gutters"));
        // The older event that says it, and keys that have blanks after the colon.
        let event = br#"{"type": "event_msg", "payload": {"type": "user_message", "message": "wash the car \u00e9", "images": ["AAAA"#;
        assert_eq!(long_asked(event, b"").as_deref(), Some("wash the car \u{e9}"));
        // A string that the end cuts off is what there is of it, an escape that is cut is let go of.
        let cut = br#"{"payload":{"role": "user","type":"message","content":[{"type":"input_text","text":"fix the roof \u00"#;
        assert_eq!(long_asked(cut, br#"","type":"response_item"}"#).as_deref(), Some("fix the roof"));
    }

    #[test]
    fn a_session_meta_of_more_than_a_line_is_the_first_line_is_kept_to_a_megabyte() {
        let dir = folder("meta");
        let now = SystemTime::now();
        let path = rollout(&dir, "big-meta", &[header("big-meta", PROJECT, 600_000), fx::said(Shape::New, 1, "user", vec![fx::words(Shape::New, "input_text", "tidy the shelves")])], now);
        let head = head_of(&path).unwrap();
        assert_eq!((head.id.as_deref(), head.cwd.as_deref(), head.asked.as_deref()), (Some("big-meta"), Some(Path::new(PROJECT)), Some("tidy the shelves")));
        // Over a megabyte it is not a header that is read: it is no session.
        let path = rollout(&dir, "huge-meta", &[header("huge-meta", PROJECT, MOST_FIRST + 10)], now);
        assert!(head_of(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- (b) the folders ----

    #[test]
    fn a_session_in_a_folder_outside_the_project_is_in_the_all_folders_listing_and_not_in_the_projects() {
        let fixture = Fixture::new("folders");
        let project = earlier(Path::new(PROJECT), &fixture.homes(), 50, fixture.now);
        // The one in a folder inside the project is the project's. Newest first.
        assert_eq!(ids(&project), ["a1", "a2", "a3", "a4", "a5"]);
        let all = all_codex(&fixture.home, 50, None, fixture.now);
        let want: Vec<&str> = SESSIONS.iter().filter(|sess| sess.folder(fixture.database).is_some()).map(|sess| sess.id).collect();
        assert_eq!(ids(&all), want);
        assert!(all.len() >= 7 && all.iter().all(|past| past.product == Product::Codex && past.cwd.is_absolute()));
        for sess in &SESSIONS {
            if let Some(folder) = sess.folder(fixture.database) {
                assert_eq!(by_id(&all, sess.id).cwd, Path::new(folder), "{}", sess.id);
            }
        }
        // Capped, and only the ones that were written to lately (a1, a2 and a3 are the ones of the last four days).
        assert_eq!(ids(&all_codex(&fixture.home, 3, None, fixture.now)), ["a1", "a2", "a3"]);
        assert_eq!(ids(&all_codex(&fixture.home, 50, Some(Duration::from_secs(4 * 86_400 + 60)), fixture.now)), ["a1", "a2", "a3"]);
        assert!(all_codex(&fixture.home, 0, None, fixture.now).is_empty());
    }

    // ---- (c) the names ----

    #[test]
    fn a_session_is_called_by_the_name_in_the_index_then_the_title_in_the_database_then_what_was_asked() {
        let fixture = Fixture::new("names");
        let all = all_codex(&fixture.home, 50, None, fixture.now);
        for sess in SESSIONS.iter().filter(|sess| sess.folder(fixture.database).is_some()) {
            let past = by_id(&all, sess.id);
            assert_eq!((past.title.as_str(), past.named), (sess.title(fixture.database), sess.named(fixture.database)), "{}", sess.id);
        }
        // Said again, not by the table: the last name in the index is the name (the first of the index, and the title that the
        // database has, are not); an entry that names nothing takes no name away; a thread that the database does not know is
        // called by what was asked.
        let named = |id: &str| (by_id(&all, id).title.clone(), by_id(&all, id).named);
        assert_eq!(named("a1"), ("Widget rename".to_string(), true));
        assert_eq!(named("o2"), ("Bread".to_string(), true));
        assert_eq!(named("a3"), ("plant the garden".to_string(), false));
        assert_eq!(named("a5"), ("mend the fence".to_string(), false));
        if fixture.database {
            assert_eq!(named("a2"), ("Kettle whistle".to_string(), true));
            assert_eq!(named("o1"), ("Shed paint".to_string(), true));
            // The file of this one has no folder in it: the database's is it.
            assert_eq!((named("o3"), by_id(&all, "o3").cwd.as_path()), (("what day is it".to_string(), true), Path::new("/w")));
        } else {
            eprintln!("SKIPPED: no sqlite3 here, so the titles and folders of the database are not checked");
            assert!(!ids(&all).contains(&"o3"));
        }
    }

    #[test]
    fn a_database_that_cannot_be_read_leaves_what_the_files_say_and_the_newest_number_is_the_one_read() {
        let fixture = Fixture::new("database");
        if !fixture.database {
            eprintln!("SKIPPED: no sqlite3 here");
            return;
        }
        // The newer file is not a database: it is the one read, and says nothing, and what the files say is what is listed.
        std::fs::write(fixture.home.join("state_6.sqlite"), b"this is not a database but a line of text, and no more than that").unwrap();
        let all = all_codex(&fixture.home, 50, None, fixture.now);
        for sess in SESSIONS.iter().filter(|sess| sess.cwd.is_some()) {
            let past = by_id(&all, sess.id);
            assert_eq!((past.title.as_str(), past.named), (sess.title(false), sess.named(false)), "{}", sess.id);
        }
        assert!(!ids(&all).contains(&"o3"));
        // Without any database file at all, the same.
        let again = Fixture::new("database-none");
        std::fs::remove_file(again.home.join("state_5.sqlite")).unwrap();
        assert_eq!(ids(&all_codex(&again.home, 50, None, again.now)), ids(&all));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_not_done_in_time_is_ended_and_one_that_says_too_much_or_fails_says_nothing() {
        let said = run_within(
            {
                let mut command = Command::new("sh");
                command.args(["-c", "echo [1]"]);
                command
            },
            crate::testkit::slack_for(Duration::from_secs(20)),
        );
        assert_eq!(said.as_deref(), Some(&b"[1]\n"[..]));
        let begun = Instant::now();
        let mut slow = Command::new("sh");
        // Not the last command of the shell, so the shell stays the parent of `sleep` (as dash does even for the last one): ending the
        // shell alone would leave `sleep` holding the pipe for the thirty seconds.
        slow.args(["-c", "sleep 30; true"]);
        assert_eq!(run_within(slow, Duration::from_millis(300)), None);
        let mut flood = Command::new("sh");
        flood.args(["-c", "yes | head -c 40000000"]);
        assert_eq!(run_within(flood, Duration::from_millis(500)), None);
        let mut fails = Command::new("sh");
        fails.args(["-c", "echo [1]; exit 3"]);
        assert_eq!(run_within(fails, Duration::from_secs(20)), None);
        assert_eq!(run_within(Command::new("/no/such/program/anywhere"), Duration::from_secs(20)), None);
        assert!(begun.elapsed() < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(30)), "{:?}", begun.elapsed());
    }

    #[test]
    fn the_index_is_read_from_its_end_the_last_entry_of_an_id_is_the_name_and_a_line_that_is_not_one_is_let_go_of() {
        let dir = folder("index");
        let path = dir.join("session_index.jsonl");
        let entry = |id: &str, name: &str| json!({"id": id, "thread_name": name, "updated_at": 1}).to_string();
        let long = json!({"id": "long", "thread_name": "x".repeat(MOST_INDEX_LINE + 10)}).to_string();
        let lines = [
            entry("a", "First"),
            "{not json".to_string(),
            entry("a", "Second"),
            long,
            entry("blank", "   "),
            entry("ctl", "tab\there \u{1b}[31m red"),
            json!({"id": "a", "updated_at": 3}).to_string(),
            json!({"thread_name": "no id"}).to_string(),
            entry("wide", &"word ".repeat(100)),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let names = read_index(&path);
        assert_eq!(names.get("a").map(String::as_str), Some("Second"));
        assert_eq!(names.get("ctl").map(String::as_str), Some("tab here [31m red"));
        assert_eq!(names.get("wide").map(|name| name.chars().count()), Some(TITLE));
        assert!(!names.contains_key("long") && !names.contains_key("blank") && names.len() == 3, "{names:?}");
        // A long file is read from its end: what is before the last `MOST_INDEX` bytes is not there.
        let mut text = entry("early", "Early") + "\n";
        text.push_str(&format!("{}\n", entry("pad", &"p".repeat(1000))).repeat((MOST_INDEX as usize) / 1000));
        text.push_str(&format!("{}\n", entry("late", "Late")));
        std::fs::write(&path, text).unwrap();
        let names = read_index(&path);
        assert_eq!((names.get("early"), names.get("late").map(String::as_str)), (None, Some("Late")));
        assert!(read_index(&dir.join("none.jsonl")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- (d) put away, and gone ----

    #[test]
    fn a_session_that_is_put_away_or_has_no_file_is_not_listed_unless_the_listing_asks_for_the_first() {
        let fixture = Fixture::new("put-away");
        let all = all_codex(&fixture.home, 50, None, fixture.now);
        for gone in ["x1", "g1", "g2"] {
            assert!(!ids(&all).contains(&gone), "{gone}");
        }
        assert!(ids(&earlier(Path::new(PROJECT), &fixture.homes(), 50, fixture.now)).iter().all(|id| *id != "x1"));
        // Asked for, the one that is put away is there, and says so: not the threads that have no file, which cannot be gone back to.
        let with = all_codex_archived(&fixture.home, 50, None, fixture.now);
        let put_away = by_id(&with, "x1");
        assert_eq!((put_away.archived, put_away.title.as_str(), put_away.cwd.as_path()), (true, PUT_AWAY.title(fixture.database), Path::new(PROJECT)));
        assert!(put_away.file.as_ref().is_some_and(|file| file.starts_with(fixture.home.join("archived_sessions"))));
        assert!(!ids(&with).contains(&"g1") && !ids(&with).contains(&"g2"));
        assert_eq!(with.len(), all.len() + 1);
        assert!(with.iter().filter(|past| past.archived).count() == 1);
        // The others are not archived and are listed as they were.
        assert_eq!(ids(&with).into_iter().filter(|id| *id != "x1").collect::<Vec<_>>(), ids(&all));
    }

    #[test]
    fn a_session_that_the_database_says_is_archived_is_left_out_though_its_file_is_where_the_others_are() {
        let fixture = Fixture::new("flagged");
        if !fixture.database {
            eprintln!("SKIPPED: no sqlite3 here");
            return;
        }
        let said = std::process::Command::new("sqlite3").arg(fixture.home.join("state_5.sqlite")).arg("update threads set archived = 1 where id = 'a2'").output().unwrap();
        assert!(said.status.success());
        let all = all_codex(&fixture.home, 50, None, fixture.now);
        assert!(!ids(&all).contains(&"a2"));
        let with = all_codex_archived(&fixture.home, 50, None, fixture.now);
        assert_eq!((by_id(&with, "a2").archived, by_id(&with, "a1").archived), (true, false));
    }

    // ---- (e) what is hostile ----

    #[cfg(unix)]
    #[test]
    fn a_corrupt_line_a_cut_file_a_pipe_a_link_loop_and_a_sparse_file_hang_nothing_and_panic_at_nothing() {
        let dir = folder("hostile");
        let home = dir.join("codex");
        let now = SystemTime::now();
        let asked = |text: &str| fx::said(Shape::New, 2, "user", vec![fx::words(Shape::New, "input_text", text)]);
        // Good, but for a line in the middle that is not JSON.
        rollout(&home, "corrupt", &[header("corrupt", "/w/app", 100), "{\"broken\":".to_string(), "\u{0}\u{1}not a record".to_string(), asked("fix the corrupt one")], now);
        // Cut off in the middle of a line, after what was asked.
        let cut = rollout(&home, "cut", &[header("cut", "/w/app", 100), asked("fix the cut one")], now);
        std::fs::OpenOptions::new().append(true).open(&cut).unwrap().write_all(br#"{"ordinal":3,"payload":{"type":"mess"#).unwrap();
        aged(&cut, now);
        // Cut off in the middle of its first line.
        let first = rollout(&home, "cut-first", &[header("cut-first", "/w/app", 100)], now);
        std::fs::write(&first, &std::fs::read(&first).unwrap()[..200]).unwrap();
        aged(&first, now);
        // A file that is not UTF-8, and one that is nothing.
        let binary = rollout(&home, "binary", &[], now);
        std::fs::write(&binary, [0xff_u8, 0xfe, 0x00, b'\n', 0xc3, 0x28, b'\n']).unwrap();
        aged(&binary, now);
        rollout(&home, "empty", &[], now);
        // Lines that are all over the cap, more than a file is read for: no end to them that would be waited for.
        let heavy = rollout(&home, "heavy", &[header("heavy", "/w/app", 100)], now);
        let line = "z".repeat(300 * 1024);
        let mut file = std::fs::OpenOptions::new().append(true).open(&heavy).unwrap();
        for _ in 0..40 {
            writeln!(file, "{line}").unwrap();
        }
        writeln!(file, "{}", asked("this is past what is read")).unwrap();
        drop(file);
        aged(&heavy, now);
        // A pipe that nobody writes to, a link that leads to itself, a folder that is a link to the folder it is in.
        let days = home.join("sessions/2026/09/20");
        let fifo = std::ffi::CString::new(days.join("rollout-2026-09-20T10-00-00-pipe.jsonl").to_str().unwrap()).unwrap();
        // SAFETY: a valid C string; a named pipe is made.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        std::os::unix::fs::symlink(days.join("rollout-2026-09-20T10-00-00-self.jsonl"), days.join("rollout-2026-09-20T10-00-00-self.jsonl")).unwrap();
        std::os::unix::fs::symlink("..", days.join("up")).unwrap();
        std::os::unix::fs::symlink(".", home.join("sessions/2026/here")).unwrap();
        // A file of 5 GB that is nothing but a hole: nothing in it ends a line.
        let sparse = File::create(days.join("rollout-2026-09-20T10-00-00-sparse.jsonl")).unwrap();
        sparse.set_len(5 << 30).unwrap();
        sparse.set_modified(now - Duration::from_secs(3 * 86_400)).unwrap();
        let (done, listed) = std::sync::mpsc::channel();
        let where_it_is = home.clone();
        std::thread::spawn(move || {
            let _ = done.send((all_codex(&where_it_is, 50, None, now), all_codex_archived(&where_it_is, 50, None, now)));
        });
        let (all, with) = listed.recv_timeout(Duration::from_secs(60)).expect("something was waited for");
        let mut found: Vec<(&str, &str)> = all.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        found.sort();
        assert_eq!(found, [("corrupt", "fix the corrupt one"), ("cut", "fix the cut one")]);
        assert_eq!(with.len(), 2);
        let _ = std::fs::remove_file(days.join("rollout-2026-09-20T10-00-00-sparse.jsonl"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- the reading of lines ----

    #[test]
    fn a_line_is_kept_whole_up_to_the_cap_by_its_two_ends_beyond_it_and_one_that_does_not_end_is_not_one() {
        let dir = folder("read-lines");
        let path = dir.join("file");
        let mut bytes = b"first\n".to_vec();
        bytes.extend(vec![b'a'; MOST_LINE]);
        bytes.push(b'\n');
        bytes.extend(vec![b'b'; MOST_LINE + 1]);
        bytes.push(b'\n');
        bytes.extend(b"START");
        bytes.extend(vec![b'm'; 3 << 20]);
        bytes.extend(b"THE END\n");
        bytes.extend(b"is being written");
        std::fs::write(&path, &bytes).unwrap();
        let mut seen = Vec::new();
        read_lines(&path, |index, line| {
            seen.push(match line {
                Line::Whole(line) => format!("{index} whole {}", line.len()),
                Line::Long { first, tail } => {
                    let mid = first.len() < MOST_LINE || tail.contains(&b'm') && !tail.ends_with(b"THE END") && index == 3;
                    assert!(!mid || index != 3 || first.starts_with(b"START"));
                    assert!(index != 3 || (first.starts_with(b"START") && tail.ends_with(b"THE END") && tail.len() == TAIL));
                    format!("{index} long {} {}", first.len(), tail.len())
                }
            });
            true
        })
        .unwrap();
        assert_eq!(seen, ["0 whole 5", format!("1 whole {MOST_LINE}").as_str(), &format!("2 long {MOST_LINE} {TAIL}"), &format!("3 long {MOST_LINE} {TAIL}")]);
        // At most `MOST_LINES` lines, and asking to stop stops.
        std::fs::write(&path, "x\n".repeat(MOST_LINES * 3)).unwrap();
        let mut count = 0;
        read_lines(&path, |_, _| {
            count += 1;
            true
        })
        .unwrap();
        assert_eq!(count, MOST_LINES);
        let mut count = 0;
        read_lines(&path, |_, _| {
            count += 1;
            count < 3
        })
        .unwrap();
        assert_eq!(count, 3);
        assert!(read_lines(&dir.join("none"), |_, _| true).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- going back, and what is told to another computer ----

    #[test]
    fn a_session_of_another_folder_is_gone_back_to_in_its_own_folder_and_what_is_typed_names_no_folder() {
        let fixture = Fixture::new("resume");
        let all = all_codex(&fixture.home, 50, None, fixture.now);
        let other = by_id(&all, "o1");
        // The folder is the session's own: it is where the tab goes back to it from (`resume_session` and `resume_found` open the
        // tab there, and the split one is told to `cd` there first), and nothing typed names another.
        assert_eq!(other.cwd, Path::new(fx::at::OTHER));
        assert_ne!(other.cwd, Path::new(PROJECT));
        assert_eq!(other.product.resume_pane(&other.id, false, true), Some(("codex resume o1".to_string(), "o1".to_string())));
        let (chat, session) = other.product.resume_pane(&other.id, true, true).unwrap();
        // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
        assert_eq!(chat, "\"$CURSIO_BIN\" acp --name \"Codex\" --resume o1 -- npx -y @agentclientprotocol/codex-acp@2.13.0");
        assert_eq!(session, "o1");
        for typed in ["codex resume o1", chat.as_str()] {
            assert!(!typed.contains("--cd") && !typed.contains("cd ") && !typed.contains(PROJECT), "{typed}");
        }
    }

    #[test]
    fn what_a_session_says_of_its_name_and_of_being_put_away_crosses_the_wire_and_an_older_end_says_neither() {
        let now = SystemTime::now();
        let past = Past {
            product: Product::Codex,
            id: "c1".into(),
            title: "Widget rename".into(),
            cwd: PathBuf::from("/w/app"),
            at: now,
            file: None,
            archived: true,
            named: true,
        };
        let text = serde_json::to_string(&past.told(now)).unwrap();
        assert!(text.contains("\"named\":true") && text.contains("\"archived\":true"), "{text}");
        let heard = serde_json::from_str::<Told>(&text).unwrap().past(now);
        assert_eq!((heard.archived, heard.named, heard.title.as_str()), (true, true, "Widget rename"));
        // A session that is neither says nothing of it, which is what an older Cursio says; and what says nothing is neither.
        let plain = Past { archived: false, named: false, ..past };
        let text = serde_json::to_string(&plain.told(now)).unwrap();
        assert!(!text.contains("named") && !text.contains("archived"), "{text}");
        let old: Told = serde_json::from_str(r#"{"product":"codex","id":"a","title":"t","cwd":"/w","secs_ago":5}"#).unwrap();
        assert_eq!((old.archived, old.named, old.past(now).named), (false, false, false));
    }
}
