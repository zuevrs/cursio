//! When a message came, as this window saw it come, and the quiet time over the top edge of a message while the pointer rests on it
//! (`t1` of `build98_g2_threads_small_hands`); the day that a Thread turns over a night (`t7`) reads the same stamps.
//!
//! A message carries no time of its own (`chat::Item` has none, and the agent's frames do not say it), so the only true time there is
//! is the one at which the window SAW the message come. That is true for a message that comes while the window looks, and it is a
//! lie for one that was only told again: the rows of a session that was resumed, the rows that a window that came late is told, the
//! rows of a preview. For those the window shows nothing, never a time it made up: a place is stamped only when it came one at a time
//! (`BURST`), after the view was a moment old (`ATTACH`), and not among the first rows of a session that was told again
//! (`ChatLog::history`, the preview's rows). What it cannot know is left empty, and `of` says so.

use super::*;
use crate::zone;
use std::collections::{BTreeMap, BTreeSet};

/// How long the pointer rests on a message before its time shows. Where no motion is wanted (a script, someone who asked for less) the
/// time shows as soon as the pointer is on the message.
pub(super) const REST: Duration = Duration::from_millis(300);

/// How long after a view began nothing is stamped: what a window that attaches to a Thread that already runs is told, it is told in the
/// first moments (the agent says the whole conversation again), and none of it came while the window looked.
pub(super) const ATTACH: Duration = Duration::from_millis(1500);

/// The most messages that one look at the Thread may find new and still stamp them: a look that finds more is a conversation that was told
/// again (a window that came late, a reconnection), and none of its messages is stamped.
const BURST: usize = 2;

/// How many places before the end of the items a look goes back to: a message that waited for its turn is taken in its place, which is
/// among the last of the items (`Event::Started`), and is a message from then on.
const WAITING_SLACK: usize = 64;

/// How long the pointer may be off a message before its label goes: a long answer is a row for each of its blocks and the pointer goes from
/// one row to the next, which is two events (it left one, it came onto the other) in no fixed order, and the time must not blink for it.
const LEAVE: Duration = Duration::from_millis(90);

/// How high the label is: a line of `THREAD_META`, which stands in the room above the message.
pub(super) const LABEL_H: f32 = 14.0;

/// The wall clock that the time of a message and the line between two days are read at: the system's, and, in an offscreen build or a test,
/// moved on by what the virtual clock was moved by (`tick` of a script, `advance_clock`), so that a night can pass in a script. Where nothing
/// moved it, it is the system's clock, or the frozen one of a picture (`sessions::wall_now`).
pub(super) fn wall() -> SystemTime {
    let now = crate::sessions::wall_now();
    #[cfg(any(feature = "offscreen", test))]
    {
        now + Duration::from_millis(widgets::clock_ms())
    }
    #[cfg(not(any(feature = "offscreen", test)))]
    {
        now
    }
}

/// The names of the months, as a date is written in the label and in the line between two days.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Whether an item is a message of the conversation: what the user said (not what waits for its turn) and what the agent said.
pub(super) fn is_message(item: &Item) -> bool {
    matches!(item, Item::User { queued: false, .. } | Item::Said(_))
}

/// What says that the message at a place is the one that was stamped there: the words of what the user said (they do not change), and
/// nothing for the agent's answer, which grows as it is written. A message that moved to another place (a steered one is taken out and put
/// at the end of the queue) is not the one that was stamped there, and shows no time.
fn print_of(item: &Item) -> u64 {
    match item {
        Item::User { text, .. } => {
            let mut hasher = DefaultHasher::new();
            text.hash(&mut hasher);
            hasher.finish() | 1
        }
        _ => 0,
    }
}

/// Seconds since 1970 at a moment; a moment before it is negative.
fn secs_of(at: SystemTime) -> i64 {
    match at.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

/// The wall clock of someone at a moment, in seconds: how many the clock is ahead of UTC at that very moment is `offset_of`'s to say, so that
/// a night in which the clock was set back or forward is each of its two days (and never a day of 23 or 25 hours measured by one offset).
fn local_secs(at: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> i64 {
    secs_of(at).saturating_add(offset_of(at))
}

/// The number of the local day of a moment (days since 1970-01-01 by the wall clock).
pub(super) fn day_of(at: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> i64 {
    local_secs(at, offset_of).div_euclid(zone::DAY)
}

/// The date of a day number as the label says it: `Oct 28`, with the year after it when it is not this year's.
fn date_words(day: i64, today: i64) -> String {
    let (year, month, date) = zone::civil_from_days(day);
    let month = MONTHS[usize::try_from(month.clamp(1, 12) - 1).unwrap_or(0)];
    if year == zone::civil_from_days(today).0 { format!("{month} {date}") } else { format!("{month} {date}, {year}") }
}

/// The time of a message as the label says it: `14:07` for a message of today, `Oct 28, 14:07` for one of another day (`Oct 28, 2025, 14:07`
/// of another year).
pub(super) fn time_words(at: SystemTime, now: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> String {
    let local = local_secs(at, offset_of);
    let (day, today) = (local.div_euclid(zone::DAY), day_of(now, offset_of));
    let clock = local.rem_euclid(zone::DAY);
    let clock = format!("{:02}:{:02}", clock / 3600, clock % 3600 / 60);
    if day == today { clock } else { format!("{}, {clock}", date_words(day, today)) }
}

/// What the line between two days says: `Today`, `Yesterday`, or the date.
pub(super) fn day_words(at: SystemTime, now: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> String {
    let (day, today) = (day_of(at, offset_of), day_of(now, offset_of));
    match today - day {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ => date_words(day, today),
    }
}

/// What a Thread knows of the time of its messages: by their place among the items.
pub(super) struct Whens {
    /// The moment at which each message was seen to come, and what says that it is the message that was there.
    at: BTreeMap<usize, (SystemTime, u64)>,
    /// The places before this one were there when the view began, or were told again after that: they came when nobody here was looking.
    unknown_before: usize,
    /// The places from `unknown_before` on that came in a burst or in the first moments of the view.
    told_again: BTreeSet<usize>,
    /// How many of the first items are of a session that was told again (`ChatLog::history`) or of its preview: no time for those, even
    /// where one was made before the log said that they were old (`Event::Resumed` comes after the items).
    old: usize,
    /// How many items there were at the last look.
    looked: usize,
    /// When the view began, or began again, on the motion clock.
    began: Instant,
}

impl Whens {
    /// A view that begins with `len` items already in the Thread: it saw none of them come.
    pub(super) fn begin(len: usize, now: Instant) -> Self {
        Whens { at: BTreeMap::new(), unknown_before: len, told_again: BTreeSet::new(), old: 0, looked: len, began: now }
    }

    /// The Thread began again (it was told again whole, or its rows were replaced): nothing of what was known is, and what is in it now was
    /// not seen to come.
    pub(super) fn restart(&mut self, len: usize, now: Instant) {
        *self = Whens::begin(len, now);
    }

    /// A look at the items from `from` on, at `wall` o'clock: each message that is new here is stamped, unless it came with others in a burst
    /// or in the first moments of the view, which is not coming but being told again.
    pub(super) fn look(&mut self, items: &[Item], from: usize, old: usize, now: Instant, wall: SystemTime) {
        self.old = old;
        // What is not a message any more (a message was taken back, the place has another thing now) has no time.
        if items.len() < self.looked {
            self.at.retain(|&place, _| items.get(place).is_some_and(is_message));
            self.told_again.retain(|&place| place < items.len());
            self.unknown_before = self.unknown_before.min(items.len());
        }
        let start = from.max(self.unknown_before).max(self.looked.saturating_sub(WAITING_SLACK)).min(items.len());
        self.looked = items.len();
        // A place that holds no message now (a message that waits for its turn took the place of one that was moved) keeps nothing that was said of
        // the one before it: what is taken from the queue into it is a message that comes at that moment.
        for (place, item) in items.iter().enumerate().skip(start) {
            if !is_message(item) {
                self.at.remove(&place);
                self.told_again.remove(&place);
            }
        }
        let new: Vec<usize> = (start..items.len())
            .filter(|&place| is_message(&items[place]) && !self.at.contains_key(&place) && !self.told_again.contains(&place))
            .collect();
        if new.is_empty() {
            return;
        }
        if now.saturating_duration_since(self.began) < ATTACH || new.len() > BURST {
            self.told_again.extend(new);
            return;
        }
        for place in new {
            self.at.insert(place, (wall, print_of(&items[place])));
        }
    }

    /// The time at which the message at `place` was seen to come, if it was: none for a message that the view did not see come, so that what
    /// it shows is never made up.
    pub(super) fn of(&self, place: usize, items: &[Item]) -> Option<SystemTime> {
        if place < self.unknown_before.max(self.old) || self.told_again.contains(&place) {
            return None;
        }
        let (at, print) = self.at.get(&place)?;
        (items.get(place).is_some_and(is_message) && print_of(&items[place]) == *print).then_some(*at)
    }

    /// The message before `place` that has a time, and what it is.
    pub(super) fn before(&self, place: usize, items: &[Item]) -> Option<(usize, SystemTime)> {
        self.at.range(..place).rev().find_map(|(&earlier, _)| self.of(earlier, items).map(|at| (earlier, at)))
    }
}

/// What the pointer does over the messages: which one it is on, since when, when it left it, and the task that makes the label come after
/// `REST` and the one that makes it go after `LEAVE`.
#[derive(Default)]
pub(super) struct Rest {
    over: Option<usize>,
    /// Which block of `over` the pointer is on (a long answer is a row for each of its blocks; a message that is one row is its block 0).
    part: usize,
    since: Option<Instant>,
    /// When the pointer left `over`: the label stays for `LEAVE` more, so that the pointer can go on to the next block of the same message
    /// (a long answer is a row for each of its blocks) without the time blinking.
    left: Option<Instant>,
    _wake: Option<gpui_kit::Task<()>>,
}

/// What a Thread keeps of the time of its messages (a field of the view, at the end of its list).
pub(super) struct Moments {
    pub(super) whens: Whens,
    pub(super) rest: Rest,
}

impl Moments {
    pub(super) fn begin(len: usize) -> Self {
        Moments { whens: Whens::begin(len, widgets::now()), rest: Rest::default() }
    }
}

impl ChatView {
    /// The time at which the message at `ix` came, if this window saw it come.
    pub(super) fn when_of(&self, ix: usize, items: &[Item]) -> Option<SystemTime> {
        self.moments.whens.of(ix, items)
    }

    /// What a row of the message at `ix` knows of its time: when it came, if this window saw it, and whether its label shows now. None for the
    /// first message of a Thread that went on with another agent, which is a card.
    pub(super) fn moment_of(&self, ix: usize, cx: &App) -> Option<(SystemTime, bool)> {
        let log = self.terminal.read(cx).chat()?;
        let at = self.when_of(ix, &log.items).filter(|_| carried::facts_of(&log.items, ix).is_none())?;
        Some((at, self.time_shows(ix)))
    }

    /// The pointer came onto the block `part` of the message at `ix`, or left it. The label comes once the pointer has rested there (at once
    /// where no motion is wanted), and goes `LEAVE` after the pointer left (at once where no motion is wanted). The two blocks of a message
    /// between which the pointer goes are told in no fixed order, and the label stays through either: a word that a block was left is no news
    /// once the pointer is on another block of the same message.
    pub(super) fn message_over(&mut self, ix: usize, part: usize, over: bool, cx: &mut Context<Self>) {
        let (now, moves) = (widgets::now(), widgets::moves());
        let rest = &mut self.moments.rest;
        if !over {
            if rest.over != Some(ix) || rest.part != part || rest.left.is_some() {
                return;
            }
            if !moves {
                *rest = Rest::default();
                cx.notify();
                return;
            }
            rest.left = Some(now);
            rest._wake = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LEAVE).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            }));
            return;
        }
        // The pointer came onto another block of the message that it is on, before the block that it left was told so: that block is the one now.
        if rest.over == Some(ix) && rest.left.is_none() {
            rest.part = part;
            return;
        }
        // The pointer is back on the message that it was on a moment ago (the next block of it): the label that shows goes on showing.
        if rest.over == Some(ix) && rest.left.is_some_and(|left| now.saturating_duration_since(left) < LEAVE) {
            (rest.left, rest.part) = (None, part);
            return;
        }
        if rest.over != Some(ix) || rest.left.is_some() {
            *rest = Rest { over: Some(ix), part, ..Rest::default() };
            self.message_rests(cx);
        }
    }

    /// The pointer moved on the message at `ix`: it has not rested yet, and the label that has not come waits for `REST` from now.
    pub(super) fn message_moved(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.moments.rest.over == Some(ix) && !self.time_shows(ix) {
            self.message_rests(cx);
        }
    }

    /// Starts to wait for the pointer to rest on the message that it is on.
    fn message_rests(&mut self, cx: &mut Context<Self>) {
        let rest = &mut self.moments.rest;
        rest.since = Some(widgets::now());
        rest._wake = None;
        if widgets::moves() {
            rest._wake = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(REST).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            }));
        }
        cx.notify();
    }

    /// Whether the label of the message at `ix` shows now: the pointer is on it (or left it less than `LEAVE` ago) and has rested for `REST`, or
    /// no motion is wanted.
    pub(super) fn time_shows(&self, ix: usize) -> bool {
        let rest = &self.moments.rest;
        if rest.over != Some(ix) {
            return false;
        }
        let now = widgets::now();
        if rest.left.is_some_and(|left| now.saturating_duration_since(left) >= LEAVE) {
            return false;
        }
        !widgets::moves() || rest.since.is_some_and(|since| now.saturating_duration_since(since) >= REST)
    }
}

/// The label itself: the time in the quiet words of the Thread, in the room over the top edge of the message (`top` is where the message
/// begins in its row), at its right edge for what the user said and at its left for what the agent said. It is a thing of its own beside
/// the words and holds no part of them, so that a selection, a find and the copy of a message never take it.
pub(super) fn label(ix: usize, words: String, right: bool, top: f32, theme: Theme) -> AnyElement {
    named(
        div()
            .absolute()
            .top(px(top - LABEL_H))
            .when(right, |this| this.right(px(0.0)))
            .when(!right, |this| this.left(px(0.0)))
            .h(px(LABEL_H))
            .flex()
            .items_center()
            .whitespace_nowrap()
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .child(SharedString::from(words)),
        move || format!("chat-time-{ix}"),
    )
    .into_any_element()
}

/// The row of a message that has a time, held by the place where the pointer's rest is watched: the whole width of the column is the message,
/// as it is for the buttons under it. A long answer is a row for each block (`part`), and every one of them holds the message `ix`.
pub(super) fn holding(row: AnyElement, ix: usize, part: usize, view: &WeakEntity<ChatView>) -> AnyElement {
    let (over, moved) = (view.clone(), view.clone());
    div()
        .id(("chat-when", ix * 1000 + part))
        .w_full()
        .on_hover(move |hovered: &bool, _, cx| {
            let hovered = *hovered;
            over.update(cx, |this, cx| this.message_over(ix, part, hovered, cx)).ok();
        })
        .on_mouse_move(move |_, _, cx| {
            moved.update(cx, |this, cx| this.message_moved(ix, cx)).ok();
        })
        .child(row)
        .into_any_element()
}

/// What the line between two days is made of: the word in the dim ink of the Thread's quiet words, and a hairline of the same at a third of
/// its strength on both sides of it. It is no news and no accent: the day that goes by is told as quietly as a time is.
pub(super) fn day_inks(theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (dim(theme), dim(theme).opacity(0.30))
}

/// The line between two days (`Today`, `Yesterday`, or the date), as high as the New line (`NEW_LINE_ROW`): the word in the middle of a
/// rule that runs to both edges of the column. It is the room over a message, not a row of the list: the find, the selection and the count
/// of rows know nothing of it.
pub(super) fn day_line(ix: usize, words: String, theme: Theme) -> AnyElement {
    let (word, rule) = day_inks(theme);
    let rule = move || div().flex_1().min_w_0().h(px(1.0)).bg(rule);
    named(
        div()
            .w_full()
            .h(px(NEW_LINE_ROW))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(rule())
            .child(named(
                div().flex_none().text_size(px(THREAD_META)).line_height(relative(1.0)).text_color(word).child(SharedString::from(words)),
                move || format!("chat-day-line-word-{ix}"),
            ))
            .child(rule()),
        move || format!("chat-day-line-{ix}"),
    )
    .into_any_element()
}

/// Puts the line of a new day over a row, in the same row of the list as the New line is (`with_new_line`): `gap` is the room that the
/// row has over it, which the line takes in its place.
pub(super) fn with_day_line(row: AnyElement, ix: usize, words: Option<String>, gap: f32, inside: bool, theme: Theme) -> AnyElement {
    let Some(words) = words else { return row };
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(gap))
        .child(in_column(div().w_full().when(inside, |this| this.pl(px(S4))).child(day_line(ix, words, theme))))
        .child(row)
        .into_any_element()
}

impl Whens {
    /// The time of the message at `place` when it is the first one of a day that the message before it that has a time did not see: the line
    /// between two days goes over it. None for a message that has no time, and for the first message that has one (never a line before the
    /// first message, and never one for a day that is guessed).
    pub(super) fn begins_day(&self, place: usize, items: &[Item], offset_of: &dyn Fn(SystemTime) -> i64) -> Option<SystemTime> {
        let at = self.of(place, items)?;
        let (_, earlier) = self.before(place, items)?;
        (day_of(at, offset_of) != day_of(earlier, offset_of)).then_some(at)
    }
}

impl ChatView {
    /// What the line over the message at `ix` says, when it begins a new day: `Today`, `Yesterday`, or the date.
    pub(super) fn day_words_of(&self, ix: usize, cx: &App) -> Option<String> {
        let log = self.terminal.read(cx).chat()?;
        if carried::facts_of(&log.items, ix).is_some() {
            return None;
        }
        let at = self.moments.whens.begins_day(ix, &log.items, &crate::sessions::utc_offset)?;
        Some(day_words(at, wall(), &crate::sessions::utc_offset))
    }
}

#[cfg(test)]
mod tests;
