//! When a message came, as this window saw it come: the line that a Thread draws over the first message of a new day (`t7` of
//! `build98_g2_threads_small_hands`) reads these stamps. The time of a message is NOT drawn over its top edge any more (`build126`, t5:
//! the owner asked why the time shows in several places at once while the pointer is on a message): it is said once, quietly, by the buttons
//! under an answer (`cards::message_strip`) and by the corner of his own box (`cards::message_corner`), from their own stamps.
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

/// How long after a view began nothing is stamped: what a window that attaches to a Thread that already runs is told, it is told in the
/// first moments (the agent says the whole conversation again), and none of it came while the window looked.
pub(super) const ATTACH: Duration = Duration::from_millis(1500);

/// The most messages that one look at the Thread may find new and still stamp them: a look that finds more is a conversation that was told
/// again (a window that came late, a reconnection), and none of its messages is stamped.
const BURST: usize = 2;

/// How many places before the end of the items a look goes back to: a message that waited for its turn is taken in its place, which is
/// among the last of the items (`Event::Started`), and is a message from then on.
const WAITING_SLACK: usize = 64;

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
const MONTHS: [&str; 12] = [
    tr_const!("Jan"),
    tr_const!("Feb"),
    tr_const!("Mar"),
    tr_const!("Apr"),
    tr_const!("May"),
    tr_const!("Jun"),
    tr_const!("Jul"),
    tr_const!("Aug"),
    tr_const!("Sep"),
    tr_const!("Oct"),
    tr_const!("Nov"),
    tr_const!("Dec"),
];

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
pub(super) fn local_secs(at: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> i64 {
    secs_of(at).saturating_add(offset_of(at))
}

/// The number of the local day of a moment (days since 1970-01-01 by the wall clock).
pub(super) fn day_of(at: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> i64 {
    local_secs(at, offset_of).div_euclid(zone::DAY)
}

/// The date of a day number as the label says it: `Oct 28`, with the year after it when it is not this year's. The time under a message
/// (`rows::clock_words`) says its day in the same words.
pub(super) fn date_words(day: i64, today: i64) -> String {
    let (year, month, date) = zone::civil_from_days(day);
    let month = tr!(MONTHS[usize::try_from(month.clamp(1, 12) - 1).unwrap_or(0)]);
    if year == zone::civil_from_days(today).0 { tr_f!("{month} {date}", month = month, date = date) } else { tr_f!("{month} {date}, {year}", month = month, date = date, year = year) }
}

/// The moment `at` as the card of the time under an answer says it: the date with its year and the clock of that day, `Nov 29, 2026, 10:46` (by the 24-hour clock of the person, as every time of
/// the window is set), where the label itself says how long ago (`rows::ago_words`). `offset_of` says how far ahead of UTC the clock stands at a moment, as in `local_secs`.
pub(super) fn dated_words(at: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> String {
    let local = local_secs(at, offset_of);
    let (year, month, date) = zone::civil_from_days(local.div_euclid(zone::DAY));
    let month = tr!(MONTHS[usize::try_from(month.clamp(1, 12) - 1).unwrap_or(0)]);
    let into_day = local.rem_euclid(zone::DAY);
    format!("{}, {:02}:{:02}", tr_f!("{month} {date}, {year}", month = month, date = date, year = year), into_day / 3600, into_day % 3600 / 60)
}

/// What the line between two days says: `Today`, `Yesterday`, or the date.
pub(super) fn day_words(at: SystemTime, now: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> String {
    let (day, today) = (day_of(at, offset_of), day_of(now, offset_of));
    match today - day {
        0 => tr!("Today").to_string(),
        1 => tr!("Yesterday").to_string(),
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

/// What a Thread keeps of the time of its messages (a field of the view, at the end of its list). It had the place of the pointer's rest as
/// well, for the label that stood over a message (`build126`, t5: the time is said once, by the strip under an answer and the corner of his
/// box), and that is gone.
pub(super) struct Moments {
    pub(super) whens: Whens,
}

impl Moments {
    pub(super) fn begin(len: usize) -> Self {
        Moments { whens: Whens::begin(len, widgets::now()) }
    }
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
pub(super) fn with_day_line(row: AnyElement, ix: usize, words: Option<String>, gap: f32, theme: Theme) -> AnyElement {
    let Some(words) = words else { return row };
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(gap))
        .child(in_column(div().w_full().child(day_line(ix, words, theme))))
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
#[cfg(test)]
mod ru_tests;
