//! The record of what stands over the Thread coming and going (a reader sees the card of the message that sticks to the top, and the end of the answer, blink while the page is scrolled or a fold
//! is opened). A window of the tests does not order its frames as a real one does, so what a real window does with them is told by this file: when the card that sticks to
//! the top of the list, the `Commit` chip over the field, or the card at the end of an answer is on show, is gone, and is on show again within `WITHIN` frames, ONE line is added to
//! `pin-flips.jsonl` in Cursio's data folder, and the newest `KEPT` lines stay. So is a card that gives its place to the card of another message and takes it back within `WITHIN` frames
//! while the list goes on the way it was going (`swap`): the card of the wrong message stood for those frames.
//!
//! ```text
//! {"ms":1731544800123,"element":"card","gone":2,"cause":"rule","below":812.5,"viewport":618.0,"content":4200.0,"width":860.0,"high":58.0}
//! ```
//!
//! `ms` is the time of the clock of this computer, `element` is which of the three (`card`, `chip`, `end`) and `gone` how many frames it was away. `cause` says which of the numbers round
//! it moved between the last frame that it was on show and the frame that it came back in: the width of the Thread (`width`, the side panel's glide), the height of the list's box (`viewport`),
//! how tall its rows are (`content`, a row that was measured or a fold that opened), a hand of the reader on the list (`hand`: a flick that went back is the reader's), the list's own place with
//! no hand (`scroll`: a glide or a jump of the window's), and `rule` when none of them moved and the thing came and went by what was asked of it alone, which is the blink. The numbers are
//! those of the frame that it came back in: `below` is how many points of rows are below the box of the list, `viewport` and `content` as in `pill-flips.jsonl`, `width` how wide the Thread is and
//! `high` how tall the thing is where it is known (0 where it is not).
//!
//! No word of the conversation and no path goes into a line: numbers and words of a short list.

use crate::{atomic_file, config};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::path::{Path, PathBuf};

/// How many lines the file keeps: the newest.
pub(super) const KEPT: usize = 200;

/// A thing that is gone for this many frames or fewer and then back is a blink; one that is gone for longer was put away.
pub(super) const WITHIN: u64 = 4;

/// How long after a hand of the reader moved the list a move of it is the reader's, in milliseconds.
pub(super) const HAND_MS: u128 = 250;

/// Where the lines are kept.
pub(super) fn path() -> PathBuf {
    config::data_dir().join("pin-flips.jsonl")
}

/// Which of the three things that stand over the Thread came and went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Element {
    /// The card of the message that sticks to the top of the list.
    Card,
    /// The chip over the field that stands in for the card at the end of the answer.
    Chip,
    /// The card at the end of the answer.
    End,
}

/// What moved round the thing between the frame it was last on show in and the frame it came back in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Cause {
    Width,
    Viewport,
    Content,
    Hand,
    Scroll,
    Rule,
    /// The card of another message stood between two frames of this one, with no turn of the list's way and no change of its box or its rows.
    Swap,
}

/// What the list and the Thread were in one frame, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Numbers {
    pub(super) below: f32,
    pub(super) viewport: f32,
    pub(super) content: f32,
    pub(super) width: f32,
    pub(super) high: f32,
    /// A hand of the reader moved the list a moment ago (`HAND_MS`).
    pub(super) hand: bool,
}

/// Which of the numbers round a thing moved from the frame that it was last on show in (`before`) to the frame that it is back in (`now`). The width of the Thread comes first, for a width that
/// moves is what every height depends on; a hand comes before the list's place, which is the hand's own when one was near.
pub(super) fn cause_of(before: Numbers, now: Numbers) -> Cause {
    let moved = |a: f32, b: f32| (a - b).abs() > 0.5;
    if moved(before.width, now.width) {
        Cause::Width
    } else if moved(before.viewport, now.viewport) {
        Cause::Viewport
    } else if moved(before.content, now.content) {
        Cause::Content
    } else if before.hand || now.hand {
        Cause::Hand
    } else if moved(before.below, now.below) {
        Cause::Scroll
    } else {
        Cause::Rule
    }
}

/// One blink, as a line of the file (the fields are written in this order).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Blink {
    /// When, in milliseconds since 1970 (`switch_timeline::unix_ms`).
    pub(super) ms: u64,
    pub(super) element: Element,
    /// How many frames it was gone.
    pub(super) gone: u64,
    pub(super) cause: Cause,
    /// How many points of rows are below the box of the list in the frame it came back in (to a tenth).
    pub(super) below: f32,
    pub(super) viewport: f32,
    pub(super) content: f32,
    pub(super) width: f32,
    pub(super) high: f32,
}

/// What the recorder keeps of one thing between frames.
#[derive(Default)]
pub(super) struct Watch {
    on: Cell<Option<bool>>,
    /// How many frames in a row it has been gone (0 while it is on show).
    gone: Cell<u64>,
    /// It has been on show before the gap that it is in: a thing that was never there has not blinked.
    had: Cell<bool>,
    /// Which one stood in the last frame that it was on show in: the card of the message that stuck then. The card of another message that takes its place is a hand-over, which a list that is
    /// scrolled makes at every message, and no blink.
    key: Cell<Option<usize>>,
    /// What the frame that it was last on show in looked like.
    before: Cell<Option<Numbers>>,
    /// How many frames in a row the one that is on show has stood.
    run: Cell<u64>,
    /// The one that stood before the one that stands now, and what the frame that it was last on show in looked like: what a card that comes back after another's is told from a first one by.
    prev: Cell<Option<(usize, Numbers)>>,
}

impl Watch {
    /// The frame says which one of the thing is on show (the item of the message whose card it is; any number for what there is one of), or none. When the same one is on show again after
    /// `WITHIN` frames or fewer of being gone, having been on show before, the answer is how many frames it was away and what moved; in every other frame there is none.
    pub(super) fn frame(&self, key: Option<usize>, now: Numbers) -> Option<(u64, Cause)> {
        let on = key.is_some();
        let was = self.on.replace(Some(on));
        if !on {
            self.gone.set(if was == Some(false) { self.gone.get().saturating_add(1) } else { 1 });
            return None;
        }
        let gone = self.gone.replace(0);
        let before = self.before.replace(Some(now));
        let last = self.key.replace(key);
        let same = last == key;
        let blinked = was == Some(false) && self.had.get() && same && (1..=WITHIN).contains(&gone);
        self.had.set(true);
        if blinked {
            return Some((gone, cause_of(before.unwrap_or(now), now)));
        }
        if same {
            self.run.set(self.run.get().saturating_add(1));
            return None;
        }
        self.hand_over(key, last, before, now)
    }

    /// The card of one message gave its place to the card of another in this frame: whether it is a card that is back after another's stood for `WITHIN` frames or fewer, which is a blink
    /// where the list went on the way it was going and nothing round it moved (a list that was turned back by a hand is the reader's), and none for a hand-over to a message that had not stood
    /// before, which a list that is scrolled makes at every message.
    fn hand_over(&self, key: Option<usize>, last: Option<usize>, before: Option<Numbers>, now: Numbers) -> Option<(u64, Cause)> {
        let stood = self.run.replace(1);
        let swapped = match (self.prev.get(), before) {
            (Some((then, then_at)), Some(was_at)) if Some(then) == key && stood <= WITHIN => {
                let steady = matches!(cause_of(then_at, now), Cause::Hand | Cause::Scroll | Cause::Rule);
                let on_its_way = (was_at.below - then_at.below) * (now.below - was_at.below) >= 0.0;
                (steady && on_its_way).then_some((stood, Cause::Swap))
            }
            _ => None,
        };
        self.prev.set(last.zip(before));
        swapped
    }
}

/// The three of them.
#[derive(Default)]
pub(super) struct Watches {
    card: Watch,
    chip: Watch,
    end: Watch,
}

impl Watches {
    pub(super) fn of(&self, element: Element) -> &Watch {
        match element {
            Element::Card => &self.card,
            Element::Chip => &self.chip,
            Element::End => &self.end,
        }
    }
}

/// The line of `blink` is added to the file at `file`, which keeps the newest `KEPT`: the whole file is made again beside itself and takes the place of the old one
/// (`atomic_file::write_quick`, which does not wait for the disk, for this is asked on the window's own thread), so a window that is closed in the middle of it
/// leaves the file as it was. A line that was in the file stays as it is, and a file that is not there is made.
pub(super) fn keep_in(file: &Path, blink: &Blink) -> std::io::Result<()> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let new = serde_json::to_string(blink).map_err(std::io::Error::other)?;
    let mut lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    lines.push(&new);
    let from = lines.len().saturating_sub(KEPT);
    let mut out = lines[from..].join("\n");
    out.push('\n');
    atomic_file::write_quick(file, out.as_bytes(), atomic_file::PRIVATE)
}

/// The same in Cursio's data folder. A record of what the window did must never stop the window: a line that cannot be written is let go.
pub(super) fn keep(blink: &Blink) {
    let _ = keep_in(&path(), blink);
}

impl super::ChatView {
    /// What the list and the Thread are in this frame, for the record of what stands over them.
    fn pin_numbers(&self, high: f32, cx: &gpui_kit::App) -> Numbers {
        let list = self.list.read(cx);
        let (viewport, content) = list.extent();
        let hand = list.hand().1.is_some_and(|at| crate::widgets::now().saturating_duration_since(at).as_millis() < HAND_MS);
        Numbers { below: list.below(), viewport, content, width: self.rest.marks.pane_span().map_or(0.0, |(left, right)| right - left), high, hand }
    }

    /// The frame has drawn `element` or has not (`key`: which one of it, the item of the message whose card it is, and none where it was not drawn): a blink is a line of the record of what stands over
    /// the Thread. `high` is how tall the thing is where that is known.
    pub(super) fn watch_pin(&self, element: Element, key: Option<usize>, high: f32, cx: &gpui_kit::App) {
        let now = self.pin_numbers(high, cx);
        if let Some((gone, cause)) = self.rest.latest.pins.of(element).frame(key, now) {
            let tenth = |points: f32| (points * 10.0).round() / 10.0;
            keep(&Blink {
                ms: crate::switch_timeline::unix_ms(),
                element,
                gone,
                cause,
                below: tenth(now.below),
                viewport: tenth(now.viewport),
                content: tenth(now.content),
                width: tenth(now.width),
                high: tenth(now.high),
            });
        }
    }
}
