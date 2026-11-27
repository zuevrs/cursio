//! The tape of an agent's pane: what the pane printed and the sizes it had, for the last hour, so that the screen as it stood some
//! minutes ago can be built again (`cursio read PANE --at 10m`). Typing is never put on it, only what came out of the pane, which is what
//! a person looking at it would have seen.
//!
//! A tape is a row of segments. A segment begins with a picture of the screen (a keyframe) and goes on with the output in the order it
//! came, each piece with the time since the one before, and the new size when the pane was resized. It is closed when it has grown to a
//! megabyte or has been open for five minutes, and then it is packed (zstd, the one the app reads session files with) into a file of
//! its own that nobody but the owner can open. A screen is built again by feeding the segment that holds the time to a terminal of its
//! own up to that time, so the oldest second of a segment costs what the newest does.
//!
//! The limits are hard. The packed files on the disk, the segments that wait for the disk and the one that is being made are counted
//! together and never come to more than `Limits::most_bytes`: when a piece would not fit, the oldest segment goes, then the next one,
//! and its file is removed at once. A segment whose newest second is older than `Limits::keep_ms` goes whatever the bytes. `Tape` is the
//! state and takes the time as an argument; the server (`server_tape.rs`) decides which panes have one and puts the files on the disk
//! once a second, away from the thread that reads what the program prints.

use std::collections::VecDeque;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{CharsetIndex, Processor, StandardCharset, StdSyncHandler};
use ruzstd::decoding::StreamingDecoder;
use ruzstd::encoding::{compress_to_vec, CompressionLevel};

use crate::server::sizes::{MOST_COLS, MOST_ROWS};

/// How much of a pane is kept, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// How far back a time may be asked for, and how long a segment is kept after its newest second.
    pub keep_ms: u64,
    /// The most that the files, the segments that wait for the disk and the segment that is being made come to together.
    pub most_bytes: u64,
    /// A segment is closed when its records come to this many bytes, or when it has been open for `seal_after_ms`.
    pub seal_bytes: usize,
    pub seal_after_ms: u64,
}

impl Limits {
    pub const DEFAULT: Limits =
        Limits { keep_ms: 60 * 60 * 1000, most_bytes: 64 * 1024 * 1024, seal_bytes: 1024 * 1024, seal_after_ms: 5 * 60 * 1000 };

    /// Limits for a test: a segment is never more than a quarter of the whole, so that there is always an older one to let go of.
    #[cfg(test)]
    pub fn small(keep_ms: u64, most_bytes: u64, seal_bytes: usize, seal_after_ms: u64) -> Limits {
        let quarter = usize::try_from(most_bytes / 4).unwrap_or(usize::MAX).max(1);
        Limits { keep_ms, most_bytes, seal_bytes: seal_bytes.clamp(1, quarter), seal_after_ms }
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits::DEFAULT
    }
}

const KEY: u8 = 1;
const OUT: u8 = 2;
const SIZE: u8 = 3;

const MAGIC: &[u8; 8] = b"CURTAPE1";

/// What a file has before its records: the magic, when the segment began (milliseconds since the epoch), how long the records are
/// unpacked, and whether they are packed (1) or stored as they are (0).
const HEADER: usize = 8 + 8 + 4 + 1;

/// The most that a record adds to its bytes: its tag and two numbers.
const RECORD: usize = 1 + 10 + 10;

/// What a segment may unpack to. A file that says more is not one that was made here, and is not read.
const MOST_RAW: usize = 16 * 1024 * 1024;

/// The widest window that a file may ask the unpacker for; what the packer makes at its fastest asks far less.
const MOST_WINDOW: u64 = 8 * 1024 * 1024;

/// How long a pane has to be quiet for its next output to be a start (`Tape::bursts`): a spinner that is redrawn ten times a second is one stretch of output, and the time the agent went on after
/// it was waiting is another.
const QUIET_MS: u64 = 5_000;

/// How many starts a tape keeps the time of: a tape holds an hour, and a start needs five quiet seconds before it.
const MOST_STARTS: usize = 256;

fn put(into: &mut Vec<u8>, mut number: u64) {
    loop {
        let low = (number & 0x7f) as u8;
        number >>= 7;
        if number == 0 {
            into.push(low);
            return;
        }
        into.push(low | 0x80);
    }
}

fn take(from: &[u8], at: &mut usize) -> Option<u64> {
    let mut number = 0_u64;
    for shift in (0..64).step_by(7) {
        let byte = *from.get(*at)?;
        *at += 1;
        number |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(number);
        }
    }
    None
}

fn key_record(size: (u16, u16), screen: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(screen.len() + RECORD + 8);
    raw.push(KEY);
    put(&mut raw, u64::from(size.0));
    put(&mut raw, u64::from(size.1));
    put(&mut raw, screen.len() as u64);
    raw.extend_from_slice(screen);
    raw
}

/// Where the stream of bytes is, as far as what a keyframe cannot carry goes: a picture of the screen holds what was drawn, and not the
/// middle of a sequence that the program has begun and the next read finishes, nor the first bytes of a letter. A segment begins only
/// where the stream is at rest, so that its first piece is not the end of something that began in the last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Rest {
    #[default]
    Ground,
    /// After an escape.
    Escape,
    /// Inside a control sequence, before its last byte.
    Csi,
    /// Inside a command that ends with a bell or a string terminator.
    Osc,
    /// Inside a device control, an application command, a privacy message or a start of string: only a string terminator ends it.
    Text,
    /// Inside a letter of several bytes, with this many to come.
    Letter(u8),
}

/// Where the stream is after `bytes`, from where it was. It says Ground only where the terminal's own parser surely is: when in doubt
/// it says that it is not, and the segment is closed a little later.
fn scan(mut state: Rest, bytes: &[u8]) -> Rest {
    for &byte in bytes {
        state = match (state, byte) {
            (_, 0x18 | 0x1a) => Rest::Ground,
            (_, 0x1b) => Rest::Escape,
            (Rest::Escape, b'[') => Rest::Csi,
            (Rest::Escape, b']') => Rest::Osc,
            (Rest::Escape, b'P' | b'X' | b'^' | b'_') => Rest::Text,
            (Rest::Escape, 0x20..=0x2f) => Rest::Escape,
            (Rest::Escape, _) => Rest::Ground,
            (Rest::Csi, 0x40..=0x7e) => Rest::Ground,
            (Rest::Csi, _) => Rest::Csi,
            (Rest::Osc, 0x07) => Rest::Ground,
            (Rest::Osc, _) => Rest::Osc,
            (Rest::Text, _) => Rest::Text,
            (Rest::Letter(left), 0x80..=0xbf) => {
                if left <= 1 {
                    Rest::Ground
                } else {
                    Rest::Letter(left - 1)
                }
            }
            (Rest::Letter(_) | Rest::Ground, 0xc0..=0xdf) => Rest::Letter(1),
            (Rest::Letter(_) | Rest::Ground, 0xe0..=0xef) => Rest::Letter(2),
            (Rest::Letter(_) | Rest::Ground, 0xf0..=0xf7) => Rest::Letter(3),
            (Rest::Letter(_) | Rest::Ground, _) => Rest::Ground,
        };
    }
    state
}

/// A segment that is being made: its records, in the order they came.
struct Open {
    start_ms: u64,
    last_ms: u64,
    raw: Vec<u8>,
    records: usize,
}

/// A closed segment that is still in memory: it waits for the disk or is on its way there. One that was let go of while it was on its way
/// is `dead`: its bytes stay counted until the write says it is over, so that the disk never holds what the tape does not count.
struct Waiting {
    seq: u64,
    start_ms: u64,
    end_ms: Option<u64>,
    raw: Arc<Vec<u8>>,
    writing: bool,
    dead: bool,
}

impl Waiting {
    /// What its file comes to at the most: a segment that does not pack smaller is stored as it is.
    fn bytes(&self) -> u64 {
        self.raw.len() as u64 + HEADER as u64
    }
}

/// A segment that is a file.
struct Kept {
    seq: u64,
    start_ms: u64,
    end_ms: Option<u64>,
    bytes: u64,
}

/// What the tape of one pane has, and what it takes to keep it.
#[derive(Default)]
pub struct Tape {
    limits: Limits,
    /// Where the files are, once the tape has begun.
    folder: Option<PathBuf>,
    on: bool,
    /// The pane is gone: nothing more is taken and nothing is written.
    shut: bool,
    size: (u16, u16),
    rest: Rest,
    /// The newest time that was told to the tape: a clock that goes back does not put a segment before the one it follows.
    last: u64,
    next: u64,
    open: Option<Open>,
    waiting: VecDeque<Waiting>,
    kept: VecDeque<Kept>,
    waiting_bytes: u64,
    kept_bytes: u64,
    /// When the program last printed, and the times it began to print after `QUIET_MS` of nothing (`bursts`).
    last_out_ms: u64,
    starts: VecDeque<u64>,
}

/// A closed segment that is to be put on the disk.
pub struct Piece {
    pub seq: u64,
    pub start_ms: u64,
    pub raw: Arc<Vec<u8>>,
}

/// What the saving thread has to do for a tape in this pass.
pub struct Work {
    pub folder: PathBuf,
    pub write: Vec<Piece>,
    /// The tape has nothing left and is not being made: its folder may go.
    pub clear: bool,
}

/// Why a time cannot be built again.
#[derive(Debug, PartialEq, Eq)]
pub enum Missing {
    /// Nothing was kept: no agent has been in the pane, or tapes are off.
    Nothing,
    /// The tape begins after that time; it goes back this far.
    Before { goes_back_ms: u64 },
    /// The tape stopped before that time (no agent was in the pane) and began again later, or has not.
    Gap { stopped_ago_ms: u64, again_ago_ms: Option<u64> },
    /// More than a tape keeps.
    Beyond,
}

/// The segment that holds a time, and the time.
pub struct Hit {
    source: Source,
    at_ms: u64,
}

enum Source {
    Here { start_ms: u64, raw: Arc<Vec<u8>> },
    File { path: PathBuf },
}

/// The screen of a time as a picture that a window draws again: the size it had and the escape sequences that make it (`snapshot::screen_snapshot`).
pub struct Picture {
    pub cols: u16,
    pub rows: u16,
    pub screen: Vec<u8>,
}

impl Hit {
    /// What `make` builds from the segment and the time, or nothing when the segment cannot be read (its file is gone or is not one of ours).
    fn built<R>(&self, make: impl Fn(&[u8], u64, u64) -> Option<R>) -> Option<R> {
        match &self.source {
            Source::Here { start_ms, raw } => make(raw, *start_ms, self.at_ms),
            Source::File { path } => {
                let (start_ms, raw) = read(path)?;
                make(&raw, start_ms, self.at_ms)
            }
        }
    }

    /// The screen as text, or nothing when the segment cannot be read (its file is gone or is not one of ours).
    pub fn screen(&self) -> Option<String> {
        self.built(screen_at)
    }

    /// The screen as a picture, or nothing when the segment cannot be read.
    pub fn picture(&self) -> Option<Picture> {
        self.built(picture_at)
    }
}

impl Tape {
    #[cfg(test)]
    pub fn with_limits(limits: Limits) -> Tape {
        Tape { limits, ..Tape::default() }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Whether there is anything for the saving thread to look at: a segment is being made, or one waits, or is kept.
    pub fn busy(&self) -> bool {
        self.on || self.open.is_some() || !self.waiting.is_empty() || !self.kept.is_empty()
    }

    /// The bytes that the tape holds, on the disk and in memory together.
    pub fn held(&self) -> u64 {
        let open = self.open.as_ref().map_or(0, |open| open.raw.len() as u64 + HEADER as u64);
        open + self.waiting_bytes + self.kept_bytes
    }

    fn tick(&mut self, now_ms: u64) -> u64 {
        self.last = self.last.max(now_ms);
        self.last
    }

    fn file_of(&self, seq: u64) -> PathBuf {
        segment_path(self.folder.as_deref().unwrap_or(Path::new("")), seq)
    }

    fn let_go(&self, seq: u64) {
        if self.folder.is_some() {
            let _ = std::fs::remove_file(self.file_of(seq));
        }
    }

    /// The pane has an agent in it from now on: `screen` is the keyframe of the screen as it is, and `folder` is where the files go.
    pub fn start(&mut self, now_ms: u64, size: (u16, u16), screen: &[u8], folder: PathBuf) {
        if self.on || self.shut {
            return;
        }
        let now_ms = self.tick(now_ms);
        self.on = true;
        self.size = size;
        self.rest = Rest::Ground;
        self.folder = Some(folder);
        self.begin(now_ms, screen);
    }

    /// The agent is no longer in the pane, or tapes are off: what was made is closed, and nothing more is taken until the next start.
    pub fn stop(&mut self, now_ms: u64) {
        if !self.on {
            return;
        }
        let now_ms = self.tick(now_ms);
        self.on = false;
        let last = self.open.as_ref().map_or(now_ms, |open| open.last_ms);
        self.seal(Some(now_ms.max(last)));
    }

    /// What the program printed, told BEFORE the terminal takes it. `screen` is asked for only when a segment begins, and says nothing
    /// when the terminal holds bytes back that it has not acted on (a synchronised update), in which case the segment goes on.
    pub fn heard(&mut self, now_ms: u64, bytes: &[u8], screen: impl FnOnce() -> Option<Vec<u8>>) {
        if !self.on || self.shut || bytes.is_empty() {
            return;
        }
        let now_ms = self.tick(now_ms);
        let roll = match &self.open {
            None => true,
            Some(open) => {
                let due = open.raw.len() >= self.limits.seal_bytes || now_ms.saturating_sub(open.start_ms) >= self.limits.seal_after_ms;
                // A stream that is never at rest (a string that does not end) must not make a segment that grows without end.
                let forced = open.raw.len() >= self.limits.seal_bytes.saturating_mul(2);
                due && (self.rest == Rest::Ground || forced)
            }
        };
        if roll {
            match screen() {
                Some(key) => {
                    self.seal(None);
                    self.begin(now_ms, &key);
                }
                None if self.open.is_none() => return,
                None => {}
            }
        }
        self.make_room(bytes.len() + RECORD);
        let Some(open) = self.open.as_mut() else { return };
        open.raw.push(OUT);
        put(&mut open.raw, now_ms.saturating_sub(open.last_ms));
        put(&mut open.raw, bytes.len() as u64);
        open.raw.extend_from_slice(bytes);
        open.last_ms = now_ms;
        open.records += 1;
        self.rest = scan(self.rest, bytes);
        if now_ms.saturating_sub(self.last_out_ms) >= QUIET_MS {
            if self.starts.len() >= MOST_STARTS {
                self.starts.pop_front();
            }
            self.starts.push_back(now_ms);
        }
        self.last_out_ms = now_ms;
    }

    /// The pane has a new size.
    pub fn resized(&mut self, now_ms: u64, size: (u16, u16)) {
        self.size = size;
        if !self.on || self.shut || self.open.is_none() {
            return;
        }
        let now_ms = self.tick(now_ms);
        self.make_room(RECORD + 10);
        let Some(open) = self.open.as_mut() else { return };
        open.raw.push(SIZE);
        put(&mut open.raw, now_ms.saturating_sub(open.last_ms));
        put(&mut open.raw, u64::from(size.0));
        put(&mut open.raw, u64::from(size.1));
        open.last_ms = now_ms;
        open.records += 1;
    }

    fn begin(&mut self, now_ms: u64, screen: &[u8]) {
        self.make_room(screen.len() + RECORD + 8);
        let raw = key_record(self.size, screen);
        self.open = Some(Open { start_ms: now_ms, last_ms: now_ms, raw, records: 0 });
        if self.held() > self.limits.most_bytes {
            self.open = None;
        }
    }

    fn seal(&mut self, ended_ms: Option<u64>) {
        let Some(open) = self.open.take() else { return };
        let seq = self.next;
        self.next += 1;
        let one = Waiting { seq, start_ms: open.start_ms, end_ms: ended_ms, raw: Arc::new(open.raw), writing: false, dead: false };
        self.waiting_bytes += one.bytes();
        self.waiting.push_back(one);
    }

    /// Lets go of the oldest segments until `extra` more bytes fit, and of the segment that is being made when nothing older is left.
    fn make_room(&mut self, extra: usize) {
        while self.held() + extra as u64 > self.limits.most_bytes {
            if !self.drop_oldest() {
                self.open = None;
                return;
            }
        }
    }

    /// Lets go of the oldest segment that is not the one being made; a file is removed on the spot. Says whether there was one.
    fn drop_oldest(&mut self) -> bool {
        if let Some(one) = self.kept.pop_front() {
            self.kept_bytes -= one.bytes;
            self.let_go(one.seq);
            return true;
        }
        let Some(at) = self.waiting.iter().position(|one| !one.dead) else { return false };
        if self.waiting[at].writing {
            self.waiting[at].dead = true;
        } else if let Some(one) = self.waiting.remove(at) {
            self.waiting_bytes -= one.bytes();
        }
        true
    }

    /// Lets go of the segments that are older than the tape keeps.
    fn expire(&mut self, now_ms: u64) {
        let horizon = now_ms.saturating_sub(self.limits.keep_ms);
        loop {
            let mut ones = self
                .kept
                .iter()
                .map(|one| (one.start_ms, one.end_ms))
                .chain(self.waiting.iter().filter(|one| !one.dead).map(|one| (one.start_ms, one.end_ms)))
                .chain(self.open.iter().map(|one| (one.start_ms, None)));
            let Some((_, end_ms)) = ones.next() else { return };
            let next_ms = ones.next().map(|(start_ms, _)| start_ms);
            let past = next_ms.is_some_and(|start_ms| start_ms <= horizon) || end_ms.is_some_and(|end_ms| end_ms <= horizon);
            if !past || !self.drop_oldest() {
                return;
            }
        }
    }

    /// What the saving thread does for this tape once a second: lets go of what is too old, closes a segment that has been open long
    /// enough, and hands back the segments to put on the disk. Nothing when there is nothing to do.
    pub fn work(&mut self, now_ms: u64) -> Option<Work> {
        let now_ms = self.tick(now_ms);
        self.expire(now_ms);
        if self.on
            && self.rest == Rest::Ground
            && let Some(open) = &self.open
            && open.records > 0
            && now_ms.saturating_sub(open.start_ms) >= self.limits.seal_after_ms
        {
            self.seal(None);
        }
        let folder = self.folder.clone()?;
        let write: Vec<Piece> = self
            .waiting
            .iter_mut()
            .filter(|one| !one.writing)
            .map(|one| {
                one.writing = true;
                Piece { seq: one.seq, start_ms: one.start_ms, raw: one.raw.clone() }
            })
            .collect();
        let clear = !self.busy();
        if clear {
            self.folder = None;
        }
        (!write.is_empty() || clear).then_some(Work { folder, write, clear })
    }

    /// The write of a segment is over: `bytes` is the size of its file, and nothing when it failed. Says whether the file is wanted; a
    /// file that is not (the pane was closed, or the segment was let go of while it was written) is removed by whoever wrote it.
    pub fn wrote(&mut self, seq: u64, bytes: Option<u64>) -> bool {
        let Some(at) = self.waiting.iter().position(|one| one.seq == seq) else { return false };
        let Some(one) = self.waiting.remove(at) else { return false };
        self.waiting_bytes -= one.bytes();
        let Some(bytes) = bytes else { return false };
        if one.dead || self.shut {
            return false;
        }
        self.kept_bytes += bytes;
        self.kept.push_back(Kept { seq, start_ms: one.start_ms, end_ms: one.end_ms, bytes });
        true
    }

    /// All of the tape is given up, and the folder that is to be removed is handed back (to be removed by the caller, not under the pane's
    /// lock). A tape may begin again later. A segment that is being written when this is called is not counted any more, so whoever
    /// writes it is told (`wrote`) that its file is not wanted.
    pub fn clear(&mut self) -> Option<PathBuf> {
        self.on = false;
        self.open = None;
        self.waiting.clear();
        self.kept.clear();
        self.waiting_bytes = 0;
        self.kept_bytes = 0;
        self.rest = Rest::Ground;
        self.last_out_ms = 0;
        self.starts.clear();
        self.folder.take()
    }

    /// The pane is gone: `clear`, and no tape begins in it again.
    pub fn close(&mut self) -> Option<PathBuf> {
        self.shut = true;
        self.clear()
    }

    /// When the oldest segment that is held began.
    fn first_ms(&self) -> Option<u64> {
        self.kept
            .front()
            .map(|one| one.start_ms)
            .or_else(|| self.waiting.iter().find(|one| !one.dead).map(|one| one.start_ms))
            .or_else(|| self.open.as_ref().map(|open| open.start_ms))
    }

    /// How far back the tape goes at `now_ms`, in milliseconds, and no further than it keeps: none where it holds nothing.
    pub fn reach(&self, now_ms: u64) -> Option<u64> {
        let first_ms = self.first_ms()?;
        Some(now_ms.max(self.last).saturating_sub(first_ms).min(self.limits.keep_ms))
    }

    /// How long before `now_ms` the program began to print after `QUIET_MS` of nothing, newest first, for the times that the tape reaches.
    pub fn bursts(&self, now_ms: u64) -> Vec<u64> {
        let now_ms = now_ms.max(self.last);
        let reach = self.reach(now_ms).unwrap_or(0);
        self.starts.iter().rev().map(|&at_ms| now_ms.saturating_sub(at_ms)).take_while(|&ago_ms| ago_ms <= reach).collect()
    }

    /// The segment that holds the time `ago_ms` before `now_ms`, or why there is none.
    pub fn find(&self, now_ms: u64, ago_ms: u64) -> Result<Hit, Missing> {
        if ago_ms > self.limits.keep_ms {
            return Err(Missing::Beyond);
        }
        let now_ms = now_ms.max(self.last);
        let at_ms = now_ms.saturating_sub(ago_ms);
        let ones: Vec<(u64, Option<u64>)> = self
            .kept
            .iter()
            .map(|one| (one.start_ms, one.end_ms))
            .chain(self.waiting.iter().filter(|one| !one.dead).map(|one| (one.start_ms, one.end_ms)))
            .chain(self.open.iter().map(|one| (one.start_ms, None)))
            .collect();
        let Some(&(first_ms, _)) = ones.first() else { return Err(Missing::Nothing) };
        let Some(which) = ones.iter().rposition(|&(start_ms, _)| start_ms <= at_ms) else {
            return Err(Missing::Before { goes_back_ms: now_ms.saturating_sub(first_ms) });
        };
        if let (_, Some(end_ms)) = ones[which]
            && at_ms > end_ms
        {
            return Err(Missing::Gap {
                stopped_ago_ms: now_ms.saturating_sub(end_ms),
                again_ago_ms: ones.get(which + 1).map(|&(start_ms, _)| now_ms.saturating_sub(start_ms)),
            });
        }
        let source = if let Some(one) = self.kept.get(which) {
            Source::File { path: self.file_of(one.seq) }
        } else {
            let live: Vec<&Waiting> = self.waiting.iter().filter(|one| !one.dead).collect();
            match live.get(which - self.kept.len()) {
                Some(one) => Source::Here { start_ms: one.start_ms, raw: one.raw.clone() },
                None => {
                    let open = self.open.as_ref().ok_or(Missing::Nothing)?;
                    Source::Here { start_ms: open.start_ms, raw: Arc::new(open.raw.clone()) }
                }
            }
        };
        Ok(Hit { source, at_ms })
    }
}

/// A span of time in the words of a message: seconds up to two minutes, then minutes up to two hours, then hours.
fn span(ms: u64) -> String {
    let seconds = ms / 1000;
    let (number, unit) = if seconds < 120 {
        (seconds, "second")
    } else if seconds < 7200 {
        (seconds / 60, "minute")
    } else {
        (seconds / 3600, "hour")
    };
    format!("{number} {unit}{}", if number == 1 { "" } else { "s" })
}

impl Missing {
    /// What is said to the person (or the agent) who asked for the time.
    pub fn words(&self, pane: u32) -> String {
        match self {
            Missing::Nothing => format!(
                "pane {pane} has no tape: one is kept only for a pane that an agent runs in, and only while the setting terminal.pane_tape is on"
            ),
            Missing::Before { goes_back_ms } => {
                format!("the tape of pane {pane} goes back {} only: that time is before it began", span(*goes_back_ms))
            }
            Missing::Gap { stopped_ago_ms, again_ago_ms } => {
                let again = again_ago_ms.map(|ms| format!(" and began again {} ago", span(ms))).unwrap_or_default();
                format!("the tape of pane {pane} has nothing for that time: it stopped {} ago (no agent was in the pane){again}", span(*stopped_ago_ms))
            }
            Missing::Beyond => format!("a tape keeps {} at the most", span(Limits::DEFAULT.keep_ms)),
        }
    }
}

/// How long ago a person writes it: `90s`, `10m`, `2h` or the two together (`1h30m`); a number with no unit is not a time. In seconds.
pub fn parse_ago(text: &str) -> Result<u64, String> {
    let text = text.trim();
    let wants = || format!("{text:?} is not a time: write it as 90s, 10m, 2h or 1h30m");
    let mut total = 0_u64;
    let mut rest = text;
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        if digits == 0 {
            return Err(wants());
        }
        let number: u64 = rest[..digits].parse().map_err(|_| wants())?;
        rest = rest[digits..].trim_start();
        let unit = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let per: u64 = match rest[..unit].to_ascii_lowercase().as_str() {
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            _ => return Err(wants()),
        };
        total = number.checked_mul(per).and_then(|seconds| total.checked_add(seconds)).ok_or_else(wants)?;
        rest = rest[unit..].trim_start();
    }
    if total == 0 {
        return Err(format!("{text:?} is not a time before now: write it as 90s, 10m, 2h or 1h30m"));
    }
    Ok(total.min(u64::from(u32::MAX)))
}

/// The folder of the tapes: one folder for each pane, under the data folder.
pub fn root(dir: &Path) -> PathBuf {
    dir.join("tape")
}

pub fn folder(dir: &Path, pane: u32) -> PathBuf {
    root(dir).join(pane.to_string())
}

fn segment_path(folder: &Path, seq: u64) -> PathBuf {
    folder.join(format!("{seq:010}.tape"))
}

/// The tapes of a server that ended, or of one that is beginning: no pane outlives the server, so no tape does.
pub fn sweep(dir: &Path) {
    let _ = std::fs::remove_dir_all(root(dir));
}

/// A segment as a file's bytes: packed when that is smaller, and as it is when it is not.
fn pack(start_ms: u64, raw: &[u8]) -> Vec<u8> {
    let packed = compress_to_vec(raw, CompressionLevel::Fastest);
    let (kind, body) = if packed.len() < raw.len() { (1_u8, packed.as_slice()) } else { (0_u8, raw) };
    let mut file = Vec::with_capacity(HEADER + body.len());
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&start_ms.to_le_bytes());
    file.extend_from_slice(&u32::try_from(raw.len()).unwrap_or(u32::MAX).to_le_bytes());
    file.push(kind);
    file.extend_from_slice(body);
    file
}

/// What `pack` made, or nothing when the bytes are not that (a file that was cut, changed, or put there by someone else).
fn unpack(file: &[u8]) -> Option<(u64, Vec<u8>)> {
    if file.len() < HEADER || &file[..8] != MAGIC {
        return None;
    }
    let start_ms = u64::from_le_bytes(file[8..16].try_into().ok()?);
    let length = usize::try_from(u32::from_le_bytes(file[16..20].try_into().ok()?)).ok()?;
    if length > MOST_RAW {
        return None;
    }
    let body = &file[HEADER..];
    let raw = match file[20] {
        0 => body.to_vec(),
        1 => {
            let decoder = StreamingDecoder::new_with_max_window_size(body, MOST_WINDOW).ok()?;
            let mut raw = Vec::with_capacity(length);
            decoder.take(length as u64 + 1).read_to_end(&mut raw).ok()?;
            raw
        }
        _ => return None,
    };
    (raw.len() == length).then_some((start_ms, raw))
}

/// Puts a segment on the disk, for the owner alone, whole or not at all; the size of the file.
pub fn write(folder: &Path, piece: &Piece) -> std::io::Result<u64> {
    let file = pack(piece.start_ms, &piece.raw);
    crate::atomic_file::write_quick(&segment_path(folder, piece.seq), &file, crate::atomic_file::PRIVATE)?;
    Ok(file.len() as u64)
}

fn read(path: &Path) -> Option<(u64, Vec<u8>)> {
    if std::fs::metadata(path).ok()?.len() > (MOST_RAW + HEADER) as u64 {
        return None;
    }
    unpack(&std::fs::read(path).ok()?)
}

/// One pass of the saving thread over one pane's tape. `with` gives it the tape: the pane's lock is taken for each call and is never held
/// across the disk.
pub fn pass(now_ms: u64, mut with: impl FnMut(&mut dyn FnMut(&mut Tape))) {
    for _ in 0..8 {
        let mut work = None;
        with(&mut |tape| work = tape.work(now_ms));
        let Some(work) = work else { return };
        for piece in &work.write {
            let wrote = write(&work.folder, piece).ok();
            let mut wanted = false;
            with(&mut |tape| wanted = tape.wrote(piece.seq, wrote));
            if wrote.is_some() && !wanted {
                let _ = std::fs::remove_file(segment_path(&work.folder, piece.seq));
                let _ = std::fs::remove_dir(&work.folder);
            }
        }
        if work.clear {
            let _ = std::fs::remove_dir(&work.folder);
        }
        if work.write.is_empty() {
            return;
        }
    }
}

/// A picture of the screen to begin a segment with. Nothing when the terminal is in a state that a picture does not carry and the next
/// byte depends on: it holds bytes that it has not acted on (a synchronised update), the cursor waits at the end of a row for the next
/// letter to wrap, or a character set other than the plain one is in use. The segment begins a little later.
pub fn keyframe<L: EventListener>(term: &mut Term<L>, parser: &Processor<StdSyncHandler>) -> Option<Vec<u8>> {
    let cursor = &term.grid().cursor;
    let plain = [CharsetIndex::G0, CharsetIndex::G1, CharsetIndex::G2, CharsetIndex::G3]
        .into_iter()
        .all(|index| cursor.charsets[index] == StandardCharset::Ascii);
    let at_rest = parser.sync_bytes_count() == 0 && !cursor.input_needs_wrap && plain;
    at_rest.then(|| crate::snapshot::screen_snapshot(term))
}

struct Dims(usize, usize);

impl Dims {
    fn of(cols: u64, rows: u64) -> Dims {
        Dims(cols.clamp(2, u64::from(MOST_COLS)) as usize, rows.clamp(1, u64::from(MOST_ROWS)) as usize)
    }
}

impl Dimensions for Dims {
    fn total_lines(&self) -> usize {
        self.1
    }

    fn screen_lines(&self) -> usize {
        self.1
    }

    fn columns(&self) -> usize {
        self.0
    }
}

/// The terminal of a segment that began at `start_ms` as it stood at `at_ms`: the keyframe is drawn on a terminal of its own and the records
/// that came by `at_ms` are fed to it the way the server feeds a pane. Nothing when the records are damaged.
fn term_at(raw: &[u8], start_ms: u64, at_ms: u64) -> Option<Term<VoidListener>> {
    let mut at = 0;
    if *raw.first()? != KEY {
        return None;
    }
    at += 1;
    let cols = take(raw, &mut at)?;
    let rows = take(raw, &mut at)?;
    let length = usize::try_from(take(raw, &mut at)?).ok()?;
    let screen = raw.get(at..at.checked_add(length)?)?;
    at += length;
    let mut term = Term::new(crate::osc::emulator(0, Osc52::CopyPaste), &Dims::of(cols, rows), VoidListener);
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut taps = crate::osc::Taps::default();
    crate::osc::advance(&mut parser, &mut term, &mut taps, None, screen);
    let mut now_ms = start_ms;
    while at < raw.len() {
        let tag = raw[at];
        at += 1;
        now_ms = now_ms.saturating_add(take(raw, &mut at)?);
        match tag {
            OUT => {
                let length = usize::try_from(take(raw, &mut at)?).ok()?;
                let bytes = raw.get(at..at.checked_add(length)?)?;
                at += length;
                if now_ms > at_ms {
                    break;
                }
                crate::osc::advance(&mut parser, &mut term, &mut taps, None, bytes);
            }
            SIZE => {
                let cols = take(raw, &mut at)?;
                let rows = take(raw, &mut at)?;
                if now_ms > at_ms {
                    break;
                }
                term.resize(Dims::of(cols, rows));
            }
            _ => return None,
        }
    }
    // A synchronised update that is still held when the time comes is not drawn, as the pane did not draw it then.
    Some(term)
}

/// The screen at `at_ms` of a segment that began at `start_ms`, as text. A tab that a program printed is a blank in it, wherever the segment began: a
/// picture of the screen paints the mark of a tab as a blank, so the text must not tell the two apart.
pub fn screen_at(raw: &[u8], start_ms: u64, at_ms: u64) -> Option<String> {
    let term = term_at(raw, start_ms, at_ms)?;
    Some(crate::snapshot::text(&term, 0).replace('\t', " "))
}

/// The screen at `at_ms` of a segment that began at `start_ms`, as a picture that a window draws again (`snapshot::screen_snapshot`), with the size the screen had then.
pub fn picture_at(raw: &[u8], start_ms: u64, at_ms: u64) -> Option<Picture> {
    let mut term = term_at(raw, start_ms, at_ms)?;
    let (cols, rows) = (term.columns(), term.screen_lines());
    let screen = crate::snapshot::screen_snapshot(&mut term);
    Some(Picture { cols: u16::try_from(cols).ok()?, rows: u16::try_from(rows).ok()?, screen })
}

#[cfg(test)]
#[path = "pane_tape_tests.rs"]
mod tests;
