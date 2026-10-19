//! How the conversation moves: what opens and shuts (`Disclosures`, `reveal`), told as rules of numbers and instants that a test can
//! step through, and the elements that draw them. Every move is one `widgets::Tempo` of Cursor's table, asks `widgets::moves()` first, and
//! where motion is not wanted is the element as it ends up, with no timer started.

use super::*;
use gpui_kit::base::motion::MotionReveal;
use gpui_kit::{Bounds, ContentMask, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, RenderOnce, Style};
use widgets::{Curve, Dur, Tempo};

/// How long a disclosure may have been out of sight and still move when it is seen to have changed: a row that was not drawn for longer
/// than this (it was scrolled away, or the window was not shown) is drawn as it is now, and does not play what it missed.
const STALE: Duration = Duration::from_secs(2);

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

    /// The move of what goes the other way as this one goes (what shows of a card while it is shut, as the card opens): shut as this is
    /// open, and as open as this is shut, at every moment of the move.
    pub(super) fn inverse(self) -> Moving {
        Moving { epoch: self.epoch, from: 1.0 - self.from, open: !self.open }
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
}

impl Disclosures {
    /// Looks at the disclosure `key`, drawn `open` or shut as of now, and says whether it is in a move, and which. The first look at a
    /// disclosure is not a move, and neither is a change that was not seen as it came (`STALE`). `wanted` is whether motion is wanted:
    /// where it is not, nothing is a move and nothing is kept.
    pub(super) fn look(&mut self, key: &str, open: bool, tempo: Tempo, now: Instant, wanted: bool) -> Option<Moving> {
        if !wanted {
            return None;
        }
        let Some(seen) = self.seen.get_mut(key) else {
            self.seen.insert(key.to_string(), Seen { open, looked: now, moved: None });
            return None;
        };
        if seen.open != open {
            seen.moved = (now.saturating_duration_since(seen.looked) <= STALE).then(|| {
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
    }
}

/// Where the body of a thought is while the thought folds after it ended, and what its box is then. The fold has its own stages, in the order
/// of Cursor's (study E4): the body goes to its first line, the line is held as a preview, and the preview goes. None of them touches the
/// opacity of the body: only its height moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stage {
    /// All of the body, as it is while it is thought, or as the reader opened it.
    Open,
    /// On its way to its first line, `done` of `Tempo::FOLD_BODY` gone.
    Shrinking { done: f32 },
    /// The first line alone, for `Dur::FOLD_HOLD`.
    Held,
    /// The first line on its way out, `done` of `Tempo::FOLD_PREVIEW_OUT` gone.
    Going { done: f32 },
    /// Nothing of the body.
    Gone,
    /// Turned round on its way (the reader pressed the thought, or it is thought again): from the place `from` to the place `to`, `done` of
    /// `Tempo::OPEN` gone. A place is 0 for nothing of the body, 1 for its first line, and 2 for all of it.
    Turning { from: f32, to: f32, done: f32 },
}

impl Stage {
    /// Where the body is, from 0 (nothing of it) through 1 (its first line) to 2 (all of it), and exactly at an end where the move of the
    /// stage is over.
    pub(super) fn place(self) -> f32 {
        match self {
            Stage::Open => 2.0,
            Stage::Shrinking { done } => 2.0 - Tempo::FOLD_BODY.curve.at(done),
            Stage::Held => 1.0,
            Stage::Going { done } => 1.0 - Tempo::FOLD_PREVIEW_OUT.curve.at(done),
            Stage::Gone => 0.0,
            Stage::Turning { to, done, .. } if done >= 1.0 => to,
            Stage::Turning { from, to, done } => from + (to - from) * Tempo::OPEN.curve.at(done),
        }
    }

    /// How tall the box of the body is when the body is `whole` tall and its first line, with the gap above it, is `line`: none while it is
    /// open, where the box is as tall as the body is. A body that is no taller than a line has no first line to go to.
    pub(super) fn height(self, whole: f32, line: f32) -> Option<f32> {
        if self == Stage::Open {
            return None;
        }
        let line = line.min(whole);
        let place = self.place();
        Some(if place >= 2.0 {
            whole
        } else if place <= 1.0 {
            line * place
        } else {
            line + (whole - line) * (place - 1.0)
        })
    }

    /// Whether the body is on its way somewhere, so that another frame is wanted after this one.
    pub(super) fn is_moving(self) -> bool {
        !matches!(self, Stage::Open | Stage::Gone)
    }
}

/// What a thought's body is going through. Looked at once in each frame with what the thought is wanted to be (open while it is thought, shut
/// after), it says the stage of the body. A thought that ends goes through the stages of its fold in their time; one that the reader shuts
/// is left to the disclosure's own move (`reveal`); a press in the middle of a fold turns it round from where the body is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fold {
    /// What the last look wanted: all of the body, or none of it.
    wanted: bool,
    looked: Instant,
    plan: Plan,
    /// The reader pressed the thought since the last look.
    pressed: bool,
}

#[derive(Clone, Copy, Debug)]
enum Plan {
    /// Where it is wanted: all of the body, or none.
    Rest,
    Folding { since: Instant },
    Turning { since: Instant, from: f32, to: f32 },
}

impl Fold {
    /// A thought that is seen for the first time, `wanted` open or shut: it is as it is, and nothing is played.
    pub(super) fn new(wanted: bool, now: Instant) -> Fold {
        Fold { wanted, looked: now, plan: Plan::Rest, pressed: false }
    }

    /// The stage of the body as of `now`, by what the thought is going through.
    fn stage(&self, now: Instant) -> Stage {
        match self.plan {
            Plan::Rest if self.wanted => Stage::Open,
            Plan::Rest => Stage::Gone,
            Plan::Folding { since } => {
                let gone = now.saturating_duration_since(since);
                let (shrinks, goes) = (Tempo::FOLD_BODY.time, Tempo::FOLD_PREVIEW_OUT.time);
                if gone < shrinks {
                    Stage::Shrinking { done: fraction(gone, shrinks) }
                } else if gone < shrinks + Dur::FOLD_HOLD {
                    Stage::Held
                } else if gone < shrinks + Dur::FOLD_HOLD + goes {
                    Stage::Going { done: fraction(gone - shrinks - Dur::FOLD_HOLD, goes) }
                } else {
                    Stage::Gone
                }
            }
            Plan::Turning { since, from, to } => {
                // It is a turn for its time and a moment, as the move of the disclosure is that is begun by the same press (`Disclosures::look`),
                // so that the disclosure's move is over when the turn is: the body is not drawn by that move after the turn has drawn it.
                let gone = now.saturating_duration_since(since);
                match (gone < Tempo::OPEN.time + Dur::INSTANT, to > 0.0) {
                    (true, _) => Stage::Turning { from, to, done: fraction(gone, Tempo::OPEN.time) },
                    (false, true) => Stage::Open,
                    (false, false) => Stage::Gone,
                }
            }
        }
    }

    /// Looks at the thought as of `now`, `wanted` open or shut, and says the stage of its body. `moves` is whether motion is wanted: where it
    /// is not, the body is all there or not there at all, and nothing is kept. A change that was not seen as it came (`STALE`) is not played.
    pub(super) fn look(&mut self, now: Instant, wanted: bool, moves: bool) -> Stage {
        if !moves {
            *self = Fold::new(wanted, now);
            return self.stage(now);
        }
        if wanted != self.wanted {
            // Where the body is as it changes: all there, nothing there, or somewhere on a way (the fold, or a turn).
            let place = self.stage(now).place();
            let seen = self.pressed || now.saturating_duration_since(self.looked) <= STALE;
            self.plan = if !seen {
                Plan::Rest
            } else if place > 0.0 && place < 2.0 {
                Plan::Turning { since: now, from: place, to: if wanted { 2.0 } else { 0.0 } }
            } else if !wanted && !self.pressed {
                // A thought that ended by itself, with all of its body there. What the reader shut, or opened from nothing, is the
                // disclosure's own move (`reveal`).
                Plan::Folding { since: now }
            } else {
                Plan::Rest
            };
            self.wanted = wanted;
        }
        self.pressed = false;
        self.looked = now;
        self.stage(now)
    }

    /// The reader pressed the thought: the change that comes of it is theirs, and is played whatever the time since the last look.
    pub(super) fn touched(&mut self) {
        self.pressed = true;
    }
}

/// The thoughts of the conversation, each with its fold, by the key of its row.
#[derive(Debug, Default)]
pub(super) struct Folds {
    by_key: HashMap<String, Fold>,
}

impl Folds {
    /// Looks at the thought `key`, `wanted` open or shut as of now, and says the stage of its body (see `Fold::look`). The first look at a
    /// thought is not a fold. Where motion is not wanted nothing is kept.
    pub(super) fn look(&mut self, key: &str, now: Instant, wanted: bool, moves: bool) -> Stage {
        if !moves {
            self.by_key.remove(key);
            return if wanted { Stage::Open } else { Stage::Gone };
        }
        match self.by_key.get_mut(key) {
            Some(fold) => fold.look(now, wanted, moves),
            None => {
                self.by_key.insert(key.to_string(), Fold::new(wanted, now));
                if wanted { Stage::Open } else { Stage::Gone }
            }
        }
    }

    /// The reader pressed what is at `key`. A press on what was not looked at is nothing.
    pub(super) fn touched(&mut self, key: &str) {
        if let Some(fold) = self.by_key.get_mut(key) {
            fold.touched();
        }
    }

    /// All of it is let go of: the conversation began again.
    pub(super) fn clear(&mut self) {
        self.by_key.clear();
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

/// Whether the reader is at the end of the conversation, for what comes after it: the end is no further below the list than one row
/// (`end` is how far, and how high the last row is: a scroll of less than a row, as a trackpad makes of itself, has not left the end).
/// An end that is not in sight is far.
pub(super) fn at_the_end(end: Option<(f32, f32)>) -> bool {
    end.is_some_and(|(below, row)| below <= row)
}

/// Whether the list goes to the end for what came: for a turn of the reader's always, and for what the agent does only while the reader is
/// at the end (the list does not move under someone who scrolled up to read).
pub(super) fn goes_to_end(came: Came, end: Option<(f32, f32)>) -> bool {
    came == Came::You || at_the_end(end)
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
    let row = div().w_full().overflow_hidden().child(
        div()
            .w_full()
            .h(px(QUEUED_ROW))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .text_size(px(META))
            .text_color(dim(theme))
            .child(glyph(assets::STEER, 12.0, theme.text_faint))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(line.words.clone()))),
    );
    widgets::eased(true, row, ("chat-queue-gone", line.key), Tempo::LEAVE.time, |row, done| {
        let way = Tempo::LEAVE.curve.at(done);
        row.h(px(QUEUED_ROW * (1.0 - way))).opacity(1.0 - way)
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

/// The height of a line of text, as a multiple of its size (the one that GPUI sets when nothing says another).
const LINE: f32 = 1.618_034;

/// A line that rolls to what it is asked to say (see `Roll`), set as a quiet line of `size` and `colour`; where motion is not wanted it is
/// the line that says the words, with no state. While it is at rest it is the plain line of those words, so that nothing about it differs
/// from a line that does not roll.
#[derive(IntoElement)]
pub(super) struct Rolling {
    id: ElementId,
    words: SharedString,
    size: f32,
    colour: gpui_kit::Hsla,
}

impl Rolling {
    pub(super) fn new(id: impl Into<ElementId>, words: impl Into<SharedString>, size: f32, colour: gpui_kit::Hsla) -> Self {
        Self { id: id.into(), words: words.into(), size, colour }
    }
}

impl RenderOnce for Rolling {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, colour) = (self.size, self.colour);
        let line = move |words: &str| div().min_w_0().truncate().text_size(px(size)).text_color(colour).child(SharedString::from(words.to_string()));
        if !widgets::moves() {
            return line(&self.words).into_any_element();
        }
        let now = widgets::now();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Roll::new(&self.words, now));
        state.update(cx, |roll, _| roll.say(&self.words, now));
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
            Frame::Still(shown) => line(shown).into_any_element(),
            Frame::Rolling { leaving, coming, done } => {
                if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                let way = Tempo::ROLL.curve.at(done);
                let height = size * LINE;
                // Both lines are the one line's room, and the box is clipped to it: the old one goes up out of it, and the new one comes in
                // from under it, a whole line each (translateY from 100% to 0 and from 0 to -100%).
                div()
                    .relative()
                    .overflow_hidden()
                    .min_w_0()
                    .h(px(height))
                    .child(line(leaving).absolute().w_full().top(px(-way * height)).opacity(1.0 - way))
                    .child(line(coming).absolute().w_full().top(px((1.0 - way) * height)).opacity(way))
                    .into_any_element()
            }
        }
    }
}

/// How much of `time` has gone, from 0 to 1.
fn fraction(since: Duration, time: Duration) -> f32 {
    if time.is_zero() { 1.0 } else { (since.as_secs_f32() / time.as_secs_f32()).clamp(0.0, 1.0) }
}

/// How far below its place what arrives starts, in points (Cursor's tray: 8).
const RISE: f32 = 8.0;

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

/// How clear a new line of streamed thought is at its moment: 23 % when it begins (`0 ms`), clearing linearly to 100 % over
/// `Tempo::CHUNK_IN` (`130 ms`; study §1 E3). The answer's own streamed text (`Item::Said`) is not touched: whether Cursor fades
/// the text of an answer is not in the recording.
pub(super) const CHUNK_ALPHA_START: f32 = 0.23;

pub(super) fn chunk_alpha(age: Duration) -> f32 {
    let done = Tempo::CHUNK_IN.curve.at(fraction(age, Tempo::CHUNK_IN.time));
    CHUNK_ALPHA_START + (1.0 - CHUNK_ALPHA_START) * done
}

/// What opens or shuts, drawn as its move says: it grows from the line that heads it to its height (or goes back to nothing) and comes
/// clear as it grows, clipped to what it has grown to so far. `place` tells this one from the others; `moving` is `None` where nothing moves
/// (the body is then as it is). A body that has shut is nothing at the end of its move.
pub(super) fn reveal(body: impl IntoElement + 'static, place: (&'static str, usize), moving: Option<Moving>, tempo: Tempo) -> AnyElement {
    let Some(moving) = moving else {
        return body.into_any_element();
    };
    // Each move begins its own animation; the reveal keeps what it measured of the body from one move to the next.
    let key = (place.0, fade_key(place.1, u64::from(moving.epoch)));
    widgets::eased(true, body.into_any_element(), key, tempo.time, move |body: AnyElement, done| {
        if done >= 1.0 {
            return if moving.open { body } else { div().into_any_element() };
        }
        let way = moving.way(done, tempo.curve);
        MotionReveal::new(place, way, crate::probe::with_opacity(way, (0.0, 0.0), div().w_full().opacity(way).child(body))).into_any_element()
    })
}

#[cfg(test)]
thread_local! {
    /// The time that the fold of a thought reads in a test, where one is set.
    pub(super) static STEPPED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// The clock of the fold of a thought: the window's own, which a script steps by hand; a test sets its own.
pub(super) fn clock() -> Instant {
    #[cfg(test)]
    if let Some(now) = STEPPED.with(|stepped| stepped.get()) {
        return now;
    }
    widgets::now()
}

/// The body of a thought, drawn in a stage of its fold: the body is laid out whole, at its own height, in a box that is as tall as the stage
/// says, and what is below the box is clipped. Nothing about the body is faded: only the box moves, as the box of the row that glides does
/// (`Glide`). It remembers how tall the body was in the frame before (a stage needs it to know how far to go, and the frame in which the
/// fold begins has the body whole), and puts no id on GPUI's element stack, so that the body keeps its text selection and its links when
/// the stage changes.
struct Folding {
    id: ElementId,
    stage: Stage,
    /// The first line of the body with the gap above it: the height that the box is held at.
    line: f32,
    child: Option<AnyElement>,
}

impl Folding {
    /// How tall the body was when it was laid out last, as the library keeps what an element asks it to, while it is drawn in each frame.
    fn natural(&self, window: &mut Window) -> Option<f32> {
        window.with_global_id(self.id.clone(), |id, window| {
            window.with_element_state(id, |state: Option<Option<f32>>, _| {
                let natural = state.flatten();
                (natural, natural)
            })
        })
    }

    fn remember(&self, window: &mut Window, natural: f32) {
        window.with_global_id(self.id.clone(), |id, window| window.with_element_state(id, |_: Option<Option<f32>>, _| ((), Some(natural))));
    }
}

impl IntoElement for Folding {
    type Element = Folding;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl gpui_kit::Element for Folding {
    type RequestLayoutState = (AnyElement, LayoutId);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let natural = self.natural(window);
        let mut child = self.child.take().expect("a fold is laid out once");
        let inside = child.request_layout(window, cx);
        let mut style = Style::default();
        if let Some(height) = natural.and_then(|natural| self.stage.height(natural, self.line)) {
            style.size.height = px(height).into();
        }
        (window.request_layout(style, [inside], cx), (child, inside))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (child, inside): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The body was laid out at its own height, inside a box that is as tall as the stage has got to: this is how tall it is.
        let natural = f32::from(window.layout_bounds(*inside).size.height);
        self.remember(window, natural);
        if self.stage.is_moving() && !widgets::step_mode() {
            window.request_animation_frame();
        }
        if self.stage == Stage::Open {
            child.prepaint(window, cx);
        } else {
            window.with_content_mask(Some(ContentMask { bounds }), |window| child.prepaint(window, cx));
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (child, _): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.stage == Stage::Open {
            child.paint(window, cx);
        } else {
            window.with_content_mask(Some(ContentMask { bounds }), |window| child.paint(window, cx));
        }
    }
}

/// The body of the thought `ix` as `stage` of its fold says it is, `line` being the height of its first line and the gap above it. It is
/// remembered across frames under the thought's own place, for as long as it is drawn in each frame.
pub(super) fn folding(body: impl IntoElement + 'static, ix: usize, stage: Stage, line: f32) -> AnyElement {
    Folding { id: ElementId::from(("thought-fold", ix)), stage, line, child: Some(body.into_any_element()) }.into_any_element()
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
    fn where_motion_is_not_wanted_nothing_moves_and_nothing_is_kept() {
        let (mut all, start) = (Disclosures::default(), Instant::now());
        assert_eq!(all.look("tool-6", true, OPEN, start, false), None);
        assert_eq!(all.look("tool-6", false, OPEN, at(start, 10), false), None, "a change is not a move");
        assert!(all.seen.is_empty(), "no memory is made for a run that has no motion");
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
    fn what_goes_the_other_way_is_as_shut_as_the_other_is_open_at_every_moment() {
        let opening = Moving { epoch: 1, from: 0.25, open: true };
        for step in 0..=10 {
            let done = step as f32 / 10.0;
            let sum = opening.way(done, Curve::OUT_STRONG) + opening.inverse().way(done, Curve::OUT_STRONG);
            assert!((sum - 1.0).abs() < 1e-5, "at {done} the two are {sum} together");
        }
        assert_eq!(opening.inverse().inverse(), opening);
    }

    #[test]
    fn a_turn_of_the_readers_own_always_goes_to_the_end() {
        assert!(goes_to_end(Came::You, Some((0.0, 40.0))));
        assert!(goes_to_end(Came::You, Some((4_000.0, 40.0))), "from far above, where they were reading");
        assert!(goes_to_end(Came::You, None), "from further than the rows that are built");
    }

    #[test]
    fn what_the_agent_does_goes_to_the_end_only_while_the_reader_is_within_a_row_of_it() {
        assert!(goes_to_end(Came::Agent, Some((0.0, 40.0))), "at the end");
        assert!(goes_to_end(Came::Agent, Some((40.0, 40.0))), "a row away is still at the end");
        assert!(!goes_to_end(Came::Agent, Some((40.5, 40.0))), "more than a row away has left it");
        assert!(!goes_to_end(Came::Agent, Some((600.0, 90.0))), "scrolled up to read");
        assert!(!goes_to_end(Came::Agent, None), "the end is not even in sight");
        // A tall last row (a long answer) is a long way to be from the end and still be at it; a short one is a short way.
        assert!(at_the_end(Some((200.0, 300.0))) && !at_the_end(Some((200.0, 24.0))));
    }

    #[test]
    fn the_way_back_counts_what_came_while_the_reader_was_away_and_nothing_at_the_end() {
        assert_eq!(unread_after(0, 1, true), 1);
        assert_eq!(unread_after(2, 3, true), 5, "what came is added to what waits");
        assert_eq!(unread_after(2, 3, false), 0, "back at the end, nothing is unseen");
        assert_eq!(unread_after(0, 0, true), 0);
    }

    #[test]
    fn what_arrives_rises_eight_points_on_a_curve_that_ends_in_its_place() {
        let rise = |done: f32| RISE * (1.0 - Tempo::ARRIVE.curve.at(done));
        assert_eq!((rise(0.0), rise(1.0)), (8.0, 0.0), "from 8 points below to its place, to the last bit");
        assert!(rise(0.25) < 8.0 * 0.5, "outQuint has done most of its way by a quarter of its time");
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
    fn a_streamed_thought_chunk_clears_linearly_from_twenty_three_percent_in_one_hundred_and_thirty_ms() {
        assert!((chunk_alpha(Duration::ZERO) - 0.23).abs() < 1e-6);
        assert!((chunk_alpha(widgets::ms(65)) - 0.615).abs() < 1e-4, "halfway through 130 ms linear is 0.23 + 0.77 * 0.5");
        assert!((chunk_alpha(widgets::ms(130)) - 1.0).abs() < 1e-6);
        assert!((chunk_alpha(widgets::ms(200)) - 1.0).abs() < 1e-6, "clamped at 1.0 past 130 ms");
        for ms in [0, 26, 52, 78, 104, 130] {
            let expected = 0.23 + 0.77 * (ms as f32 / 130.0);
            assert!((chunk_alpha(widgets::ms(ms)) - expected).abs() < 1e-4, "linear at {ms} ms");
        }
    }

    // ---- the fold of a thought that ended (study E4) ----

    /// A body of ten lines and the gap above it, and the first line with its gap: what the thought's box is made of.
    const WHOLE: f32 = 184.0;
    const LINE: f32 = 22.0;

    /// How tall the box of the body is in a stage, where an open body is as tall as it is.
    fn tall(stage: Stage) -> f32 {
        stage.height(WHOLE, LINE).unwrap_or(WHOLE)
    }

    /// A thought that was thought as of `start`: looked at then, open.
    fn thought(start: Instant) -> Fold {
        let mut fold = Fold::new(true, start);
        assert_eq!(fold.look(start, true, true), Stage::Open);
        fold
    }

    /// The thought ended as of `start`: it is looked at in the frame after, and then each `step` ms, shut, until `until` ms. The stage at each.
    fn folds(start: Instant, until: u64, step: usize) -> Vec<(u64, Stage)> {
        let mut fold = thought(start);
        (0..=until).step_by(step).map(|ms| (ms, fold.look(at(start, ms), false, true))).collect()
    }

    fn kind(stage: Stage) -> &'static str {
        match stage {
            Stage::Open => "open",
            Stage::Shrinking { .. } => "shrinking",
            Stage::Held => "held",
            Stage::Going { .. } => "going",
            Stage::Gone => "gone",
            Stage::Turning { .. } => "turning",
        }
    }

    #[test]
    fn a_thought_that_is_seen_for_the_first_time_is_as_it_is_and_does_not_fold() {
        let start = Instant::now();
        let mut shut = Fold::new(false, start);
        assert_eq!(shut.look(start, false, true), Stage::Gone, "a thought that was over before it was drawn is the line alone");
        let mut open = Fold::new(true, start);
        assert_eq!(open.look(at(start, 5_000), true, true), Stage::Open);
        assert_eq!(open.look(at(start, 5_016), true, true), Stage::Open, "and it stays all there while it is thought");
    }

    #[test]
    fn a_thought_that_ends_goes_through_the_stages_in_their_order_and_each_for_its_time() {
        let start = Instant::now();
        let seen = folds(start, 700, 1);
        let mut order: Vec<&str> = seen.iter().map(|(_, stage)| kind(*stage)).collect();
        order.dedup();
        assert_eq!(order, ["shrinking", "held", "going", "gone"], "in the order of Cursor's, each once, never back");
        let at_ms = |ms: u64| seen.iter().find(|(at, _)| *at == ms).unwrap().1;
        assert_eq!(at_ms(0), Stage::Shrinking { done: 0.0 }, "it begins in the frame that sees the thought end");
        assert_eq!(kind(at_ms(99)), "shrinking", "FOLD_BODY is 100 ms");
        assert_eq!(at_ms(100), Stage::Held);
        assert_eq!(kind(at_ms(529)), "held", "and the line is held for 430 ms: to 530");
        assert_eq!(kind(at_ms(530)), "going");
        assert_eq!(kind(at_ms(569)), "going", "and it goes in 40 ms: to 570");
        assert_eq!(at_ms(570), Stage::Gone);
        assert_eq!(at_ms(700), Stage::Gone);
    }

    #[test]
    fn the_heights_of_the_stages_add_up_to_what_the_body_gives_up_and_never_grow_on_the_way() {
        let start = Instant::now();
        let seen = folds(start, 700, 1);
        let heights: Vec<f32> = seen.iter().map(|(_, stage)| tall(*stage)).collect();
        assert_eq!(heights[0], WHOLE, "the first frame of the fold is the body whole");
        assert_eq!(*heights.last().unwrap(), 0.0, "and the last is nothing");
        let drops: Vec<f32> = heights.windows(2).map(|pair| pair[0] - pair[1]).collect();
        assert!(drops.iter().all(|drop| *drop >= -1e-3), "the box only gets shorter");
        assert!((drops.iter().sum::<f32>() - WHOLE).abs() < 1e-2, "what the page above drops by in all is the body: {}", drops.iter().sum::<f32>());
        let shrinking: f32 = drops[..100].iter().sum();
        assert!((shrinking - (WHOLE - LINE)).abs() < 1e-2, "the first stage gives up all but the first line: {shrinking}");
        assert!(heights[100..=530].iter().all(|height| (*height - LINE).abs() < 1e-3), "the first line is the box from 100 to 530 ms");
        let going: f32 = drops[530..570].iter().sum();
        assert!((going - LINE).abs() < 1e-2, "and the last stage gives up the line: {going}");
    }

    #[test]
    fn the_body_gives_up_its_height_in_three_near_equal_drops_in_the_time_of_three_frames() {
        // The recording is at 30 Hz: the body was 181 points less tall in three steps within 100 ms, linear (study E4).
        let start = Instant::now();
        let seen = folds(start, 100, 1);
        let height = |ms: u64| tall(seen.iter().find(|(at, _)| *at == ms).unwrap().1);
        let third = (WHOLE - LINE) / 3.0;
        for (from, to) in [(0, 33), (33, 67), (67, 100)] {
            let drop = height(from) - height(to);
            assert!((drop - third).abs() <= third * 0.12, "{from} to {to} ms: it gave up {drop} points, a third is {third}");
        }
    }

    #[test]
    fn a_body_that_is_no_taller_than_a_line_keeps_its_height_to_the_end_of_the_hold_and_then_goes() {
        let line = |stage: Stage| stage.height(LINE, LINE);
        assert_eq!(line(Stage::Shrinking { done: 0.5 }), Some(LINE), "a line has no line to go to: nothing shrinks");
        assert_eq!(line(Stage::Held), Some(LINE));
        assert_eq!(line(Stage::Going { done: 0.5 }), Some(LINE / 2.0));
        assert_eq!(Stage::Held.height(10.0, LINE), Some(10.0), "a body that is shorter than a line is as tall as it is, and not a line");
        assert_eq!(Stage::Open.height(WHOLE, LINE), None, "an open body is as tall as it is, whatever that is");
    }

    #[test]
    fn a_click_that_opens_it_again_in_the_middle_of_any_stage_goes_on_from_where_the_body_is() {
        for ms in [0u64, 33, 99, 100, 300, 529, 530, 550, 569] {
            let start = Instant::now();
            let mut fold = thought(start);
            for step in 0..=ms {
                fold.look(at(start, step), false, true);
            }
            let before = fold.look(at(start, ms), false, true);
            fold.touched();
            let after = fold.look(at(start, ms), true, true);
            assert!((tall(after) - tall(before)).abs() < 1e-3, "{ms} ms: the box does not jump when it is pressed: {} then {}", tall(before), tall(after));
            if ms == 0 {
                assert_eq!(after, Stage::Open, "the body that has not begun to go is all there: it simply stays");
                continue;
            }
            assert!(matches!(after, Stage::Turning { to, .. } if to == 2.0), "{ms} ms: it turns round: {after:?}");
            let mut last = tall(after);
            for step in 1..150 {
                let stage = fold.look(at(start, ms + step), true, true);
                assert!(tall(stage) >= last, "{ms} + {step} ms: it only grows on the way back");
                assert!(stage.height(WHOLE, LINE).is_none_or(|height| height <= WHOLE));
                last = tall(stage);
            }
            let done = fold.look(at(start, ms + 150), true, true);
            assert_eq!(tall(done), WHOLE, "{ms} ms: all there in Tempo::OPEN, 150 ms");
            assert_eq!(fold.look(at(start, ms + 199), true, true).height(WHOLE, LINE), Some(WHOLE), "and the box is held a moment as the disclosure's move is");
            assert_eq!(fold.look(at(start, ms + 200), true, true), Stage::Open, "then it is the body as it is");
            assert_eq!(fold.look(at(start, ms + 5_000), true, true), Stage::Open);
        }
    }

    #[test]
    fn a_click_after_the_fold_is_over_opens_the_thought_the_plain_way() {
        let start = Instant::now();
        let mut fold = thought(start);
        for ms in (0..=700).step_by(10) {
            fold.look(at(start, ms), false, true);
        }
        assert_eq!(fold.look(at(start, 700), false, true), Stage::Gone);
        fold.touched();
        assert_eq!(fold.look(at(start, 710), true, true), Stage::Open, "nothing of the body is on show: the disclosure's own move opens it");
    }

    #[test]
    fn a_click_that_shuts_it_again_on_the_way_back_turns_round_from_where_it_is() {
        let start = Instant::now();
        let mut fold = thought(start);
        for ms in (0..=300).step_by(10) {
            fold.look(at(start, ms), false, true);
        }
        fold.touched();
        assert!(matches!(fold.look(at(start, 300), true, true), Stage::Turning { to, .. } if to == 2.0));
        let midway = fold.look(at(start, 350), true, true);
        fold.touched();
        let turned = fold.look(at(start, 350), false, true);
        assert!((tall(midway) - tall(turned)).abs() < 1e-3, "the box does not jump when it turns round");
        assert!(matches!(turned, Stage::Turning { to, .. } if to == 0.0), "{turned:?}");
        let mut last = tall(turned);
        for step in 1..150 {
            let height = tall(fold.look(at(start, 350 + step), false, true));
            assert!(height <= last, "it only goes down on the way");
            last = height;
        }
        assert_eq!(tall(fold.look(at(start, 500), false, true)), 0.0, "it is all the way down in 150 ms");
        assert_eq!(fold.look(at(start, 550), false, true), Stage::Gone, "and the move of the disclosure is over with the turn, so it draws nothing");
    }

    #[test]
    fn a_thought_that_the_reader_shut_does_not_fold_the_disclosure_shuts_it() {
        let start = Instant::now();
        let mut fold = thought(start);
        fold.touched();
        assert_eq!(fold.look(at(start, 100), false, true), Stage::Gone, "the reader's own press is the plain move, and not a fold");
        assert_eq!(fold.look(at(start, 300), false, true), Stage::Gone);
    }

    #[test]
    fn a_thought_that_is_thought_again_while_it_folds_is_turned_round_without_a_click() {
        let start = Instant::now();
        let mut fold = thought(start);
        for ms in (0..=300).step_by(10) {
            fold.look(at(start, ms), false, true);
        }
        let held = fold.look(at(start, 300), false, true);
        let again = fold.look(at(start, 310), true, true);
        assert!(matches!(again, Stage::Turning { to, .. } if to == 2.0), "{again:?}");
        assert!((tall(held) - tall(again)).abs() < 1e-3);
    }

    #[test]
    fn a_thought_that_ended_out_of_sight_is_shut_and_does_not_play_what_it_missed() {
        let start = Instant::now();
        let mut fold = thought(start);
        assert_eq!(fold.look(at(start, 3_000), false, true), Stage::Gone, "it was not drawn for more than STALE: it is the line alone");
        let mut near = thought(start);
        assert_eq!(kind(near.look(at(start, 1_900), false, true)), "shrinking", "a look a moment after the last is the change seen as it came");
    }

    #[test]
    fn where_motion_is_not_wanted_a_thought_that_ends_is_shut_at_once() {
        let start = Instant::now();
        let mut fold = thought(start);
        assert_eq!(fold.look(at(start, 16), false, false), Stage::Gone, "no stage, no timer: the body is not there from the first frame");
        assert_eq!(fold.look(at(start, 32), false, false), Stage::Gone);
        assert_eq!(fold.look(at(start, 48), true, false), Stage::Open, "and where it is thought it is all there");
        // Motion that is switched off while a fold is on stops it where it is: shut.
        let mut folding = thought(start);
        assert_eq!(kind(folding.look(at(start, 10), false, true)), "shrinking");
        assert_eq!(folding.look(at(start, 20), false, false), Stage::Gone);
    }

    #[test]
    fn the_thoughts_of_a_conversation_each_fold_on_their_own_and_what_is_let_go_of_is_new() {
        let start = Instant::now();
        let mut folds = Folds::default();
        assert_eq!(folds.look("thought-1", start, true, true), Stage::Open);
        assert_eq!(folds.look("thought-3", start, true, true), Stage::Open);
        assert_eq!(kind(folds.look("thought-1", at(start, 16), false, true)), "shrinking");
        assert_eq!(folds.look("thought-3", at(start, 16), true, true), Stage::Open, "the other one is still thought");
        folds.touched("thought-9");
        assert_eq!(folds.look("thought-9", at(start, 32), false, true), Stage::Gone, "a press on what was never looked at is nothing");
        folds.clear();
        assert_eq!(folds.look("thought-1", at(start, 48), false, true), Stage::Gone, "what is let go of is looked at as new");
        assert_eq!(folds.look("thought-1", at(start, 64), false, false), Stage::Gone);
    }
}
