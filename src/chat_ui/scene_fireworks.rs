//! A show of fireworks over a Thread's room.
//!
//! `/fireworks` sets one off, and one goes off by itself when the agent says the word "merged" (`Word`, whole and in any case, looked for in what it said in a turn that has just ended, as the original does with
//! each block of a reply) and when the pull request of a Task is merged (`on_merge_unseen`: the Board reads that where no room is in view, so the show waits for the first room that is drawn, and a merge that the
//! agent announced a moment before is not shown twice). `/fireworks auto off` ends both (`prefs`). A show is six bursts, one second after another, over seven seconds: each is a ring of eighteen spokes round a bright core that blooms, thins and is gone in a second and seven tenths. The
//! places, sizes and hues are the table of Anthropic's own fireworks (theme-examples, `hooks/fireworks.ts`, Apache-2.0), laid for a room 1600 wide and spread over the room that there is. One show goes at a time:
//! asking for another while one goes does nothing.
//!
//! The bursts are drawn over the background of every Thread whose room is shown and under its words, which stand in the list over every layer; a burst that falls where the words stand is drawn at a fifth of its
//! strength (the same feather as the veil of a scene, `scene_veil::strength_at`) so that nothing a show does is brighter behind the words than the room itself. Behind a conversation the words stand in the
//! whole height of the reading column; in the empty room they stand only in the block of the field in the middle, so a burst above or under that block is whole. A window that asked for less motion shows none
//! (`widgets::moves`): the command still answers and nothing is drawn. No two bursts begin less than a second apart, so there is never more than one flash a second.
//!
//! The model (the table, the bloom, the spokes, the clock of the show) holds nothing of a window, so a test holds every rule of it; `layer` is the one canvas that paints it.

use super::veil;
use crate::chat::Item;
use super::{ChatView, COLUMN, Heard, scale, widgets};
use crate::theme::{Appearance, Theme};
use gpui_kit::{AnyElement, Bounds, ContentMask, Corners, Hsla, IntoElement, PathBuilder, Pixels, Styled, WeakEntity, Window, canvas, fill, point, px, size};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// The room that the table of bursts is laid for, in points.
pub const REF_WIDTH: f32 = 1600.0;
pub const REF_HEIGHT: f32 = 900.0;

/// How long one burst lives, and how long the show is from the first burst's start to the last one's end.
pub const BLOOM_SECONDS: f32 = 1.7;
pub const SHOW_SECONDS: f32 = 7.0;

/// A burst is this many spokes round a core. The even ones reach the burst's whole size and the odd ones `SHORT_SPOKE` of it, and each begins `SPOKE_FROM` of the size from the middle; the core is a disc of `CORE`
/// of the size. Their width is `SPOKE_WIDTH` points in a room of the table's width.
pub const SPOKES: usize = 18;
pub const SHORT_SPOKE: f32 = 0.72;
pub const SPOKE_FROM: f32 = 0.18;
pub const CORE: f32 = 0.12;
pub const SPOKE_WIDTH: f32 = 3.0;

/// How much of a burst is left where it falls under the reading column.
pub const UNDER_WORDS: f32 = 0.2;

/// How strong the colour of a burst is, and how light it is over a pale look and over a dark one (the table's own: dark enough to read on white, light enough to glow on black).
const SATURATION: f32 = 0.9;
const LIGHTNESS_OVER_PALE: f32 = 0.40;
const LIGHTNESS_OVER_DARK: f32 = 0.68;

/// How often a frame is asked for while a show goes: a thirtieth of a second, as the scenes that move do.
const FRAME: Duration = Duration::from_millis(33);

/// One burst of the table: where it goes off (points from the room's corner, in a room of `REF_WIDTH` by `REF_HEIGHT`), its hue in degrees, how many seconds after the show's start, and how big it grows, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub x: f32,
    pub y: f32,
    pub hue: f32,
    pub delay: f32,
    pub size: f32,
}

/// The six bursts, in the order they go off, a second apart.
pub const BURSTS: [Burst; 6] = [
    Burst { x: 220.0, y: 230.0, hue: 48.0, delay: 0.0, size: 150.0 },
    Burst { x: 1380.0, y: 200.0, hue: 330.0, delay: 1.0, size: 170.0 },
    Burst { x: 800.0, y: 40.0, hue: 190.0, delay: 2.0, size: 120.0 },
    Burst { x: 1470.0, y: 560.0, hue: 20.0, delay: 3.0, size: 140.0 },
    Burst { x: 140.0, y: 620.0, hue: 280.0, delay: 4.0, size: 120.0 },
    Burst { x: 1340.0, y: 380.0, hue: 300.0, delay: 5.0, size: 130.0 },
];

/// How far a burst has come: how wide it is, as a share of its size, and how much of its colour shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloom {
    pub scale: f32,
    pub opacity: f32,
}

/// The bloom `age` seconds after a burst began, or none before it began and after it ended. It opens fast and slows (to its whole size at 65% of its life, and a little past it, 1.12, by the end), and its colour comes up
/// over the first eighth of its life and fades out over the rest.
pub fn bloom(age: f32) -> Option<Bloom> {
    if !(0.0..=BLOOM_SECONDS).contains(&age) {
        return None;
    }
    let life = age / BLOOM_SECONDS;
    let scale = if life < 0.65 { 1.0 - (1.0 - life / 0.65).powi(3) } else { 1.0 + 0.12 * (life - 0.65) / 0.35 };
    let opacity = if life < 0.12 { life / 0.12 } else { 1.0 - (life - 0.12) / 0.88 };
    Some(Bloom { scale, opacity: opacity.clamp(0.0, 1.0) })
}

/// The eighteen spokes of a burst `size` points big at its whole size: each as the angle it points to (radians, the first straight up, then clockwise) and the two distances from the middle that it runs between.
pub fn spokes(size: f32) -> [(f32, f32, f32); SPOKES] {
    std::array::from_fn(|index| {
        let angle = index as f32 / SPOKES as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let reach = if index % 2 == 0 { 1.0 } else { SHORT_SPOKE };
        (angle, size * SPOKE_FROM, size * reach)
    })
}

/// The colour of a burst of `hue` degrees at `alpha`, over a dark look or a pale one.
pub fn ink(hue: f32, dark: bool, alpha: f32) -> Hsla {
    Hsla { h: (hue / 360.0).rem_euclid(1.0), s: SATURATION, l: if dark { LIGHTNESS_OVER_DARK } else { LIGHTNESS_OVER_PALE }, a: alpha.clamp(0.0, 1.0) }
}

/// How much of a burst's strength stands at the point `x`, `y` (points from the room's corner), in a room `width` points wide with a reading column `column` wide in the middle: all of it in the margins, `UNDER_WORDS`
/// of it where the words stand, and a smooth step between. `band` is the height the words stand in, from the first point to the last: none where they stand the whole height of the column (behind a conversation),
/// and in the empty room the block of the field in the middle. A number that is not a number is under the words, the quiet end.
pub fn under_words(x: f32, y: f32, width: f32, column: f32, band: Option<(f32, f32)>) -> f32 {
    let left = ((width - column) / 2.0).max(0.0);
    let right = left + column.min(width).max(0.0);
    let across = veil::strength_at(x, left, right, veil::FEATHER);
    let down = band.map_or(1.0, |(top, bottom)| veil::strength_at(y, top, bottom, veil::FEATHER));
    1.0 - across * down * (1.0 - UNDER_WORDS)
}

std::thread_local! {
    /// When the show that goes began, in the seconds of the program's clock (`scene_sound::now`); none: no show goes. The window's thread draws and asks, so no lock is needed.
    static BEGAN: Cell<Option<f64>> = const { Cell::new(None) };
}

/// How many seconds into the show that goes it is `now`, or none when none goes. A show that has run its seven seconds is forgotten here.
pub fn going(now: f64) -> Option<f32> {
    BEGAN.with(|began| {
        let since = now - began.get()?;
        if (0.0..f64::from(SHOW_SECONDS)).contains(&since) {
            return Some(since as f32);
        }
        began.set(None);
        None
    })
}

std::thread_local! {
    /// When the last show began, in the seconds of the program's clock, and not forgotten when it ends: a merge that is read soon after is the one it was for (`SAME_MERGE`).
    static LAST: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Sets a show off `now`. False: one goes already, and nothing is done. A show that waited for a room is the one that began.
pub fn start(now: f64) -> bool {
    if going(now).is_some() {
        return false;
    }
    BEGAN.with(|began| began.set(Some(now)));
    LAST.with(|last| last.set(Some(now)));
    WAITING.with(|waiting| waiting.set(None));
    true
}

/// The agent said "merged" in a Thread that is drawn: a show goes off by itself now, when the person has not turned that off. True when one began.
pub fn on_merge() -> bool {
    super::sound::prefs::get().fireworks_auto && start(super::sound::now())
}

/// How long a show that waits for a room to be drawn is still wanted, in seconds.
pub const WAITS_AT_MOST: f64 = 600.0;

std::thread_local! {
    /// When a show was asked for that no room was in view to show: the seconds of the program's clock, none when none waits.
    static WAITING: Cell<Option<f64>> = const { Cell::new(None) };
}

/// A merge that is read this many seconds after a show began is the merge that show was for (the agent said "merged" a moment before the Board read the pull request): no second show is made of it.
pub const SAME_MERGE: f64 = 120.0;

/// A Task's pull request was merged where no room is in view (the Board read it): the show waits for the first room that is drawn, and is let go after `WAITS_AT_MOST` seconds. True when one now waits, false
/// where the person has turned the automatic show off or a show began a moment ago (`SAME_MERGE`).
pub fn on_merge_unseen() -> bool {
    wait_at(super::sound::now())
}

fn wait_at(now: f64) -> bool {
    if !super::sound::prefs::get().fireworks_auto || LAST.with(Cell::get).is_some_and(|last| now - last < SAME_MERGE) {
        return false;
    }
    WAITING.with(|waiting| waiting.set(Some(now)));
    true
}

/// A room is drawn at `now`: the show that waited for one begins, unless one goes already or it waited too long. What waited is let go either way.
fn begin_waiting(now: f64) {
    if let Some(since) = WAITING.with(Cell::take)
        && now - since <= WAITS_AT_MOST
    {
        start(now);
    }
}

/// The most rows that may come between two looks and still be what a conversation does: more than this is a history that was loaded, and says nothing.
const MOST_NEW: usize = 24;

/// Whether `text` has the word "merged" in it, whole and in any case: "merged", "Merged." and "(merged)" have it and "unmerged", "emerged" and "merged_branch" have not (the original's own `\bmerged\b`: the
/// letters, the digits and the underscore of ASCII hold a word together, and nothing else does).
pub fn has_the_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    let word = b"merged";
    let holds = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    bytes
        .windows(word.len())
        .enumerate()
        .any(|(at, found)| found.eq_ignore_ascii_case(word) && (at == 0 || !holds(bytes[at - 1])) && bytes.get(at + word.len()).is_none_or(|next| !holds(*next)))
}

/// What the show has read of a Thread's rows: how many there were at the last look, so that a look finds the turns that ended since. Nothing of what was said is kept.
#[derive(Debug, Default)]
pub struct Word {
    seen: Option<usize>,
}

impl Word {
    /// Looks at the rows `items`: true when a turn that ended since the last look has the word "merged" in what the agent said (its `Said` rows, from the person's message or the footer of the turn before it down to
    /// its footer). `ready` is whether the agent can be talked to: the rows that come before it are the history of a session that loads and say nothing, now or when it comes up. The first look at a Thread has
    /// nothing new, and neither has a list that is shorter than it was (a history cut) or one that came all at once (a history loaded); one look tells once, however many turns ended.
    pub fn look(&mut self, items: &[Item], ready: bool) -> bool {
        let len = items.len();
        let before = self.seen.replace(len);
        let Some(before) = before.filter(|_| ready) else { return false };
        if len <= before || len - before > MOST_NEW {
            return false;
        }
        (before..len).any(|end| matches!(items[end], Item::Footer { .. }) && says_it(&items[..end]))
    }
}

/// Whether the agent said the word in the turn whose footer comes after `rows`.
fn says_it(rows: &[Item]) -> bool {
    rows.iter().rev().take_while(|item| !matches!(item, Item::User { .. } | Item::Footer { .. })).any(|item| matches!(item, Item::Said(text) if has_the_word(text)))
}

/// The show that goes, as one canvas over the room, or none when none goes or the window asked for less motion. It asks for its next frame a thirtieth of a second on for as long as the show lasts. `over` is how
/// high the room is over the block of the empty Thread's field (`ChatView::block_room`), when the Thread is the empty room and has measured it: the words stand only there, and nowhere else is quiet.
pub fn layer(theme: Theme, heard: Rc<Heard>, view: WeakEntity<ChatView>, over: Option<f32>) -> Option<AnyElement> {
    begin_waiting(super::sound::now());
    if !widgets::moves() || going(super::sound::now()).is_none() {
        return None;
    }
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                let Some(since) = going(super::sound::now()) else { return };
                paint(bounds, since, over, &theme, window);
                heard.settle_in(&view, cx, FRAME);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element(),
    )
}

/// Paints the bursts that are alive `since` seconds into the show, over the card that `bounds` is, cut at its edges.
fn paint(bounds: Bounds<Pixels>, since: f32, over: Option<f32>, theme: &Theme, window: &mut Window) {
    let k = scale::factor();
    let room = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
    if room.0 < super::MIN_WIDTH || room.1 <= 0.0 {
        return;
    }
    let dark = theme.appearance == Appearance::Dark;
    // The block of the empty room is as far from the foot as it is from the head.
    let band = over.map(|over| (over, room.1 - over));
    let across = room.0 / REF_WIDTH;
    let unit = across.clamp(0.4, 1.3);
    let line = (SPOKE_WIDTH * across).clamp(1.5, 4.0);
    let at = |x: f32, y: f32| point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for burst in BURSTS {
            let Some(Bloom { scale: grown, opacity }) = bloom(since - burst.delay) else { continue };
            let (x, y) = (burst.x * across, burst.y * room.1 / REF_HEIGHT);
            let core = CORE * burst.size * unit * grown * k;
            let strength = opacity * under_words(x, y, room.0, COLUMN, band);
            if strength > 0.0 {
                let colour = ink(burst.hue, dark, strength);
                window.paint_quad(fill(Bounds::centered_at(at(x, y), size(px(core * 2.0), px(core * 2.0))), colour).corner_radii(Corners::all(px(core))));
            }
            for (angle, from, to) in spokes(burst.size * unit) {
                let (sin, cos) = angle.sin_cos();
                // Each spoke is as strong as the room is where its middle lies: a burst beside the words has its spokes that point at them come in under them quietly.
                let (middle_x, middle_y) = (x + cos * (from + to) / 2.0 * grown, y + sin * (from + to) / 2.0 * grown);
                let strength = opacity * under_words(middle_x, middle_y, room.0, COLUMN, band);
                if strength <= 0.0 {
                    continue;
                }
                let mut builder = PathBuilder::stroke(px(line * k));
                builder.move_to(at(x + cos * from * grown, y + sin * from * grown));
                builder.line_to(at(x + cos * to * grown, y + sin * to * grown));
                // A line that the tessellator refuses is a spoke left out, and the others are drawn.
                if let Ok(path) = builder.build() {
                    window.paint_path(path, ink(burst.hue, dark, strength));
                }
            }
        }
    });
}

#[cfg(test)]
pub fn forget_show() {
    BEGAN.with(|began| began.set(None));
    LAST.with(|last| last.set(None));
    WAITING.with(|waiting| waiting.set(None));
}

#[cfg(test)]
#[path = "scene_fireworks_tests.rs"]
mod tests;
