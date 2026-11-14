//! The record of the way back to the latest coming and going (`fix392`, the owner's A794: "when the agent works, a blue Latest button flickers over the
//! field"). A window of the tests never draws the pill the way a real one orders its frames, so the flash cannot be seen there, and what a real window does
//! with it is told by this file: every time the word that `ChatView::pill_allowed` says (the raw word, before `Page::pill` waits a frame for it) is not the
//! word it said in the frame before, ONE line is added to `pill-flips.jsonl` in Cursio's data folder, and the newest `KEPT` lines stay:
//!
//! ```text
//! {"ms":1731544800123,"raw":true,"frames":212,"offered":false,"owns_end":true,"end_known":false,"viewport":618.0,"content":2400.5,"following":false}
//! {"ms":1731544800139,"raw":false,"frames":1,"offered":false,"owns_end":true,"end_known":true,"viewport":618.0,"content":2400.5,"following":false}
//! ```
//!
//! `ms` is the time of the clock of this computer, `raw` the word now (the line before it held the other one), `frames` how many frames the other word held,
//! `offered` what the kit was told in this frame (`jump_button`), `owns_end` whether a page owns the end of the list in this frame and `end_known` whether the
//! end of what was said last was drawn in the frame before (a row that came was not). `viewport` is how tall the box of the list was laid out in points, `content`
//! how tall its rows are (the box's height where they fit in it) and `following` whether the list follows its end (fix399, the owner's A817: a viewport that is
//! shorter for a few frames is read off two lines, and whether a hand or the window took the list from its end is read off `following`; lines written before it have
//! none of the three, and read back as 0 and false). A way back that is mended shows as lines in which `raw` is true for a stretch shorter than `page::SETTLE`, in
//! however many frames (the line that follows has `frames` of them, and its `ms` is later than that of the line before by the stretch), and `offered` is false; one
//! that is not shows such a stretch of `page::SETTLE` or more where `owns_end` is true, which is a way back that was offered (before `fix413_latest_pill_dock_frame`
//! it was `frames` of 2 or more), or lines that say nothing of what was drawn (then the cause is elsewhere).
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

/// One flip of the raw word of `pill_allowed`, as a line of the file (the fields are written in this order).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Flip {
    /// When, in milliseconds since 1970 (`switch_timeline::unix_ms`).
    pub(super) ms: u64,
    /// The word that `pill_allowed` says now: in the frame before it said the other.
    pub(super) raw: bool,
    /// How many frames in a row the other word held, up to this one.
    pub(super) frames: u64,
    /// What the kit was told in this frame, which `Page::pill` may have held back for a frame.
    pub(super) offered: bool,
    /// A page owns the end of the list in this frame (`Page::owns_the_end`): the one case in which the pill waits.
    pub(super) owns_end: bool,
    /// The end of what was said last was drawn in the frame before (`Spans::end_of` knew it).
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
}

/// What the recorder keeps between frames: the word of the frame before, and for how many frames in a row it has been the word.
#[derive(Default)]
pub(super) struct Watch {
    word: Cell<Option<bool>>,
    frames: Cell<u64>,
}

impl Watch {
    /// The frame says `raw`. When it is not what the frame before said, the answer is how many frames the other word held; in every other frame, and in the first,
    /// which has no word before it, there is none.
    pub(super) fn frame(&self, raw: bool) -> Option<u64> {
        match self.word.replace(Some(raw)) {
            None => {
                self.frames.set(1);
                None
            }
            Some(was) if was == raw => {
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
