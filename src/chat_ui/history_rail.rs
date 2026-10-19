//! The strip at the side of a Thread: a short stack of faint dashes at the pane's right edge, one for each message the person wrote. A
//! pointer on it brings a panel with the list of the messages in two tabs (what the person wrote, what the agent answered), and a press
//! on a dash or on a row takes the Thread there (`ChatView::reveal`). It is variant B of the study of 2026-10-19, drawn after bb.
//!
//! What the strip shows comes from the items of the log (`log.items`) and never from the rows that are drawn: the list is virtual and a
//! long Thread is built from its last items only (`chat_msgs::FIRST`), so the dashes of a Thread of 500 are all there, and a press on
//! one of the older ones builds the earlier rows first (`reveal` does). This file has two layers: the plain rules (no drawing: what
//! counts as a message, where the person is, when the strip hides, what a row says), which the unit tests of
//! `tests/history_rail.rs` hold, and the strip's own view.

use super::*;

// ---- the numbers -------------------------------------------------------------------------------------------------------------------

/// The kit's scrollbar track: 16 points at the pane's right edge (`gpui-base-0.7.3/src/scrollbar.rs`: `WIDTH = 4 * 2 + 8`); in it is the
/// thumb, 6 points wide (8 while it is pointed at), 4 points in from the edge. The strip ends where the track begins.
pub(super) const TRACK: f32 = 16.0;
/// The one named frame of the strip: a press anywhere on it goes to the nearest dash, so the 24-point rule of controls holds for it.
pub(super) const FRAME: f32 = 28.0;
/// A few points of air between the frame and the column of the Thread.
pub(super) const AIR: f32 = 4.0;
/// How many messages there must be for the strip to be of any use.
pub(super) const LEAST: usize = 3;
/// How many dashes the stack has at most: more messages are thinned (`thinned`).
pub(super) const MOST: usize = 20;
/// How close to the end of the list the person is, in points, for the strip to say that the person is at the last message.
pub(super) const BOTTOM: f32 = 25.0;
/// How far under the point where `reveal` lands a row a message must begin, in points, to be the one that is read: a row that has
/// landed is a few tenths of a point off its place, and the message after it is a row and an answer further down.
pub(super) const SLACK: f32 = 4.0;

/// The narrowest pane that shows the strip: the column of the Thread and, on each side of it, the scroll bar's track, the frame and some
/// air (780 + 2 x (16 + 28 + 4) = 876). A pane that is narrower has no free edge, and the strip would stand over the words.
pub(super) fn hides_below() -> f32 {
    COLUMN + 2.0 * (TRACK + FRAME + AIR)
}

// ---- what counts ------------------------------------------------------------------------------------------------------------------

/// The items that are messages of the person: the queued ones wait in a strip over the field and are not in the list yet.
pub(super) fn marks_of(items: &[Item]) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(ix, _)| ix).collect()
}

/// The items that are answers of the agent: what it said, with words in it (what it did, thought or asked is not a message).
pub(super) fn answers_of(items: &[Item]) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Said(text) if !text.trim().is_empty())).map(|(ix, _)| ix).collect()
}

/// Whether the message at the item `ix` is older than what the Thread has built (`from` is the first item it built): it has no row, it is
/// above every row there is, and a press on it widens the built part before it goes there.
pub(super) fn older_than_cut(ix: usize, from: usize) -> bool {
    ix < from
}

/// At most `most` of the `n` dashes, evenly spread, with the first, the last and the active one always among them.
pub(super) fn thinned(n: usize, active: usize, most: usize) -> Vec<usize> {
    if n <= most || most < 3 {
        return (0..n).collect();
    }
    let mut keep: Vec<usize> = (0..most).map(|i| (i * (n - 1) + (most - 1) / 2) / (most - 1)).collect();
    keep.dedup();
    if !keep.contains(&active) {
        // The nearest of the middle ones gives way: the first and the last never do.
        let last = keep.len() - 1;
        let at = (1..last).min_by_key(|&i| keep[i].abs_diff(active)).unwrap_or(1);
        keep[at] = active;
        keep.sort_unstable();
        keep.dedup();
    }
    keep
}

// ---- where the person is ----------------------------------------------------------------------------------------------------------

/// Where the rows of the list were drawn the last time: each as its item and the heights it reaches from and to (`cursor::Spans`).
pub(super) type Rows = [(usize, f32, f32)];

/// Whether the person is at the end of the list: it is not scrolled up (it follows the end, or all of it fits), or what ends the
/// conversation is no more than `BOTTOM` points under the bottom of the list (`distance`, from `Spans::end_of`: none where the last row
/// was not drawn, which is when it is further away than that).
pub(super) fn at_end(scrolled_up: bool, distance: Option<f32>) -> bool {
    !scrolled_up || distance.is_some_and(|below| below <= BOTTOM)
}

/// Which of `marks` (items, in order) the person is at: the last one that begins at or above `line` (a height in the window, a little
/// under where `reveal` lands a row), and the last of them when the list is at its end. A message that is older than the cut has no row
/// and is above all that are drawn, and so is one that is before the first row that was drawn. Where the first message is under the line
/// (the top of the Thread) the person is at the first. `None` where there is no message.
pub(super) fn reading_at(marks: &[usize], from: usize, rows: &Rows, line: f32, at_end: bool) -> Option<usize> {
    let last = marks.len().checked_sub(1)?;
    // Nothing drawn yet, or the end in sight: the person is where a Thread is read as it grows.
    let Some(&(first_drawn, ..)) = rows.first().filter(|_| !at_end) else { return Some(last) };
    let above = |ix: usize| {
        older_than_cut(ix, from) || ix < first_drawn || rows.iter().find(|(at, ..)| *at == ix).is_some_and(|(_, top, _)| *top <= line)
    };
    Some(marks.partition_point(|&ix| above(ix)).saturating_sub(1))
}

/// Whether the whole Thread is in view: the list is at its end, nothing is left out before the built part, and no row that was drawn
/// begins above the top of the list (the rows round the screen are built too, so one that does not is the first row of the Thread).
pub(super) fn fits_on_screen(scrolled_up: bool, from: usize, rows: &Rows, top: f32) -> bool {
    !scrolled_up && from == 0 && !rows.is_empty() && rows.iter().all(|(_, row_top, _)| *row_top >= top - 0.5)
}

// ---- when it hides ----------------------------------------------------------------------------------------------------------------

/// Why the strip is not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hidden {
    /// Fewer than `LEAST` messages, which is what a pane that holds no Thread (a Terminal) has.
    Few,
    /// The pane's width is not known yet: the strip is drawn from the second frame on, so that a pane that is too narrow for it never
    /// shows it for one.
    Unmeasured,
    /// A pane narrower than `hides_below()`.
    Narrow,
    /// The whole Thread is in view: there is nothing to move through.
    Fits,
}

/// Why the strip is not drawn for a Thread of `messages` messages in a pane `width` points wide (`None`: not measured yet), the whole of
/// which is in view where `fits`; `None` where it is drawn.
pub(super) fn hidden_for(messages: usize, width: Option<f32>, fits: bool) -> Option<Hidden> {
    if messages < LEAST {
        return Some(Hidden::Few);
    }
    match width {
        None => Some(Hidden::Unmeasured),
        Some(width) if width < hides_below() => Some(Hidden::Narrow),
        Some(_) if fits => Some(Hidden::Fits),
        Some(_) => None,
    }
}

// ---- what a row says ---------------------------------------------------------------------------------------------------------------

/// The most characters that a row keeps: it shows two lines of its message, and no row has room for more.
const WORDS: usize = 160;
/// How much of a long answer is read to find the words of its row: it can be tens of thousands of characters, and a row shows two lines.
const READ: usize = 1_000;

/// The first two lines of `text` that have words in them, run together on one line and cut to `WORDS` characters.
fn two_lines(text: &str) -> String {
    let mut out = String::new();
    let mut chars = 0;
    for word in text.lines().map(str::trim).filter(|line| !line.is_empty()).take(2).flat_map(str::split_whitespace) {
        if chars >= WORDS {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
            chars += 1;
        }
        out.push_str(word);
        chars += word.chars().count();
    }
    out.chars().take(WORDS).collect()
}

/// What the row of a message of the person says: its first two lines, or, for a message with no words, what went along with it (the
/// picture or the pictures, or how many files).
pub(super) fn your_words(text: &str, files: &[String]) -> String {
    let words = two_lines(text);
    if !words.is_empty() {
        return words;
    }
    let pictures = files.iter().filter(|file| is_picture(Path::new(file))).count();
    match (pictures, files.len()) {
        (_, 0) => "Empty message".to_string(),
        (1, 1) => "Image".to_string(),
        (many, all) if many == all => format!("{many} images"),
        (_, all) => cursor::prompt_words("", all),
    }
}

/// What the row of an answer of the agent says: its first two lines with the marks of the words taken off (a heading's mark, `**`, a
/// link's brackets) and a block of code's fence and the word after it (`rust`) cut, so that a row never says "```rust pub fn".
pub(super) fn answer_words(markdown: &str) -> String {
    let head: String = markdown.chars().take(READ).collect();
    let words = two_lines(&chat_msgs::plain_of(&head));
    if words.is_empty() { two_lines(&head) } else { words }
}
