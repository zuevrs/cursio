//! The room under the last row of the conversation: what keeps its rows still while something under the end comes or goes.
//!
//! The end of the conversation stands at the card of the field. In Cursor it does not rest anywhere else: the list keeps one number under its last row, worked out from the
//! box of the field and the box of the list, and nothing about how long the turn has gone on or where a message was sent. Here that number is `END`, and the room of this
//! file is what is asked of the last row besides it: the line that says what the agent does now (`live_line`) and the words of a plugin that holds the end of a turn
//! (`turn_hold`) hang under the last row in room that it keeps, and a bar that comes over the field (a goal, the plan, the subagents, a message that waits) takes its
//! height from the box of the list.
//!
//! The room is one number, the height of an empty space under the last row of the list (`ChatView::room_for_rows`, put there by `under`): not a row of its own, so that
//! `Spans`, the find, the selection and the sticky card do not know of it, and not a scroll, so that a reader who scrolled up sees nothing of it. The list in follow
//! mode puts the end of what it has at the bottom of its box, so the space under the last row is all it takes for that row to stand above the card.
//!
//! The space is part of the last row and not the list's own bottom padding on purpose: the library's wheel and scrollbar work out where the list is from the heights of the
//! rows alone and leave the padding out, so with the room in the padding the first touch of the wheel would take the room away at once, and the rows would jump down by
//! all of it.
//!
//! A bar that comes over the field takes its height from the box of the list in the frame in which it is drawn, and the end of the list, which is laid against the foot
//! of that box, would rise by all of it in that one frame (b488). The last row takes the same height from the room under it at once instead (`Room::give_up`): the card
//! that marks the foot of the list sees that it moved while the rows of the same frame are laid out, so no row moves in that frame, and the rows then go to where
//! the end is to be over `Tempo::LEAVE`, and where motion is not wanted at once (`Room::drawn`). A bar that goes is the same the other way.

use super::*;
use std::cell::Cell;
use std::rc::Rc;
use widgets::Tempo;

/// How long the work of a turn takes to fold when the fold is a move of the window: its time (`Tempo::OPEN`), the moment that the last frame of a move is drawn in
/// (`Disclosures::look`) and a frame more. Where motion is not wanted the fold is a step of one frame and there is no time to wait for.
fn fold_time() -> Duration {
    widgets::Tempo::OPEN.time + widgets::Dur::INSTANT + Duration::from_millis(16)
}

/// Whether the work after a message folds when its turn ends: a run of it is shut (`Slot::shut`), which it is only when the turn is over and the agent said something
/// after the work. Where the calls are grouped (`Calls::Grouped`) a run is one shut line from its second row, nothing stands open to fold at the end of the turn, and no
/// room is kept for it.
pub(super) fn work_folds(calls: Calls, after: &[Slot]) -> bool {
    calls == Calls::Every && after.iter().any(|slot| slot.shut && matches!(slot.shown, Shown::Run(_) | Shown::Inside(_)))
}

/// The move of the rows from where they stood to where the end is to be, when a bar came over the field or went, or the work of a turn folded: the way is what the rows
/// stood on in the frame of the change and what is asked for under the last row, in the ease-out of `Tempo::LEAVE`.
#[derive(Default)]
pub(super) struct Room {
    /// How far the room that is asked for is above the one that is laid out, while the room under the last row gives up the height of a bar that came over the field:
    /// from where it began, when, and on which move. It goes to none over that move (`drawn`).
    owed: Option<(f32, Instant, Tempo)>,
    /// What the rows stood on in the frame in which the foot of the list moved, and the move that they come to their place on, until the next frame lays the room again
    /// (`give_up`, `lowers_from`, `drawn`).
    stood: Option<(f32, Tempo)>,
}

impl Room {
    /// The foot of the list moved in the last frame (shorter when a bar came over the field, longer when it went) and the rows of that frame stood on `stood` under the last
    /// row: what they stood on before and the move of the foot more. The next `drawn` sees to the part that the room could not give.
    fn give_up(&mut self, stood: f32) {
        self.stood = Some((stood, Tempo::LEAVE));
    }

    /// What the frame that begins makes of the move of the foot that the last frame saw (`stood`: what the rows stood on, none when the foot did not move). A reader who has scrolled has his
    /// place in his hand: the room does not go on easing under him, since a room that is less than none for a moment shortens the list under a place that is not the end, and the part that
    /// grows back takes him to the end. What was owed ends at once and none begins; the ease is for the rows of a reader who follows the end.
    fn foot_moved(&mut self, stood: Option<f32>, scrolled_up: bool) {
        if scrolled_up {
            self.owed = None;
            self.stood = None;
        } else if let Some(stood) = stood {
            self.give_up(stood);
        }
    }

    /// The room that the rows are laid out with in the frame of `now`, when the line and the hold ask for `target`. Where a bar took more than the room had (`give_up`), the
    /// rows have stood where they were and their room is less than none for a moment: it comes up to `target` over `Tempo::LEAVE`, which is the rows rising by the part
    /// that was missing and no more. Where motion is not wanted it is there at once.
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

    /// The rows stood on `room` until this frame, which is more than they are to stand on: `drawn` brings the room down from it to what it is to be over `Tempo::LEAVE`. A frame in
    /// which a bar made the room give up its height has said so already, and that is what stands.
    fn lowers_from(&mut self, room: f32) {
        self.stood.get_or_insert((room, Tempo::LEAVE));
    }
}

/// What the window said of the pane in its last frame: where its top is and how tall it is, and where the bottom of the list (the top of the card) is. Real points; one
/// frame behind, as everything that is measured in a frame is.
#[derive(Default)]
pub(super) struct Marks {
    pane: Cell<(f32, f32)>,
    /// Where the pane stood sideways in the last frame: its left edge from the window's left, and how wide it was, in real points.
    span: Cell<(f32, f32)>,
    card: Cell<f32>,
    /// A change of the height of the list's box is taken by the room under the last row (`Room::give_up`): while a turn is at work and the list follows its end. Said by
    /// `take_the_foot` for the frame that it draws.
    keeps: Cell<bool>,
    /// A card that takes its room from the list little by little (`ask_dock::room_comes`) said in the last frame that its move was not at its end. The parts of the foot's move are then
    /// the rows' own: they rise with it, in the very time in which the room that the line kept goes down, and a room that gave up each part as well would count that move twice.
    by_degrees: Cell<bool>,
    /// How far the foot of the list moved since the room was last laid out, in real points (negative: the box got shorter), as the card that marks the foot saw it in this
    /// frame. The last row takes it from its room in the same frame (`room_under`) and the next `take_the_foot` takes it into the room (`give_up`).
    shift: Cell<f32>,
    /// The room that the last frame laid the rows out with, before the shift took its part of it.
    laid: Cell<f32>,
    /// How tall the space under the last row was made when that row was last laid out (`under`), in points of the design: the part of the end of the list that is blank, for the scrollbar.
    blank: Cell<f32>,
}

impl Marks {
    /// Where the pane's foot was in the last frame, in real points from the top of the window; none until a frame has drawn the pane.
    pub(super) fn pane_bottom(&self) -> Option<f32> {
        let (top, height) = self.pane.get();
        (height > 0.0).then_some(top + height)
    }

    /// Where the pane's top was in the last frame, in real points from the top of the window; none until a frame has drawn the pane. What a card that hangs over the field of an empty Thread keeps
    /// its height to (`plugin_acts`).
    pub(super) fn pane_top(&self) -> Option<f32> {
        let (top, height) = self.pane.get();
        (height > 0.0).then_some(top)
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

    /// A card that takes its room from the list by degrees laid itself out in this frame, and its move is not at its end: the frame after it leaves the foot's move to the rows
    /// (`take_the_foot`). The frame that draws the end of the move is one of those, since the frame before it said so, and so its last part is the rows' too.
    pub(super) fn foot_goes_by_degrees(&self) {
        self.by_degrees.set(true);
    }

    /// The room under the last row in this frame, given what the last frame laid out: less by what the foot of the list lost to a bar in this very frame
    /// (more where a bar went). With no room to take it from the room is less than none, and the rows stand where they were while it comes up over the next
    /// moments (`Room::drawn`); where motion is not wanted it is none, the rows are where they belong at once.
    pub(super) fn room_under(&self, laid: f32, moves: bool) -> f32 {
        let room = laid + crate::scale::design(self.shift.get());
        if moves { room } else { room.max(0.0) }
    }

    /// The last row was laid out with `room` under it: the part of the end of the list that is blank (a negative room is no blank).
    pub(super) fn laid_under(&self, room: f32) {
        self.blank.set(room.max(0.0));
    }

    /// How tall the space under the last row was when it was last laid out.
    pub(super) fn blank_laid(&self) -> f32 {
        self.blank.get()
    }

    /// The room under the last row that the last frame laid the rows out with (the line's, the hold's, less what a bar made it give up): for the tables of the tests that read what a frame did.
    #[cfg(test)]
    pub(super) fn room_laid(&self) -> f32 {
        self.laid.get()
    }

    /// A measure has come in: when the foot of the list moved, one more frame of the view is asked for, which takes the move into the room.
    fn asked(&self, view: &WeakEntity<ChatView>, cx: &mut App) {
        if self.shift.get() != 0.0 {
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |_, cx| cx.notify()).ok();
            });
        }
    }

    /// The pane has no room for the list and the field (`give_up`): nothing of this view lays the room out until it has, so a move of the foot that stood when the pane shrank is no
    /// move that anything will take, and the canvas of the pane asks for one more frame at each frame that one is left (`asked`): the window drew for ever while the pane stayed small and
    /// the agent worked. The place of the foot goes with it, or the first frame of the wide pane would take the whole way from the old place for the move of a bar.
    pub(super) fn forget_the_foot(&self) {
        self.shift.set(0.0);
        self.card.set(0.0);
    }

    /// How far the foot moved and has not been taken into the room yet, for the tests of a pane that gave up.
    #[cfg(test)]
    pub(super) fn foot_shift(&self) -> f32 {
        self.shift.get()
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
        move |bounds, _, cx| {
            // The rows of this frame are laid out after this mark is, so what it sees here is what they can take from the room under the last row at once.
            let was = marks.card.replace(f32::from(bounds.bottom()));
            if marks.keeps.get() && was > 0.0 {
                marks.shift.set(marks.shift.get() + (f32::from(bounds.bottom()) - was));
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
    /// The end of the list and the message that was sent and has not come in yet (see `latest`).
    pub(super) latest: super::latest::Latest,
    /// The message that was sent stands at the top of the list, with the room under it (see `send_top`).
    pub(super) top: super::send_top::Top,
    /// The room that the rows stood on when a turn whose work folds ended, and the time of that frame: the end keeps all of it until the work has folded (`ChatView::room_for_rows`).
    folded: Option<(f32, Instant)>,
    /// Whether the turn was at work in the frame that laid the rows out last.
    worked: bool,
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
pub(super) fn under(row: AnyElement, room: f32) -> AnyElement {
    if room == 0.0 {
        return row;
    }
    let space = if room > 0.0 { div().w_full().h(px(room)) } else { div().w_full().h(px(1.0)).mt(px(room - 1.0)) };
    div().w_full().flex().flex_col().child(row).child(space).into_any_element()
}

impl ChatView {
    /// The frame begins: what the foot of the list did in the frame before (a bar that came over the field or went) was taken from the room under the last row by the rows of
    /// that frame, and the room takes it in now, before it is told what it should be. While a turn is at work and the list follows its end, a change of the height of the
    /// list's box is the room's to take (`Room::give_up`), unless the foot goes by degrees (`Marks::foot_goes_by_degrees`): its part in each frame is small, the rows go up with it
    /// at once, and the room that the line keeps goes down in the same time, so a room that gave up each part too would take the line's own move twice and sink the rows.
    pub(super) fn take_the_foot(&mut self, working: bool, scrolled_up: bool) {
        let marks = self.rest.marks.clone();
        let shift = marks.shift.replace(0.0);
        let stood = (shift != 0.0).then(|| {
            let stood = marks.laid.get() + crate::scale::design(shift);
            if widgets::moves() { stood } else { stood.max(0.0) }
        });
        self.rest.room.foot_moved(stood, scrolled_up);
        let by_degrees = marks.by_degrees.replace(false);
        marks.keeps.set(working && !scrolled_up && !by_degrees);
    }

    /// The room that the rows are laid out with in this frame, when the line and the hold ask for `target` under the last row: `target`, less what the room is still giving up
    /// to a bar that came over the field (`Room::drawn`), and never less than the turn left under its end while its work folds (`keep_through_fold`). A frame is asked for
    /// while it does, unless the clock is stepped by hand.
    pub(super) fn room_for_rows(&mut self, target: f32, working: bool, window: &mut Window) -> f32 {
        let now = widgets::now();
        let target = self.keep_through_fold(target, working, now, window);
        let room = self.rest.room.drawn(target, now, widgets::moves());
        self.rest.marks.laid.set(room);
        if self.rest.room.owing(now) && !widgets::step_mode() {
            window.request_animation_frame();
        }
        room
    }

    /// The work of a turn folds into one line when the turn ends, over `Tempo::OPEN`, and the room under the end (the line's and the hold's) goes over `Tempo::LEAVE` in the same
    /// frames. A list that ends against the foot of its box carries its rows down by the room that goes, and the rows over the answer give up their height from the second frame of their
    /// move only, so the answer was put back for a frame or two before it came up. The turn keeps the room that it had until the time of the fold (`fold_time`) has gone, and
    /// the room goes from there to what it is to be (`Room::lowers_from`). Where motion is not wanted the fold is a step of one frame and so is the room.
    fn keep_through_fold(&mut self, target: f32, working: bool, now: Instant, window: &mut Window) -> f32 {
        let was_at_work = std::mem::replace(&mut self.rest.worked, working);
        if was_at_work && !working && widgets::moves() && self.last_turn_folds() {
            self.rest.folded = Some((self.rest.marks.laid.get(), now));
        }
        let Some((kept, since)) = self.rest.folded else { return target };
        if working || now.saturating_duration_since(since) >= fold_time() {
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
        work_folds(self.calls, &self.slots[from..])
    }
}

// The arithmetic of a room that gives up the height of a bar (no window needed).
#[cfg(test)]
mod bar_tests;
// What a pane that gave up for want of room leaves of the foot's move (no window needed).
#[cfg(test)]
mod small_pane_tests;
// What the room does under a reader who has scrolled (no window needed).
#[cfg(test)]
mod scrolled_tests;

// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::super::window_tests::chat_window;
    use super::*;
    use crate::chat::Event;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt as _;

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

    /// The box that `name` was drawn in: x, y, width, height.
    fn drawn(name: &str) -> (f32, f32, f32, f32) {
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
        (x, y, w, h)
    }

    fn bottom_of(view: &Entity<ChatView>, item: usize, cx: &App) -> f32 {
        view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).1
    }

    /// The person asks, and the agent begins its turn.
    fn begins(terminal: &Entity<Terminal>, view: &Entity<ChatView>, cx: &mut App) {
        let asked = Event::User { text: "Please do the next thing".into(), queued: false, files: Vec::new() };
        terminal.update(cx, |terminal, cx| terminal.hears(&[asked, Event::Started], cx));
        view.update(cx, |view, cx| view.sync(cx));
    }

    /// Time goes by on the window's motion clock, which the test pinned, and a frame is drawn. The glide of a row and the live line read that clock, so what a frame
    /// shows is what the time says and never how long the frames took to draw.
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

    /// A turn that begins in a window of `height` points and has its live line 300 ms in: the end of the conversation is `live_line::ROOM` above the card from the first frame of the
    /// turn, before the line has come, and stays there while the line stands, and it is at the card again when the turn ends. Nothing else is under the end, in a window of any
    /// height: the room under the last row is what the line asks for and is never made from how tall the pane is. Mended to the new fact: the room is the turn's from its first frame
    /// (`Live::lay_with`), where the test before asked for the card until the line came.
    fn the_end_is_at_the_card_but_for_the_line(height: f32, cx: &mut TestAppContext) {
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(height)));
            window.bounds_changed(cx);
            frames(&view, 100, window, cx);
            let last = terminal.read(cx).chat().unwrap().items.len() - 1;
            assert!(above_the_card(&view, last, cx).abs() < 1.5, "{height}: a conversation at rest ends at the card");
            // The turn begins: the line counts its wait from the first frame of it, and the row that came has its glide.
            begins(&terminal, &view, cx);
            passes(&view, 0, window, cx);
            frames(&view, 275, window, cx);
            passes(&view, 24, window, cx);
            assert!(!line_is_drawn(), "{height}: no line 299 ms into the turn");
            let gap = above_the_card(&view, last + 1, cx);
            assert!((gap - live_line::ROOM).abs() < 1.5, "{height}: the room of the line is there before the line has come: {gap} points above the card");
            // It comes at 300 ms into the room that is there, and the end stays where it is.
            passes(&view, 1, window, cx);
            assert!(line_is_drawn(), "{height}: the line comes 300 ms into the turn");
            frames(&view, MOVE_MS, window, cx);
            assert!(line_is_drawn(), "{height}: and stands");
            let gap = above_the_card(&view, last + 1, cx);
            assert!((gap - live_line::ROOM).abs() < 1.5, "{height}: the end is {} points above the card while the line stands: {gap}", live_line::ROOM);
            // The turn ends: the line goes in that frame, and the end comes down to the card, in a move.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            passes(&view, 0, window, cx);
            assert!(!line_is_drawn(), "{height}: the line goes in the frame in which the turn ends");
            frames(&view, MOVE_MS, window, cx);
            let footer = terminal.read(cx).chat().unwrap().items.len() - 1;
            let gap = above_the_card(&view, footer, cx);
            assert!(gap.abs() < 1.5, "{height}: when the turn is over the end is at the card again: {gap} points above it");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn the_end_is_at_the_card_but_for_the_line_in_a_pane_of_600_points(cx: &mut TestAppContext) {
        the_end_is_at_the_card_but_for_the_line(600.0, cx);
    }

    #[gpui_kit::test]
    fn the_end_is_at_the_card_but_for_the_line_in_a_pane_of_900_points(cx: &mut TestAppContext) {
        the_end_is_at_the_card_but_for_the_line(900.0, cx);
    }

    #[gpui_kit::test]
    fn the_end_is_at_the_card_but_for_the_line_in_a_pane_of_1200_points(cx: &mut TestAppContext) {
        the_end_is_at_the_card_but_for_the_line(1200.0, cx);
    }
}
