//! What the list does while the agent writes at its end: the row at the end grows, and the rows above it rise with it over a moment, as the
//! rows of Cursor's do, and do not jump by what the row grew.
//!
//! The list keeps itself at its end while the reader is there (`FollowMode::Tail`): at every layout it lays the rows out from the last one
//! up, with the bottom of the last row at the bottom of the list. So a last row that is laid out a little taller in each frame lifts the
//! rest by exactly that, and nothing of the list's own scroll has to move. `Glide` holds the row in a box whose height goes from what it
//! was to what the row is (`Height`) while the row inside is laid out whole, at its own height, and drawn at once: it overflows the box at
//! the bottom, over the room that the list keeps under its last row, and is clipped by the list where there is no room.

use super::*;
use gpui_kit::{Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Style};
use widgets::Tempo;

/// A way of more than this many points takes `Tempo::FOLLOW_LONG`; one of this many or fewer, `Tempo::FOLLOW`.
const LONG_ABOVE: f32 = 28.0;

/// Two heights this near are one: the layout does not measure to the last bit.
const SAME: f32 = 0.01;

/// How tall the box of the row at the end is, from how tall the row is. The box is as tall as the row was when it was last laid out until
/// the row says it is taller or shorter, and then goes to the new height over a `Tempo::FOLLOW`, from where it is (a move that is changed
/// on its way goes on from the height that was laid out last, and not from an end).
#[derive(Clone, Copy, Debug)]
pub(super) struct Height {
    /// Whether the row came (it was not there before, and is laid out at nothing until it says how tall it is) or was there (it is as tall as
    /// it is from the first frame).
    came: bool,
    /// The height that was laid out last: where a move that begins now goes on from.
    shown: f32,
    from: f32,
    /// The height the row said it has the last time it was looked at; none before it was looked at.
    to: Option<f32>,
    began: Instant,
    tempo: Tempo,
}

impl Height {
    #[cfg(test)]
    pub fn new(came: bool, now: Instant) -> Self {
        Self::after_room(came, 0.0, now)
    }

    /// The box of a row that came after an answer whose room under it went when the row came (`Slot::over`): it is as tall as that room at
    /// first, and not as tall as nothing, so that the rows above do not move by the room at once, before the row's own rise begins.
    pub fn after_room(came: bool, room: f32, now: Instant) -> Self {
        Self { came, shown: room, from: room, to: None, began: now, tempo: Tempo::FOLLOW }
    }

    /// Where the box is on its way to the height of the row at `now`: the row's own height, to the last bit, once the time of the move is gone.
    fn at(&self, now: Instant) -> Option<f32> {
        let to = self.to?;
        let time = self.tempo.time.as_secs_f32();
        let done = if time > 0.0 { now.saturating_duration_since(self.began).as_secs_f32() / time } else { 1.0 };
        Some(if done >= 1.0 { to } else { self.from + (to - self.from) * self.tempo.curve.at(done) })
    }

    /// The height of the box in the frame of `now`; the box is as tall as its row, whatever it is, where this says none.
    pub fn lay(&mut self, now: Instant) -> Option<f32> {
        let height = match self.at(now) {
            Some(height) => height,
            None if self.came => self.from,
            None => return None,
        };
        self.shown = height;
        Some(height)
    }

    /// The row says how tall it is when laid out whole, in the frame of `now`. Whether the box is still on its way to that (a frame is wanted).
    pub fn see(&mut self, natural: f32, now: Instant) -> bool {
        match self.to {
            // A row that was there is as tall as it turns out to be from its first frame: nothing moves.
            None if !self.came => (self.from, self.shown, self.to) = (natural, natural, Some(natural)),
            Some(to) if (natural - to).abs() <= SAME => {}
            _ => self.begin(natural, now),
        }
        self.at(now) != self.to
    }

    /// A move to `to` from the height that was laid out last.
    fn begin(&mut self, to: f32, now: Instant) {
        self.from = self.shown;
        self.to = Some(to);
        self.began = now;
        self.tempo = if (to - self.from).abs() > LONG_ABOVE { Tempo::FOLLOW_LONG } else { Tempo::FOLLOW };
    }
}

/// The clock of a glide: the window's own, which a script steps by hand; a test of this file sets its own.
fn clock() -> Instant {
    #[cfg(all(test, feature = "offscreen"))]
    if let Some(now) = tests::STEPPED.with(|stepped| stepped.get()) {
        return now;
    }
    widgets::now()
}

/// What tells the box of one row of the list from that of another: the item and the part of it.
fn id_of(entry: RowEntry) -> ElementId {
    ElementId::from(("chat-glide", (entry.ix << 20) | entry.part.min((1 << 20) - 1)))
}

/// A row held in a box that is as tall as the row is while it is at rest, and goes from one height to another while it grows (see the top
/// of the file). It puts no id on GPUI's element stack, so that what is inside it keeps the ids it had (its popovers, its hover and its
/// presses) when the box comes and goes with the end of the list.
struct Glide {
    id: ElementId,
    /// The item and the part of it, for the recording's note of how tall the row is.
    at: (usize, usize),
    came: bool,
    /// How much room under the answer above it went when the row came (`ChatView::room_gone_before`), for a row that came.
    room: f32,
    /// Whether the row is cut off at the bottom of its box (see `State::clip_before`).
    clip: bool,
    child: Option<AnyElement>,
}

impl Glide {
    /// What the box of this row remembers across frames, as the library keeps what an element asks it to: for as long as the row is drawn
    /// in each frame, which it is while it is at the end of the list.
    fn with_height<R>(&self, window: &mut Window, f: impl FnOnce(&mut Height) -> R) -> R {
        let (came, room) = (self.came, self.room);
        window.with_global_id(self.id.clone(), |id, window| {
            window.with_element_state(id, |state: Option<Height>, _| {
                let mut height = state.unwrap_or_else(|| Height::after_room(came, room, clock()));
                let out = f(&mut height);
                (out, height)
            })
        })
    }
}

impl IntoElement for Glide {
    type Element = Glide;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Glide {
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
        let now = clock();
        let height = self.with_height(window, |height| height.lay(now));
        let mut child = self.child.take().expect("a glide is laid out once");
        let inside = child.request_layout(window, cx);
        let mut style = Style::default();
        if let Some(height) = height {
            style.size.height = gpui_kit::px(height).into();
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
        // The row was laid out at its own height, inside a box that is as tall as the move has got to: this is how tall it is.
        let natural = f32::from(window.layout_bounds(*inside).size.height);
        #[cfg(feature = "offscreen")]
        super::flash_frames::note_natural(self.at.0, self.at.1, natural);
        let now = clock();
        let moving = self.with_height(window, |height| height.see(natural, now));
        if moving && !widgets::step_mode() {
            window.request_animation_frame();
        }
        if self.clip {
            window.with_content_mask(Some(gpui_kit::ContentMask { bounds }), |window| child.prepaint(window, cx));
        } else {
            child.prepaint(window, cx);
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
        if self.clip {
            window.with_content_mask(Some(gpui_kit::ContentMask { bounds }), |window| child.paint(window, cx));
        } else {
            child.paint(window, cx);
        }
    }
}

/// The row as it is, or held in a box that glides where `on` is true: it is the row at the end of a list that follows its end, and motion
/// is wanted. `came` is that the row was not there a moment ago. `clip` is for a row that has another row that glides below it: its box is
/// not the last, so it opens as a window over its text and does not overflow onto the row under it.
fn wrap(row: AnyElement, entry: RowEntry, came: bool, room: f32, on: bool, clip: bool) -> AnyElement {
    if on { Glide { id: id_of(entry), at: (entry.ix, entry.part), came, room, clip, child: Some(row) }.into_any_element() } else { row }
}

/// What the window knows of the end of its list: which row it is while the list follows its end and motion is wanted (the item and the
/// list row, set in each frame), and the rows that were added to a run of the parts of one answer a moment ago (blocks of a long answer that
/// is written as it goes), with the time: what tells a row that came from one that was there.
#[derive(Default)]
pub(super) struct State {
    end: Option<(usize, usize)>,
    part: Option<(std::ops::Range<usize>, Instant)>,
    /// The rows of the end that come before this list row are in boxes that cut them off at the bottom: when words come faster than frames, two
    /// or three blocks of an answer arrive in one, and each of them is in a box of its own, so that none is drawn over the one after it. Zero
    /// where only the last row glides.
    clip_before: usize,
}

impl State {
    /// The list grew by the rows `rows` (none where no row of it came: see `parts_that_came`): they are the next parts of an answer that was already in
    /// parts, which come by the glide, and not the first part of an answer that is cut for the first time, whose earlier part gets shorter by what it hands
    /// on (that is no row that came).
    pub fn grew(&mut self, rows: std::ops::Range<usize>, now: Instant) {
        self.part = (!rows.is_empty()).then_some((rows, now));
    }
}

/// The list rows that came as further parts of an answer that was already cut into rows, when the rows went from `before` to `after` by appending (`lead` is the
/// number of list rows that are not these: the rows before them): one row where one block came, and two or three where the words came faster than the frames and
/// that many blocks were laid out in one. Empty where what was added is not the next part of the last answer.
pub(super) fn parts_that_came(before: &[RowEntry], after: &[RowEntry], lead: usize) -> std::ops::Range<usize> {
    let at = lead + before.len();
    let Some(first) = after.get(before.len()) else { return at..at };
    if !before.last().is_some_and(|last| last.parts_len > 1 && last.ix == first.ix) {
        return at..at;
    }
    at..at + after[before.len()..].iter().take_while(|row| row.ix == first.ix).count()
}

impl ChatView {
    /// The item and the list row that are the end of what is drawn, while the list follows its end, the agent works and motion is wanted; none
    /// otherwise. The end is the last row of the last item that has a row of its own (the messages that wait have none). The list's own state
    /// cannot be read while it lays rows out, so this is read in the frame's render and kept (`State::end`). The ease is for the work, and for the end of
    /// it (`turn_just_ended`): a row that comes when nobody works (a late line, a note) is where it is in the frame in which it comes, and the list is
    /// at its end in that frame.
    pub(super) fn follows_end(&self, cx: &App) -> Option<(usize, usize)> {
        if !widgets::moves() || !self.list.read(cx).is_following_tail() {
            return None;
        }
        let log = self.terminal.read(cx).chat()?;
        let item = last_drawn(&self.slots)?;
        let rows = self.list_rows_of(item)?;
        if log.working.is_some() {
            let last = rows.end.checked_sub(1)?;
            // The parts of an answer that came together in one frame glide together: the end begins at the first of them.
            let first = self.glide.part.as_ref().filter(|(parts, when)| parts.end == rows.end && !parts.is_empty() && widgets::now().saturating_duration_since(*when) < ARRIVED);
            return Some((item, first.map_or(last, |(parts, _)| parts.start.min(last))));
        }
        if !self.turn_just_ended(log) {
            return None;
        }
        // The end of a turn is its footer and what hangs under it (a checkpoint, a note of the undo): the rows of the end, each in a box of its own, and the glide is theirs from the first of them.
        let first = (0..=item).rev().take_while(|at| log.items.get(*at).is_some_and(|it| kind_of(it) == Kind::End)).last().unwrap_or(item);
        Some((first, self.list_rows_of(first)?.start))
    }

    /// Whether the turn ended a moment ago: its footer is among the last three items (what hangs under the footer, its checkpoint and the note of the undo, come with it) and came less than
    /// `ARRIVED` ago. The end of the work is the last move of the work: the line that ends the turn, and the card of the files it changed, come by the glide as every row of the work does, and
    /// not in one frame by all their height (176 points in the measure of a stand-in's run, and the answer above them went up by that at once).
    fn turn_just_ended(&self, log: &chat::ChatLog) -> bool {
        log.items.iter().enumerate().rev().take(3).any(|(at, item)| matches!(item, Item::Footer { .. }) && self.arrival(at).is_some())
    }

    /// Whether the row `entry`, which is the list row `at`, came a moment ago: an item that arrived and is whole in its row, or the next
    /// part of an answer that is in parts.
    fn came_to_end(&self, entry: RowEntry, at: usize) -> bool {
        let whole = entry.part == 0 && entry.parts_len == 1 && self.arrival(entry.ix).is_some();
        whole || self.glide.part.as_ref().is_some_and(|(parts, when)| parts.contains(&at) && widgets::now().saturating_duration_since(*when) < ARRIVED)
    }

    /// How much room under the answer above the row of the item `ix` went when that row came: an answer keeps the room for its copy line
    /// while nothing follows it, and gives it up when a row does (`Slot::over`), which would move the rows above by it at once, in the one
    /// frame, where the row that came moves them by its height over a moment. What stands between the answer and the row without a height
    /// (the end of a turn that has nothing to show) is passed over; the answer's room is `STRIP`.
    fn room_gone_before(&self, ix: usize, cx: &App) -> f32 {
        let Some(log) = self.terminal.read(cx).chat() else { return 0.0 };
        for at in (0..ix.min(self.slots.len())).rev() {
            if matches!(self.slots[at].shown, Shown::Hidden) {
                continue;
            }
            match log.items.get(at) {
                Some(item) if kind_of(item) == Kind::End => continue,
                Some(Item::Said(_)) if self.slots[at].over => return STRIP,
                _ => return 0.0,
            }
        }
        0.0
    }

    /// Sets what is the end of the list in this frame (see `follows_end`).
    pub(super) fn find_end(&mut self, cx: &App) {
        self.glide.end = self.follows_end(cx);
        // Only while the agent works: the rows of the end of a turn that is over each glide, and are not cut off.
        let working = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some());
        self.glide.clip_before = match self.glide.end {
            Some(_) if working => last_drawn(&self.slots).and_then(|item| self.list_rows_of(item)).map_or(0, |rows| rows.end.saturating_sub(1)),
            _ => 0,
        };
    }
}

/// The row at the list row `at`, held in a box that glides when it is the end of the list (`State::end`). The row is given with what hangs
/// under it, the live line where it is the last (`live_line::hang`): that overflows the box with the row and goes up with it.
pub(super) fn tail(row: AnyElement, entry: RowEntry, at: usize, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (end, came, room, clip) = view
        .read_with(cx, |this, cx| {
            let came = this.came_to_end(entry, at);
            // The room that the row above gave up when this one came: the answer above it keeps room for its copy line until a row follows it (`room_gone_before`), and the part of an answer
            // above a part that came is the same: the last part carries the copy line and the part that comes makes it the part before the last, so its line goes in the frame the new part
            // is laid out in. The box of the part starts at that room, and the rows above stay where they were instead of going down by it and up again as the box eases.
            // Only the first row of the end has it: the room went once, and the rows of the end that follow it (a footer's checkpoint) come after the footer, with none of their own.
            let first = this.glide.end.is_none_or(|(_, row)| row >= at);
            // The footer of a turn that is over has none either: the copy line of the answer above it did not go, it is the line of a finished answer (`closes_last`), taller by a few points than
            // the one it kept while the agent wrote, and the footer's box that began at the room of a line that was still there moved every row over it by that room in its first frame.
            let over = this.terminal.read(cx).chat().is_some_and(|log| log.working.is_none());
            let room = match (came, entry.part) {
                (false, _) => 0.0,
                (true, _) if !first || over => 0.0,
                (true, 0) => this.room_gone_before(entry.ix, cx),
                (true, _) => STRIP,
            };
            (this.glide.end.is_some_and(|(_, row)| row <= at), came, room, at < this.glide.clip_before)
        })
        .unwrap_or((false, false, 0.0, false));
    wrap(row, entry, came, room, end, clip)
}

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
        /// The time that a glide reads in a test of this file, where one is set.
        pub(super) static STEPPED: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// A row that came and said it is `natural` tall in the frame that it was first laid out in.
    fn came_and_seen(natural: f32) -> (Height, Instant) {
        let start = Instant::now();
        let mut height = Height::new(true, start);
        assert_eq!(height.lay(start), Some(0.0), "a row that came is laid out at nothing in its first frame");
        assert!(height.see(natural, start), "and it is on its way as it says how tall it is");
        (height, start)
    }

    #[test]
    fn a_row_that_came_rises_to_its_height_and_does_not_go_back_on_the_way() {
        let (mut height, start) = came_and_seen(28.0);
        let mut last = 0.0;
        for ms in (0..=140).step_by(4) {
            let shown = height.lay(after(start, ms)).expect("a row that came has a height");
            assert!(shown >= last, "{ms} ms: {shown} is not less than {last}");
            assert!(shown <= 28.0, "{ms} ms: {shown} is not more than the row is");
            last = shown;
        }
        assert_eq!(last, 28.0);
    }

    #[test]
    fn it_is_exactly_as_tall_as_the_row_when_the_time_of_the_move_is_gone() {
        let (mut height, start) = came_and_seen(28.0);
        assert!(height.lay(after(start, 90)).unwrap() < 28.0, "a move of 28 points is not over before its time");
        assert_eq!(height.lay(after(start, 100)), Some(28.0), "FOLLOW takes 100 ms");
        assert!(!height.see(28.0, after(start, 100)), "and nothing is on its way after it");
        let (mut long, start) = came_and_seen(40.0);
        assert!(long.lay(after(start, 110)).unwrap() < 40.0, "a move of more than 28 points takes FOLLOW_LONG, 120 ms");
        assert_eq!(long.lay(after(start, 120)), Some(40.0));
        assert_eq!(long.lay(after(start, 5_000)), Some(40.0), "and it stays");
    }

    #[test]
    fn what_it_has_done_at_a_third_and_two_thirds_of_its_time_is_what_cursors_list_has_done() {
        // The recording: 6, 74, 94 and 100 per cent at 0, 33, 67 and 100 ms, give or take a frame of 33 ms (study 5.5).
        let (mut height, start) = came_and_seen(28.0);
        for (ms, per_cent) in [(0u64, 0.0), (33, 74.0), (67, 94.0), (100, 100.0)] {
            let done = height.lay(after(start, ms)).unwrap() / 28.0 * 100.0;
            assert!((done - per_cent).abs() <= 12.0, "{ms} ms: {done:.1} per cent, Cursor's is {per_cent}");
        }
    }

    #[test]
    fn a_row_that_says_it_is_taller_on_its_way_goes_on_from_the_height_it_has() {
        let (mut height, start) = came_and_seen(28.0);
        let at_fifty = height.lay(after(start, 50)).unwrap();
        assert!(at_fifty > 0.0 && at_fifty < 28.0);
        assert!(height.see(60.0, after(start, 50)), "it grew while it came");
        assert_eq!(height.at(after(start, 50)), Some(at_fifty), "the new move begins where the old one was, with no step");
        let mut last = at_fifty;
        for ms in (54..=170).step_by(4) {
            let shown = height.lay(after(start, ms)).unwrap();
            assert!(shown >= last && shown <= 60.0, "{ms} ms: {shown} between {last} and 60");
            last = shown;
        }
        assert_eq!(last, 60.0);
        assert!(height.at(after(start, 50 + 110)).unwrap() < 60.0, "a way of more than 28 points is a long one: 120 ms from where it turned");
        assert_eq!(height.at(after(start, 50 + 120)), Some(60.0));
    }

    #[test]
    fn a_row_that_says_it_is_shorter_goes_down_the_same_way() {
        let start = Instant::now();
        let mut height = Height::new(false, start);
        assert!(!height.see(80.0, start));
        assert!(height.see(60.0, after(start, 16)), "a row that shrank is on its way");
        let mut last = 80.0;
        for ms in (16..=140).step_by(4) {
            let shown = height.lay(after(start, ms)).unwrap();
            assert!(shown <= last && shown >= 60.0, "{ms} ms: {shown}");
            last = shown;
        }
        assert_eq!(last, 60.0);
    }

    #[test]
    fn a_row_seen_for_the_first_time_without_having_come_is_as_tall_as_it_is() {
        // A conversation that is loading: nothing rises.
        let start = Instant::now();
        let mut height = Height::new(false, start);
        assert_eq!(height.lay(start), None, "until it is looked at the box is as tall as its row, whatever that is");
        assert!(!height.see(52.0, start), "it is not on its way anywhere");
        assert_eq!(height.lay(after(start, 16)), Some(52.0));
        assert_eq!(height.lay(after(start, 5_000)), Some(52.0));
    }

    #[test]
    fn a_row_that_does_not_change_is_not_on_its_way_and_a_hair_of_change_is_not_a_change() {
        let (mut height, start) = came_and_seen(28.0);
        let end = after(start, 200);
        assert!(!height.see(28.0, end));
        assert!(!height.see(28.0 + SAME / 2.0, after(start, 216)), "a row that is measured a hair taller is the same row");
        assert_eq!(height.lay(after(start, 232)), Some(28.0));
        assert!(height.see(29.0, after(start, 248)), "a point is a change");
    }

    #[test]
    fn where_motion_is_not_wanted_the_row_is_the_plain_row_and_where_it_is_it_is_held_in_a_box() {
        let entry = RowEntry { ix: 4, part: 0, parts_len: 1, sig: 0 };
        let mut plain = wrap(div().into_any_element(), entry, true, 0.0, false, false);
        assert!(plain.downcast_mut::<Div>().is_some(), "the natural height: no box round the row, so its height is its own");
        let mut held = wrap(div().into_any_element(), entry, true, 0.0, true, false);
        assert!(held.downcast_mut::<Glide>().is_some(), "the row at the end is in a box");
    }

    #[test]
    fn each_part_of_each_answer_has_a_box_of_its_own() {
        let id = |ix, part| id_of(RowEntry { ix, part, parts_len: 3, sig: 0 });
        assert_ne!(id(1, 0), id(1, 1));
        assert_ne!(id(1, 1), id(2, 0));
        assert_eq!(id(7, 2), id(7, 2));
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

    /// Draws a frame of the window at `ms` of the clock that the glide reads.
    fn frame(view: &Entity<ChatView>, start: Instant, ms: u64, window: &mut Window, cx: &mut App) {
        STEPPED.with(|stepped| stepped.set(Some(after(start, ms))));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }

    #[gpui_kit::test]
    fn the_end_of_the_list_is_in_the_box_that_glides_only_while_the_agent_works(cx: &mut TestAppContext) {
        // Mended to the new fact (`build120_thread_calm`, t4): this test drew the row that comes at the end of a Thread at rest and read its ease. The
        // ease is for the work now (`follows_end`), and a row that comes when nobody works is where it is in its first frame (`follow_calm.rs`), so what
        // is read here is which of the two the end of the list is in: the box of a row that comes while the agent works (the ease itself is
        // `Height`, above, and the e2e script `chat_follow_gui.sh` reads it in the window). Mended again (the motion of a live run, 2026-12-06): the end of
        // the turn is the last move of the work, and the footer that comes with it is in the box too, for the moment that it comes (`turn_just_ended`): it
        // came whole in one frame, with the card of the files and the strip under it, by 176 points that the answer above it went up by at once.
        let mut said = turns(16);
        said.push(Event::Started);
        said.push(Event::ToolBegan { id: "c1".into(), title: "Read a.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded { id: "c1".into(), title: "Read a.rs".into(), ok: true, details: Vec::new(), stopped: false });
        let (_guard, handle, terminal, view) = chat_window(cx, true, said);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(600.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            for _ in 0..4 {
                frame(&view, start, 0, window, cx);
            }
            assert!(view.read(cx).list.read(cx).is_following_tail(), "the list is at its end, which it follows");
            // The sixteen turns are items 0 to 47, the call is 48.
            assert_eq!(view.read(cx).glide.end, Some((48, 48)), "the agent works and the list follows its end: the last row is in the box that glides");
            assert_eq!(view.read(cx).follows_end(cx), Some((48, 48)));
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            frame(&view, start, 100, window, cx);
            assert!(terminal.read(cx).chat().is_some_and(|log| log.working.is_none()), "the turn is over");
            // The footer is item 49, the first of the end of the turn, and it is in the box that glides while it is coming (`ARRIVED`).
            assert_eq!(view.read(cx).glide.end, Some((49, 49)), "the turn ended a moment ago: the footer that ends it comes by the glide as the rows of the work do");
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_thread_at_rest_has_no_row_in_a_box(cx: &mut TestAppContext) {
        // Nobody works and no turn ended a moment ago: the list is at its end in the frame in which a row comes, and no row is in a box.
        let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(600.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            for _ in 0..4 {
                frame(&view, start, 0, window, cx);
            }
            assert!(view.read(cx).list.read(cx).is_following_tail(), "the list is at its end, which it follows");
            assert_eq!(view.read(cx).glide.end, None);
            assert_eq!(view.read(cx).follows_end(cx), None);
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }

    /// The box that the probe of `name` drew in the last frame: left, top, width, height.
    fn box_of(name: &str) -> (f32, f32, f32, f32) {
        let all = crate::probe::all();
        let rest = all.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or_else(|| panic!("{name} is not drawn"));
        let n: Vec<f32> = rest.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        (n[0], n[1], n[2], n[3])
    }

    #[gpui_kit::test]
    fn the_line_of_the_last_answer_stays_at_its_edge_when_a_note_comes_and_the_list_that_follows_its_end_does_not_jump_by_the_room_that_went(
        cx: &mut TestAppContext,
    ) {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(16));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(600.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            for _ in 0..4 {
                frame(&view, start, 0, window, cx);
            }
            assert!(view.read(cx).list.read(cx).is_following_tail(), "the list is at its end, which it follows");
            // 46 is the last answer, 47 the end of its turn; the note will be 48.
            let seen = |ms: u64, window: &mut Window, cx: &mut App| {
                frame(&view, start, ms, window, cx);
                crate::probe::forget();
                frame(&view, start, ms, window, cx);
                (box_of("chat-said-46"), box_of("msg-strip-46"))
            };
            let (answer, strip) = seen(0, window, cx);
            let flow = strip.1 - (answer.1 + answer.3);
            assert!((flow - (STRIP_HANG - STRIP)).abs() <= 0.5, "the last answer has its line under it, in its room: {flow}");
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Note { text: "Plan mode off.".into(), bad: false }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            let mut tops = Vec::new();
            for ms in [0u64, 17, 33, 50, 67, 83, 100, 117, 133, 200] {
                let (now_answer, now_strip) = seen(100 + ms, window, cx);
                let against = now_strip.1 - (now_answer.1 + now_answer.3);
                // (the dump is in whole points, the answer is on its way and a half point rounds either way)
                assert!((against - flow).abs() <= 1.0, "{ms} ms: the line stands {against} under its answer, it stood {flow}");
                tops.push((ms, now_answer.1));
            }
            // Mended to the new fact (`build120_thread_calm`, t4): nobody works, so the ease is not asked for (`follows_end`) and the list is at its end in
            // the frame in which the note comes. That frame takes it up by all that is new, the note and its room above it less the room that went
            // (the room of the line under the answer, `STRIP_HANG`: it does not make it jump, it is taken out of what the new row asks), and no frame
            // after it moves it again. Mended to the new fact: the room above a note that comes under an answer is a step, not a `NOTE`, so that the
            // answer's copy line, which hangs over that room, has the whole step and not the words of the note under it (`list_slots::mark_strips_over`).
            let first = tops[0].1;
            let note = box_of("chat-note-48");
            let new = STEP + note.3 - STRIP_HANG;
            assert!((answer.1 - first - new).abs() <= 1.0, "the frame that the note comes in takes the list up by what is new, {new} for a note {} tall: {} to {first}", note.3, answer.1);
            for (ms, top) in &tops {
                assert!((top - first).abs() <= 1.0, "{ms} ms: the list stays where the first frame put it: {tops:?}");
            }
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }

    #[test]
    fn a_part_that_is_added_to_a_cut_answer_came_and_the_first_cut_of_an_answer_did_not() {
        let start = Instant::now();
        let mut state = State::default();
        state.grew(9..10, start);
        assert_eq!(state.part, Some((9..10, start)));
        state.grew(10..10, after(start, 20));
        assert_eq!(state.part, None, "where the earlier part gets shorter by what it hands on, no row came");
    }

    #[test]
    fn the_rows_that_came_are_the_parts_that_were_added_to_an_answer_that_was_in_parts_and_nothing_else() {
        let row = |ix, part, parts_len| RowEntry { ix, part, parts_len, sig: 0 };
        // A question, then an answer in three parts (the list has two rows before these: the lead).
        let before = [row(0, 0, 1), row(1, 0, 3), row(1, 1, 3), row(1, 2, 3)];
        let with = |more: &[RowEntry]| [&before[..], more].concat();
        assert_eq!(parts_that_came(&before, &with(&[row(1, 3, 4)]), 2), 6..7, "one more block of the answer");
        assert_eq!(parts_that_came(&before, &with(&[row(1, 3, 5), row(1, 4, 5)]), 2), 6..8, "two blocks that came in one frame are both rows that came");
        assert_eq!(parts_that_came(&before, &with(&[row(1, 3, 5), row(2, 0, 1)]), 2), 6..7, "the row of another item that came with the block is not one of its parts");
        assert_eq!(parts_that_came(&before, &with(&[row(2, 0, 1)]), 2), 6..6, "a row of another item is no part of the answer");
        assert_eq!(parts_that_came(&before, &before, 2), 6..6, "nothing was added");
        // The first cut of an answer: the one row of it becomes two, and the first of them is the row that was there.
        let whole = [row(0, 0, 1), row(1, 0, 1)];
        assert_eq!(parts_that_came(&whole, &[row(0, 0, 1), row(1, 0, 2), row(1, 1, 2)], 0), 2..2, "the first cut of an answer is no row that came");
    }

    #[gpui_kit::test]
    fn blocks_of_an_answer_that_came_in_one_frame_glide_together_and_all_but_the_last_are_cut_off_at_their_boxes(cx: &mut TestAppContext) {
        // The words came faster than the frames: two blocks of an answer that is already in rows were laid out in one frame. Only the last row used to be
        // in a box, so the first of the two came at once, by its whole height, under the reader's eyes, while the last one eased in.
        let paragraph = |n: usize| format!("Paragraph {n}: {}\n\n", "word ".repeat(40));
        let mut said = turns(2);
        said.push(Event::Started);
        said.push(Event::Said { text: (0..7).map(paragraph).collect(), fresh: false });
        let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(600.0)));
            window.bounds_changed(cx);
            let start = Instant::now();
            for _ in 0..4 {
                frame(&view, start, 0, window, cx);
            }
            // Two turns are items 0 to 5, the answer being written is item 6, and an answer of more than 1,200 bytes is a row for each block.
            let rows = view.read(cx).list_rows_of(6).expect("the answer is drawn");
            assert!(rows.len() >= 7, "{rows:?}");
            assert_eq!(view.read(cx).glide.end, Some((6, rows.end - 1)), "one row at the end: the last is in the box that glides");
            assert_eq!(view.read(cx).glide.clip_before, rows.end - 1, "and none above it is cut off");
            // The last two blocks came in one frame.
            view.update(cx, |view, _| view.glide.grew(rows.end - 2..rows.end, widgets::now()));
            frame(&view, start, 50, window, cx);
            assert_eq!(view.read(cx).glide.end, Some((6, rows.end - 2)), "the end is the first of the two rows that came, and both are in boxes");
            assert_eq!(view.read(cx).glide.clip_before, rows.end - 1, "the first of them is cut off at its box and the last is not");
            frame(&view, start, 100, window, cx);
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }
}
