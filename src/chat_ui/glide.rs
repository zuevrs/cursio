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

/// How long after its words were last let into view an answer stays part of the end of the list: the longest move of a row (`Tempo::FOLLOW_LONG`) is over by then.
const PACED_FOR: Duration = widgets::Dur::NORMAL;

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

    /// Whether the row says another height than the one the box is going to. A box that has not been told one yet is going to none: a row that says its first is no change.
    pub fn is_told_another(&self, natural: f32) -> bool {
        self.to.is_some_and(|to| (natural - to).abs() > SAME)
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
    /// How much room the row above gave up when this one came (`room_at_start`), for a row that came.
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
/// list row, set in each frame), and the rows that were added to the parts of one answer a moment ago (blocks of a long answer that
/// is written as it goes), with the time: what tells a row that came from one that was there.
#[derive(Default)]
pub(super) struct State {
    end: Option<(usize, usize)>,
    /// What `end` was in the frame before: the rows from it on were in boxes then, and a box that was there goes on from the height it had.
    was_end: Option<(usize, usize)>,
    /// The rows that came, in the runs in which they came (the rows of one frame are one run), oldest first, each run with its time. A run that follows the one
    /// before it is another run of the same parts: the parts that came a few frames apart are in their boxes together, and a part is let out of its box when
    /// its own time is gone, and not when the next one comes while it is still on its way.
    part: Vec<(std::ops::Range<usize>, Instant)>,
    /// The rows of the end that come before this list row are in boxes that cut them off at the bottom: when words come faster than frames, two
    /// or three blocks of an answer arrive in one, and each of them is in a box of its own, so that none is drawn over the one after it. Zero
    /// where only the last row glides.
    clip_before: usize,
    /// The answer whose words are let into view at a pace (`reveal`), and when it was last looked at: its row grows while they come, and when a row that
    /// came after it stands below it (a call, or the footer of the turn) that growth is a move of the end like any other, and glides.
    paced: Option<(usize, Instant)>,
}

impl State {
    /// The pace of the answers was looked at: `item` is the answer whose words are being let into view, none where no answer is.
    pub fn pace_looked(&mut self, item: Option<usize>, now: Instant) {
        if let Some(item) = item {
            self.paced = Some((item, now));
        }
    }

    /// The answer whose words were let into view a moment ago: for as long as the move of its row takes, it is part of the end, though other rows came after it.
    fn paced_item(&self, now: Instant) -> Option<usize> {
        let (item, when) = self.paced.as_ref()?;
        (now.saturating_duration_since(*when) < PACED_FOR).then_some(*item)
    }

    /// The list grew by the rows `rows` (none where no row of it came: see `parts_that_came`): they are the next parts of an answer that was already in
    /// parts, which come by the glide, and not the first part of an answer that is cut for the first time, whose earlier part gets shorter by what it hands
    /// on (that is no row that came).
    pub fn grew(&mut self, rows: std::ops::Range<usize>, now: Instant) {
        // A run whose time is gone is a part that is where it is.
        self.part.retain(|(_, when)| now.saturating_duration_since(*when) < ARRIVED);
        if rows.is_empty() {
            self.part.clear();
        } else if self.part.last().is_some_and(|(last, _)| last.end == rows.start) {
            self.part.push((rows, now));
        } else {
            self.part = vec![(rows, now)];
        }
    }

    /// The list row where the parts of an answer that came a moment ago begin, when they lead up to the list row `end` (where the rows that follow them
    /// begin): the parts that came in one frame glide together, and so do those that came in the frames just before, while each has its time.
    fn part_before(&self, end: usize, now: Instant) -> Option<usize> {
        if self.part.last()?.0.end != end {
            return None;
        }
        self.part.iter().find(|(parts, when)| !parts.is_empty() && now.saturating_duration_since(*when) < ARRIVED).map(|(parts, _)| parts.start)
    }

    /// Whether the list row `at` came a moment ago as a part of an answer.
    fn came(&self, at: usize, now: Instant) -> bool {
        self.part.iter().any(|(parts, when)| parts.contains(&at) && now.saturating_duration_since(*when) < ARRIVED)
    }

    /// Whether the list row `at` is the first of a run of parts that came together: the answer above it gave up the room of its copy line when they came, once.
    fn begins_run(&self, at: usize, now: Instant) -> bool {
        self.part.iter().any(|(parts, when)| parts.start == at && now.saturating_duration_since(*when) < ARRIVED)
    }

    /// Whether the row above the list row `at` was in a box in the frame before and is in one now: its box goes on from the height it had, and the line of its room that goes
    /// when a part comes goes with the box, little by little, so the part that comes begins at nothing. Where it was not in a box before (the turn was over and the end was the
    /// footer), the row is as tall as it is from its first frame, and the part that comes begins at the room that went.
    fn above_goes_on(&self, at: usize) -> bool {
        at > 0 && self.end.is_some_and(|(_, row)| row < at) && self.was_end.is_some_and(|(_, row)| row < at)
    }
}

/// Where the end of the list begins when parts of an answer came a moment ago, the first of them being the list row `first` and the rows of the answer's item beginning
/// at `from`: at the part that was the last before they came, which has its own box and may be on its way to the height of the words it was given last. A part that is let
/// out of its box while it is on its way goes to its height in one frame, by what is left of the way (131 points in the frame recording of a wall of text).
fn with_the_part_before(first: usize, from: usize) -> usize {
    first.saturating_sub(1).max(from)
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

/// The list rows that came as further parts of an answer that was already cut into rows, when they were put in before the rows that follow it: the turn ended
/// while the last words of the answer were still being let out, so the footer of the turn is a row already and the next block of the answer is laid out above it
/// (`lead` is as in `parts_that_came`). Empty where what changed is not that.
pub(super) fn parts_that_came_before_rows(before: &[RowEntry], after: &[RowEntry], lead: usize) -> std::ops::Range<usize> {
    let same = |a: &RowEntry, b: &RowEntry| a.ix == b.ix && a.part == b.part;
    let front = before.iter().zip(after).take_while(|(a, b)| same(a, b)).count();
    let back = before[front..].iter().rev().zip(after[front..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let came = after.len().saturating_sub(front + back);
    let at = lead + front;
    // Rows were put in the middle and none went, and the rows before them end with an answer that was in parts.
    let Some(answer) = front.checked_sub(1).map(|last| before[last]).filter(|last| last.parts_len > 1) else { return at..at };
    if front + back != before.len() || !after[front..front + came].iter().all(|row| row.ix == answer.ix) {
        return at..at;
    }
    at..at + came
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
            // The parts of an answer that came together in one frame, or in the frames just before, glide together: the end begins at the part before the first of them, which may still be on its way.
            let first = self.glide.part_before(rows.end, widgets::now());
            return Some((item, self.paced_start(item, first.map_or(last, |first| with_the_part_before(first, rows.start).min(last)))));
        }
        if !self.turn_just_ended(log) {
            return None;
        }
        // The end of a turn is its footer and what hangs under it (a checkpoint, a note of the undo): the rows of the end, each in a box of its own, and the glide is theirs from the first of them.
        let first = (0..=item).rev().take_while(|at| log.items.get(*at).is_some_and(|it| kind_of(it) == Kind::End)).last().unwrap_or(item);
        let start = self.list_rows_of(first)?.start;
        // The words of an answer are let out at a pace and go on coming after the work has ended: a block of them that is laid out in the frames of the turn's end comes above the footer, and glides with it from
        // the first of them. It used to come by its whole height in one frame and took every row above it up by as much (59 points in the frame recording of a reply).
        let start = self.glide.part_before(start, widgets::now()).map_or(start, |part| part.saturating_sub(1).min(start));
        Some((first, self.paced_start(first, start)))
    }

    /// Where the end begins when the answer whose words are being let into view stands above the item `item`, which begins it: at the last row of that answer. Its
    /// words come at a pace and go on coming after a call has begun or the turn has ended, so its row grows with rows below it, and that growth is a move of the end
    /// as the growth of the last row is: the rows above it rise over a moment with it and do not jump by a line in one frame (42 points in the frame recording of a
    /// sentence and the call that follows it). The rows below it come with no room of their own then (`tail`: the answer's box lets its own go).
    fn paced_start(&self, item: usize, start: usize) -> usize {
        let now = widgets::now();
        self.glide
            .paced_item(now)
            .filter(|answer| *answer < item)
            .and_then(|answer| self.list_rows_of(answer))
            .and_then(|rows| {
                let last = rows.end.checked_sub(1)?;
                // The parts of that answer that came a moment ago and lead up to its last row are on their way too.
                Some(self.glide.part_before(rows.end, now).map_or(last, |first| with_the_part_before(first, rows.start).min(last)))
            })
            .map_or(start, |first| first.min(start))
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
        whole || self.glide.came(at, widgets::now())
    }

    /// Sets what is the end of the list in this frame (see `follows_end`).
    pub(super) fn find_end(&mut self, cx: &App) {
        self.glide.was_end = self.glide.end;
        self.glide.end = self.follows_end(cx);
        // Each row above the last of the end is in a box that cuts it off at the bottom, so that it is not drawn over the row under it while it opens: the blocks of an answer that came in one frame, and
        // the blocks that came above the footer of a turn that is over. The footer and the rows that hang under it are not cut off.
        let working = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some());
        self.glide.clip_before = match self.glide.end {
            Some(_) if working => last_drawn(&self.slots).and_then(|item| self.list_rows_of(item)).map_or(0, |rows| rows.end.saturating_sub(1)),
            Some((item, row)) => self.list_rows_of(item).map_or(0, |rows| if row < rows.start { rows.start } else { 0 }),
            None => 0,
        };
    }
}

/// The row at the list row `at`, held in a box that glides when it is the end of the list (`State::end`). The row is given with what hangs
/// under it, the live line where it is the last (`live_line::hang`): that overflows the box with the row and goes up with it.
pub(super) fn tail(row: AnyElement, entry: RowEntry, at: usize, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (end, came, room, clip) = view
        .read_with(cx, |this, _| {
            let came = this.came_to_end(entry, at);
            // The room that the row above gave up when this one came: an answer keeps the room of its copy line whether a row follows it or not, so a row that comes after an answer takes no
            // room from it. The part of an answer above a part that came is the one that gives its room up: the last part carries the copy line and the part that comes makes it the part
            // before the last, so its line goes in the frame the new part is laid out in. The box of the part starts at that room, and the rows above stay where they were instead of going down
            // by it and up again as the box eases. Only the first row of the end has it: the room went once, and the rows of the end that follow it (a footer's checkpoint) have none of their own.
            // The end of the list begins at the part before the parts that came, so it is the first of the parts that came together, and not the first row of the end, that has the room of a part.
            let first = if came && entry.parts_len > 1 {
                this.glide.begins_run(at, widgets::now()) && !this.glide.above_goes_on(at)
            } else {
                this.glide.end.is_none_or(|(_, row)| row >= at)
            };
            let room = room_at_start(came, entry.part, first);
            (this.glide.end.is_some_and(|(_, row)| row <= at), came, room, at < this.glide.clip_before)
        })
        .unwrap_or((false, false, 0.0, false));
    wrap(row, entry, came, room, end, clip)
}

/// How tall the box of a row that came is in its first frame: the room that the row above gave up (`tail`). `first` is that this is the first row of the end, or the first of the parts that came
/// together. A row that comes after an answer takes no room from it, while the agent works or when the turn is over: the answer keeps the room of its copy line, and the footer of a turn that
/// is over has none to take either (the line of the answer above it did not go, it is the line of a finished answer, `closes_last`, taller by a few points than the one it kept while the agent
/// wrote). A part of an answer takes the copy line from the part before it whether the agent works or the turn is over: the last words of an answer are let into view at a pace and go on coming
/// after the footer is there, and a part that began then started at nothing while the part before it lost its line in the same frame, so every row over them went down by the line and up
/// again as the part rose (a dip of 20 points in the frame record of a long answer's end).
fn room_at_start(came: bool, part: usize, first: bool) -> f32 {
    match (came, part) {
        (false, _) => 0.0,
        (true, _) if !first => 0.0,
        (true, 0) => 0.0,
        (true, _) => STRIP,
    }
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
    fn the_line_of_the_last_answer_stays_at_its_edge_when_a_note_comes_and_the_list_that_follows_its_end_takes_nothing_off_what_is_new(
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
            // the frame in which the note comes. That frame takes it up by all that is new, the note and the step above it, and no frame after it moves it again.
            // Mended to the new fact again: the room of the line under the answer (`STRIP_HANG`) stays where it is whether a row follows or not, so nothing is
            // taken out of what the new row asks, and the room above a note that comes under an answer is a step, not a `NOTE` (`list_slots::mark_strips_over`).
            let first = tops[0].1;
            let note = box_of("chat-note-48");
            let new = STEP + note.3;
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
        assert_eq!(state.part, vec![(9..10, start)]);
        state.grew(10..10, after(start, 20));
        assert!(state.part.is_empty(), "where the earlier part gets shorter by what it hands on, no row came");
    }

    #[test]
    fn parts_that_came_a_few_frames_apart_are_in_their_boxes_together_until_each_has_had_its_time() {
        let start = Instant::now();
        let mut state = State::default();
        // A wall of text: a block of the answer came, and two more in the frame after it, while the first is still on its way to its height.
        state.grew(5..6, start);
        state.grew(6..8, after(start, 30));
        assert_eq!(state.part_before(8, after(start, 40)), Some(5), "the part that came a frame before is not let out of its box when the next ones come");
        assert!(state.came(5, after(start, 40)) && state.came(6, after(start, 40)) && state.came(7, after(start, 40)), "all three came");
        assert!(state.begins_run(5, after(start, 40)) && state.begins_run(6, after(start, 40)), "each frame's rows are a run, and the first of each has the room of the part before it");
        assert!(!state.begins_run(7, after(start, 40)), "the second of two blocks that came together has none");
        // The first has had its time, the two that came after it have not.
        assert_eq!(state.part_before(8, after(start, 310)), Some(6));
        assert!(!state.came(5, after(start, 310)) && state.came(6, after(start, 310)));
        assert_eq!(state.part_before(8, after(start, 335)), None, "all of them are where they are");
        // A row that does not follow the parts that came begins them again.
        state.grew(5..6, after(start, 400));
        state.grew(9..10, after(start, 420));
        assert_eq!(state.part_before(10, after(start, 430)), Some(9));
        assert_eq!(state.part_before(6, after(start, 430)), None, "the end of the earlier run leads to nothing now");
        assert!(!state.came(5, after(start, 430)));
        // Rows that are not parts of the answer, or are not added, end the run.
        state.grew(10..10, after(start, 440));
        assert_eq!(state.part_before(10, after(start, 450)), None);
    }

    #[test]
    fn a_part_that_comes_begins_at_nothing_where_the_part_before_it_goes_on_in_its_box_and_at_the_room_that_went_where_it_does_not() {
        let mut state = State { end: Some((6, 8)), was_end: Some((6, 8)), ..State::default() };
        assert!(state.above_goes_on(9), "the row above was in a box in the frame before and is in one now: the line it gives up goes with its box, little by little");
        state.was_end = Some((6, 9));
        assert!(!state.above_goes_on(9), "the row above was not in a box before (the end was the footer): it is as tall as it is from its first frame");
        state.was_end = None;
        assert!(!state.above_goes_on(9), "nothing was in a box");
        state.end = Some((6, 9));
        state.was_end = Some((6, 8));
        assert!(!state.above_goes_on(9), "the row above is let out of its box now");
        assert!(!state.above_goes_on(0), "there is no row above the first");
    }

    #[test]
    fn the_end_of_the_list_begins_at_the_part_before_the_parts_that_came_and_not_before_the_answer() {
        assert_eq!(with_the_part_before(7, 3), 6, "the last part before them, which may be on its way to the height of its last words");
        assert_eq!(with_the_part_before(3, 3), 3, "the first row of the answer is the first there is: the row before it is another item's");
        assert_eq!(with_the_part_before(0, 0), 0);
    }

    #[test]
    fn rows_put_in_before_the_footer_are_parts_of_the_answer_that_came_and_nothing_else_is() {
        let row = |ix, part, parts_len| RowEntry { ix, part, parts_len, sig: 0 };
        // A question, an answer in three parts and the footer of its turn (the list has two rows before these: the lead).
        let before = [row(0, 0, 1), row(1, 0, 3), row(1, 1, 3), row(1, 2, 3), row(2, 0, 1)];
        // The last words of the answer were let out after the turn ended: the block is laid out above the footer, and the block before it is no longer the last.
        let one = [row(0, 0, 1), row(1, 0, 4), row(1, 1, 4), row(1, 2, 4), row(1, 3, 4), row(2, 0, 1)];
        assert_eq!(parts_that_came_before_rows(&before, &one, 2), 6..7, "one more block of the answer, above the footer");
        let two = [row(0, 0, 1), row(1, 0, 5), row(1, 1, 5), row(1, 2, 5), row(1, 3, 5), row(1, 4, 5), row(2, 0, 1)];
        assert_eq!(parts_that_came_before_rows(&before, &two, 2), 6..8, "two blocks that came in one frame");
        let other = [row(0, 0, 1), row(1, 0, 3), row(1, 1, 3), row(1, 2, 3), row(3, 0, 1), row(2, 0, 1)];
        assert!(parts_that_came_before_rows(&before, &other, 2).is_empty(), "a row of another item is no part of the answer");
        assert!(parts_that_came_before_rows(&before, &before, 2).is_empty(), "nothing was put in");
        let gone = [row(0, 0, 1), row(1, 0, 2), row(1, 1, 2), row(2, 0, 1)];
        assert!(parts_that_came_before_rows(&before, &gone, 2).is_empty(), "rows that went are no rows that came");
        // The first cut of an answer: the one row of it becomes two, and the first of them is the row that was there.
        let whole = [row(0, 0, 1), row(1, 0, 1), row(2, 0, 1)];
        let cut = [row(0, 0, 1), row(1, 0, 2), row(1, 1, 2), row(2, 0, 1)];
        assert!(parts_that_came_before_rows(&whole, &cut, 0).is_empty(), "the first cut of an answer is no row that came");
    }

    #[test]
    fn the_end_of_a_turn_begins_at_the_parts_that_came_up_to_its_footer_and_at_nothing_else() {
        let start = Instant::now();
        let mut state = State::default();
        state.grew(5..6, start);
        assert_eq!(state.part_before(6, after(start, 50)), Some(5), "a part that came right before the footer glides with it");
        assert_eq!(state.part_before(7, after(start, 50)), None, "rows between the part and the footer are not what the part leads to");
        assert_eq!(state.part_before(6, start + ARRIVED), None, "a part that came a while ago is where it is");
        state.grew(5..5, after(start, 60));
        assert_eq!(state.part_before(6, after(start, 70)), None, "no part came");
    }

    #[test]
    fn the_answer_whose_words_are_let_into_view_is_part_of_the_end_for_a_moment_after_it_was_last_looked_at() {
        let start = Instant::now();
        let mut state = State::default();
        assert_eq!(state.paced_item(start), None, "no answer was looked at");
        state.pace_looked(Some(7), start);
        assert_eq!(state.paced_item(after(start, 50)), Some(7), "it is looked at while its words are let out, and a call that came after it is below it");
        assert_eq!(state.paced_item(start + PACED_FOR), None, "a moment after the last look it is a row like the others");
        state.pace_looked(None, after(start, 400));
        assert_eq!(state.paced_item(after(start, 410)), None, "a look at no pace keeps no answer in the end");
        state.pace_looked(Some(9), after(start, 500));
        assert_eq!(state.paced_item(after(start, 520)), Some(9), "the answer that is paced now is the one");
    }

    #[test]
    fn a_part_that_comes_after_the_turn_has_ended_starts_at_the_line_that_the_part_before_it_gave_up_and_a_footer_starts_at_nothing() {
        assert_eq!(room_at_start(true, 3, true), STRIP, "a part that comes takes the copy line from the part before it, while the agent works and in the frames after the footer too, as the last words are let into view");
        // Mended to the new fact: an answer keeps the room of its copy line whether a row follows it or not, so a row that comes after an answer, the footer of a turn that is over too, takes none from it.
        assert_eq!(room_at_start(true, 0, true), 0.0, "a row that comes after an answer has none: the line of the answer above it stays");
        assert_eq!(room_at_start(true, 3, false), 0.0, "the room went once: the rows of the end after the first have none");
        assert_eq!(room_at_start(false, 3, true), 0.0, "a row that did not come has none");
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
            // MENDED with the box that a part keeps while it is on its way: the end begins at the part before the two that came, which may be on its way to the height of its last words.
            assert_eq!(view.read(cx).glide.end, Some((6, rows.end - 3)), "the end is the part before the two rows that came, and all three are in boxes");
            assert_eq!(view.read(cx).glide.clip_before, rows.end - 1, "the first of them is cut off at its box and the last is not");
            frame(&view, start, 100, window, cx);
            STEPPED.with(|stepped| stepped.set(None));
        })
        .unwrap();
    }
}
