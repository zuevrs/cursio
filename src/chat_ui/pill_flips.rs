//! The record of the way back to the latest coming and going (`fix392`, the owner's A794: "when the agent works, a blue Latest button flickers over the
//! field"). A window of the tests never draws the pill the way a real one orders its frames, so the flash cannot be seen there, and what a real window does
//! with it is told by this file: every time the word that the kit is told (`ChatView::pill_in_this_frame`, from the numbers of the list: `latest::pill`) is not the
//! word it was told in the frame before, ONE line is added to `pill-flips.jsonl` in Cursio's data folder, and the newest `KEPT` lines stay:
//!
//! ```text
//! {"ms":1731544800123,"raw":true,"frames":212,"offered":true,"owns_end":true,"end_known":false,"viewport":618.0,"content":2400.5,"following":false,"distance":96.3,"hand_ms":40}
//! {"ms":1731544800139,"raw":false,"frames":1,"offered":false,"owns_end":true,"end_known":true,"viewport":618.0,"content":2400.5,"following":true,"distance":0.0,"hand_ms":912}
//! ```
//!
//! `ms` is the time of the clock of this computer, `offered` the word now (the line before it held the other one) and `frames` how many frames the other word held.
//! `raw` is what the numbers alone say in this frame (the list does not follow its end and its end is further below its box than `RETAKE` points), which is the word.
//! `owns_end` is false in every line that is written now: it said whether the room under a message that was sent to the top of the list was kept, and the field stays so that older
//! lines and what reads them keep their shape. `end_known` says whether the end of what was said last was drawn in the frame before (a row that came was not): the pill is not
//! asked of it, and the line keeps it so that a word that flips with it can be seen to be no longer the pill's. `viewport` is how tall the box of the list was laid out in points, `content` how tall its rows are (the box's height
//! where they fit in it) and `following` whether the list follows its end (fix399, the owner's A817: a viewport that is shorter for a few frames is read off two lines,
//! and whether a hand or the window took the list from its end is read off `following`; lines written before it have none of the three, and read back as 0 and false).
//! `distance` is how many points of rows are below the box (to a tenth: the number that the way back is asked of, against `RETAKE`) and `hand_ms` how many milliseconds ago
//! a hand of the reader last moved the list (a wheel, the scroll bar, a key, a glide), or -1 when none has since the Thread opened: a flip that comes within a few
//! milliseconds of a hand is the reader's, and one with no hand near it is the window's. A line written before these two has neither, and reads back as 0 and -1.
//! A way back that is mended shows as a reader's scroll that has ONE line in which `offered` flips to true, in the frame that has his move, and one in which it flips
//! back when he is at the end; lines in which the word flips back and forth in a few frames where `viewport` and `content` are those of the line before are the blink,
//! and then the cause is in the numbers that were asked.
//!
//! No word of the conversation and no path goes into a line: numbers and five answers of yes or no.

use crate::{atomic_file, config};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::path::{Path, PathBuf};

/// How many lines the file keeps: the newest.
pub(super) const KEPT: usize = 400;

/// Where the lines are kept.
pub(super) fn path() -> PathBuf {
    config::data_dir().join("pill-flips.jsonl")
}

/// What a line that was written before `hand_ms` says of the hand: none.
fn no_hand() -> i64 {
    -1
}

/// One flip of the word that the kit is told, as a line of the file (the fields are written in this order).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Flip {
    /// When, in milliseconds since 1970 (`switch_timeline::unix_ms`).
    pub(super) ms: u64,
    /// What the numbers of the list say in this frame: the list does not follow its end and the end is further below its box than `RETAKE` points.
    pub(super) raw: bool,
    /// How many frames in a row the other word held, up to this one.
    pub(super) frames: u64,
    /// What the kit was told in this frame (`jump_button`): the word that flipped.
    pub(super) offered: bool,
    /// Always false now (see the top of the file): lines written before a message that was sent stopped being kept at the top of the list say whether a page owned the end.
    pub(super) owns_end: bool,
    /// The end of what was said last was drawn in the frame before (`Spans::end_of` knew it). The pill is not asked of it.
    pub(super) end_known: bool,
    /// How tall the box of the list was laid out, in points (to a tenth).
    #[serde(default)]
    pub(super) viewport: f32,
    /// How tall the rows of the list are, in points (to a tenth), or the height of the box where they fit in it.
    #[serde(default)]
    pub(super) content: f32,
    /// The list follows its end in this frame: false once a hand took it from there, or a page left it where it stands.
    #[serde(default)]
    pub(super) following: bool,
    /// How many points of rows are below the box of the list in this frame (to a tenth): the number that the way back is asked of. A line written before it reads as 0.
    #[serde(default)]
    pub(super) distance: f32,
    /// How many milliseconds ago a hand of the reader last moved the list, or -1 when none has since the Thread opened. A line written before it reads as -1.
    #[serde(default = "no_hand")]
    pub(super) hand_ms: i64,
}

/// What the recorder keeps between frames: the word of the frame before, and for how many frames in a row it has been the word.
#[derive(Default)]
pub(super) struct Watch {
    word: Cell<Option<bool>>,
    frames: Cell<u64>,
}

impl Watch {
    /// The frame says `word`. When it is not what the frame before said, the answer is how many frames the other word held; in every other frame, and in the first,
    /// which has no word before it, there is none.
    pub(super) fn frame(&self, word: bool) -> Option<u64> {
        match self.word.replace(Some(word)) {
            None => {
                self.frames.set(1);
                None
            }
            Some(was) if was == word => {
                self.frames.set(self.frames.get().saturating_add(1));
                None
            }
            Some(_) => Some(self.frames.replace(1)),
        }
    }
}

/// The line of `flip` is added to the file at `file`, which keeps the newest `KEPT`: the whole file is made again beside itself and takes the place of the old one
/// (`atomic_file::write_quick`, which does not wait for the disk, for this is asked on the window's own thread), so a window that is closed in the middle of it
/// leaves the file as it was. A line that was in the file stays as it is, and a file that is not there is made.
pub(super) fn keep_in(file: &Path, flip: &Flip) -> std::io::Result<()> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let new = serde_json::to_string(flip).map_err(std::io::Error::other)?;
    let mut lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    lines.push(&new);
    let from = lines.len().saturating_sub(KEPT);
    let mut out = lines[from..].join("\n");
    out.push('\n');
    atomic_file::write_quick(file, out.as_bytes(), atomic_file::PRIVATE)
}

/// The same in Cursio's data folder. A record of what the window did must never stop the window: a line that cannot be written is let go.
pub(super) fn keep(flip: &Flip) {
    let _ = keep_in(&path(), flip);
}
