//! Which messages the ticks of the strip stand for when a Thread has more of them than the strip has room for. The strip draws one tick for each message of a stretch of at most `MOST`
//! of them, the window, and never a sample spread over all of them: a tick that stood for one message in thirty could not be said to be any of them, and a person who wanted the message beside
//! it had no way to it. The window moves along the messages, and this file is how:
//!
//! - It follows the message that is read, as little as it can: it stands still while the person reads through the middle of it, and goes on a tick at a time when he comes within `AHEAD`
//!   ticks of an end that has more messages beyond it, so that the way ahead is always in sight. A message that is far from it (a jump, the End key) is put in the middle of it.
//! - It does not move by itself under a pointer that rests on the strip: a tick that moved under the pointer would be a card that changed under it. The wheel moves it, a tick for each
//!   `PITCH` points of it, and the keys move it as they move the marked message.
//!
//! It is the way Cursor's strip goes (the window of its minimap: the message that is read in the middle of it, the start never before the first message nor so late that a tick has no message,
//! and as little moved as shows the message that was gone to). No drawing is here, only the numbers; `tests/history_window.rs` holds them.

use super::ticks::PITCH;
use gpui_kit::{Pixels, ScrollDelta};

/// How many ticks of the way ahead the window keeps in sight of the message that is followed, at an end that has more messages beyond it.
pub(in crate::chat_ui) const AHEAD: usize = 6;

/// How many ticks the window has for `count` messages in a room that holds `fit` of them: one for each message while they all fit, and `fit` of them when they do not.
pub(in crate::chat_ui) fn size(count: usize, fit: usize) -> usize {
    count.min(fit)
}

/// Where a window of `size` ticks begins over `count` messages when the message `anchor` is put in the middle of it: never before the first message, and never so late that a tick has no message.
pub(in crate::chat_ui) fn centred(count: usize, anchor: usize, size: usize) -> usize {
    anchor.saturating_sub(size / 2).min(count.saturating_sub(size))
}

/// Where the window that began at `start` begins when it follows the message `anchor`: where it was while the message is `AHEAD` ticks in from an end that has more beyond it, moved so far
/// and no farther that it is where it is not, and put in the middle of the window when it is a whole window or more away (a jump goes there, a walk does not).
pub(in crate::chat_ui) fn follow(start: usize, size: usize, count: usize, anchor: usize) -> usize {
    let Some(last) = count.checked_sub(1) else { return 0 };
    let latest = count.saturating_sub(size);
    let (start, anchor) = (start.min(latest), anchor.min(last));
    if anchor.saturating_add(size) < start || anchor >= start.saturating_add(size.saturating_mul(2)) {
        return centred(count, anchor, size);
    }
    // A window cannot keep more ticks of the way ahead than it can hold on both sides of the message.
    let ahead = AHEAD.min(size.saturating_sub(1) / 2);
    let (first, farthest) = (anchor.saturating_sub(ahead), anchor.saturating_add(ahead).min(last));
    let start = if first < start {
        first
    } else if farthest >= start.saturating_add(size) {
        farthest + 1 - size
    } else {
        start
    };
    start.min(latest)
}

/// How much of its length a tick keeps: at an end of the window that has more messages beyond it, the outermost tick is the shortest and the one in from it a little shorter than the rest,
/// so that the strip looks cut there and says that it goes on; a strip that has every message has no such end. The length is the one thing a tick can give up and still be read (its ink is kept
/// above the floor of what can be seen), and the ticks that the pointer is near grow from it as they do anywhere.
pub(in crate::chat_ui) fn reach(tick: usize, size: usize, start: usize, count: usize) -> f32 {
    let kept = |from_end: usize| match from_end {
        0 => CUT.0,
        1 => CUT.1,
        _ => 1.0,
    };
    let before = if start > 0 { kept(tick) } else { 1.0 };
    let after = if start.saturating_add(size) < count { kept(size.saturating_sub(1).saturating_sub(tick)) } else { 1.0 };
    before.min(after)
}

/// What the outermost tick and the one in from it keep of their length at a cut end.
const CUT: (f32, f32) = (0.5, 0.75);

/// Where the window that began at `start` begins after the wheel moved it `ticks` ticks along the messages (a negative number is towards the first), never out of them.
pub(in crate::chat_ui) fn moved(start: usize, size: usize, count: usize, ticks: isize) -> usize {
    start.saturating_add_signed(ticks).min(count.saturating_sub(size))
}

/// How many whole ticks a turn of the wheel of `by` points makes with what was left of the turns before it (`rest`), and what is left: a trackpad sends many small turns and no one of them is a
/// tick by itself, a mouse sends few big ones. A positive `by` is towards the later messages. A number that is not a number is no turn.
pub(in crate::chat_ui) fn wheel_ticks(rest: f32, by: f32) -> (isize, f32) {
    if !by.is_finite() || !rest.is_finite() {
        return (0, 0.0);
    }
    let all = rest + by;
    let ticks = (all / PITCH).trunc();
    let left = all - ticks * PITCH;
    (ticks as isize, if left.is_finite() { left } else { 0.0 })
}

/// How far a turn of the wheel goes along the strip, in the points that `wheel_ticks` counts (positive is towards the later messages): a trackpad's points as they are, and the lines of a
/// mouse wheel at `line` points each, so that a notch of three lines is a few ticks. A wheel that the system is set to turn one screen at a time (`wheel::screens`) says four billion lines for
/// a notch, which are all the ticks that there are; its notch is the ticks that the strip shows, `size` of them, `PITCH` points to each, and a part of a notch of a finer wheel is a part of that.
pub(in crate::chat_ui) fn wheel_points(delta: ScrollDelta, line: Pixels, size: usize) -> f32 {
    match crate::wheel::screens(delta) {
        Some(screens) => -screens * size.max(1) as f32 * PITCH,
        None => -f32::from(delta.pixel_delta(line).y),
    }
}
