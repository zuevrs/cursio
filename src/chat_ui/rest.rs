//! Where the end of the conversation rests while the agent is at work.
//!
//! In Cursor the end of an answer that is being written does not sink down to the card of the field: it rests about half way down the
//! window, with a good deal of empty room under it, and when the turn is over the room goes away. Here the room is one number, the
//! height of an empty space under the last row of the list (`ChatView::room_now`, put there by `under`): not a row of its own, so that
//! `Spans`, the find, the selection and the sticky card do not know of it, and not a scroll, so that a reader who scrolled up sees nothing
//! of it. The list in follow mode puts the end of what it has at the bottom of its box, so the space under the last row is all it takes
//! for that row to stand above the card; the rows that arrive grow into the room (`glide`) and the end stays where it is.
//!
//! The space is part of the last row and not the list's own bottom padding on purpose: the library's wheel and scrollbar work out where
//! the list is from the heights of the rows alone and leave the padding out, so with the room in the padding the first touch of the
//! wheel would take the room away at once, and the rows would jump down by all of it.
//!
//! A bar that comes over the field (a goal, the plan, the subagents, a message that waits) takes its height from the box of the list in
//! the frame in which it is drawn, and the end of the list, which is laid against the foot of that box, would rise by all of it, and then
//! sink back as the room learned the bar's height a frame later (b488). The bar lies over the empty space instead (`Room::give_up`):
//! the card that marks the foot of the list sees that it moved while the rows of the same frame are laid out, and the last row takes
//! the same height from the room under it at once, so that no row moves; where the room is less than the bar the rows rise by the part
//! that is missing and no more, over `Tempo::LEAVE`, and where motion is not wanted at once (`Room::drawn`). It is the rule of the
//! line that says what the agent does now (`live_line`): a pane with room does not move, a pane without room does.

use super::*;
use std::cell::Cell;
use std::rc::Rc;
use widgets::{Curve, Tempo};

/// Where the end of the conversation rests, as a share of the height of the pane: Cursor's rests at 540 to 580 points of a window of
/// 1,045 (study E6), and the pane is the window less its bars.
const REST_AT: f32 = 0.525;

/// A pane that is not this tall keeps the end of the conversation at the card: there is not room to rest in. (A message that is sent gets
/// its page in a pane of any height since `fix208_thread_send_to_top`, with the room that the box has left under it; this is the rest's own.)
pub(super) const TALL: f32 = 700.0;

/// A room that would be less than this is no room: two rows of empty space under the end say nothing and cost a row of the text.
const MIN_ROOM: f32 = 56.0;

/// The room is moved only when it is this far from what it should be: the card that grew a line, a strip that came, or the window that
/// is dragged a little are not a move of all the text. (It is also what keeps the room still while a measure of the card is a frame late.)
const BAND: f32 = 24.0;

/// How much room to leave under the last row of the conversation so that its end rests at `REST_AT` of a pane `window_height` tall
/// whose card of the field begins at `card_top` (both in points from the top of the pane). It is the room that is left between the
/// rest line and the card, less the `END` the list keeps under its last row anyway; none for a pane that is not tall, and none for what
/// would be less than `MIN_ROOM`.
pub(super) fn rest_room(window_height: f32, card_top: f32) -> f32 {
    if window_height < TALL {
        return 0.0;
    }
    let room = card_top - END - REST_AT * window_height;
    if room < MIN_ROOM { 0.0 } else { room }
}

/// How much room the list should have under its end, from what is said of the pane: none while the turn is over, and none (not yet
/// known) while the pane has not been measured. The pane is measured in real points, the room is worked out in design points, as every
/// length of the chat is (see `scale`).
fn wanted(working: bool, marks: &Marks) -> Option<f32> {
    if !working {
        return Some(0.0);
    }
    let (top, height) = marks.pane.get();
    (height > 0.0).then(|| rest_room(crate::scale::design(height), crate::scale::design(marks.card.get() - top)))
}

/// The move of the rows from where they stood to their place when the page gives the end to the follow (`ChatView::rows_stand_on`): the way is what the end had gone over the place
/// that the follow keeps for it and the line that the work keeps under the row, up to a few lines, and it is the end of the answer that is being read that goes up it, so it is the
/// gentlest move of the room: 300 ms (`Tempo::ROLL`), slow to begin and settling, on which no frame takes more than a tenth of the way.
const HAND_OVER: Tempo = Tempo { time: Tempo::ROLL.time, curve: Curve::EASE_OUT };

/// The room under the end of the conversation, and the move it makes between one size and another. It is told what it should be at each
/// frame and says what it is; a change of less than `BAND` is not a change.
#[derive(Default)]
pub(super) struct Room {
    /// Where the room is to be; none until the first frame that knew.
    to: Option<f32>,
    /// What the room was when the move to `to` began, and when that was (none when it is there).
    from: f32,
    began: Option<Instant>,
    /// The room is the one that a page gave (see `keep`) and the rest has not laid it out since.
    paged: bool,
    /// How far the room that is asked for is above the one that is laid out, while the room under the last row gives up the height of a bar that came
    /// over the field, or the list was put to the end by the page: from where it began, when, and on which move. It goes to none over that move (`drawn`).
    owed: Option<(f32, Instant, Tempo)>,
    /// What the rows stood on in the frame in which the foot of the list moved, or the page put the list to the end, and the move that they come to their place on, until the next
    /// frame lays the room again (`give_up`, `hands_over_from`, `drawn`).
    stood: Option<(f32, Tempo)>,
}

impl Room {
    /// The room in the frame of `now`: what it is to be, to the last bit, once the time of the move is gone.
    fn at(&self, now: Instant) -> f32 {
        let (Some(to), Some(began)) = (self.to, self.began) else { return self.to.unwrap_or(0.0) };
        let done = now.saturating_duration_since(began).as_secs_f32() / Tempo::LEAVE.time.as_secs_f32();
        if done >= 1.0 { to } else { self.from + (to - self.from) * Tempo::LEAVE.curve.at(done) }
    }

    /// The room that the list is laid out with in the frame of `now`, given what it should be (none where that is not known yet). The
    /// first time it is known the room is there whole (a window opened in the middle of a turn does not make it come); after that a
    /// change of more than `BAND` is a move from the room that there is, over `Tempo::LEAVE` whether it comes or goes, and where motion
    /// is not wanted it is a step.
    pub fn lay(&mut self, wanted: Option<f32>, now: Instant, moves: bool) -> f32 {
        if let Some(wanted) = wanted {
            if self.to.is_none() {
                (self.to, self.from, self.began) = (Some(wanted), wanted, None);
            } else if self.stale(wanted) {
                self.from = self.at(now);
                self.to = Some(wanted);
                self.began = moves.then_some(now);
            }
        }
        self.at(now)
    }

    /// Whether there is room, or it is on its way to there being some.
    pub fn is_up(&self) -> bool {
        self.to.is_some_and(|to| to > 0.0)
    }

    /// Whether the room is still on its way, and a frame is wanted.
    pub fn moving(&self, now: Instant) -> bool {
        self.to.is_some_and(|to| self.at(now) != to)
    }

    /// The room is `room` as the page gave it, with no move: when the page lets go the room goes on from there.
    fn keep(&mut self, room: f32) {
        (self.to, self.from, self.began, self.paged) = (Some(room), room, None, true);
    }

    /// Whether `wanted` is far enough from where the room is to go to for a move to begin.
    fn stale(&self, wanted: f32) -> bool {
        self.to.is_none_or(|to| (wanted - to).abs() > BAND)
    }

    /// The foot of the list moved by `by` design points in the last frame (shorter when negative: a bar came over the field; longer: it went) while
    /// the end of the conversation was at rest: the rows of that frame stood on `stood` under the last row, which is what they stood on before and
    /// `by` more. The room that is to be moves with the foot, where it can (a room is never less than none), so that what the measures of the next
    /// frame say is where it already is, and it is the next `drawn` that sees to what the room could not give.
    fn give_up(&mut self, by: f32, stood: f32) {
        self.to = self.to.map(|to| (to + by).max(0.0));
        self.from = (self.from + by).max(0.0);
        self.stood = Some((stood, Tempo::LEAVE));
    }

    /// The room that the rows are laid out with in the frame of `now`, when the rest and the line ask for `target`. Where a bar took more than the room had
    /// (`give_up`), the rows have stood where they were and their room is less than none for a moment: it comes up to `target` over `Tempo::LEAVE`, which is
    /// the rows rising by the part that was missing and no more; where the page put the list to the end (`hands_over_from`) the rows come to their place over `HAND_OVER`
    /// from where they stood, and that is up or down by what `target` is to what they stood on. Where motion is not wanted it is there at once.
    fn drawn(&mut self, target: f32, now: Instant, moves: bool) -> f32 {
        if let Some((stood, tempo)) = self.stood.take() {
            self.owed = moves.then_some((target - stood, now, tempo)).filter(|(owed, ..)| owed.abs() > 0.5);
        }
        let Some((owed, began, tempo)) = self.owed else { return target };
        let done = now.saturating_duration_since(began).as_secs_f32() / tempo.time.as_secs_f32();
        if done >= 1.0 {
            self.owed = None;
            return target;
        }
        target - owed * (1.0 - tempo.curve.at(done))
    }

    /// Whether the room still gives up the height of a bar, and a frame is wanted.
    fn owing(&self, now: Instant) -> bool {
        self.owed.is_some_and(|(_, began, tempo)| now.saturating_duration_since(began) < tempo.time)
    }

    /// The rows stood on `room` until this frame, which is more than they are to stand on: `drawn` brings the room down from it to what it is to be over `Tempo::LEAVE`. A frame in which
    /// a bar made the room give up its height has said so already, and that is what stands.
    fn lowers_from(&mut self, room: f32) {
        self.stood.get_or_insert((room, Tempo::LEAVE));
    }

    /// The rows stood on `room` until this frame, in which the page gave the end to the follow and the list is put to the end: `drawn` takes them from it to what the room is to be over
    /// `HAND_OVER`. A frame in which a bar made the room give up its height has said so already, and that is what stands.
    fn hands_over_from(&mut self, room: f32) {
        self.stood.get_or_insert((room, HAND_OVER));
    }
}

/// What the window said of the pane in its last frame: where its top is and how tall it is, and where the bottom of the list (the top
/// of the card) is. Real points; one frame behind, as everything that is measured in a frame is. And what the room was last told, so that
/// a measure that says it is out of date can ask for the frame that mends it.
#[derive(Default)]
pub(super) struct Marks {
    pane: Cell<(f32, f32)>,
    /// Where the pane stood sideways in the last frame: its left edge from the window's left, and how wide it was, in real points.
    span: Cell<(f32, f32)>,
    card: Cell<f32>,
    /// How tall the window was when the card was last measured, in real points: a window that is dragged taller gives its pane the points the same frame
    /// (`list_bottom_now`).
    viewport: Cell<f32>,
    working: Cell<bool>,
    to: Cell<Option<f32>>,
    /// The last frame had its room from a page (`page`), which works it out from the measures of every frame and is never out of date.
    paged: Cell<bool>,
    /// The end of the conversation rests while a turn is at work and the list follows it: a change of the height of the list's box is taken by the room under
    /// the last row (`Room::give_up`). Said by `room_now` for the frame that it draws.
    keeps: Cell<bool>,
    /// The room of the last frame is a page's that holds and has landed (`page`): its room is worked out from the foot of the frame before, so it takes the move of the foot in the
    /// frame that sees it (`card_mark`, b981). The end that the list follows after a page let go (`paged` too) has no room to move.
    holding: Cell<bool>,
    /// How far the foot of the list moved since the room was last laid out, in real points (negative: the box got shorter), as the card that marks the foot saw
    /// it in this frame. The last row takes it from its room in the same frame (`room_under`) and the next `room_now` takes it into the room (`give_up`). The room of
    /// a page that holds takes it in the same frame too (b981); the next frame works that room out again from the foot it measured.
    shift: Cell<f32>,
    /// The room that the last frame laid the rows out with, before the shift took its part of it.
    laid: Cell<f32>,
}

impl Marks {
    /// Where the pane's foot was in the last frame, in real points from the top of the window; none until a frame has drawn the pane.
    pub(super) fn pane_bottom(&self) -> Option<f32> {
        let (top, height) = self.pane.get();
        (height > 0.0).then_some(top + height)
    }

    /// How tall the pane was in the last frame, in real points; none until a frame has drawn the pane. What the most rows of the field are worked out from (`field::most_rows`).
    pub(super) fn pane_height(&self) -> Option<f32> {
        let (_, height) = self.pane.get();
        (height > 0.0).then_some(height)
    }

    /// Where the pane stood sideways in the last frame, as its left edge and its right edge in real points from the left of the window: what a
    /// popup that must stay inside the pane is kept to (a window may hold other panes and a rail beside this one, so the window's edge is not
    /// the pane's). None until a frame has drawn the pane.
    pub(super) fn pane_span(&self) -> Option<(f32, f32)> {
        let (left, width) = self.span.get();
        (width > 0.0).then_some((left, left + width))
    }

    /// Where the bottom of the list is going to be in the frame that is being made, in real points from the top of the window: where the last frame had it, and as much further down as the
    /// window has grown since (the card that marks the foot is a frame late, and a list whose message is held at the top slides down by every
    /// point that the box is taller than the room under the end of it, so the room has to know the box of this frame). A window that is shorter, or
    /// a pane that changes with the window as it is, leaves the last frame's foot: a room that is too much for a frame moves nothing.
    pub(super) fn list_bottom_now(&self, window: &Window) -> f32 {
        let (foot, was) = (self.card.get(), self.viewport.get());
        let grown = f32::from(window.viewport_size().height) - was;
        if was > 0.0 && grown > 0.0 { foot + grown } else { foot }
    }

    /// The room that the last frame meant to leave under the end of the conversation: where the room was going to, none when it had none or no
    /// frame has known it. It is room and not distance to a reader who is up in the Thread (`near_end`).
    pub(super) fn room_to(&self) -> f32 {
        self.to.get().unwrap_or(0.0)
    }

    /// Whether the room that the last frame laid out is not the one the measures of the last frame call for.
    fn stale(&self) -> bool {
        if self.paged.get() {
            return false;
        }
        match (wanted(self.working.get(), self), self.to.get()) {
            (Some(wanted), Some(to)) => (wanted - to).abs() > BAND,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    /// The room under the last row in this frame, given what the last frame laid out: less by what the foot of the list lost to a bar in this very frame
    /// (more where a bar went). With no room to take it from the room is less than none, and the rows stand where they were while it comes up over the next
    /// moments (`Room::drawn`); where motion is not wanted it is none, the rows are where they belong at once.
    pub(super) fn room_under(&self, laid: f32, moves: bool) -> f32 {
        let room = laid + crate::scale::design(self.shift.get());
        if moves { room } else { room.max(0.0) }
    }

    /// A measure has come in: when the room is out of date because of it, one more frame of the view is asked for (a window that is made
    /// taller, or a strip that came under the list, changes what the room should be after the frame that drew it).
    fn asked(&self, view: &WeakEntity<ChatView>, cx: &mut App) {
        if self.stale() || self.shift.get() != 0.0 {
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |_, cx| cx.notify()).ok();
            });
        }
    }
}

/// A mark at the corner of the pane, with nothing to see, that says where the pane is, how tall and how wide.
pub(super) fn pane_mark(marks: &Rc<Marks>, view: &WeakEntity<ChatView>) -> AnyElement {
    let (marks, view) = (marks.clone(), view.clone());
    gpui_kit::canvas(
        move |bounds, _, cx| {
            marks.pane.set((f32::from(bounds.top()), f32::from(bounds.size.height)));
            marks.span.set((f32::from(bounds.left()), f32::from(bounds.size.width)));
            marks.asked(&view, cx);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// A mark at the corner of the list, with nothing to see, that says where its bottom is: the top of the card of the field.
pub(super) fn card_mark(marks: &Rc<Marks>, view: &WeakEntity<ChatView>) -> AnyElement {
    let (marks, view) = (marks.clone(), view.clone());
    gpui_kit::canvas(
        move |bounds, window, cx| {
            // The rows of this frame are laid out after this mark is, so what it sees here is what they can take from the room under the last row at once.
            let foot = f32::from(bounds.bottom());
            marks.viewport.set(f32::from(window.viewport_size().height));
            let was = marks.card.replace(foot);
            // A page that holds has its room worked out from the foot of the frame before: a card that leaves in this frame (the question that was answered) makes the box
            // taller than the room was made for, and a room that is not taller by as much leaves the content under the box and the list follows the end (b981).
            // The whole move of the foot is taken here and once, a window that grew in the same frame included (b997, `send_top`): a frame in which a card is answered has a row that
            // came, where the page keeps its room and does not work it out again from `list_bottom_now` (`Page::frame`, `held.room`), so the growth is in the room by this move alone.
            // In a frame with no such row `list_bottom_now` has the growth already and the room is over by it for that one frame, which moves nothing: room that is SHORT is what
            // lets the list follow the end.
            if (marks.keeps.get() || marks.holding.get()) && was > 0.0 {
                marks.shift.set(marks.shift.get() + (foot - was));
            }
            marks.asked(&view, cx);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// What the view keeps of the room between frames.
#[derive(Default)]
pub(super) struct State {
    room: Room,
    pub(super) marks: Rc<Marks>,
    /// The page that a message sent from the end of the Thread has while its turn goes on (see `page`); while one holds, it has the room.
    pub(super) page: super::page::Page,
    /// The room that the rows stood on when a turn whose work folds ended, and the time of that frame: the end keeps all of it until the work has folded (`ChatView::room_for_rows`).
    folded: Option<(f32, Instant)>,
    /// Whether the turn was at work in the frame that laid the rows out last.
    worked: bool,
}

/// The clock of the room: the window's own, which a script steps by hand; a test of this file sets its own.
fn clock() -> Instant {
    #[cfg(all(test, feature = "offscreen"))]
    if let Some(now) = tests::STEPPED.with(|stepped| stepped.get()) {
        return now;
    }
    widgets::now()
}

/// The row `row` with the room under it, when there is room: an empty space of that height in the same box. The marks that `Spans` keeps are taken inside
/// `row`, so they do not cover the space. A room that is less than none (a bar took more than the room had, and the rows stand where they were while it
/// comes up: `Room::drawn`) makes the box that much shorter than the row, so that the end of the row is under the foot of the list, cut by it. The layout
/// takes the negative part of a margin into the height of the box only from an item that has a height of its own to shrink (taffy scales the shrink of an
/// item by its flex basis, so a space of no height with a margin of minus n adds nothing and the box stays as tall as the row): the space is one point tall
/// and its margin is one point more, which is minus n in all. And a box is never shorter than none: a room that is less than none by more than the row is
/// tall is taken up to the height of the row and the rest rises at once, a short row at the end (a message just sent) and a tall bar in a pane with no room
/// of its own make the rows go by that part in the frame in which the bar comes (`bar_stands`, the last of its tests). The room is under the last row that has one,
/// not under a message that waits or a question that waits at the end of the items, which have no row of their own (`render`).
pub(super) fn under(row: AnyElement, room: f32, named: bool) -> AnyElement {
    if room == 0.0 {
        return row;
    }
    let space = if room > 0.0 { div().w_full().h(px(room)) } else { div().w_full().h(px(1.0)).mt(px(room - 1.0)) };
    // The room that a message sent gave (`page`) is known to a script by `chat-send-room`: a space and no row, so that nothing selects, finds or counts it.
    let space = if named { crate::probe::named(space, || "chat-send-room".to_string()) } else { space };
    div().w_full().flex().flex_col().child(row).child(space).into_any_element()
}

impl ChatView {
    /// The room under the last row of the list in this frame: the room to rest in while a turn is at work, none otherwise (see the top of
    /// the file). A reader who is up in the conversation (`scrolled_up`) keeps the room that there is after the turn is over, until he is
    /// back at the end: the room that goes would take the list from under him, and move what he reads by all it is. While the room is on
    /// its way a frame is asked for, unless the clock is stepped by hand.
    pub(super) fn room_now(&mut self, working: bool, scrolled_up: bool, following: bool, window: &mut Window) -> f32 {
        let now = clock();
        let marks = self.rest.marks.clone();
        // What the foot of the list did in the frame before (a bar that came over the field or went): the rows of that frame took it from the room under
        // the last row, and the room takes it in now, before it is told what it should be.
        let shift = marks.shift.replace(0.0);
        marks.keeps.set(false);
        marks.holding.set(false);
        // A page that holds has the room, worked out from where the rows were drawn; the room of the rest is told where it is, so that it
        // goes on from there when the page lets go.
        let from = self.rest.room.at(now);
        let paged = self.page_room(working, now, following, from, window);
        marks.paged.set(paged.is_some());
        if let Some(room) = paged {
            // Only a page that has landed takes the move of the foot in its own frame (b981): the foot of a page that has not is still on its way.
            marks.holding.set(self.rest.page.landed());
            self.rest.room.keep(room);
            marks.to.set(Some(room));
            // The message is on its way to its line: a frame is asked for until it is there (`Page::glide_frame`).
            if self.rest.page.gliding() && !widgets::step_mode() {
                window.request_animation_frame();
            }
            // While the work of the turn folds the page waits for the rows to stand still: a frame has to come after they do.
            if self.rest.page.folding() && !widgets::step_mode() {
                window.request_animation_frame();
            }
            return room;
        }
        // The answer outgrew the room that a page gave and the list follows the end of the turn: no room comes up under the end until the turn is
        // over, whatever the pane would rest in (a room that came up now would raise the answer from the reader's eyes at the moment he reads it).
        if self.rest.page.follows_the_end(working) {
            self.rest.room.keep(0.0);
            marks.to.set(Some(0.0));
            marks.paged.set(true);
            self.rest.page.leaves_room(false);
            return 0.0;
        }
        // A room that a page gave stays as it was while the reader is up in the Thread (the page let go because he scrolled, or because the
        // turn ended with its end out of sight): a room that moved would take the list from under him, as the room that goes with the end of
        // a turn does not while he reads above. It is the rest's own again when he is back at the end.
        if self.rest.room.paged {
            if scrolled_up {
                marks.paged.set(true);
                self.rest.page.leaves_room(true);
                return self.rest.room.at(now);
            }
            self.rest.room.paged = false;
        }
        self.rest.page.leaves_room(false);
        let at_work = working || (scrolled_up && self.rest.room.is_up());
        if shift != 0.0 {
            let by = crate::scale::design(shift);
            let stood = marks.laid.get() + by;
            self.rest.room.give_up(by, if widgets::moves() { stood } else { stood.max(0.0) });
        }
        let room = self.rest.room.lay(wanted(at_work, &marks), now, widgets::moves());
        // While a turn is at work and the list follows its end, a change of the height of the list's box is the room's to take (`Room::give_up`).
        marks.keeps.set(working && !scrolled_up);
        marks.working.set(at_work);
        marks.to.set(self.rest.room.to);
        if self.rest.room.moving(now) && !widgets::step_mode() {
            window.request_animation_frame();
        }
        room
    }
}

impl ChatView {
    /// The room that the rows are laid out with in this frame, when the rest and the live line ask for `target` under the last row: `target`, less what the room is still
    /// giving up to a bar that came over the field (`Room::drawn`), and never less than the turn left under its end while its work folds (`keep_through_fold`). A frame is
    /// asked for while it does, unless the clock is stepped by hand.
    pub(super) fn room_for_rows(&mut self, target: f32, working: bool, window: &mut Window) -> f32 {
        let now = clock();
        let target = self.keep_through_fold(target, working, now, window);
        let room = self.rest.room.drawn(target, now, widgets::moves());
        self.rest.marks.laid.set(room);
        if self.rest.room.owing(now) && !widgets::step_mode() {
            window.request_animation_frame();
        }
        room
    }

    /// The page gave the end to the follow in this frame and the list is put to the end: the rows of the last frame stood on `stood` under the last row (`Page::take_hand_over_stood`;
    /// less than none where the end was past the place that the follow keeps for it), and they stand on it in this frame and come to their place over `HAND_OVER`
    /// (`Room::drawn`), where the whole of the way, and the line that the work keeps under the row, was taken in one frame and the end of the answer jumped. Where motion is
    /// not wanted the room is what it is to be at once.
    pub(super) fn rows_stand_on(&mut self, stood: f32) {
        self.rest.room.hands_over_from(stood);
    }

    /// The work of a turn folds into one line when the turn ends, over `Tempo::OPEN`, and the room under the end (the rest's and the line's) goes over `Tempo::LEAVE` in the same
    /// frames. A list that ends against the foot of its box carries its rows down by the room that goes, and the rows over the answer give up their height from the second frame of their
    /// move only, so the answer was put back for a frame or two before it came up. The turn keeps the room that it had until the time of the fold (`page::fold_time`) has gone, and
    /// the room goes from there to what it is to be (`Room::lowers_from`). A page that holds waits for the fold itself (`Held::fold_room`), and where motion is not wanted the fold is a
    /// step of one frame and so is the room.
    fn keep_through_fold(&mut self, target: f32, working: bool, now: Instant, window: &mut Window) -> f32 {
        let was_at_work = std::mem::replace(&mut self.rest.worked, working);
        if was_at_work && !working && widgets::moves() && !self.rest.page.holds() && self.last_turn_folds() {
            self.rest.folded = Some((self.rest.marks.laid.get(), now));
        }
        let Some((kept, since)) = self.rest.folded else { return target };
        if working || now.saturating_duration_since(since) >= super::page::fold_time() {
            self.rest.folded = None;
            self.rest.room.lowers_from(kept);
            return target;
        }
        if !widgets::step_mode() {
            window.request_animation_frame();
        }
        target.max(kept)
    }

    /// Whether the work of the turn that is last in the list folds into a line now that the turn is over (`work_folds`): the rows from the message that began it on.
    fn last_turn_folds(&self) -> bool {
        let Some(turn) = self.slots.last().map(|slot| slot.turn) else { return false };
        let from = self.slots.iter().position(|slot| slot.turn == turn).unwrap_or(0);
        super::page::work_folds(self.calls, &self.slots[from..])
    }
}

// The arithmetic of a room that gives up the height of a bar (no window needed).
#[cfg(test)]
mod bar_tests;
// The arithmetic of the rows that come to their place when the page gives the end to the follow (no window needed).
#[cfg(test)]
mod hand_over_tests;

// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::super::window_tests::chat_window;
    use super::*;
    use crate::chat::Event;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt as _;
    use std::cell::Cell;

    thread_local! {
        /// The time that the room reads in a test of this file, where one is set.
        pub(super) static STEPPED: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn in_a_window_of_cursors_size_the_end_rests_where_cursors_rests() {
        // The recording: a window of 1,045 points, the card of the field at 835, the end of the stream at 540 to 580 and some 290 points of
        // empty room between it and the card (study E6).
        let room = rest_room(1045.0, 835.0);
        let end = 835.0 - END - room;
        assert!((540.0..=580.0).contains(&end), "the end rests at {end}, room {room}");
        let empty = 835.0 - end;
        assert!((255.0..=295.0).contains(&empty), "{empty} points of room between the end and the card");
    }

    #[test]
    fn the_end_rests_at_the_same_share_of_a_pane_of_any_height_that_is_tall_enough() {
        for height in [700.0, 800.0, 1045.0, 1400.0] {
            let card = height * 0.8;
            let end = card - END - rest_room(height, card);
            assert!((end / height - REST_AT).abs() < 0.001, "{height}: the end rests at {end}, which is {} of it", end / height);
        }
    }

    #[test]
    fn a_pane_that_is_not_tall_keeps_the_end_at_the_card() {
        assert_eq!(rest_room(699.0, 560.0), 0.0);
        assert_eq!(rest_room(300.0, 200.0), 0.0);
        assert!(rest_room(TALL, 0.8 * TALL) > 0.0, "a pane of {TALL} points is tall enough");
    }

    #[test]
    fn the_room_is_what_the_card_is_below_the_line_and_never_less_than_none() {
        assert_eq!(rest_room(1000.0, 400.0), 0.0, "a card that is above the line leaves nothing to rest above");
        let (a, b) = (rest_room(1000.0, 800.0), rest_room(1000.0, 850.0));
        assert!((b - a - 50.0).abs() < 0.01, "a card that is lower by 50 points leaves 50 more: {a} and {b}");
        for card in (0..1100).step_by(25) {
            assert!(rest_room(1000.0, card as f32) >= 0.0);
        }
    }

    #[test]
    fn a_room_of_less_than_two_rows_is_no_room() {
        let line = REST_AT * 1000.0;
        assert_eq!(rest_room(1000.0, line + END + MIN_ROOM - 1.0), 0.0);
        assert!(rest_room(1000.0, line + END + MIN_ROOM + 1.0) >= MIN_ROOM);
    }

    #[test]
    fn the_room_is_wanted_while_a_turn_is_at_work_and_only_once_the_pane_is_measured() {
        let marks = Marks::default();
        assert_eq!(wanted(true, &marks), None, "a pane that was not measured has no line to rest at");
        assert_eq!(wanted(false, &marks), Some(0.0), "a turn that is over has none, measured or not");
        marks.pane.set((40.0, 1000.0));
        marks.card.set(40.0 + 800.0);
        assert_eq!(wanted(true, &marks), Some(rest_room(1000.0, 800.0)));
        assert!(wanted(true, &marks).unwrap() > 0.0);
        assert_eq!(wanted(false, &marks), Some(0.0), "and none when the turn ends");
    }

    #[test]
    fn a_room_that_is_seen_for_the_first_time_is_there_whole_and_does_not_come() {
        let start = Instant::now();
        let mut room = Room::default();
        assert_eq!(room.lay(None, start, true), 0.0, "until it is known what it is to be there is none, and nothing is begun");
        assert_eq!(room.lay(Some(250.0), after(start, 16), true), 250.0, "a window opened in the middle of a turn has its room from the first frame");
        assert!(!room.moving(after(start, 16)));
    }

    #[test]
    fn the_room_comes_in_an_ease_out_and_is_what_it_is_to_be_to_the_last_bit_when_the_time_is_gone() {
        let start = Instant::now();
        let mut room = Room::default();
        assert_eq!(room.lay(Some(0.0), start, true), 0.0);
        assert_eq!(room.lay(Some(250.0), after(start, 10), true), 0.0, "the first frame of a move is where the room was");
        assert!(room.moving(after(start, 10)));
        let mut last = 0.0;
        for ms in (10..=210).step_by(10) {
            let shown = room.lay(Some(250.0), after(start, ms), true);
            let expected = 250.0 * Tempo::LEAVE.curve.at(((ms - 10) as f32 / 200.0).min(1.0));
            assert!(shown >= last, "{ms} ms: {shown} is not less than {last}");
            assert!((shown - expected).abs() < 0.01, "{ms} ms: {shown}, an ease-out of 200 ms is at {expected}");
            last = shown;
        }
        assert_eq!(last, 250.0);
        assert!(room.moving(after(start, 10 + 199)));
        assert!(!room.moving(after(start, 10 + 200)));
    }

    #[test]
    fn the_room_goes_away_the_same_way_and_the_text_does_not_jump_by_it() {
        // The end of the list is laid out with the room under it: what the room gives up is how far the text goes down, so it goes in a
        // move and not in a step. The first frame of the release is the room as it was.
        let start = Instant::now();
        let mut room = Room::default();
        room.lay(Some(250.0), start, true);
        assert_eq!(room.lay(Some(0.0), after(start, 1000), true), 250.0, "the first frame of the release is the room that there was");
        let mut last = 250.0;
        for ms in (1008..=1208).step_by(8) {
            let shown = room.lay(Some(0.0), after(start, ms), true);
            let expected = 250.0 * (1.0 - Tempo::LEAVE.curve.at(((ms - 1000) as f32 / 200.0).min(1.0)));
            assert!(shown <= last, "{ms} ms: {shown} is not more than {last}");
            assert!((shown - expected).abs() < 0.01, "{ms} ms: {shown}, an ease-out of 200 ms is at {expected}");
            last = shown;
        }
        assert_eq!(last, 0.0);
        assert!(!room.moving(after(start, 1200)));
    }

    #[test]
    fn a_change_of_less_than_a_band_is_left_alone_and_a_bigger_one_goes_on_from_where_the_room_is() {
        let start = Instant::now();
        let mut room = Room::default();
        room.lay(Some(250.0), start, true);
        assert!(!room.stale(250.0 + BAND - 1.0));
        assert_eq!(room.lay(Some(250.0 + BAND - 1.0), after(start, 16), true), 250.0, "a card that grew a line does not move the text twice");
        assert!(!room.moving(after(start, 16)));
        assert!(room.stale(250.0 - 2.0 * BAND));
        assert_eq!(room.lay(Some(250.0 - 2.0 * BAND), after(start, 32), true), 250.0, "a bigger change begins where the room is");
        let on_its_way = room.lay(Some(250.0 - 2.0 * BAND), after(start, 132), true);
        assert!(on_its_way < 250.0 && on_its_way > 250.0 - 2.0 * BAND, "and is on its way: {on_its_way}");
        assert_eq!(room.lay(Some(250.0), after(start, 132), true), on_its_way, "a change on the way goes on from the room it has, with no step");
    }

    #[test]
    fn where_motion_is_not_wanted_the_room_is_there_at_once() {
        let start = Instant::now();
        let mut room = Room::default();
        assert_eq!(room.lay(Some(0.0), start, false), 0.0);
        assert_eq!(room.lay(Some(250.0), after(start, 16), false), 250.0);
        assert_eq!(room.lay(Some(0.0), after(start, 32), false), 0.0);
        assert!(!room.moving(after(start, 32)));
    }

    /// A conversation of `turns` turns, each of three items (the question, the answer, the end of the turn): long enough to fill the list.
    fn turns(turns: usize) -> Vec<Event> {
        let mut said = Vec::new();
        for n in 0..turns {
            said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
            said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
            said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        }
        said
    }

    /// Draws a frame of the window with the clock of the room at `ms` after `start`.
    fn frame(view: &Entity<ChatView>, start: Instant, ms: u64, window: &mut Window, cx: &mut App) {
        STEPPED.with(|stepped| stepped.set(Some(after(start, ms))));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }

    /// Frames from `from` to `to` ms, one every `every` ms; while `following` is asked for, the list must follow its end in each of them
    /// and offer no way back to the latest (the pill is drawn by the kit over its own clock, which a test does not move: what it is drawn
    /// for is `is_scrolled_up`).
    fn run(view: &Entity<ChatView>, start: Instant, (from, to, every): (u64, u64, usize), following: bool, window: &mut Window, cx: &mut App) {
        for ms in (from..=to).step_by(every) {
            frame(view, start, ms, window, cx);
            if following {
                assert!(!view.read(cx).list.read(cx).is_scrolled_up(), "{ms} ms: a list that follows its end is not scrolled up, room and all");
                assert!(!crate::probe::all().contains("chat-latest"), "{ms} ms: a list that follows its end offers no way back to the latest");
            }
        }
    }

    /// The box that `name` was drawn in: x, y, width, height.
    fn drawn(name: &str) -> (f32, f32, f32, f32) {
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
        (x, y, w, h)
    }

    fn bottom_of(view: &Entity<ChatView>, item: usize, cx: &App) -> f32 {
        view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).1
    }

    fn top_of(view: &Entity<ChatView>, item: usize, cx: &App) -> f32 {
        view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).0
    }

    /// The person asks, and the agent begins its turn.
    fn begins(terminal: &Entity<Terminal>, view: &Entity<ChatView>, cx: &mut App) {
        let asked = Event::User { text: "Please do the next thing".into(), queued: false, files: Vec::new() };
        terminal.update(cx, |terminal, cx| terminal.hears(&[asked, Event::Started], cx));
        view.update(cx, |view, cx| view.sync(cx));
    }

    /// The agent says one more thing, and the row has the time of its glide (the real clock's: a row's box does not read the stepped one).
    fn says(terminal: &Entity<Terminal>, view: &Entity<ChatView>, text: &str, cx: &mut App) {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: text.into(), fresh: true }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    }

    fn glided() {
        std::thread::sleep(Duration::from_millis(150));
    }

    #[gpui_kit::test]
    fn the_end_rests_in_the_middle_of_the_pane_while_a_turn_is_at_work_and_comes_to_the_card_when_it_ends(cx: &mut TestAppContext) {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            run(&view, start, (0, 100, 25), true, window, cx);
            let last = terminal.read(cx).chat().unwrap().items.len() - 1;
            let list = drawn("chat-transcript");
            assert!((bottom_of(&view, last, cx) - (list.1 + list.3 - END)).abs() < 1.5, "a conversation at rest ends at the card: {list:?}");
            // The turn begins: the end goes up to the line and rests there, with room under it.
            begins(&terminal, &view, cx);
            frame(&view, start, 100, window, cx);
            glided();
            run(&view, start, (125, 1000, 25), true, window, cx);
            let (pane, list) = (drawn("chat"), drawn("chat-transcript"));
            let line = pane.1 + REST_AT * pane.3;
            assert!((bottom_of(&view, last + 1, cx) - line).abs() < 2.0, "the end rests at {line}: {} in {list:?}", bottom_of(&view, last + 1, cx));
            assert!(list.1 + list.3 - bottom_of(&view, last + 1, cx) > 150.0, "with room under it");
            assert!(view.read(cx).spans.borrow().span_of(last + 2).is_none(), "the room is no row");
            // What the agent says grows into the room, and the end stays where it rests.
            let mut ms = 1000;
            for (n, said) in ["First of it.", "A second thing to say.", "And a third, which goes on a little: word word word word word word word word."].iter().enumerate() {
                says(&terminal, &view, said, cx);
                frame(&view, start, ms + 25, window, cx);
                glided();
                run(&view, start, (ms + 50, ms + 300, 25), true, window, cx);
                ms += 300;
                let row = last + 2 + n;
                assert!((bottom_of(&view, row, cx) - line).abs() < 2.0, "row {n}: the end is still at {line}: {}", bottom_of(&view, row, cx));
            }
            // The turn ends: the end comes down to the card, in a move, and does not go up on the way.
            let end = last + 4;
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            frame(&view, start, ms, window, cx);
            glided();
            let mut bottoms = Vec::new();
            for step in 0..=24 {
                frame(&view, start, ms + step * 12, window, cx);
                bottoms.push(bottom_of(&view, end, cx));
            }
            for pair in bottoms.windows(2) {
                assert!(pair[1] >= pair[0] - 0.5, "the end only goes down while the room goes: {bottoms:?}");
            }
            run(&view, start, (ms + 400, ms + 600, 50), true, window, cx);
            let list = drawn("chat-transcript");
            let footer = end + 1;
            assert!((bottom_of(&view, footer, cx) - (list.1 + list.3 - END)).abs() < 1.5, "when the turn is over the end is at the card again: {list:?}");
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }

    /// Time goes by on the window's motion clock, which the test pinned, and a frame is drawn. The room of the rest, the glide of a row and the
    /// live line all read that clock, so what a frame shows is what the time says and never how long the frames took to draw.
    fn passes(view: &Entity<ChatView>, ms: u64, window: &mut Window, cx: &mut App) {
        widgets::advance_clock(Duration::from_millis(ms));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }

    /// `ms` of that clock, a frame at every 25 ms of it; the list follows its end in each of them and offers no way back to the latest.
    fn frames(view: &Entity<ChatView>, ms: u64, window: &mut Window, cx: &mut App) {
        for _ in 0..ms / 25 {
            passes(view, 25, window, cx);
            assert!(!view.read(cx).list.read(cx).is_scrolled_up(), "a list that follows its end is not scrolled up, room and all");
            assert!(!crate::probe::all().contains("chat-latest"), "a list that follows its end offers no way back to the latest");
        }
    }

    /// Whether the last frame drew the live line.
    fn line_is_drawn() -> bool {
        crate::probe::all().contains("chat-live-line")
    }

    /// The time that a move of the room is given: `Tempo::LEAVE` is 200 ms, and a little more is let go by.
    const MOVE_MS: u64 = 250;

    /// How far the bottom of the item `end` is above the card of the field, in the last frame: the list ends at the card less the `END` that it keeps.
    fn above_the_card(view: &Entity<ChatView>, end: usize, cx: &App) -> f32 {
        let list = drawn("chat-transcript");
        (list.1 + list.3 - END) - bottom_of(view, end, cx)
    }

    /// Mended to the new fact of `design18_thread_alive` (the live line), by the clock of the window and not by the time that its frames took. It
    /// said "the end is at the card while a turn is at work", which held only until the line came 300 ms into the turn; the line counts those 300 ms
    /// on `widgets::now()`, which that test did not pin (it stepped only the clock of the room), so it passed or failed by whether its frames took
    /// 300 ms of the wall clock. A pane under 700 points has no room to rest in: the end is at the card until the line has come, `ROOM` above it
    /// while the line stands, and at the card again when the turn ends.
    #[gpui_kit::test]
    fn a_pane_that_is_not_tall_has_the_end_at_the_card_until_the_live_line_comes_and_a_line_of_room_above_it_after(cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(600.0)));
            window.bounds_changed(cx);
            frames(&view, 100, window, cx);
            let last = terminal.read(cx).chat().unwrap().items.len() - 1;
            assert!(above_the_card(&view, last, cx).abs() < 1.5, "a conversation at rest ends at the card");
            // The turn begins: the line counts its wait from the first frame of it, and the row that came has its glide.
            begins(&terminal, &view, cx);
            passes(&view, 0, window, cx);
            frames(&view, 275, window, cx);
            passes(&view, 24, window, cx);
            assert!(!line_is_drawn(), "no line 299 ms into the turn");
            let gap = above_the_card(&view, last + 1, cx);
            assert!(gap.abs() < 1.5, "the end is at the card in a pane of 600 points until the line has come: {gap} points above it");
            // It comes at 300 ms, and the end goes up by the room that it takes, in the time of a move.
            passes(&view, 1, window, cx);
            assert!(line_is_drawn(), "the line comes 300 ms into the turn");
            frames(&view, MOVE_MS, window, cx);
            assert!(line_is_drawn(), "and stands");
            let gap = above_the_card(&view, last + 1, cx);
            assert!((gap - live_line::ROOM).abs() < 1.5, "the end is {} points above the card in a pane of 600 points while the line stands: {gap}", live_line::ROOM);
            // The turn ends: the line goes in that frame, and the end comes down to the card, in a move.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            passes(&view, 0, window, cx);
            assert!(!line_is_drawn(), "the line goes in the frame in which the turn ends");
            frames(&view, MOVE_MS, window, cx);
            let footer = terminal.read(cx).chat().unwrap().items.len() - 1;
            let gap = above_the_card(&view, footer, cx);
            assert!(gap.abs() < 1.5, "when the turn is over the end is at the card again: {gap} points above it");
        })
        .unwrap();
    }

    /// The same turn in a pane that is just tall enough (`TALL`): the rest keeps a room that is larger than the line's, the line hangs in it, and the
    /// end is where the rest put it before the line came and where it is after (a taller pane does not move).
    #[gpui_kit::test]
    fn a_pane_that_is_tall_enough_does_not_move_the_end_when_the_live_line_comes(cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(TALL)));
            window.bounds_changed(cx);
            frames(&view, 100, window, cx);
            let last = terminal.read(cx).chat().unwrap().items.len() - 1;
            begins(&terminal, &view, cx);
            passes(&view, 0, window, cx);
            frames(&view, 275, window, cx);
            passes(&view, 24, window, cx);
            assert!(!line_is_drawn(), "no line 299 ms into the turn");
            let (pane, before) = (drawn("chat"), bottom_of(&view, last + 1, cx));
            let rests_at = pane.1 + REST_AT * pane.3;
            assert!((before - rests_at).abs() < 2.0, "the end rests at {rests_at} in a pane of {TALL} points before the line has come: {before} in {pane:?}");
            passes(&view, 1, window, cx);
            assert!(line_is_drawn(), "the line comes 300 ms into the turn");
            frames(&view, MOVE_MS, window, cx);
            assert!(line_is_drawn(), "and stands");
            let after = bottom_of(&view, last + 1, cx);
            assert!((after - before).abs() < 0.5, "the end did not move for the line in a pane of {TALL} points: {before} and {after}");
        })
        .unwrap();
    }

    /// Six turns whose answers are long: the end of the list is in the middle of an answer whose prompt is out of sight, and the card of
    /// that prompt sticks to the top.
    fn long_answers() -> Vec<Event> {
        let mut said = Vec::new();
        for turn in 0..6 {
            said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
            said.push(Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(30)), fresh: true });
            said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        }
        said
    }

    #[gpui_kit::test]
    fn the_sticky_card_the_pill_and_the_rows_of_a_reader_who_scrolled_up_do_not_know_of_the_room(cx: &mut TestAppContext) {
        let (_guard, handle, terminal, view) = chat_window(cx, true, long_answers());
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            run(&view, start, (0, 100, 25), true, window, cx);
            let sticks = |name: &str| crate::probe::all().contains(name);
            assert!(sticks("chat-sticky-prompt"), "the prompt of the answer that is read sticks, at rest");
            let sticky = drawn("chat-sticky-prompt");
            // The turn begins and the room comes: the card that sticks is where it was, and no pill comes for the room.
            begins(&terminal, &view, cx);
            frame(&view, start, 100, window, cx);
            glided();
            run(&view, start, (125, 1000, 25), true, window, cx);
            assert!(sticks("chat-sticky-prompt"), "the prompt still sticks while the room is there");
            let with_room = drawn("chat-sticky-prompt");
            assert!((with_room.1 - sticky.1).abs() < 1.0 && (with_room.3 - sticky.3).abs() < 1.0, "the card is where it was: {sticky:?} and {with_room:?}");
            assert!(view.read(cx).list.read(cx).is_following_tail(), "the list follows its end, room and all");
            // The reader scrolls up: the rows do not move for the room, and the pill that brings him back is offered.
            view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
            run(&view, start, (1025, 1100, 25), false, window, cx);
            assert!(view.read(cx).list.read(cx).is_scrolled_up(), "a reader who scrolled up is offered the way back");
            let before = top_of(&view, 0, cx);
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            run(&view, start, (1125, 1500, 25), false, window, cx);
            assert_eq!(top_of(&view, 0, cx), before, "the room going away does not move the rows of a reader who is up in the conversation");
            assert!(view.read(cx).list.read(cx).is_scrolled_up(), "and he is still offered the way back");
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_reader_who_wheeled_up_a_little_keeps_his_rows_when_the_turn_ends_and_the_room_goes_when_he_is_back_at_the_end(cx: &mut TestAppContext) {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            run(&view, start, (0, 100, 25), true, window, cx);
            begins(&terminal, &view, cx);
            frame(&view, start, 100, window, cx);
            glided();
            run(&view, start, (125, 1000, 25), true, window, cx);
            let last = terminal.read(cx).chat().unwrap().items.len() - 1;
            let before = top_of(&view, last, cx);
            let list = drawn("chat-transcript");
            let room = list.1 + list.3 - bottom_of(&view, last, cx);
            // A touch of the trackpad: much less than the room that is under the end.
            let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: gpui_kit::point(px(430.0), px(300.0)),
                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(80.0))),
                modifiers: gpui_kit::Modifiers::none(),
                touch_phase: gpui_kit::TouchPhase::Moved,
                source: gpui_kit::ScrollSource::Pointer,
            });
            window.dispatch_event(wheel, cx);
            run(&view, start, (1025, 1100, 25), false, window, cx);
            assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the wheel took the reader off the end");
            let seen = top_of(&view, last, cx);
            assert!(seen > before + 40.0 && seen - before < room / 2.0, "the touch moved the rows by what it is, and not by the room under the end: {before} to {seen}, room {room}");
            // The turn ends: his rows stay where they are, and he is still off the end.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            for ms in (1125..=1700).step_by(25) {
                frame(&view, start, ms, window, cx);
                assert_eq!(top_of(&view, last, cx), seen, "{ms} ms: the rows of a reader who is up are not moved by the room that goes");
                assert!(view.read(cx).list.read(cx).is_scrolled_up(), "{ms} ms: and he is not taken to the end");
            }
            // He goes back to the end: now the room goes, in a move, and the end is at the card.
            view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
            frame(&view, start, 1725, window, cx);
            glided();
            run(&view, start, (1750, 2300, 25), false, window, cx);
            assert!(!view.read(cx).list.read(cx).is_scrolled_up(), "back at the end the list follows it");
            let list = drawn("chat-transcript");
            let footer = terminal.read(cx).chat().unwrap().items.len() - 1;
            assert!((bottom_of(&view, footer, cx) - (list.1 + list.3 - END)).abs() < 1.5, "and the end is at the card: {list:?}");
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }
}
