//! How the conversation moves: what opens and shuts (`Disclosures`, `reveal`), told as rules of numbers and instants that a test can
//! step through, and the elements that draw them. Every move is one `widgets::Tempo` of Cursor's table, asks `widgets::moves()` first, and
//! where motion is not wanted is the element as it ends up, with no timer started.

use super::*;
use gpui_kit::base::motion::MotionReveal;
use gpui_kit::{ElementId, RenderOnce};
use widgets::{Curve, Dur, Tempo};

/// How long a disclosure may have been out of sight and still move when it is seen to have changed: a row that was not drawn for longer
/// than this (it was scrolled away, or the window was not shown) is drawn as it is now, and does not play what it missed.
const STALE: Duration = Duration::from_secs(2);

/// How long a disclosure may go unlooked at before `look` lets go of its record. A record that was last looked at more than `STALE` ago answers as no record does (the next look at it
/// is a first look, and `way` of it is all open or all shut), so what is let go of changes nothing that is seen: it only stops a Thread that is kept open for days from carrying
/// a record of every card it ever drew.
const FORGET: Duration = Duration::from_secs(600);

/// How many records the map holds before `look` first goes through it for old ones: a few hundred are cheaper kept than counted.
const SWEEP_FROM: usize = 256;

thread_local! {
    /// Whether the row that is being laid out is laid out for the list's overdraw and not to be seen (`out_of_sight`).
    static OUT_OF_SIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    /// Whether a row that is laid out out of sight plays its moves in this thread, as every row did before `out_of_sight`: the walk that shows what that was for turns it on
    /// (`window_tests/scroll_walks/swipe_control.rs`).
    static PLAYS_UNSEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Rows that are laid out out of sight play their moves in this thread (`on`), which is what the list did before it told them apart: for the walk that shows the page jump without it.
#[cfg(test)]
pub(super) fn play_when_out_of_sight(on: bool) {
    PLAYS_UNSEEN.with(|set| set.set(on));
}

/// Whether the row that is being laid out is one that nobody sees: it is laid out out of sight (`out_of_sight`), unless a test has such rows play their moves in this thread.
fn laid_out_unseen() -> bool {
    #[cfg(test)]
    {
        OUT_OF_SIGHT.with(std::cell::Cell::get) && !PLAYS_UNSEEN.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        OUT_OF_SIGHT.with(std::cell::Cell::get)
    }
}

/// What `build` makes is a row that the list lays out for its overdraw only when `out` is true: the 400 points that it builds over and under its box so that a wheel finds rows there,
/// which are measured and kept but not painted. A change that a disclosure of such a row is first seen to make is no move (`Disclosures::look`), for nobody sees it ease and its
/// height would be kept as it was in the first frame of the move, to be taken for the row's own by the hand that comes to it.
pub(super) fn out_of_sight<R>(out: bool, build: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            OUT_OF_SIGHT.with(|set| set.set(self.0));
        }
    }
    let _back = Back(OUT_OF_SIGHT.with(|set| set.replace(out)));
    build()
}

/// A disclosure that is going from one state to the other: which move it is (it tells one move from the next), how open it was when the
/// move began (a move that is turned round on its way goes on from where it is, and not from an end), and which way it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moving {
    pub epoch: u32,
    pub from: f32,
    pub open: bool,
}

impl Moving {
    /// How open it is when `done` of its time is gone: `from` at the start, and at the end all open or all shut, to the last bit.
    pub(super) fn way(self, done: f32, curve: Curve) -> f32 {
        let to = if self.open { 1.0 } else { 0.0 };
        if done >= 1.0 { to } else { self.from + (to - self.from) * curve.at(done) }
    }
}

#[derive(Clone, Copy, Debug)]
struct Moved {
    at: Instant,
    epoch: u32,
    from: f32,
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    open: bool,
    looked: Instant,
    moved: Option<Moved>,
}

/// What opens and shuts in the conversation (the card of a tool, a thought, a line of work, the drawer of to-dos), as each was when it was
/// last looked at. A change that is seen between two looks that are a moment apart is a move, and so it is for a disclosure that is shut
/// by itself (a thought that ends) as for one that is pressed: the move is what is seen, not what caused it.
#[derive(Debug, Default)]
pub(super) struct Disclosures {
    seen: HashMap<String, Seen>,
    count: u32,
    /// How many records the map may hold before `look` goes through it for the old ones again: twice what it held after it last did.
    sweep_at: usize,
}

impl Disclosures {
    /// Looks at the disclosure `key`, drawn `open` or shut as of now, and says whether it is in a move, and which. The first look at a
    /// disclosure is not a move, and neither is a change that was not seen as it came (`STALE`), nor one that is first seen in a row that is laid out out of
    /// sight (`out_of_sight`): it is drawn as it is now, and what the disclosure does after that is a move from there. A move that is on its way goes on, in
    /// a row that is laid out out of sight as in one that is not. `wanted` is whether motion is wanted: where it is not, nothing is a move and nothing is kept.
    pub(super) fn look(&mut self, key: &str, open: bool, tempo: Tempo, now: Instant, wanted: bool) -> Option<Moving> {
        if !wanted {
            return None;
        }
        let unseen = laid_out_unseen();
        let Some(seen) = self.seen.get_mut(key) else {
            self.let_go_of_the_old(now);
            self.seen.insert(key.to_string(), Seen { open, looked: now, moved: None });
            return None;
        };
        if seen.open != open {
            seen.moved = (!unseen && now.saturating_duration_since(seen.looked) <= STALE).then(|| {
                self.count += 1;
                // Where it was when it turned: at an end, or on the way of a move that it interrupts.
                let before = Moving { epoch: 0, from: seen.moved.map_or(f32::from(u8::from(seen.open)), |moved| moved.from), open: seen.open };
                let done = seen.moved.map_or(1.0, |moved| fraction(now.saturating_duration_since(moved.at), tempo.time));
                Moved { at: now, epoch: self.count, from: before.way(done, tempo.curve) }
            });
            seen.open = open;
        }
        seen.looked = now;
        // A move is a move for its time and a moment (the last frame of it is the one that draws the end).
        let moved = seen.moved.filter(|moved| now.saturating_duration_since(moved.at) < tempo.time + Dur::INSTANT)?;
        Some(Moving { epoch: moved.epoch, from: moved.from, open })
    }

    /// How open the disclosure `key`, drawn `open` or shut as of now, is at `now`: where it is on the way of its move (`look` has seen it change), else all open or all shut as it
    /// stands. What takes room in a list for a body that opens follows this, so that the room grows and shrinks with the body that is drawn in it.
    pub(super) fn way(&self, key: &str, open: bool, tempo: Tempo, now: Instant) -> f32 {
        let rest = f32::from(u8::from(open));
        let Some(moved) = self.seen.get(key).and_then(|seen| seen.moved) else { return rest };
        let since = now.saturating_duration_since(moved.at);
        if since >= tempo.time {
            return rest;
        }
        Moving { epoch: moved.epoch, from: moved.from, open }.way(fraction(since, tempo.time), tempo.curve)
    }

    /// The user pressed what is at `key`: it is looked at as of now, so that the change that comes of it is a move whatever the time since
    /// it was drawn last (a card that was shut while the conversation was quiet).
    pub(super) fn touched(&mut self, key: &str, now: Instant) {
        if let Some(seen) = self.seen.get_mut(key) {
            seen.looked = now;
        }
    }

    /// Any move of the disclosure `key` is ended at once: the disclosure is drawn whole in its present state, without animating from where it was.
    pub(super) fn settle_now(&mut self, key: &str) {
        self.seen.remove(key);
    }

    /// All of it is let go of: the conversation began again.
    pub(super) fn clear(&mut self) {
        self.seen.clear();
        self.sweep_at = 0;
    }

    /// Lets go of the records that were last looked at more than `FORGET` ago, when the map holds twice what it did after it last did (and at least `SWEEP_FROM`): going through it costs
    /// about as much as the growth that called for it, so a look is no dearer for it on average, and the map stays about as large as what was drawn in the last ten minutes.
    fn let_go_of_the_old(&mut self, now: Instant) {
        if self.seen.len() < self.sweep_at.max(SWEEP_FROM) {
            return;
        }
        self.seen.retain(|_, seen| now.saturating_duration_since(seen.looked) <= FORGET);
        self.sweep_at = self.seen.len() * 2;
    }
}

/// What came to the conversation, for the list to know whether to go with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Came {
    /// Something that the agent did or said: the reader keeps their place unless they were at the end.
    Agent,
    /// A turn of the reader's own: they want to see it go, wherever they were.
    You,
}

/// Whether the reader is at the end of the conversation, for what comes after it: the end is no further below the list than `RETAKE` points, Cursor's `nearBottomThresholdPx` (4, `bottom-pin`).
/// That is the way that a hand which comes down is given the end back by, and the one that the arrow of the way back to the latest counts the reader as being at it (`below` is
/// `MessageScrollerState::below`: the same whether the last row is drawn or is laid out for its overdraw only, as the last row of an answer that is written is). A reader that the arrow
/// offers the way back to is never carried there by what comes: a reach of a row, or of two lines, measured to the end of the last row that was drawn, took a reader who stood 10 points
/// over the end, with the arrow on his screen, to it with the next row, with a message of his own that waits, or with a question that has no row, and what he read moved.
pub(super) fn at_the_end(below: f32) -> bool {
    below <= reach()
}

#[cfg(test)]
thread_local! {
    /// How far below the list the end may be in this thread for the reader to be at it, in place of `RETAKE`: the table of `window_tests/stays_put.rs` widens it to see what a list that takes a
    /// reader a few lines over the end with whatever comes does to the rows that he reads.
    static REACH: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

/// The end is as far as `points` below the list for the reader to be at it in this thread (`None`: as far as `RETAKE`): for the control of the table that shows the jump this ends.
#[cfg(test)]
pub(super) fn reach_in_test(points: Option<f32>) {
    REACH.with(|set| set.set(points));
}

fn reach() -> f32 {
    #[cfg(test)]
    {
        if let Some(points) = REACH.with(std::cell::Cell::get) {
            return points;
        }
    }
    scroller::RETAKE
}

/// Whether the list goes to the end for what came: for a turn of the reader's always, and for what the agent does only while the reader is
/// at the end (the list does not move under someone who scrolled up to read). `below` is how far the end of the list is below its box.
pub(super) fn goes_to_end(came: Came, below: Option<f32>) -> bool {
    came == Came::You || below.is_some_and(at_the_end)
}

/// How many messages wait behind the way back to the latest, when `came` more were written: those that came while the reader was away from
/// the end are counted (`away`), and for a reader who is at the end none is.
pub(super) fn unread_after(unread: usize, came: usize, away: bool) -> usize {
    if away { unread + came } else { 0 }
}

/// What entered the drawn transcript since the last look (`seen` items then, of which `waiting_before` waited in the queue strip at the end;
/// `waiting_now` wait at the end now): whether the reader sent a new turn straight into the transcript (`Came::You`) or what entered was the
/// agent's or a message taken from the queue (`Came::Agent`), how many messages arrived for the unread count (`Item::Said` plus any message
/// taken from the queue once), and whether a queued message was taken into the transcript.
pub(super) fn arrived_drawn(items: &[Item], seen: usize, waiting_before: usize, waiting_now: usize) -> (Came, usize, bool) {
    let drawn_before = seen.saturating_sub(waiting_before);
    let drawn_now = items.len().saturating_sub(waiting_now);
    let new_drawn = items.get(drawn_before..drawn_now).unwrap_or_default();
    let said = new_drawn.iter().filter(|item| matches!(item, Item::Said(_))).count();
    let users = new_drawn.iter().filter(|item| matches!(item, Item::User { queued: false, .. })).count();
    let taken = users.min(waiting_before);
    let fresh_you = users.saturating_sub(taken);
    let came = if fresh_you > 0 { Came::You } else { Came::Agent };
    (came, said + taken, taken > 0)
}

/// The lines of the queue of messages that wait for their turn, as they were at the last look. A line that is not there any more has left
/// (it was sent, taken back or removed): it is kept for the time of its going, so that the strip can shrink it and clear it away from where
/// it stood, and the lines under it come up with it, instead of the strip cutting it out in one frame.
#[derive(Debug, Default)]
pub(super) struct Queue {
    last: Vec<String>,
    seen: Option<Instant>,
    gone: Vec<Gone>,
    count: usize,
}

/// A line of the queue on its way out: where it stood in the lines of the last look, and what it said.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Gone {
    /// One for each line that left, so that two lines that leave from the same place one after another are two moves.
    pub(super) key: usize,
    pub(super) at: usize,
    pub(super) words: String,
    since: Instant,
}

impl Queue {
    /// Look at the lines that wait as of `now` (each as the words it is told by). The lines of the last look that are not among them have
    /// left; a line that moved up or down among them is still there. Where motion is not wanted, or the last look is not recent (the strip
    /// was out of sight, and what left meanwhile left unseen), nothing is kept. Returns the lines that are on their way out.
    pub(super) fn look(&mut self, lines: &[String], now: Instant, wanted: bool) -> &[Gone] {
        let recent = self.seen.is_some_and(|seen| now.saturating_duration_since(seen) <= STALE);
        if wanted && recent {
            let mut there: Vec<&String> = lines.iter().collect();
            for (at, words) in self.last.iter().enumerate() {
                match there.iter().position(|line| *line == words) {
                    Some(place) => {
                        there.remove(place);
                    }
                    None => {
                        self.count += 1;
                        self.gone.push(Gone { key: self.count, at, words: words.clone(), since: now });
                    }
                }
            }
        }
        let going = if wanted { Tempo::LEAVE.time + Dur::INSTANT } else { Duration::ZERO };
        self.gone.retain(|gone| now.saturating_duration_since(gone.since) < going);
        self.last = lines.to_vec();
        self.seen = Some(now);
        &self.gone
    }
}

/// The line that left the queue, drawn as its row was but without its buttons (nothing is to be done with a line that is going): it
/// shrinks to nothing and clears over `Tempo::LEAVE`, and the lines under it come up with it.
pub(super) fn gone_row(line: &Gone, theme: Theme) -> AnyElement {
    use super::thread_card::{self, Row, Seat};
    let row = div().w_full().overflow_hidden().child(
        Row::new(("queue-gone-row", line.key)).sign(glyph(assets::STEER, crate::controls::ICON_SMALL, theme.text_faint)).quiet().name(line.words.clone()).element(Seat::Field, theme, false),
    );
    widgets::eased(true, row, ("chat-queue-gone", line.key), Tempo::LEAVE.time, |row, done| {
        let way = Tempo::LEAVE.curve.at(done);
        row.h(px(thread_card::ROW * (1.0 - way))).opacity(1.0 - way)
    })
}

/// A line of words that rolls to the next: what it said rolls up and out as what it says now comes up from below, over `Tempo::ROLL`, and
/// each status is held for at least `Dur::HOLD` from the moment that its roll began before the line rolls to the next. A status that is asked
/// for while the hold is on waits for it, and is dropped for a later one that is asked for before the hold is over (a line that says A,
/// then B, then C within the hold rolls from A to C).
#[derive(Debug)]
pub(super) struct Roll {
    shown: String,
    since: Instant,
    gone: Option<String>,
    /// When a look is already asked for at the end of a hold, so that a line that is looked at again meanwhile does not ask again.
    wake: Option<Instant>,
}

/// What a rolling line is, at a moment.
#[derive(Debug, PartialEq)]
pub(super) enum Frame<'a> {
    Still(&'a str),
    /// `done` of the roll is gone: `leaving` is on its way up and out, `coming` on its way up from below.
    Rolling { leaving: &'a str, coming: &'a str, done: f32 },
}

/// The digits as a face draws them when a number changes in place (`tnum`): each takes the one width, so `11s` turning into `12s` moves nothing that
/// stands beside it, where proportional digits (a `1` is narrower than a `0` in most faces) shift the edge of a pill by up to two points a second.
/// A face that has no such digits draws what it always drew.
pub(super) fn tabular() -> gpui_kit::FontFeatures {
    static TABULAR: std::sync::OnceLock<gpui_kit::FontFeatures> = std::sync::OnceLock::new();
    TABULAR.get_or_init(|| gpui_kit::FontFeatures(std::sync::Arc::new(vec![("tnum".to_string(), 1)]))).clone()
}

/// The numbers in some words, each as the run of digits it is written with (`Explored 12 files, ran 3 commands` has `12` and `3`). What a count
/// is, to `Roll::say_count`: a line rolls when these change, and not when only the words around them do.
pub(super) fn numbers(words: &str) -> Vec<&str> {
    words.split(|ch: char| !ch.is_ascii_digit()).filter(|run| !run.is_empty()).collect()
}

impl Roll {
    /// A line that says `words` as of `now`: it was not rolled to, so it does not roll, but its hold begins.
    pub(super) fn new(words: &str, now: Instant) -> Roll {
        Roll { shown: words.to_string(), since: now, gone: None, wake: None }
    }

    /// The line is asked to say `words` as of `now`: it rolls to them when it says something else and what it says has been held for
    /// `Dur::HOLD`; else it goes on saying what it said.
    pub(super) fn say(&mut self, words: &str, now: Instant) {
        if words != self.shown && now.saturating_duration_since(self.since) >= Dur::HOLD {
            self.gone = Some(std::mem::replace(&mut self.shown, words.to_string()));
            self.since = now;
        }
    }

    /// As `say`, for a line that is a count (`Explored 12 files`, how long a turn has gone on): it rolls only where a number in it changed. New words that leave every
    /// number as it was (`Reading 2 files` becoming `Searching 2 files`) are no count that moved: the line takes them in place, at once, and does not
    /// roll, and it never rolls to a number that it already shows.
    pub(super) fn say_count(&mut self, words: &str, now: Instant) {
        if words != self.shown && numbers(words) == numbers(&self.shown) {
            self.shown = words.to_string();
            return;
        }
        self.say(words, now);
    }

    /// What is drawn as of `now`.
    pub(super) fn frame(&self, now: Instant) -> Frame<'_> {
        let done = fraction(now.saturating_duration_since(self.since), Tempo::ROLL.time);
        match &self.gone {
            Some(gone) if done < 1.0 => Frame::Rolling { leaving: gone, coming: &self.shown, done },
            _ => Frame::Still(&self.shown),
        }
    }

    /// How long the hold of what is said still has to go, when the line is asked for other words: when to look again for the roll to begin.
    pub(super) fn hold_left(&self, words: &str, now: Instant) -> Option<Duration> {
        (words != self.shown).then(|| Dur::HOLD.saturating_sub(now.saturating_duration_since(self.since)))
    }

    /// Whether a look at the end of the hold (`left` from `now`) is to be asked for: not when one is already.
    pub(super) fn wake_at(&mut self, now: Instant, left: Duration) -> bool {
        if self.wake.is_some_and(|wake| wake > now) {
            return false;
        }
        self.wake = Some(now + left);
        true
    }
}

/// The height of a line of text, as a multiple of its size (the one that GPUI sets when nothing says another: the golden ratio, which is
/// the very `f32` that the literal `1.618_034` was, bit for bit).
const LINE: f32 = std::f32::consts::GOLDEN_RATIO;

/// A line that rolls to what it is asked to say (see `Roll`), set as a quiet line of `size` and `colour`; where motion is not wanted it is
/// the line that says the words, with no state. While it is at rest it is the plain line of those words, so that nothing about it differs
/// from a line that does not roll.
#[derive(IntoElement)]
pub(super) struct Rolling {
    id: ElementId,
    words: SharedString,
    size: f32,
    colour: gpui_kit::Hsla,
    /// The words are a count (`Roll::say_count`): the digits stand each in the same width (`tabular`), and the line rolls only where a number changed.
    count: bool,
    /// The name that a script finds the line by, on its box (it stands for the roll too).
    probe: Option<String>,
    /// The words shimmer while the line stands at rest (the status of a subagent at work, Cursor's `shimmer`): this tells the shimmer from the others of the window.
    shimmer: Option<ElementId>,
}

impl Rolling {
    pub(super) fn new(id: impl Into<ElementId>, words: impl Into<SharedString>, size: f32, colour: gpui_kit::Hsla) -> Self {
        Self { id: id.into(), words: words.into(), size, colour, count: false, probe: None, shimmer: None }
    }

    /// The words shimmer while the line is at rest (a roll to new words is plain), where motion is wanted: the sweep of `widgets::Shimmer`, named `id`.
    pub(super) fn shimmered(mut self, id: impl Into<ElementId>) -> Self {
        self.shimmer = Some(id.into());
        self
    }

    /// The words are a count: tabular digits, and a roll only where a number moved.
    pub(super) fn count(mut self) -> Self {
        self.count = true;
        self
    }

    /// The name of the line's box for a script.
    pub(super) fn probe(mut self, name: impl Into<String>) -> Self {
        self.probe = Some(name.into());
        self
    }
}

impl RenderOnce for Rolling {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, colour, count) = (self.size, self.colour, self.count);
        let shimmer = self.shimmer.clone().filter(|_| !count);
        let line = move |words: &str| {
            let line = div().text_size(px(size)).text_color(colour).min_w_0().truncate();
            let line = if count { line.font_features(tabular()) } else { line };
            line.child(SharedString::from(words.to_string()))
        };
        // The box is named for a script, and while it rolls it has a second name (`-rolling`), so that a script can tell a line at rest from one that moves.
        let probe = self.probe.clone();
        let named_as = move |element: Div, rolling: bool| match &probe {
            Some(name) => {
                let (still, moving) = (name.clone(), format!("{name}-rolling"));
                let element = named(element, move || still);
                if rolling { named(element, move || moving) } else { element }
            }
            None => element,
        };
        if !widgets::moves() {
            return named_as(line(&self.words), false).into_any_element();
        }
        let now = widgets::now();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Roll::new(&self.words, now));
        state.update(cx, |roll, _| if count { roll.say_count(&self.words, now) } else { roll.say(&self.words, now) });
        // The line is looked at again when a roll is to begin: the hold is a time, and no one else asks for a frame then.
        let wait = state.read(cx).hold_left(&self.words, now);
        if !widgets::step_mode()
            && let Some(left) = wait.filter(|left| state.update(cx, |roll, _| roll.wake_at(now, *left)))
        {
            let view = window.current_view();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(left).await;
                cx.update(|cx| cx.notify(view));
            })
            .detach();
        }
        let roll = state.read(cx);
        match roll.frame(now) {
            Frame::Still(shown) => match shimmer {
                // The same line, its words swept by the band: one more child in the box of the plain line, which keeps its ellipsis.
                Some(id) => named_as(div().text_size(px(size)).text_color(colour).min_w_0().child(widgets::Shimmer::new(shown.to_string()).id(id).w_full().truncate()), false).into_any_element(),
                None => named_as(line(shown), false).into_any_element(),
            },
            Frame::Rolling { leaving, coming, done } => {
                if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                let way = Tempo::ROLL.curve.at(done);
                let height = size * LINE;
                // Both lines are the one line's room, and the box is clipped to it: the old one goes up out of it, and the new one comes in
                // from under it, a whole line each (translateY from 100% to 0 and from 0 to -100%).
                let room = div().relative().overflow_hidden().h(px(height));
                let room = if count {
                    // A count is a flex item among others (the words of a fold line before its chevron): the new words
                    // stand in the flow, so that the box is as wide as they are and nothing beside it moves for the roll, and the old ones hang over them.
                    room.min_w_0()
                        .child(line(leaving).absolute().left_0().w_full().top(px(-way * height)).opacity(1.0 - way))
                        .child(line(coming).relative().top(px((1.0 - way) * height)).opacity(way))
                } else {
                    room.min_w_0()
                        .child(line(leaving).absolute().w_full().top(px(-way * height)).opacity(1.0 - way))
                        .child(line(coming).absolute().w_full().top(px((1.0 - way) * height)).opacity(way))
                };
                named_as(room, true).into_any_element()
            }
        }
    }
}

/// How much of `time` has gone, from 0 to 1.
fn fraction(since: Duration, time: Duration) -> f32 {
    if time.is_zero() { 1.0 } else { (since.as_secs_f32() / time.as_secs_f32()).clamp(0.0, 1.0) }
}

/// How far below its place what arrives starts, in points (Cursor's tray: 8).
pub(super) const RISE: f32 = 8.0;

/// What arrives from a little below (the line at the end of a turn, a question): it comes up the `RISE` of 8 points and clears as it does,
/// over `Tempo::ARRIVE`, once, when it has a `key` (it just came, and motion is wanted); as it is when it has none. The rise is an offset of
/// the drawing (`relative().top(..)`), so nothing under it moves.
pub(super) fn arrive(element: Div, key: Option<usize>) -> AnyElement {
    match key {
        Some(key) => widgets::eased(true, element, ("chat-arrive", key), Tempo::ARRIVE.time, move |element: Div, done| {
            let way = Tempo::ARRIVE.curve.at(done);
            element.opacity(way).relative().top(px(RISE * (1.0 - way)))
        }),
        None => element.into_any_element(),
    }
}

/// What the chip of a file that was just put in the field is as `done` of its arrival is gone: it comes up from `RISE` points below on the Pop spring, so it is
/// clear well before it has got there and goes a little past its place (a point of the eight) before it rests. How clear it is never goes over whole.
pub(super) fn chip_step(done: f32) -> (f32, f32) {
    let way = crate::design::springs::POP.ease(done);
    (way.clamp(0.0, 1.0), RISE * (1.0 - way))
}

/// Which of the files that go along with a message are arriving at `now`: the chip of one that was first seen less than `time` ago. `known` is what was seen, path by path and when;
/// `first` says that nothing was seen before, so a draft that is restored with its files does not bring them in (they count as arrived long ago). A file that has gone is forgotten,
/// so one that is put in again arrives again.
pub(super) fn arriving_files(known: &mut Vec<(String, Instant)>, first: bool, paths: &[&str], now: Instant, time: Duration) -> Vec<bool> {
    known.retain(|(seen, _)| paths.contains(&seen.as_str()));
    paths
        .iter()
        .map(|path| {
            let at = match known.iter().find(|(seen, _)| seen == path) {
                Some((_, at)) => *at,
                None => {
                    let at = if first { now.checked_sub(time).unwrap_or(now) } else { now };
                    known.push((path.to_string(), at));
                    at
                }
            };
            now.saturating_duration_since(at) < time
        })
        .collect()
}

/// A chip that has just come (`on`: it is a moment old, and motion is wanted) comes up as `chip_step` says, once, in a box of its own that is the chip's size; it is as it is
/// where it is not. The rise is an offset of the drawing, so nothing round it moves.
pub(super) fn chip_in(on: bool, chip: AnyElement, id: impl Into<ElementId>) -> AnyElement {
    if !on {
        return chip;
    }
    widgets::eased(true, div().flex_none().child(chip), id, crate::design::springs::POP.ease_run(), move |chip: Div, done| {
        let (clear, below) = chip_step(done);
        chip.opacity(clear).relative().top(px(below))
    })
}

/// What a card docked above the field is as `done` of its arrival is gone, as `design::motion::TRAY_IN` says (150 ms outStrong, from 8 points below, clear to whole as it comes):
/// clear by the curve's way, and `lower`ed by what is left of the rise. Each kind of box lowers its own way (`lowered` is the way of a box in the flow).
pub(super) fn tray_step<E: Styled>(element: E, done: f32, lower: impl FnOnce(E, f32) -> E) -> E {
    let (clear, below) = crate::design::motion::TRAY_IN.at(done);
    lower(element.opacity(clear), below)
}

/// A box in the flow lowered `below` points: an offset of the drawing (`relative().top(..)`), so nothing under it moves.
pub(super) fn lowered<E: Styled>(element: E, below: f32) -> E {
    element.relative().top(px(below))
}

/// A card docked above the field that comes up as `tray_step` says, once, when it comes (it is the same one for as long as it keeps its `id`); as it is where motion is not wanted
/// (`on` is false: the callers pass what `widgets::moves` says).
pub(super) fn tray_in<E: Styled + IntoElement + 'static>(on: bool, element: E, id: impl Into<ElementId>, lower: impl Fn(E, f32) -> E + 'static) -> AnyElement {
    widgets::eased(on, element, id, crate::design::motion::TRAY_IN.motion.time, move |element: E, done| tray_step(element, done, &lower))
}

/// What a list that pops up at the field (the `@` and `/` lists, what is offered to add) is as `done` of its arrival is gone, as `design::motion::POP_IN` says (100 ms outQuint,
/// two points below its place, clear to whole as it comes): clear by the curve's way, and `lower`ed by what is left of the rise.
pub(super) fn pop_step<E: Styled>(element: E, done: f32, lower: impl FnOnce(E, f32) -> E) -> E {
    let (clear, below) = crate::design::motion::POP_IN.at(done);
    lower(element.opacity(clear), below)
}

/// A list that pops up at the field as `pop_step` says, once, when it comes (it is the same one for as long as it keeps its `id`); as it is where motion is not wanted
/// (`on` is false: the callers pass what `tray_moves` says).
pub(super) fn pop_in<E: Styled + IntoElement + 'static>(on: bool, element: E, id: impl Into<ElementId>, lower: impl Fn(E, f32) -> E + 'static) -> AnyElement {
    widgets::eased(on, element, id, crate::design::motion::POP_IN.motion.time, move |element: E, done| pop_step(element, done, &lower))
}

/// Whether the cards docked above the field come up: where motion is wanted (`widgets::moves`), and never in a test. The clock of a test stands still, so a card would stay eight points
/// low and clear, and a click that a test makes at the box where the card will be would miss it; how it comes is told by the tests of `tray_step`.
pub(super) fn tray_moves() -> bool {
    !cfg!(test) && widgets::moves()
}

/// Whether the card that asks takes its room from the list by degrees (`ask_dock::room_comes`): where `tray_moves` says the cards above the field come up, and in a test that watches
/// the frames in which the rows go up with it (`room_by_degrees_in_test`), which turns it on for as long as it holds the guard.
pub(super) fn room_moves() -> bool {
    #[cfg(test)]
    {
        if ROOM_IN_TEST.with(std::cell::Cell::get) {
            return widgets::moves();
        }
    }
    tray_moves()
}

#[cfg(test)]
thread_local! {
    static ROOM_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What `room_by_degrees_in_test` gives back: the room of the card that asks is by degrees until it is let go.
#[cfg(test)]
pub(super) struct RoomByDegrees(bool);

#[cfg(test)]
impl Drop for RoomByDegrees {
    fn drop(&mut self) {
        ROOM_IN_TEST.with(|on| on.set(self.0));
    }
}

/// Turns on, for a test, the room that a card takes from the list by degrees, which `tray_moves` keeps off in every test so that a click at the box where a card will be does not miss it.
#[cfg(test)]
pub(super) fn room_by_degrees_in_test() -> RoomByDegrees {
    RoomByDegrees(ROOM_IN_TEST.with(|on| on.replace(true)))
}

/// How clear a new line of streamed thought is `age` after it came: nothing at its moment, clearing to all of it over `Tempo::CHUNK_IN` on its curve. The answer's own streamed
/// text (`Item::Said`) is not drawn here: its words come in over `Tempo::WORD_IN` from 0, by the text view of the library (`reveal::fade`).
pub(super) fn chunk_alpha(age: Duration) -> f32 {
    Tempo::CHUNK_IN.curve.at(fraction(age, Tempo::CHUNK_IN.time))
}

/// What opens or shuts, drawn as its move says: it grows from the line that heads it to its height (or goes back to nothing) and comes
/// clear as it grows, clipped to what it has grown to so far. `place` tells this one from the others; `moving` is `None` where nothing moves
/// (the body is then as it is). A body that has shut is nothing at the end of its move.
pub(super) fn reveal(body: impl IntoElement + 'static, place: (&'static str, usize), moving: Option<Moving>, tempo: Tempo) -> AnyElement {
    reveal_telling(body, place, moving, tempo, |_| {})
}

/// `reveal`, and `told` hears how much of its time is gone (`done`: less than 1 while the move goes on) each time the move is laid out, for a part of the window that must know whether
/// the height it reads is still on its way (the foot of the Thread, `ask_dock::room_comes`).
pub(super) fn reveal_telling(body: impl IntoElement + 'static, place: (&'static str, usize), moving: Option<Moving>, tempo: Tempo, told: impl Fn(f32) + 'static) -> AnyElement {
    let Some(moving) = moving else {
        return body.into_any_element();
    };
    // Each move begins its own animation; the reveal keeps what it measured of the body from one move to the next.
    let key = (place.0, fade_key(place.1, u64::from(moving.epoch)));
    widgets::eased(true, body.into_any_element(), key, tempo.time, move |body: AnyElement, done| {
        told(done);
        if done >= 1.0 {
            return if moving.open { body } else { div().into_any_element() };
        }
        let way = moving.way(done, tempo.curve);
        MotionReveal::new(place, way, crate::probe::with_opacity(way, (0.0, 0.0), div().w_full().opacity(way).child(body))).into_any_element()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Tempo = Tempo::OPEN;

    fn at(start: Instant, millis: u64) -> Instant {
        start + widgets::ms(millis)
    }

    #[test]
    fn a_disclosure_that_is_seen_for_the_first_time_does_not_move() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        assert_eq!(all.look("tool-1", true, OPEN, start, true), None, "it was open when it came");
        assert_eq!(all.look("tool-1", true, OPEN, at(start, 16), true), None, "and it still is");
        assert_eq!(all.look("tool-2", false, OPEN, at(start, 16), true), None);
    }

    #[test]
    fn a_change_seen_as_it_comes_is_a_move_for_its_time_and_a_moment() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("thought-3", true, OPEN, start, true);
        // The thought ends and shuts of itself: a move from open to shut.
        let moving = all.look("thought-3", false, OPEN, at(start, 16), true).expect("it shut as it was looked at");
        assert_eq!((moving.open, moving.from), (false, 1.0), "from all the way open, going shut");
        let ends = OPEN.time + Dur::INSTANT;
        assert!(all.look("thought-3", false, OPEN, at(start, 16) + OPEN.time / 2, true).is_some(), "still going half way");
        assert!(all.look("thought-3", false, OPEN, at(start, 16) + ends - widgets::ms(1), true).is_some(), "going until its time and a moment");
        assert_eq!(all.look("thought-3", false, OPEN, at(start, 16) + ends, true), None, "then it is shut, and not a move");
    }

    #[test]
    fn two_moves_are_told_apart_and_the_same_move_is_the_same_while_it_lasts() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("fold-0", false, OPEN, start, true);
        let first = all.look("fold-0", true, OPEN, at(start, 10), true).unwrap();
        let again = all.look("fold-0", true, OPEN, at(start, 40), true).unwrap();
        assert_eq!((first.epoch, first.from, first.open), (again.epoch, again.from, again.open), "one move, looked at twice");
        let back = all.look("fold-0", false, OPEN, at(start, 1_000), true).unwrap();
        assert_ne!(back.epoch, first.epoch, "the next move is another");
        assert_eq!((back.from, back.open), (1.0, false));
    }

    #[test]
    fn what_was_out_of_sight_when_it_changed_is_drawn_as_it_is() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-9", true, OPEN, start, true);
        // It was scrolled away, and shut meanwhile: it comes back shut, and does not play a move that is long over.
        assert_eq!(all.look("tool-9", false, OPEN, at(start, 30_000), true), None);
        assert_eq!(all.look("tool-9", false, OPEN, at(start, 30_016), true), None);
    }

    #[test]
    fn what_the_user_presses_moves_whatever_the_time_since_it_was_drawn() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-4", false, OPEN, start, true);
        all.touched("tool-4", at(start, 60_000));
        let moving = all.look("tool-4", true, OPEN, at(start, 60_001), true).expect("pressed after a quiet minute");
        assert_eq!((moving.open, moving.from), (true, 0.0));
    }

    #[test]
    fn a_move_that_is_turned_round_goes_on_from_where_it_is() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-5", true, OPEN, start, true);
        let shutting = all.look("tool-5", false, OPEN, at(start, 10), true).unwrap();
        assert_eq!(shutting.from, 1.0);
        // Half way through its time it is pressed again: the opening begins from how open it is, not from nothing and not from all.
        let half = 10 + (OPEN.time.as_millis() as u64) / 2;
        let turned = all.look("tool-5", true, OPEN, at(start, half), true).unwrap();
        let expected = shutting.way(0.5, OPEN.curve);
        assert!((turned.from - expected).abs() < 1e-4 && turned.from > 0.0 && turned.from < 1.0, "from {} on the way, expected {expected}", turned.from);
        assert!(turned.open && turned.epoch != shutting.epoch);
    }

    #[test]
    fn the_room_of_a_body_that_opens_follows_the_move_it_is_in_and_is_whole_before_and_after() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        assert_eq!((all.way("todos", false, OPEN, start), all.way("todos", true, OPEN, start)), (0.0, 1.0), "nothing seen: shut or open, as it stands");
        all.look("todos", false, OPEN, start, true);
        all.touched("todos", at(start, 1_000));
        all.look("todos", true, OPEN, at(start, 1_001), true).expect("pressed open");
        let time = OPEN.time.as_millis() as u64;
        let at_ms = |millis: u64| all.way("todos", true, OPEN, at(start, 1_001 + millis));
        assert!(at_ms(0) < 0.05, "it begins from shut: {}", at_ms(0));
        let middle = at_ms(time / 2);
        assert!(middle > 0.0 && middle < 1.0, "half way through its time it is on its way: {middle}");
        assert!(at_ms(time / 4) <= middle + 1e-6, "and only goes on opening");
        assert_eq!(at_ms(time + 50), 1.0, "all the way open when its time is over");
    }

    #[test]
    fn where_motion_is_not_wanted_nothing_moves_and_nothing_is_kept() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        assert_eq!(all.look("tool-6", true, OPEN, start, false), None);
        assert_eq!(all.look("tool-6", false, OPEN, at(start, 10), false), None, "a change is not a move");
        assert!(all.seen.is_empty(), "no memory is made for a run that has no motion");
    }

    /// The milliseconds of `FORGET`, for `at`.
    fn forget_ms() -> u64 {
        FORGET.as_millis() as u64
    }

    #[test]
    fn what_is_not_looked_at_for_ten_minutes_is_let_go_and_comes_back_as_a_first_look() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-old", true, OPEN, start, true);
        // Cards come in ten minutes later, enough of them for the map to be gone through.
        let later = at(start, forget_ms() + 1);
        for n in 0..SWEEP_FROM {
            all.look(&format!("tool-{n}"), false, OPEN, later, true);
        }
        assert!(!all.seen.contains_key("tool-old"), "ten minutes and more unlooked at: no record of it is kept");
        assert!(all.seen.contains_key("tool-0"), "what was just looked at is kept");
        assert_eq!(all.look("tool-old", false, OPEN, at(later, 16), true), None, "it comes back shut where it was open: a first look, not a move");
        assert_eq!(all.look("tool-old", true, OPEN, at(later, 32), true).map(|moving| moving.open), Some(true), "and it moves from there, as any card does");
    }

    #[test]
    fn what_is_let_go_of_answers_as_it_did_when_it_was_kept() {
        let start = Instant::now();
        // `kept` is never gone through; `swept` is, once its cards have grown in number and ten minutes have passed.
        let mut kept = Disclosures { sweep_at: usize::MAX, ..Disclosures::default() };
        let mut swept = Disclosures::default();
        for n in 0..40u64 {
            for all in [&mut kept, &mut swept] {
                all.look(&format!("old-{n}"), n % 2 == 0, OPEN, at(start, n), true);
                // Some of them were seen to change, and their moves are long over.
                all.look(&format!("old-{n}"), n % 4 != 0, OPEN, at(start, 100 + n), true);
            }
        }
        let later = forget_ms() + 5_000;
        for n in 0..SWEEP_FROM as u64 {
            for all in [&mut kept, &mut swept] {
                all.look(&format!("new-{n}"), true, OPEN, at(start, later + n), true);
            }
        }
        assert!(swept.seen.len() < kept.seen.len(), "the one that was gone through let go of the old cards: {} and {}", swept.seen.len(), kept.seen.len());
        for n in 0..40u64 {
            let key = format!("old-{n}");
            for (step, open) in [(0, n % 2 == 0), (16, n % 2 != 0), (32, n % 2 != 0)] {
                let when = at(start, later + 1_000 + step);
                assert_eq!(kept.way(&key, open, OPEN, when), swept.way(&key, open, OPEN, when), "{key}: how open it is");
                assert_eq!(kept.look(&key, open, OPEN, when, true), swept.look(&key, open, OPEN, when, true), "{key}: whether it moves");
            }
        }
    }

    #[test]
    fn the_time_of_a_move_is_less_than_the_time_after_which_a_look_is_a_first_one() {
        // A record that was looked at more than `STALE` ago has no move on its way left, for `look` to answer differently from a first look: that is what letting it go rests on.
        // The two tempos that a disclosure of the Thread is looked at with are the cards' (`OPEN`) and the to-do drawer's.
        for tempo in [Tempo::OPEN, Tempo::DRAWER] {
            assert!(tempo.time + Dur::INSTANT <= STALE, "{:?} is over before {STALE:?}", tempo.time);
        }
        assert!(FORGET > STALE);
    }

    #[test]
    fn the_map_keeps_what_was_drawn_in_the_last_ten_minutes_and_no_more_for_as_long_as_the_thread_lives() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        // A card for each second, each looked at once, for hours.
        let turns = 20_000u64;
        for turn in 0..turns {
            all.look(&format!("tool-{turn}"), false, OPEN, at(start, turn * 1_000), true);
        }
        let ten_minutes = FORGET.as_secs();
        for turn in turns - ten_minutes..turns {
            assert!(all.seen.contains_key(&format!("tool-{turn}")), "card {turn} was looked at less than ten minutes ago");
        }
        assert!(all.seen.len() <= 2 * (ten_minutes as usize + 1) + 1, "the map holds {} records of the {turns} cards that were drawn", all.seen.len());
    }

    #[test]
    fn the_map_is_gone_through_again_only_when_it_has_doubled_and_begins_again_with_a_conversation() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        for n in 0..=SWEEP_FROM {
            all.look(&format!("fold-{n}"), true, OPEN, at(start, n as u64), true);
        }
        assert_eq!(all.seen.len(), SWEEP_FROM + 1, "all of them were looked at a moment ago: none went");
        assert_eq!(all.sweep_at, 2 * SWEEP_FROM, "the next going-through waits for twice as many");
        all.clear();
        assert!(all.seen.is_empty() && all.sweep_at == 0, "a new conversation is not held to the size of the last one");
    }

    #[test]
    fn a_move_goes_from_where_it_began_to_the_end_it_goes_to_and_stops_there_exactly() {
        let opening = Moving { epoch: 1, from: 0.0, open: true };
        let shutting = Moving { epoch: 2, from: 1.0, open: false };
        for curve in [Curve::OUT_STRONG, Curve::EASE_IN_OUT] {
            assert_eq!((opening.way(0.0, curve), opening.way(1.0, curve)), (0.0, 1.0));
            assert_eq!((shutting.way(0.0, curve), shutting.way(1.0, curve)), (1.0, 0.0));
            let steps: Vec<f32> = (0..=20).map(|step| opening.way(step as f32 / 20.0, curve)).collect();
            assert!(steps.windows(2).all(|pair| pair[0] <= pair[1] + 1e-6), "it only opens while it opens: {steps:?}");
        }
        let from_half = Moving { epoch: 3, from: 0.5, open: true };
        assert_eq!((from_half.way(0.0, Curve::OUT_STRONG), from_half.way(2.0, Curve::OUT_STRONG)), (0.5, 1.0));
    }

    #[test]
    fn a_turn_of_the_readers_own_always_goes_to_the_end() {
        assert!(goes_to_end(Came::You, Some(0.0)));
        assert!(goes_to_end(Came::You, Some(4_000.0)), "from far above, where they were reading");
        assert!(goes_to_end(Came::You, None), "from further than the rows that are built");
    }

    /// Mended to the new fact (the table of `window_tests/stays_put.rs` found it): what the agent does, a message of the reader's own that waits and a question took a reader who was
    /// as far as a row, or two lines (48 points), over the end to the end, with the way back to it shown on his screen, and what he read moved. The way is `RETAKE` now, the measure that the
    /// way back asks, and nothing more: a reader who has the arrow is not carried.
    #[test]
    fn what_the_agent_does_goes_to_the_end_only_while_the_reader_is_at_it_as_the_way_back_counts() {
        use super::scroller::RETAKE;
        let table = [
            (0.0, true, "at the end"),
            (RETAKE, true, "the way that a hand that comes down is given the end back"),
            (RETAKE + 0.5, false, "a hair over it has the way back, and is not carried"),
            (10.0, false, "a pad that went up a few points: the arrow is shown, the rows stay"),
            (24.0, false, "a line, which a short last row used to be taken for the end from"),
            (48.0, false, "two lines, which a tall last row was"),
            (600.0, false, "scrolled up to read"),
        ];
        for (below, goes, why) in table {
            assert_eq!(goes_to_end(Came::Agent, Some(below)), goes, "{below} points over the end: {why}");
            assert_eq!(at_the_end(below), goes, "{below}: {why}");
        }
        assert!(!goes_to_end(Came::Agent, None), "the end is not even in sight");
    }

    #[test]
    fn a_list_that_is_given_a_reach_takes_the_end_to_be_that_far_for_the_thread_that_asked() {
        reach_in_test(Some(48.0));
        let wide = (at_the_end(48.0), at_the_end(48.5));
        reach_in_test(None);
        assert_eq!(wide, (true, false));
        assert!(!at_the_end(48.0), "and the reach is `RETAKE` again when it is let go");
    }

    #[test]
    fn the_way_back_counts_what_came_while_the_reader_was_away_and_nothing_at_the_end() {
        assert_eq!(unread_after(0, 1, true), 1);
        assert_eq!(unread_after(2, 3, true), 5, "what came is added to what waits");
        assert_eq!(unread_after(2, 3, false), 0, "back at the end, nothing is unseen");
        assert_eq!(unread_after(0, 0, true), 0);
    }

    fn lines(words: &[&str]) -> Vec<String> {
        words.iter().map(|words| words.to_string()).collect()
    }

    /// Whether an element that a helper made is one that animates (`widgets::eased` wraps it) or the plain element that was given.
    fn animates(mut element: AnyElement) -> bool {
        element.downcast_mut::<widgets::Eased<AnyElement>>().is_some() || element.downcast_mut::<widgets::Eased<Div>>().is_some()
    }

    #[test]
    fn where_motion_is_not_wanted_no_move_is_told_of_and_no_helper_builds_an_animation() {
        let (mut all, mut queue, start) = (Disclosures::default(), Queue::default(), Instant::now());
        // What the rows ask is `wanted` = `widgets::moves()`: off, a thought that ends, a fold that is pressed and a drawer that is
        // toggled are changes that no move comes of, however they come.
        let moving = all.look("thought-1", true, OPEN, start, false);
        assert_eq!(moving, None);
        all.touched("thought-1", at(start, 8));
        assert_eq!(all.look("thought-1", false, OPEN, at(start, 16), false), None, "it shut, and that is all");
        assert_eq!(all.look("todos", true, Tempo::DRAWER, at(start, 24), false), None);
        assert_eq!(all.look("todos", false, Tempo::DRAWER, at(start, 40), false), None);
        // A line that leaves the queue is not kept to be drawn going.
        queue.look(&lines(&["a", "b"]), start, false);
        assert!(queue.look(&lines(&["b"]), at(start, 16), false).is_empty());
        // So the helpers are given nothing to move, and make the plain element: no `Eased`, no timer.
        assert!(!animates(reveal(div(), ("a-body", 0), moving, OPEN)));
        assert!(!animates(reveal(div(), ("a-body", 0), None, Tempo::DRAWER)));
        assert!(!animates(arrive(div(), None)), "an arrival that was not seen to come (it is noted only where motion is wanted)");
    }

    #[test]
    fn where_motion_is_wanted_the_same_helpers_do_animate() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("thought-1", true, OPEN, start, true);
        let moving = all.look("thought-1", false, OPEN, at(start, 16), true);
        assert!(moving.is_some());
        assert!(animates(reveal(div(), ("a-body", 0), moving, OPEN)));
        assert!(animates(arrive(div(), Some(3))));
    }

    #[test]
    fn a_line_that_is_sent_is_kept_where_it_stood_for_the_time_of_its_going() {
        let (mut queue, start) = (Queue::default(), Instant::now());
        assert!(queue.look(&lines(&["one", "two"]), start, true).is_empty(), "the first look: nothing left");
        let gone = queue.look(&lines(&["two"]), at(start, 16), true).to_vec();
        assert_eq!(gone.len(), 1);
        assert_eq!((gone[0].at, gone[0].words.as_str()), (0, "one"), "the first line left, from the first place");
        let ends = Tempo::LEAVE.time + Dur::INSTANT;
        assert_eq!(queue.look(&lines(&["two"]), at(start, 16) + ends - widgets::ms(1), true).len(), 1, "going until its time and a moment");
        assert!(queue.look(&lines(&["two"]), at(start, 16) + ends, true).is_empty(), "then it is gone for good");
    }

    #[test]
    fn a_line_that_moved_up_or_down_has_not_left_and_the_last_of_two_alike_is_the_one_that_leaves() {
        let (mut queue, start) = (Queue::default(), Instant::now());
        queue.look(&lines(&["a", "b", "b"]), start, true);
        assert!(queue.look(&lines(&["b", "a", "b"]), at(start, 16), true).is_empty(), "moved, not sent");
        let gone = queue.look(&lines(&["b", "a"]), at(start, 32), true).to_vec();
        assert_eq!(gone.iter().map(|gone| (gone.at, gone.words.as_str())).collect::<Vec<_>>(), vec![(2, "b")]);
    }

    #[test]
    fn two_lines_that_leave_from_one_place_one_after_the_other_are_two_moves() {
        let (mut queue, start) = (Queue::default(), Instant::now());
        queue.look(&lines(&["a", "b"]), start, true);
        let first = queue.look(&lines(&["b"]), at(start, 16), true)[0].key;
        let gone = queue.look(&lines(&[]), at(start, 100), true).to_vec();
        assert_eq!(gone.len(), 2, "the first is still on its way out, and the second begins");
        assert_ne!(gone[0].key, gone[1].key);
        assert_eq!(gone[0].key, first, "the first goes on as the same move");
    }

    #[test]
    fn a_line_that_left_unseen_or_where_motion_is_not_wanted_is_not_kept() {
        let (mut queue, start) = (Queue::default(), Instant::now());
        queue.look(&lines(&["a"]), start, true);
        assert!(queue.look(&lines(&[]), start + STALE + widgets::ms(1), true).is_empty(), "the last look was long ago");
        queue.look(&lines(&["a"]), at(start, 10_000), true);
        assert!(queue.look(&lines(&[]), at(start, 10_016), false).is_empty(), "no motion: it is just gone");
    }

    #[test]
    fn a_line_holds_each_status_for_a_second_and_a_fifth_before_it_rolls_to_the_next() {
        let start = Instant::now();
        let mut line = Roll::new("explore \u{b7} 1 call", start);
        assert_eq!(line.frame(start), Frame::Still("explore \u{b7} 1 call"));
        // A new status that is asked for at once waits: the hold of the first has not gone.
        line.say("explore \u{b7} 2 calls", at(start, 100));
        assert_eq!(line.frame(at(start, 100)), Frame::Still("explore \u{b7} 1 call"));
        line.say("explore \u{b7} 2 calls", at(start, 1_199));
        assert_eq!(line.frame(at(start, 1_199)), Frame::Still("explore \u{b7} 1 call"), "a millisecond short of the hold");
        // The hold is over: it rolls, from the first word of the roll.
        line.say("explore \u{b7} 2 calls", at(start, 1_200));
        assert_eq!(line.frame(at(start, 1_200)), Frame::Rolling { leaving: "explore \u{b7} 1 call", coming: "explore \u{b7} 2 calls", done: 0.0 });
    }

    #[test]
    fn a_roll_takes_three_hundred_milliseconds_and_then_the_line_is_still_on_the_new_status() {
        let start = Instant::now();
        let mut line = Roll::new("a", start);
        line.say("b", at(start, 1_500));
        let half = at(start, 1_500) + Tempo::ROLL.time / 2;
        assert!(matches!(line.frame(half), Frame::Rolling { done, .. } if (done - 0.5).abs() < 1e-3), "half of the roll");
        assert_eq!(line.frame(at(start, 1_500) + Tempo::ROLL.time), Frame::Still("b"), "its time is over");
    }

    #[test]
    fn the_hold_of_a_status_is_from_the_moment_its_roll_began_and_the_latest_ask_wins() {
        let start = Instant::now();
        let mut line = Roll::new("a", start);
        line.say("b", at(start, 1_300));
        // `c` comes at once after the roll to `b` began: it waits for the hold of `b`, not for that of `a`.
        line.say("c", at(start, 1_700));
        assert_eq!(line.frame(at(start, 2_000)), Frame::Still("b"));
        assert_eq!(line.hold_left("c", at(start, 1_700)), Some(Dur::HOLD - widgets::ms(400)));
        // `d` is asked for before the hold is over and takes the place of `c`: the line rolls from `b` to `d` and never says `c`.
        line.say("d", at(start, 2_400));
        assert_eq!(line.frame(at(start, 2_400)), Frame::Still("b"), "still held: 1100 ms since the roll");
        line.say("d", at(start, 2_500));
        assert_eq!(line.frame(at(start, 2_500)), Frame::Rolling { leaving: "b", coming: "d", done: 0.0 });
    }

    #[test]
    fn a_status_that_comes_back_within_the_hold_does_not_roll_at_all() {
        let start = Instant::now();
        let mut line = Roll::new("a", start);
        line.say("b", at(start, 300));
        line.say("a", at(start, 900));
        line.say("a", at(start, 5_000));
        assert_eq!(line.frame(at(start, 5_000)), Frame::Still("a"));
        assert_eq!(line.hold_left("a", at(start, 5_000)), None, "nothing is waited for");
    }

    #[test]
    fn a_look_at_the_end_of_a_hold_is_asked_for_once() {
        let start = Instant::now();
        let mut line = Roll::new("a", start);
        assert!(line.wake_at(start, widgets::ms(900)), "the first time it is asked for");
        assert!(!line.wake_at(at(start, 100), widgets::ms(800)), "it is already asked for");
        assert!(line.wake_at(at(start, 1_000), widgets::ms(200)), "the look came and went: the next hold asks again");
    }

    #[test]
    fn what_is_let_go_of_is_looked_at_as_new() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        all.look("tool-7", true, OPEN, start, true);
        all.clear();
        assert_eq!(all.look("tool-7", false, OPEN, at(start, 10), true), None, "the conversation began again: nothing is remembered");
    }

    #[test]
    fn a_queued_message_counts_once_when_taken_into_the_transcript_and_does_not_jump_a_scrolled_up_reader() {
        let user = |text: &str, queued: bool| Item::User { text: text.into(), queued, files: Vec::new() };
        // A message that enters the strip while the agent works is not in the drawn transcript: it is not `Came::You` and counts 0.
        let items = vec![user("first", false), user("queued one", true)];
        assert_eq!(arrived_drawn(&items, 1, 0, 1), (Came::Agent, 0, false));
        // A message taken back from the strip (`Unqueued`) leaves `drawn_now == drawn_before` and counts 0.
        let after_unqueue = vec![user("first", false)];
        assert_eq!(arrived_drawn(&after_unqueue, 2, 1, 0), (Came::Agent, 0, false));
        // When the agent writes `Item::Said` while a message waits in the strip (`waiting == 1`), `Item::Said` is inserted before the
        // waiting item and is still counted in `arrived_drawn`.
        let with_said = vec![user("first", false), Item::Said("answer".into()), user("queued one", true)];
        assert_eq!(arrived_drawn(&with_said, 2, 1, 1), (Came::Agent, 1, false));
        // When the turn ends (`Footer` inserted) and the agent takes the queued message (`queued: false`), the taken message enters the
        // drawn transcript once: it is `Came::Agent` (so a scrolled-up reader is not jumped to the end) and counts 1.
        let taken = vec![
            user("first", false),
            Item::Said("answer".into()),
            Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 1 },
            user("queued one", false),
        ];
        assert_eq!(arrived_drawn(&taken, 3, 1, 0), (Came::Agent, 1, true));
        // A turn that the user sends straight into the transcript when nothing waited is `Came::You`.
        let fresh = vec![user("first", false), user("second", false)];
        assert_eq!(arrived_drawn(&fresh, 1, 0, 0), (Came::You, 0, false));
    }

    #[test]
    fn a_streamed_thought_chunk_is_nothing_at_its_moment_and_all_of_it_at_the_tables_time_and_only_goes_forward() {
        assert_eq!(chunk_alpha(Duration::ZERO), 0.0, "nothing at the moment that it came");
        assert_eq!(chunk_alpha(Tempo::CHUNK_IN.time), 1.0, "all of it at the table's time, to the last bit");
        assert_eq!(chunk_alpha(widgets::ms(5_000)), 1.0, "and after it");
        let mut last = 0.0;
        for ms in 0..=Tempo::CHUNK_IN.time.as_millis() as u64 + 50 {
            let now = chunk_alpha(widgets::ms(ms));
            assert!((last..=1.0).contains(&now), "at {ms} ms: {now} after {last}");
            last = now;
        }
    }
}
