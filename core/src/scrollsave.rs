//! A pane's scrollback kept on disk, so that a pane that ended with its server (a restart, a crash, the machine going
//! down) is not an empty screen to the person who comes back: the pane that replaces it shows what the old one had.
//!
//! What is written, and where: `panes/<id>.scroll` in the server's state folder (`config::data_dir`), the last
//! `[terminal] scrollback_saved` lines (5,000 by default, 0 keeps nothing) of the history and the screen, as text with
//! its colours and styles (the same escape text a window is sent when it comes back to a pane, run by run, see
//! `snapshot`). The folder is private to the user (mode 0700) and so is each file (0600). What a program printed is
//! in it as it was printed, passwords that were echoed included: that is why it can be turned off.
//!
//! When it is written: by the server, from a thread of its own, once a pane has been quiet for two seconds, and for
//! every pane when the server ends; never on the path that reads what a program prints. A file is written whole to a
//! name of its own and moved into place, so that a reader finds the old one or the new one. The files together are kept
//! under 200 MB: the oldest go first, and so does anything older than a month.
//!
//! The file is a header (a name, a version, the size of the screen, how many lines, when) and then pieces of whole
//! lines, each with its length and a checksum, so that a file that was cut short or damaged gives what is good of it
//! up to where it stops, and one that is not ours, or of another version, gives nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 8] = b"CURSCROL";
const VERSION: u32 = 1;
/// Magic, version, columns, rows, lines, when, and the checksum of those.
const HEADER: usize = 8 + 4 + 2 + 2 + 4 + 8 + 8;
/// A piece of the text: its length and its checksum come before it.
const PIECE_HEAD: usize = 4 + 8;
/// About how much text goes in a piece. A piece ends at the end of a line.
const PIECE: usize = 64 * 1024;

/// How many lines are kept when the setting does not say.
pub const DEFAULT_LINES: usize = 5_000;
/// The most that `scrollback_saved` may ask for.
pub const MOST_LINES: usize = 100_000;
/// How large all the files together may be.
pub const TOTAL_CAP: u64 = 200 * 1024 * 1024;
/// How large one file may be: past it the oldest lines are left out.
pub const FILE_CAP: u64 = 32 * 1024 * 1024;
/// How long a file is kept without its pane coming back for it.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How long the file of a pane that is up is left as it is while the pane still has what the file says, before it is written once more: `prune` takes a file that is older than `MAX_AGE`, and a
/// pane that runs for weeks and says the same thing every second is not one that nobody came back to.
pub const REWRITE_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// What a pane had, as it is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub cols: u16,
    pub rows: u16,
    /// When it was written, in seconds since 1970.
    pub saved_at: u64,
    /// The lines in `text`.
    pub lines: u32,
    /// The lines, as text that draws them again: a line ends in `\r\n`, except the last.
    pub text: Vec<u8>,
}

impl Saved {
    /// What the file says, as one number, but for when it was written: the size of the screen, how many lines, and the lines. Two of these that agree are two files that say the same.
    pub fn digest(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (self.cols, self.rows, self.lines).hash(&mut hasher);
        self.text.hash(&mut hasher);
        hasher.finish()
    }
}

/// Where the files of the panes are kept, under the state folder.
pub fn folder(state: &Path) -> PathBuf {
    state.join("panes")
}

/// The file of a pane.
pub fn path(state: &Path, pane: u32) -> PathBuf {
    folder(state).join(format!("{pane}.scroll"))
}

/// The seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

/// A checksum (FNV-1a): it says that what was read is what was written, not that nobody changed it. It also names the files that are kept by a key (`draft_path`, `queue_path`, `sends_kept::path`).
pub fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// The pieces of a text: whole lines, `piece` bytes or a little more each.
fn pieces(text: &[u8], piece: usize) -> Vec<&[u8]> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while at + 1 < text.len() {
        if text[at] == b'\r' && text[at + 1] == b'\n' {
            at += 2;
            if at - from >= piece {
                found.push(&text[from..at]);
                from = at;
            }
        } else {
            at += 1;
        }
    }
    if from < text.len() {
        found.push(&text[from..]);
    }
    found
}

/// How many line ends a text has.
fn breaks(text: &[u8]) -> usize {
    text.windows(2).filter(|pair| *pair == b"\r\n").count()
}

/// How many lines a text has.
fn count_lines(text: &[u8]) -> u32 {
    if text.is_empty() { 0 } else { (breaks(text) + 1) as u32 }
}

/// The bytes of the file, at most `cap` of them: when the text is longer, the oldest pieces are left out.
pub fn encode(saved: &Saved, cap: u64) -> Vec<u8> {
    let all = pieces(&saved.text, PIECE);
    let mut keep = 0;
    let mut size = HEADER as u64;
    for piece in all.iter().rev() {
        let next = size + (PIECE_HEAD + piece.len()) as u64;
        // The newest piece goes in whatever its size: a pane with one very long line is not left with nothing.
        if next > cap && keep > 0 {
            break;
        }
        size = next;
        keep += 1;
    }
    let kept = &all[all.len() - keep..];
    let lines = if kept.is_empty() { 0 } else { (kept.iter().map(|piece| breaks(piece)).sum::<usize>() + 1) as u32 };
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&saved.cols.to_le_bytes());
    out.extend_from_slice(&saved.rows.to_le_bytes());
    out.extend_from_slice(&lines.to_le_bytes());
    out.extend_from_slice(&saved.saved_at.to_le_bytes());
    let head = checksum(&out);
    out.extend_from_slice(&head.to_le_bytes());
    for piece in kept {
        out.extend_from_slice(&(piece.len() as u32).to_le_bytes());
        out.extend_from_slice(&checksum(piece).to_le_bytes());
        out.extend_from_slice(piece);
    }
    out
}

/// What a file holds: nothing when it is not ours or is of another version, and as much as is good of it when it was
/// cut short or damaged further on.
pub fn decode(bytes: &[u8]) -> Option<Saved> {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return None;
    }
    let number = |from: usize, to: usize| -> u64 {
        let mut word = [0_u8; 8];
        word[..to - from].copy_from_slice(&bytes[from..to]);
        u64::from_le_bytes(word)
    };
    if number(8, 12) != u64::from(VERSION) || number(28, 36) != checksum(&bytes[..28]) {
        return None;
    }
    let mut text = Vec::new();
    let mut at = HEADER;
    while at + PIECE_HEAD <= bytes.len() {
        let length = number(at, at + 4) as usize;
        let sum = number(at + 4, at + 12);
        let from = at + PIECE_HEAD;
        if from + length > bytes.len() || checksum(&bytes[from..from + length]) != sum {
            break;
        }
        text.extend_from_slice(&bytes[from..from + length]);
        at = from + length;
    }
    Some(Saved {
        cols: number(12, 14) as u16,
        rows: number(14, 16) as u16,
        saved_at: number(20, 28),
        lines: count_lines(&text),
        text,
    })
}

/// Writes `bytes` to `target` atomically via a temporary `.part` sibling file, `sync_all` (`fsync`), and `rename`; a link at `target`
/// is written where it points (`atomic_file::write`, which this is the older name of: the plugin host and the transcript call it).
pub fn write_atomic_file(target: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    crate::atomic_file::write(target, bytes, crate::atomic_file::Mode::Exact(mode))
}

/// Writes the file of a pane, whole, to a name of its own first and then into place. The files of all panes are kept
/// under `TOTAL_CAP` afterwards (`prune`).
pub fn write(state: &Path, pane: u32, saved: &Saved) -> std::io::Result<()> {
    write_capped(state, pane, saved, FILE_CAP, TOTAL_CAP)
}

fn write_capped(state: &Path, pane: u32, saved: &Saved, file_cap: u64, total_cap: u64) -> std::io::Result<()> {
    let bytes = encode(saved, file_cap);
    let target = path(state, pane);
    write_atomic_file(&target, &bytes, 0o600)?;
    prune(state, total_cap, MAX_AGE, Some(pane));
    Ok(())
}

/// What the file of a pane holds, if it is there and is ours.
pub fn read(state: &Path, pane: u32) -> Option<Saved> {
    decode(&fs::read(path(state, pane)).ok()?)
}

/// What the file of a pane holds, and the file is gone: a pane that takes up where an old one left off takes it once. Junk is gone
/// too, but a file that is ours and is not read (a build that writes another version made it, which a step back to this one meets)
/// stays where it is: the next write of that pane, the cap or the age takes it, and a build that reads that version finds it.
pub fn take(state: &Path, pane: u32) -> Option<Saved> {
    let saved = read(state, pane);
    if saved.is_some() || !begins_with_magic(&path(state, pane)) {
        remove(state, pane);
    }
    saved
}

/// Whether a file begins as the files of this module do: one that does and was not read by `decode` is of another version.
fn begins_with_magic(file: &Path) -> bool {
    use std::io::Read;
    let mut head = [0_u8; MAGIC.len()];
    fs::File::open(file).and_then(|mut file| file.read_exact(&mut head)).is_ok() && head == *MAGIC
}

/// The file of a pane is gone: the pane was closed by the person, and its history is not for anyone to come back to.
pub fn remove(state: &Path, pane: u32) {
    let _ = fs::remove_file(path(state, pane));
}

/// Every file is gone: the setting that keeps them was switched off. So are the pieces that a crash left beside the files that links of
/// the folder point at (`clean_beside_links`), whatever their age: nothing is written now, and a piece holds what a program printed as
/// much as the file does. They are found first, while the links are still there to be followed. What a link points at is the person's
/// own file, and stays.
pub fn clear(state: &Path) {
    clean_beside_links(state, SystemTime::now(), Duration::ZERO);
    let Ok(entries) = fs::read_dir(folder(state)) else {
        return;
    };
    for entry in entries.flatten() {
        let file = entry.path();
        if file.extension().is_some_and(|extension| extension == "scroll" || extension == "part") {
            let _ = fs::remove_file(file);
        }
    }
}

/// How old a piece of a write is that was left beside the file that a link points at, before it is taken away: a write is over in a
/// moment and only a crash leaves a piece, so a day is long past any write that is still going on.
const LEFT_PIECE_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// A write through a link (the files of the state folder kept in the person's dotfiles) makes its pieces beside the file that the link
/// points at, in a folder that `prune` does not read, and a crash leaves one there for good. What can be named is taken away: a piece
/// of the writer's own name (`atomic_file::is_piece_of`) for the file that a link of the state folder points at, once it is `age` old
/// (`prune` leaves a day for a write that is still going on, `clear` none). The one walk that `prune` and `clear` both take.
fn clean_beside_links(state: &Path, now: SystemTime, age: Duration) {
    let targets: Vec<PathBuf> = fs::read_dir(folder(state))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_str().is_some_and(|name| name.ends_with(".scroll")) && entry.file_type().is_ok_and(|kind| kind.is_symlink()))
        .filter_map(|link| crate::atomic_file::resolved(&link.path()).ok())
        .collect();
    clean_beside(&targets, now, age);
}

/// The pieces of the writer's own name beside each of `targets` that are `age` old.
fn clean_beside(targets: &[PathBuf], now: SystemTime, age: Duration) {
    let mut places: std::collections::BTreeMap<&Path, Vec<&str>> = std::collections::BTreeMap::new();
    for target in targets {
        if let (Some(place), Some(name)) = (target.parent(), target.file_name().and_then(|name| name.to_str())) {
            places.entry(place).or_default().push(name);
        }
    }
    for (place, names) in places {
        let Ok(entries) = fs::read_dir(place) else {
            continue;
        };
        for entry in entries.flatten() {
            let piece = entry.file_name();
            let Some(piece) = piece.to_str() else {
                continue;
            };
            if !names.iter().any(|name| crate::atomic_file::is_piece_of(piece, name)) {
                continue;
            }
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .is_ok_and(|modified| now.duration_since(modified).unwrap_or_default() >= age);
            if old {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Keeps what is kept in bounds: a file that nobody came for in `age` goes, and then the oldest go until the files
/// together are no more than `cap` bytes. The file of `keep` (the one that was just written) stays. The pieces of a write that a
/// crash cut off go as well, those beside the files that links of the folder point at too (`clean_beside_links`).
pub fn prune(state: &Path, cap: u64, age: Duration, keep: Option<u32>) {
    let Ok(entries) = fs::read_dir(folder(state)) else {
        return;
    };
    let now = SystemTime::now();
    // Before the loop below takes away a link that nobody came for, while there is a link to follow.
    clean_beside_links(state, now, LEFT_PIECE_AGE);
    let kept = keep.map(|pane| path(state, pane));
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let file = entry.path();
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().unwrap_or(now);
        // A piece of a write that never ended.
        if name.ends_with(".part") {
            if now.duration_since(modified).unwrap_or_default() > Duration::from_secs(60) {
                let _ = fs::remove_file(&file);
            }
            continue;
        }
        if !name.ends_with(".scroll") {
            continue;
        }
        if Some(&file) != kept.as_ref() && now.duration_since(modified).unwrap_or_default() > age {
            let _ = fs::remove_file(&file);
            continue;
        }
        files.push((modified, meta.len(), file));
    }
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, size, file) in files {
        if total <= cap {
            break;
        }
        if Some(&file) == kept.as_ref() {
            continue;
        }
        if fs::remove_file(&file).is_ok() {
            total -= size;
        }
    }
}

/// What a pane that takes up where another ended is sent before its own shell speaks: the lines as they were, and a
/// word, dim, that they are over.
pub fn replay(saved: &Saved) -> Vec<u8> {
    let mut out = b"\x1b[0m".to_vec();
    out.extend_from_slice(&saved.text);
    out.extend_from_slice(b"\x1b[0m\r\n\x1b[2;3mThis pane ended; its history is shown as it was.\x1b[0m\r\n");
    out
}

/// The most bytes a composer draft file holds (1 MiB): as many as the field takes as words. A field is folded over a chip from 100 KiB (`paste_chip::FIELD_FOLD_BYTES`) except where the words were
/// asked for as they are (⇧⌘V takes a megabyte), and a draft that holds less than the field is a draft that loses the end of what was written at the next start, with nothing said.
pub const DRAFT_MAX_BYTES: usize = 1 << 20;
/// The most bytes a structured draft file (`ChatDraft`: the header and the JSON) is: the one limit that `write_chat_draft_in` fits what it writes to and that `read_chat_draft_in` reads up to, so that the
/// reader never skips a file that the writer made (b4583). A text of `DRAFT_MAX_BYTES` is at most six times that in JSON (a control character is `\u001b`), and the 64 KiB over it are the room of the rest.
const DRAFT_FILE_MAX_BYTES: usize = DRAFT_MAX_BYTES * 6 + 64 * 1024;
/// How many draft files are kept at most before the oldest go.
const DRAFT_MAX_FILES: usize = 256;

mod later;
// What the window's Threads and prompt bar ask of the drafts' writer, and what the bench asks to put the old way beside it; the server that a window on another computer talks to
// (`--no-default-features`) has no field to save and no bench.
#[allow(unused_imports)]
pub use later::write_where_asked;
#[allow(unused_imports)]
pub use later::{write_chat_draft_later, write_draft_later};

/// Waits until every draft that was asked of the thread of the drafts is on the disk. The end of the app does not wait for that thread, so a field that has no save of its own to make at the end
/// (the prompt bar's, whose pause is over) asks it here. Nothing is waited for when no draft was ever asked for.
#[allow(dead_code)]
pub fn settle_drafts() {
    later::settle();
}

/// Where the composer drafts are kept, under the state folder.
pub fn drafts_folder(state: &Path) -> PathBuf {
    state.join("drafts")
}

#[cfg(any(test, test_support))]
std::thread_local! {
    static TEST_DRAFT_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The state folder where composer and Thread drafts are read and written: `config::data_dir()` in the app, and in
/// `#[cfg(test)]` only the thread-local folder that a draft-persistence test explicitly set (`None` by default so
/// concurrent tests never share or touch a process-wide `drafts/` directory).
pub fn draft_state_dir() -> Option<PathBuf> {
    #[cfg(not(any(test, test_support)))]
    {
        Some(crate::config::data_dir())
    }
    #[cfg(any(test, test_support))]
    {
        TEST_DRAFT_DIR.with(|slot| slot.borrow().clone())
    }
}

#[cfg(any(test, test_support))]
pub struct TestDraftDirGuard {
    prev: Option<PathBuf>,
    dir: PathBuf,
}

#[cfg(any(test, test_support))]
impl TestDraftDirGuard {
    pub fn path(&self) -> &Path {
        &self.dir
    }
}

#[cfg(any(test, test_support))]
impl Drop for TestDraftDirGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_DRAFT_DIR.with(|slot| *slot.borrow_mut() = prev);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Gives the current test thread its own isolated draft state folder for the lifetime of the returned guard.
#[cfg(any(test, test_support))]
pub fn use_test_draft_dir(label: &str) -> TestDraftDirGuard {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-test-drafts-{}-{label}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create isolated test draft dir");
    let prev = TEST_DRAFT_DIR.with(|slot| slot.replace(Some(dir.clone())));
    TestDraftDirGuard { prev, dir }
}

/// The file of a draft, named by the hex FNV-1a checksum of its key so no path or session characters reach the filesystem.
pub fn draft_path(state: &Path, key: &str) -> PathBuf {
    drafts_folder(state).join(format!("{:016x}.draft", checksum(key.as_bytes())))
}

/// Truncates `text` to at most `most` bytes between whole clusters (a family of emoji, a flag or a letter with its accents is kept whole or left out, as `graphemes::head_bytes` has it). A draft that begins with a cluster longer than `most` would be cut to nothing, so that one is cut on a character boundary and what was written is kept as far as it goes.
pub fn cap_draft_str(text: &str, most: usize) -> &str {
    let whole = crate::graphemes::head_bytes(text, most);
    if !whole.is_empty() || most == 0 {
        return whole;
    }
    let mut at = most.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    &text[..at]
}

/// The header prefix that marks a structured `ChatDraft` file inside `drafts/`.
const CHAT_DRAFT_HEADER: &[u8] = b"\0CURSIO_DRAFT_V1\n";
/// A paste as text is bounded per press. Two such pastes, or a put-aside draft and a reply,
/// can share the same saved Thread. Only use V2 when escaping the words in V1 would
/// exhaust the file budget. Its UTF-8 bytes precede the JSON.
const LONG_CHAT_HEADER: &[u8] = b"\0CURSIO_DRAFT_V2\n";
const LONG_CHAT_MAX: usize = 2 * DRAFT_MAX_BYTES + 2;
/// How every version of that header begins, so that one this build does not know is told from a plain text draft.
const CHAT_DRAFT_HEADER_OF_ANY_VERSION: &[u8] = b"\0CURSIO_DRAFT_";

/// A saved edit for one user message in a Thread (`ix` in `ChatLog.items`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedEdit {
    pub ix: usize,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// A chip that stood in the words of a draft: where it stood (bytes of the text, its words being what the text has there), what it was (the id of its token) and the name that it showed.
/// The words come back as a chip where they are still the words that it stood for.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedChip {
    pub start: usize,
    pub end: usize,
    pub id: String,
    pub label: String,
}

/// What stood in FRONT of the words of the field when a draft was kept, as `text` and `files` of the draft have it: a draft that was put aside, what waits for the agent, the draft that a message
/// that is being changed came into the field over. The field's own words and files follow it in `text` and `files`, which stay the whole draft for whoever reads them as one. It is kept so that
/// a draft that no field can hold whole (more files than a message carries) is read back as the places that it was, and not as one that has to lose files (`chat_ui::draft_front`). Anything
/// else that changes `text` or `files` leaves this behind, so a reader checks it against them and takes it for nothing where it does not fit.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Front {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// The unsent state of a Thread's composer and in-place message edits.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChatDraft {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<SavedEdit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_edit: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chips: Vec<SavedChip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<Front>,
}

impl ChatDraft {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty() && self.edits.is_empty() && self.open_edit.is_none()
    }
}

/// Keep the usual V1 text, files and front so an older reader still restores the first paste.
/// Only a record explicitly written with its full length can use the larger, bounded budget.
#[derive(serde::Serialize)]
struct LongV1<'a> {
    long_bytes: usize,
    #[serde(flatten)]
    draft: &'a ChatDraft,
}

#[derive(serde::Deserialize)]
struct LongSize {
    long_bytes: usize,
}

/// How many bytes `value` is in JSON.
fn json_len(value: &impl serde::Serialize) -> std::io::Result<usize> {
    serde_json::to_vec(value).map(|json| json.len()).map_err(std::io::Error::other)
}

/// What of `draft` is written as a structured file: never more than the reader of the file takes (`DRAFT_FILE_MAX_BYTES`, b4583). The text of the composer and of each edit is cut to `DRAFT_MAX_BYTES`; when
/// that is still more, the oldest edits are given up one after another (the least `ix` first, and the edit that was open is no longer open when its own is given up), and when the words of the composer with
/// what is named beside them are more by themselves, the mark of where the words in front end goes first (`Front`), then the chips (their words stay in the text) and then the attached files, from the last.
/// What stays is whole, and what is left in order is the order it came in.
fn fitted_draft(draft: &ChatDraft) -> std::io::Result<ChatDraft> {
    fit_with_prefix(draft, None)
}

fn fit_with_prefix(draft: &ChatDraft, prefix: Option<usize>) -> std::io::Result<ChatDraft> {
    let cut = |text: &str| cap_draft_str(text, DRAFT_MAX_BYTES).to_string();
    let front = draft.front.clone().filter(|front| front.text.len() <= DRAFT_MAX_BYTES);
    let text = if prefix.is_some() { String::new() } else { cut(&draft.text) };
    let mut fit = ChatDraft { text, files: draft.files.clone(), edits: Vec::new(), open_edit: draft.open_edit, chips: draft.chips.clone(), front };
    // What is left of the file's room once the draft is written without its edits. 16 bytes are kept back for the `"edits":[` and the `]` that a draft with edits has more than one with none, and each edit
    // is counted with its comma.
    let room_left = |fit: &ChatDraft| json_len(fit).map(|json| DRAFT_FILE_MAX_BYTES as i64 - (prefix.unwrap_or(CHAT_DRAFT_HEADER.len()) + json + 16) as i64);
    let mut room = room_left(&fit)?;
    if room < 0 {
        // Where the words in front end is a help to the reader and nothing that the draft is without (its `text` and `files` are the whole of it): it is the first to go.
        fit.front = None;
        room = room_left(&fit)?;
    }
    if room < 0 {
        fit.chips.clear();
        room = room_left(&fit)?;
    }
    while room < 0 && !fit.files.is_empty() {
        fit.files.truncate(fit.files.len() / 2);
        room = room_left(&fit)?;
    }
    let mut newest_first: Vec<usize> = (0..draft.edits.len()).collect();
    newest_first.sort_by_key(|&at| std::cmp::Reverse(draft.edits[at].ix));
    let mut kept: Vec<Option<SavedEdit>> = vec![None; draft.edits.len()];
    for at in newest_first {
        let edit = SavedEdit { ix: draft.edits[at].ix, text: cut(&draft.edits[at].text), files: draft.edits[at].files.clone() };
        room -= json_len(&edit)? as i64 + 1;
        if room < 0 {
            // This one does not fit, so none older does: the oldest are the ones that go.
            break;
        }
        kept[at] = Some(edit);
    }
    if let Some(open) = fit.open_edit
        && draft.edits.iter().zip(&kept).any(|(edit, kept)| edit.ix == open && kept.is_none())
    {
        fit.open_edit = None;
    }
    fit.edits = kept.into_iter().flatten().collect();
    Ok(fit)
}

/// Writes a structured `ChatDraft` for each key in `keys`, or removes the files when `draft` is empty. What does not fit in a file of `DRAFT_FILE_MAX_BYTES` is left out, the oldest edits first (`fitted_draft`);
/// a draft of which nothing fits leaves no file, so that an older one is not read in its place. Each file takes its place whole, but the write does not wait for the disk (`atomic_file::write_quick`): a flush held
/// the next keys up for each key that the pane has a draft under. A power cut may leave a draft empty or as it was a moment before. The pause in the typing does not write on the window's own thread
/// but asks `write_chat_draft_later`; this is for the moments that must have the words on the disk when they return (the field is let go of, a tab is closed, the window ends), and it first waits for
/// what was asked, so that an older draft does not take the place of this one.
pub fn write_chat_draft_in(state: &Path, keys: &[String], draft: &ChatDraft) -> std::io::Result<()> {
    later::settle();
    write_chat_draft_now(state, keys, draft)
}

/// `write_chat_draft_in` without the wait for what was asked later: the writer's own, which must not wait for itself.
fn write_chat_draft_now(state: &Path, keys: &[String], draft: &ChatDraft) -> std::io::Result<()> {
    if draft.is_empty() {
        clear_draft_now(state, keys);
        return Ok(());
    }
    if draft.text.len() <= DRAFT_MAX_BYTES && draft.files.is_empty() && draft.edits.is_empty() && draft.open_edit.is_none() && draft.chips.is_empty() {
        return write_draft_now(state, keys, &draft.text);
    }
    let mut bytes = CHAT_DRAFT_HEADER.to_vec();
    if draft.text.len() > DRAFT_MAX_BYTES {
        let words = cap_draft_str(&draft.text, LONG_CHAT_MAX);
        let mut capped = fit_with_prefix(draft, Some(LONG_CHAT_HEADER.len() + 4 + words.len()))?;
        capped.text = words.to_owned();
        let record = LongV1 { long_bytes: words.len(), draft: &capped };
        serde_json::to_writer(&mut bytes, &record).map_err(std::io::Error::other)?;
        if bytes.len() > DRAFT_FILE_MAX_BYTES {
            bytes.clear();
            bytes.extend_from_slice(LONG_CHAT_HEADER);
            bytes.extend_from_slice(&(words.len() as u32).to_le_bytes());
            bytes.extend_from_slice(words.as_bytes());
            capped.text.clear();
            serde_json::to_writer(&mut bytes, &capped).map_err(std::io::Error::other)?;
        }
    } else {
        let capped = fitted_draft(draft)?;
        if capped.is_empty() {
            clear_draft_now(state, keys);
            return Ok(());
        }
        serde_json::to_writer(&mut bytes, &capped).map_err(std::io::Error::other)?;
    }
    let mut last_kept = None;
    for key in keys {
        if key.is_empty() {
            continue;
        }
        let target = draft_path(state, key);
        crate::atomic_file::write_quick(&target, &bytes, crate::atomic_file::PRIVATE)?;
        last_kept = Some(target);
    }
    prune_drafts(state, last_kept.as_deref());
    Ok(())
}

/// Why a draft was not kept whole (`write_chat_draft_whole_in`). Nothing was written, or what was written is put back as it was.
#[derive(Debug)]
pub enum NotKept {
    /// What the draft holds is more than a draft file takes (`DRAFT_MAX_BYTES` of words, `DRAFT_FILE_MAX_BYTES` for the file). The other writers cut what does not fit; this one does not.
    TooMuch,
    /// A file could not be read to be kept as it was, or could not be written: what the disk said.
    Failed(std::io::Error),
}

/// Whether a queue transfer fits its original single-draft budget, including chips, files and edits. The mark of what stood in front (`Front`) is a help to a reader and is
/// not counted: a draft that has lost only that has lost nothing.
pub fn is_kept_whole(draft: &ChatDraft) -> bool {
    fitted_draft(draft).is_ok_and(|fit| fit.text == draft.text && fit.files == draft.files && fit.chips == draft.chips && fit.edits == draft.edits && fit.open_edit == draft.open_edit)
}

/// `write_chat_draft_in` for a draft whose words are the only copy of messages that were sent (the ones that waited in the queue of a Thread that is let go of, `ChatView::carry_waiting_messages`):
/// it is written whole under every key or not at all, and what a key held is never given up before the draft is whole in all of them. A draft that is more than a file takes is refused as it is, where the
/// other writers cut it (`NotKept::TooMuch`; the limits stay as they are). A key that cannot be written puts the keys that were written before it back as they were (a file that was not there is not there),
/// so that no key holds the messages while the Thread that has them goes on. A file that is there and cannot be read is not written over: what it holds could not be put back. A draft with nothing in
/// it writes nothing and takes nothing away.
pub fn write_chat_draft_whole_in(state: &Path, keys: &[String], draft: &ChatDraft) -> Result<(), NotKept> {
    later::settle();
    if draft.is_empty() {
        return Ok(());
    }
    if !is_kept_whole(draft) {
        return Err(NotKept::TooMuch);
    }
    let keys: Vec<&String> = keys.iter().filter(|key| !key.is_empty()).collect();
    let mut held: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::with_capacity(keys.len());
    for key in &keys {
        let target = draft_path(state, key);
        match fs::read(&target) {
            Ok(bytes) => held.push((target, Some(bytes))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => held.push((target, None)),
            Err(error) => return Err(NotKept::Failed(error)),
        }
    }
    for (at, key) in keys.iter().enumerate() {
        if let Err(error) = write_chat_draft_now(state, std::slice::from_ref(*key), draft) {
            for (target, bytes) in &held[..at] {
                match bytes {
                    Some(bytes) => {
                        let _ = crate::atomic_file::write_quick(target, bytes, crate::atomic_file::PRIVATE);
                    }
                    None => {
                        let _ = fs::remove_file(target);
                    }
                }
            }
            return Err(NotKept::Failed(error));
        }
    }
    Ok(())
}

/// Reads the first available `ChatDraft` for `keys`.
pub fn read_chat_draft_in(state: &Path, keys: &[String]) -> Option<ChatDraft> {
    later::settle();
    for key in keys {
        if key.is_empty() {
            continue;
        }
        let target = draft_path(state, key);
        let Ok(meta) = fs::metadata(&target) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > DRAFT_FILE_MAX_BYTES as u64 {
            continue;
        }
        let Ok(bytes) = fs::read(&target) else {
            continue;
        };
        if let Some(body) = bytes.strip_prefix(LONG_CHAT_HEADER) {
            if let Some(draft) = read_long_chat(body) {
                return Some(draft);
            }
            continue;
        }
        if let Some(json) = bytes.strip_prefix(CHAT_DRAFT_HEADER) {
            // What cannot be read stays: a draft of a newer build is the person's words, and the next draft written for the key
            // takes its place.
            if let Ok(mut draft) = serde_json::from_slice::<ChatDraft>(json) {
                let len = draft.text.len();
                if len > DRAFT_MAX_BYTES && !(len <= LONG_CHAT_MAX && serde_json::from_slice::<LongSize>(json).is_ok_and(|size| size.long_bytes == len)) {
                    draft.text.truncate(cap_draft_str(&draft.text, DRAFT_MAX_BYTES).len());
                }
                if !draft.is_empty() {
                    return Some(draft);
                }
            }
            continue;
        }
        // Another version of the header (`\0CURSIO_DRAFT_V3`, a newer build's) is not text to show in the field.
        if bytes.starts_with(CHAT_DRAFT_HEADER_OF_ANY_VERSION) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        if !text.trim().is_empty() {
            return Some(ChatDraft {
                text: cap_draft_str(&text, DRAFT_MAX_BYTES).to_string(),
                ..Default::default()
            });
        }
    }
    None
}

fn read_long_chat(body: &[u8]) -> Option<ChatDraft> {
    let (size, rest) = body.split_at_checked(4)?;
    let len = u32::from_le_bytes(size.try_into().ok()?) as usize;
    if len > LONG_CHAT_MAX || body.len() > DRAFT_FILE_MAX_BYTES - LONG_CHAT_HEADER.len() {
        return None;
    }
    let (words, json) = rest.split_at_checked(len)?;
    let mut draft = serde_json::from_slice::<ChatDraft>(json).ok()?;
    if !draft.text.is_empty() {
        return None;
    }
    draft.text = std::str::from_utf8(words).ok()?.to_owned();
    (!draft.is_empty()).then_some(draft)
}

/// Writes a composer draft for each key in `keys`, or removes the files when `text` is empty or whitespace.
/// Bounded to `DRAFT_MAX_BYTES` and mode `0600`. It does not wait for the disk, as `write_chat_draft_in` does not, and it first waits for what was asked later (`write_draft_later`).
pub fn write_draft_in(state: &Path, keys: &[String], text: &str) -> std::io::Result<()> {
    later::settle();
    write_draft_now(state, keys, text)
}

/// `write_draft_in` without the wait for what was asked later.
fn write_draft_now(state: &Path, keys: &[String], text: &str) -> std::io::Result<()> {
    if text.trim().is_empty() {
        clear_draft_now(state, keys);
        return Ok(());
    }
    let capped = cap_draft_str(text, DRAFT_MAX_BYTES);
    let mut last_kept = None;
    for key in keys {
        if key.is_empty() {
            continue;
        }
        let target = draft_path(state, key);
        crate::atomic_file::write_quick(&target, capped.as_bytes(), crate::atomic_file::PRIVATE)?;
        last_kept = Some(target);
    }
    prune_drafts(state, last_kept.as_deref());
    Ok(())
}

/// Reads the first available composer draft for `keys`, capped to `DRAFT_MAX_BYTES`.
pub fn read_draft_in(state: &Path, keys: &[String]) -> Option<String> {
    let draft = read_chat_draft_in(state, keys)?;
    (!draft.text.trim().is_empty()).then(|| cap_draft_str(&draft.text, DRAFT_MAX_BYTES).to_string())
}

/// Removes the composer draft files for `keys`, once what was asked later is written (a draft that was still to be written would else come back).
pub fn clear_draft_in(state: &Path, keys: &[String]) {
    later::settle();
    clear_draft_now(state, keys);
}

/// `clear_draft_in` without the wait for what was asked later.
fn clear_draft_now(state: &Path, keys: &[String]) {
    for key in keys {
        if !key.is_empty() {
            let _ = fs::remove_file(draft_path(state, key));
        }
    }
}

pub fn prune_drafts(state: &Path, keep: Option<&Path>) {
    let Ok(entries) = fs::read_dir(drafts_folder(state)) else {
        return;
    };
    let now = SystemTime::now();
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let file = entry.path();
        let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().unwrap_or(now);
        if name.ends_with(".part") {
            if now.duration_since(modified).unwrap_or_default() > Duration::from_secs(60) {
                let _ = fs::remove_file(&file);
            }
            continue;
        }
        if !name.ends_with(".draft") {
            continue;
        }
        if Some(file.as_path()) != keep && now.duration_since(modified).unwrap_or_default() > MAX_AGE {
            let _ = fs::remove_file(&file);
            continue;
        }
        files.push((modified, file));
    }
    if files.len() <= DRAFT_MAX_FILES {
        return;
    }
    files.sort_by_key(|(modified, _)| *modified);
    let mut count = files.len();
    for (_, file) in files {
        if count <= DRAFT_MAX_FILES {
            break;
        }
        if Some(file.as_path()) == keep {
            continue;
        }
        if fs::remove_file(&file).is_ok() {
            count -= 1;
        }
    }
}

/// A message waiting in the queue of a chat (`cursio acp`), persisted on disk so it survives a crash of the server or
/// `cursio acp` and comes back on `session/load` without sending on its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QueuedLine {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// The messages that a combination of waiting messages was made of, in their order (`acp::engine::joined`); none for a message. A build that does not know it reads the combination as one message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<QueuedLine>,
}

/// The most bytes a persisted queue file holds (256 KiB).
pub const QUEUE_MAX_BYTES: u64 = 256 * 1024;

/// Where persisted chat queues are kept, under the state folder.
pub fn queues_folder(state: &Path) -> PathBuf {
    state.join("queues")
}

/// The file of a chat's queue, named by the hex FNV-1a checksum of its key.
pub fn queue_path(state: &Path, key: &str) -> PathBuf {
    queues_folder(state).join(format!("{:016x}.queue.json", checksum(key.as_bytes())))
}

/// How many of the lines of `items`, from the oldest, a queue file of `QUEUE_MAX_BYTES` holds: they are sent in that order, so the ones that do not fit are the newest.
pub fn queue_lines_that_fit(items: &[QueuedLine]) -> std::io::Result<usize> {
    // The JSON of a list is its `[`, and each line with the `,` or the `]` after it.
    let mut size = 1u64;
    for (kept, item) in items.iter().enumerate() {
        size += json_len(item)? as u64 + 1;
        if size > QUEUE_MAX_BYTES {
            return Ok(kept);
        }
    }
    Ok(items.len())
}

/// Writes the queue of a chat for each key in `keys`, or removes the files when `items` is empty. A queue that is more than a file of `QUEUE_MAX_BYTES` holds is written as far as its oldest lines go, the
/// reader of the file being the one that takes no more (b4583); when not even the oldest line fits, the file that was there (lines of which some were sent since) is removed and not left to bring them back.
pub fn write_queue_in(state: &Path, keys: &[String], items: &[QueuedLine]) -> std::io::Result<()> {
    let kept = queue_lines_that_fit(items)?;
    if kept == 0 {
        clear_queue_in(state, keys);
        return Ok(());
    }
    let bytes = serde_json::to_vec(&items[..kept]).map_err(std::io::Error::other)?;
    for key in keys {
        if key.is_empty() {
            continue;
        }
        let target = queue_path(state, key);
        write_atomic_file(&target, &bytes, 0o600)?;
    }
    Ok(())
}

/// Reads the first available persisted queue for `keys`.
pub fn read_queue_in(state: &Path, keys: &[String]) -> Vec<QueuedLine> {
    for key in keys {
        if key.is_empty() {
            continue;
        }
        let target = queue_path(state, key);
        let Ok(meta) = fs::metadata(&target) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > QUEUE_MAX_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&target) else {
            continue;
        };
        // A queue that cannot be read stays (a newer build's lines are the person's words); the next one written takes its place.
        if let Ok(items) = serde_json::from_slice::<Vec<QueuedLine>>(&bytes)
            && !items.is_empty()
        {
            return items;
        }
    }
    Vec::new()
}

/// Removes the persisted queue files for `keys`.
pub fn clear_queue_in(state: &Path, keys: &[String]) {
    for key in keys {
        if !key.is_empty() {
            let _ = fs::remove_file(queue_path(state, key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    fn folder_for(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-scrollsave-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn lines(from: usize, to: usize) -> Vec<u8> {
        (from..to).map(|n| format!("\x1b[32mline {n}\x1b[0m")).collect::<Vec<_>>().join("\r\n").into_bytes()
    }

    fn saved(text: Vec<u8>) -> Saved {
        Saved { cols: 80, rows: 24, saved_at: 1_700_000_000, lines: count_lines(&text), text }
    }

    #[test]
    fn what_was_written_is_read_back_whole_with_its_styles() {
        let original = saved(lines(0, 10_000));
        let bytes = encode(&original, FILE_CAP);
        assert_eq!(decode(&bytes).as_ref(), Some(&original));
        // Pieces of a file are whole lines each: more than one for a long text.
        let all = pieces(&original.text, PIECE);
        assert!(all.len() > 1);
        assert!(all[..all.len() - 1].iter().all(|piece| piece.ends_with(b"\r\n")));
        let nothing = saved(Vec::new());
        assert_eq!(decode(&encode(&nothing, FILE_CAP)).map(|read| read.text), Some(Vec::new()));
    }

    #[test]
    fn a_file_that_is_not_ours_or_is_of_another_version_gives_nothing() {
        let bytes = encode(&saved(lines(0, 100)), FILE_CAP);
        assert!(decode(b"").is_none());
        assert!(decode(b"not a scrollback at all, however long it may go on for").is_none());
        let mut other_version = bytes.clone();
        other_version[8] = 2;
        assert!(decode(&other_version).is_none());
        // A header that was damaged (the size of the screen, here) is not believed.
        let mut damaged = bytes.clone();
        damaged[12] ^= 0xff;
        assert!(decode(&damaged).is_none());
        // A file that is only a header is a pane with nothing in it.
        assert_eq!(decode(&bytes[..HEADER]).map(|read| read.lines), Some(0));
    }

    #[test]
    fn a_damaged_piece_ends_the_reading_there_and_what_came_before_is_kept() {
        let original = saved(lines(0, 10_000));
        let all = pieces(&original.text, PIECE);
        assert!(all.len() >= 3, "{}", all.len());
        let bytes = encode(&original, FILE_CAP);
        // One byte of the second piece is changed.
        let second = HEADER + PIECE_HEAD + all[0].len() + PIECE_HEAD + 5;
        let mut damaged = bytes.clone();
        damaged[second] ^= 0x55;
        let read = decode(&damaged).unwrap();
        assert_eq!(read.text, all[0]);
        assert_eq!(read.lines, count_lines(all[0]));
    }

    #[test]
    fn a_file_that_was_cut_short_is_read_as_far_as_it_goes() {
        let original = saved(lines(0, 10_000));
        let all = pieces(&original.text, PIECE);
        let bytes = encode(&original, FILE_CAP);
        // In the middle of the third piece, and in the middle of the head of the second.
        let in_third = HEADER + PIECE_HEAD + all[0].len() + PIECE_HEAD + all[1].len() + PIECE_HEAD + 10;
        let read = decode(&bytes[..in_third]).unwrap();
        assert_eq!(read.text, [all[0], all[1]].concat());
        let in_second_head = HEADER + PIECE_HEAD + all[0].len() + 5;
        assert_eq!(decode(&bytes[..in_second_head]).unwrap().text, all[0]);
        // Every length gives something or nothing, and never a panic.
        for length in (0..bytes.len()).step_by(997) {
            let _ = decode(&bytes[..length]);
        }
    }

    #[test]
    fn a_file_over_its_cap_keeps_the_newest_lines() {
        let original = saved(lines(0, 20_000));
        let cap = 100 * 1024;
        let bytes = encode(&original, cap);
        assert!(bytes.len() as u64 <= cap, "{} > {cap}", bytes.len());
        let read = decode(&bytes).unwrap();
        assert!(read.lines > 1_000 && read.lines < 20_000, "{}", read.lines);
        assert!(read.text.ends_with(b"line 19999\x1b[0m"));
        assert!(original.text.ends_with(&read.text));
        // A single line longer than the cap is kept: a pane is not left with nothing for one long line.
        let long = saved(vec![b'x'; 300 * 1024]);
        assert_eq!(decode(&encode(&long, 1024)).unwrap().text.len(), 300 * 1024);
    }

    #[cfg(unix)]
    #[test]
    fn the_files_are_private_and_written_whole() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt as _;
        let state = folder_for("private");
        write(&state, 7, &saved(lines(0, 50))).unwrap();
        let file = fs::metadata(path(&state, 7)).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(folder(&state)).unwrap().permissions().mode() & 0o777, 0o700);
        // Nothing of the write is left beside it.
        let names: Vec<String> = fs::read_dir(folder(&state)).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["7.scroll".to_string()]);
        assert_eq!(read(&state, 7).unwrap().lines, 50);
        // Two writes at once for the same pane do not share a staging file.
        std::thread::scope(|scope| {
            for count in [20, 40] {
                let state = &state;
                scope.spawn(move || write(state, 7, &saved(lines(0, count))).unwrap());
            }
        });
        assert!(matches!(read(&state, 7).unwrap().lines, 20 | 40));
        let _ = fs::remove_dir_all(&state);
    }

    #[test]
    fn a_pane_that_takes_up_where_another_ended_takes_its_file_once() {
        let state = folder_for("take");
        write(&state, 3, &saved(lines(0, 10))).unwrap();
        let taken = take(&state, 3).unwrap();
        assert_eq!(taken.lines, 10);
        assert!(take(&state, 3).is_none());
        assert!(!path(&state, 3).exists());
        let shown = String::from_utf8(replay(&taken)).unwrap();
        assert!(shown.contains("line 9") && shown.contains("This pane ended; its history is shown as it was."), "{shown:?}");
        // A pane that was closed leaves nothing.
        write(&state, 4, &saved(lines(0, 10))).unwrap();
        remove(&state, 4);
        assert!(read(&state, 4).is_none());
        // And a file that is junk is gone when it was asked for, and gives nothing.
        fs::write(path(&state, 5), b"junk").unwrap();
        assert!(take(&state, 5).is_none());
        assert!(!path(&state, 5).exists());
        // Switched off, nothing is kept.
        write(&state, 6, &saved(lines(0, 10))).unwrap();
        write(&state, 8, &saved(lines(0, 10))).unwrap();
        clear(&state);
        assert!(read(&state, 6).is_none() && read(&state, 8).is_none());
        let _ = fs::remove_dir_all(&state);
    }

    #[test]
    fn all_the_files_together_stay_under_the_cap_and_the_oldest_go_first() {
        let state = folder_for("total");
        fs::create_dir_all(folder(&state)).unwrap();
        let now = SystemTime::now();
        // Five files of a kilobyte each, one more day old than the one after it.
        for pane in 1..=5_u32 {
            let file = path(&state, pane);
            fs::write(&file, vec![b'x'; 1024]).unwrap();
            let age = Duration::from_secs(u64::from(6 - pane) * 86_400);
            File::options().write(true).open(&file).unwrap().set_modified(now - age).unwrap();
        }
        prune(&state, 3 * 1024 + 100, MAX_AGE, None);
        let mut left: Vec<u32> = (1..=5).filter(|pane| path(&state, *pane).exists()).collect();
        left.sort();
        assert_eq!(left, vec![3, 4, 5], "the two oldest go");
        // The file that was just written stays, whatever its age and the cap say.
        prune(&state, 10, MAX_AGE, Some(3));
        assert!(path(&state, 3).exists() && !path(&state, 4).exists() && !path(&state, 5).exists());
        // And a file that nobody came for in a month goes, cap or no cap.
        File::options().write(true).open(path(&state, 3)).unwrap().set_modified(now - MAX_AGE - Duration::from_secs(3_600)).unwrap();
        prune(&state, TOTAL_CAP, MAX_AGE, None);
        assert!(!path(&state, 3).exists());
        let _ = fs::remove_dir_all(&state);
    }

    #[test]
    fn writing_a_pane_keeps_the_others_in_bounds_and_a_leftover_part_goes() {
        let state = folder_for("write");
        for pane in 1..=3_u32 {
            write_capped(&state, pane, &saved(lines(0, 200)), FILE_CAP, TOTAL_CAP).unwrap();
        }
        let size = fs::metadata(path(&state, 1)).unwrap().len();
        // Room for two of them: writing a fourth takes the oldest away, and leaves the new one.
        File::options().write(true).open(path(&state, 1)).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3_600)).unwrap();
        write_capped(&state, 4, &saved(lines(0, 200)), FILE_CAP, size * 3).unwrap();
        assert!(!path(&state, 1).exists());
        assert!(path(&state, 4).exists());
        // A write that was cut off by a crash is cleaned up once it is old.
        let part = folder(&state).join("9.scroll.part");
        fs::write(&part, b"x").unwrap();
        File::options().write(true).open(&part).unwrap().set_modified(SystemTime::now() - Duration::from_secs(600)).unwrap();
        prune(&state, TOTAL_CAP, MAX_AGE, None);
        assert!(!part.exists());
        let _ = fs::remove_dir_all(&state);
    }

    #[test]
    fn composer_drafts_and_chat_queues_round_trip_and_are_capped() {
        let state = folder_for("drafts-queues");
        let keys = vec!["chat-session::s-1".to_string(), "chat-cwd::Claude:~/proj".to_string()];

        // 1. Draft round-trip.
        write_draft_in(&state, &keys, "half-typed prompt\nsecond line").unwrap();
        let file = draft_path(&state, &keys[0]);
        assert!(file.exists());
        assert_eq!(read_draft_in(&state, &[keys[1].clone()]).as_deref(), Some("half-typed prompt\nsecond line"));

        // 2. Empty/whitespace draft removes the files.
        write_draft_in(&state, &keys, "   \n  ").unwrap();
        assert!(!file.exists());
        assert_eq!(read_draft_in(&state, &keys), None);

        // 3. Oversized draft is capped on a UTF-8 char boundary.
        let huge = "\u{2026}".repeat(DRAFT_MAX_BYTES);
        write_draft_in(&state, &keys, &huge).unwrap();
        let back = read_draft_in(&state, &keys).unwrap();
        assert!(((DRAFT_MAX_BYTES - 3)..=DRAFT_MAX_BYTES).contains(&back.len()));
        clear_draft_in(&state, &keys);
        assert_eq!(read_draft_in(&state, &keys), None);

        // 4. Persisted queue round-trip and clear on empty.
        let qkeys = vec!["queue-session:s-1".to_string(), "queue-cwd:Claude:/tmp/proj".to_string()];
        let items = vec![
            QueuedLine { text: "first queued".into(), files: vec!["/tmp/a.rs".into()], ..QueuedLine::default() },
            QueuedLine { text: "second queued".into(), files: Vec::new(), ..QueuedLine::default() },
        ];
        write_queue_in(&state, &qkeys, &items).unwrap();
        let qfile = queue_path(&state, &qkeys[0]);
        assert!(qfile.exists());
        assert_eq!(read_queue_in(&state, &[qkeys[1].clone()]), items);
        write_queue_in(&state, &qkeys, &[]).unwrap();
        assert!(!qfile.exists());
        assert!(read_queue_in(&state, &qkeys).is_empty());

        let _ = fs::remove_dir_all(&state);
    }

    #[cfg(unix)]
    #[test]
    fn composer_drafts_and_chat_queues_are_written_private() {
        use std::os::unix::fs::PermissionsExt as _;
        let state = folder_for("drafts-queues-private");
        let keys = vec!["chat-session::s-1".to_string(), "chat-cwd::Claude:~/proj".to_string()];
        write_draft_in(&state, &keys, "half-typed prompt\nsecond line").unwrap();
        assert_eq!(fs::metadata(draft_path(&state, &keys[0])).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(drafts_folder(&state)).unwrap().permissions().mode() & 0o777, 0o700);
        let qkeys = vec!["queue-session:s-1".to_string(), "queue-cwd:Claude:/tmp/proj".to_string()];
        write_queue_in(&state, &qkeys, &[QueuedLine { text: "first queued".into(), ..Default::default() }]).unwrap();
        assert_eq!(fs::metadata(queue_path(&state, &qkeys[0])).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = fs::remove_dir_all(&state);
    }

    /// The files of a draft, of an edit that was open and of a message that waits, spelled as a person on Windows has them (a drive, a share, backslashes, a user folder with a space, brackets, Cyrillic letters),
    /// are read back as they were written, on whatever machine they are read.
    #[test]
    fn files_that_are_spelled_as_a_windows_user_has_them_come_back_as_written_in_a_draft_an_edit_and_a_queue() {
        let state = folder_for("windows-spellings");
        let files = [r"C:\Users\Иван Петров\Мой проект (2)\черновик (1).txt".to_string(), r"\\server\share\отчет 2026.pdf".to_string()];
        let keys = vec!["chat-session::s-2".to_string()];
        let draft = ChatDraft {
            text: "see the files".into(),
            files: files.to_vec(),
            edits: vec![SavedEdit { ix: 3, text: "changed".into(), files: files[1..].to_vec() }],
            open_edit: Some(3),
            ..Default::default()
        };
        write_chat_draft_in(&state, &keys, &draft).unwrap();
        assert_eq!(read_chat_draft_in(&state, &keys), Some(draft));
        let qkeys = vec!["queue-session:s-2".to_string()];
        let items = vec![QueuedLine { text: "first queued".into(), files: files.to_vec(), ..Default::default() }, QueuedLine { text: "second queued".into(), ..Default::default() }];
        write_queue_in(&state, &qkeys, &items).unwrap();
        assert_eq!(read_queue_in(&state, &qkeys), items);
        let _ = fs::remove_dir_all(&state);
    }
}

#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod link_part_tests;
#[cfg(test)]
mod draft_cut_tests;
#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod draft_sync_tests;
#[cfg(test)]
mod draft_whole_tests;
#[cfg(test)]
mod draft_prune_tests;
#[cfg(test)]
mod later_tests;
#[cfg(test)]
mod later_order_tests;
#[cfg(test)]
mod close_save_order_tests;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod front_paths_tests;
#[cfg(test)]
mod kept_whole_tests;
