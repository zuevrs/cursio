//! What the chat has taken from Cursor's: the card of the files a turn changed (the bare name of the file; the card itself is `cards::edits_card` on `thread_card::Seat::Turn`), the card that sticks to the top of the conversation with what the user asked and the to-dos docked under it,
//! the pills over the field, what the Thread was given as chips of the card's bar (and the quiet strip under the card), and the menu that comes with a selection of what the agent said.
//!
//! What is decided (which message sticks, what a changed file is called, what a tally of git says) is a plain
//! function with a test; what is drawn is thin. They live here so that `chat_ui.rs`, which is long enough, only names them.

use super::*;
use crate::chat::{Rows, RowsMark};
use crate::design::{self, Lit, Tone};
use gpui_kit::component::Disableable as _;
use gpui_kit::{Pixels, Point, anchored, deferred, point};
use crate::design::{Form, Shaped};

pub(super) mod tray;
pub(super) use tray::{Buttons, Live, Look, SeenParts, TrayUi, compact_of, is_compacting, parts_of, usage_menu, usage_ring};
// The tests of the doors read the two kinds of button from here; the program takes them from the tray's own file.
#[cfg(test)]
pub(super) use tray::{Compact, Parts};
// The window tests read the ring's colour from here; the program takes it from the tray's own file.
#[cfg(test)]
pub(super) use tray::ring_ink;

#[cfg(test)]
thread_local! {
    /// How many times a bare name was taken out of a path by `dirs_shown`, for a test to count: the work is not done once for each pair of files.
    pub(super) static BARE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many turns the pills counted the changes of (`Pills::walk`), for a test to count: a turn that has ended is counted once, however many rows come after it.
    pub(super) static TURNS_COUNTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What stands before the bare name of each changed file: nothing, unless another changed file has the same name, and then its folder,
/// so that the two can be told apart. (The tip of every row has the whole path.)
pub(super) fn dirs_shown(paths: &[&str]) -> Vec<String> {
    fn bare(path: &str) -> &str {
        #[cfg(test)]
        BARE_CALLS.with(|calls| calls.set(calls.get() + 1));
        crate::os_paths::last_part(path)
    }
    let names: Vec<&str> = paths.iter().map(|path| bare(path)).collect();
    // How many files have each bare name, counted once for all of them: a turn can change thousands of files, and a name compared with every
    // other made this card slow at every frame it was in sight.
    let mut count: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for name in &names {
        *count.entry(name).or_insert(0) += 1;
    }
    paths.iter().zip(&names).map(|(path, name)| if count[*name] > 1 { path[..path.len() - name.len()].to_string() } else { String::new() }).collect()
}

// ---- what the child agents of a turn did -------------------------------------------------------------------------------------

/// How many child agents (the background tasks of the turn) the turn that the footer at `footer` ends started and saw through to their
/// end: the calls that start a child and are done. The turn is the one that `chat::run_of` says (b5053): what lies since the footer before it, a message that the person steered into it
/// being a part of it and no beginning of another; in what was told again from a session (the first `history` items, which have no footers) a message begins a turn. A child that is listed under
/// a call that starts a child itself (the helper that an agent's roster names, a helper's own helper) is the one that call began, as the head `Started 1 agent` counts it, and is not counted twice.
pub(super) fn finished_children(items: &[Item], history: usize, footer: usize) -> usize {
    let end = footer.min(items.len());
    let start = chat::run_of(items, history, end).map_or(0, |run| run.start);
    let turn = &items[start..end];
    let under_a_call = |tool: &chat::Tool| {
        tool.parent.as_deref().is_some_and(|parent| turn.iter().any(|item| matches!(item, Item::Tool(call) if call.id == parent && call.id != tool.id && chat_tools::starts_child(call))))
    };
    turn.iter().filter(|item| matches!(item, Item::Tool(tool) if chat_tools::starts_child(tool) && tool.state == chat::ToolState::Done && !under_a_call(tool))).count()
}

/// What the line under the answer says of them, in the two parts that a line of work has (b4870): the verb and what it was done to, `Monitored` and `background task, 1 complete`, which is how
/// Cursor words the same fact (its `step-group-display`: the completed action `Monitored`, the details `background task` and `, 1 complete`). Nothing when there were none.
pub(super) fn finished_words(count: usize) -> Option<(String, String)> {
    match count {
        0 => None,
        many => Some((tr!("Monitored").to_string(), tr_n!(many, "background task, {n} complete", "background tasks, {n} complete"))),
    }
}

/// The line under the answer of a turn that had background tasks and saw them through: the size, the height and the two greys of a line of work (`rows::line_inks`, the verb and what it was done to),
/// with no mark of its own.
pub(super) fn finished_line(ix: usize, (action, details): (String, String), theme: Theme) -> AnyElement {
    let inks = rows::line_inks(theme);
    named(
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(S1))
            .h(px(rich::TOOL_LINE))
            .text_size(px(THREAD_ROW))
            .line_height(px(rich::TOOL_LINE))
            .child(div().flex_none().text_color(inks.action).child(SharedString::from(action)))
            .child(div().min_w_0().truncate().text_color(inks.details).child(SharedString::from(details))),
        move || format!("chat-finished-tasks-{ix}"),
    )
    .into_any_element()
}

// ---- the card that sticks to the top of the conversation ---------------------------------------------------------------------

/// What the card says of a message: its words, or how many files went with them where it has no words. A prompt that another agent sent has its mark in front of its words (`control::tagged`),
/// which the row of the Thread leaves off (the head over it says who sent it), so the card leaves it off as well.
pub(super) fn prompt_words(text: &str, files: usize) -> String {
    let words = crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words).trim();
    match (words.is_empty(), files) {
        (false, _) => words.to_string(),
        (true, 0) => String::new(),
        (true, many) => tr_n!(many, "{n} attached file", "{n} attached files"),
    }
}

/// Where the rows of the list were drawn: each row says where it is as it is drawn (`recorded`), and the list says where it puts all the rows that it has measured, in every frame
/// (`complete`). Not every row is laid out in every frame: a frame that only scrolls the list is put together by the engine from what it kept, and a row that it keeps paints nothing and says
/// nothing, so the rows that said where they are are a part of the rows in sight, and another part from one frame to the next. What stands at the top is put where the rows say in the very
/// same frame (`stand::Stand`), and asks nothing of the frame before. What is made in the render pass of what was said the frame before (the strip at the side, the line over the field)
/// asks for one more frame when the first row has moved (`note`) or a card that it stands in for is not where it was taken to be (`card_moved`), and none when not.
#[derive(Default)]
pub(super) struct Spans {
    top: f32,
    /// Where the bottom of the list is: what the end of the conversation is measured against (see `end_of`).
    bottom: f32,
    /// Where its left and its right are, which is the pane that the words of a selection are in: the bar over them is kept inside (`sides`).
    sides: Option<(f32, f32)>,
    first: Option<usize>,
    shown: Option<usize>,
    asked: bool,
    /// Every row that was drawn, as the item it is and the height it reaches from and to, and the rows in sight that the list said where they stand (`complete`).
    rows: Vec<(usize, f32, f32)>,
    /// The rows as the list itself puts them, from the one at its top down to a little under its foot, where it could say (`complete`): the whole of what is at the top and under it, and
    /// nothing of what is over it. Nothing where the list has no place for its rows yet.
    listed: Vec<(usize, f32, f32)>,
    /// The items whose rows were drawn in the frame before the one that is being drawn (`begin` keeps them): the rows that are laid out now are told apart from a row that came by them (`was_drawn`).
    before: Vec<usize>,
    /// The last list row of each item whose final block was drawn on this frame, so `end_of` knows whether the bottom of a split
    /// message is in sight and how tall its last block is.
    ends: Vec<(usize, f32, f32)>,
    /// The card that a line over the field stands in for (its item) and whether it was in sight when the window last decided what that
    /// line says (`watch`): when the list has been drawn and the card is not as it was, one more frame is asked for (`card_moved`).
    card: Option<(usize, bool)>,
    /// The same for the line that ends a turn that was stopped (`watch_line`): the head of the pane says `Stopped` itself only while this
    /// line cannot be seen.
    line: Option<(usize, bool)>,
    /// What `sighted` said of each item that was watched (the newest `LATCHED`): the answer that a card at the edge of the list keeps (`COMES_IN`, `STAYS_IN`).
    latch: Vec<(usize, bool)>,
    /// The item that a search took the list to, which stands at the top edge until the frame that draws it takes it down (`aim_at`).
    aim: Option<usize>,
    /// The item that the reader was reading when rows were built over it (`widen_to`), and how far under the top of the list it stood: the frame that draws it takes the list
    /// back over the rows that came, so that it stands there again (`hold_at`, `take_hold`).
    held: Option<(usize, f32)>,
    /// How many times the list was begun to be drawn: a key between messages that comes before the next frame knows that no frame has shown it where it went.
    frames: u64,
    /// How many items the Thread had when the list was last drawn (`end_of_list`): a card that is a later item was made after that frame, and no frame has drawn it, so where it stands is not known.
    drawn: Option<usize>,
    /// The item of the message whose card stood at the top of the list in the frame that was drawn last (`stand::Stand`), for the tables of the tests that read what a frame did.
    pinned: Option<usize>,
    /// The rows of the list that were drawn in the frame that is being drawn, by their number in the list, and how tall each is (`note_row`): what the list is told when the frame has
    /// drawn them (`take_laid`), so that it knows the heights of rows that it laid out none of.
    laid: Vec<(usize, f32)>,
    /// Where the pointer was last let go over the list (`note_up`).
    up: Option<Point<Pixels>>,
    /// The item that the last press over the list was on, as the rows stood when it was pressed (`note_down`): a drag over words began there, and what it selected is of one message only where it ends in the
    /// same one (`look_at_selection`).
    down: Option<usize>,
}

/// How much of a card that is out of sight must be over the list for it to come into sight: this many points, or all of it where it is lower.
const COMES_IN: f32 = 40.0;

/// How little of a card that is in sight may be over the list for it to stay in sight: a point. The two numbers are far apart on purpose, since a card that stands at the edge of the list must not be
/// in sight in one frame and out of it in the next for a point of the scroll (what stands in for it over the field came and went with it).
const STAYS_IN: f32 = 1.0;

/// How far the list's box may be from the box that the rows were told of, in points, for what the list says of its rows to be read at the same places as theirs.
const BOX_SAME: f32 = 1.5;

/// How many items `Spans` remembers the sight of: the card of the turn, the plan, the line that ends a stopped turn, and a few that were.
const LATCHED: usize = 8;

impl Spans {
    /// The list is about to be drawn: where its top and its bottom are, and nothing of its rows is known yet.
    pub(super) fn begin(&mut self, top: f32, bottom: f32) {
        self.frames += 1;
        self.top = top;
        self.bottom = bottom;
        self.first = None;
        self.asked = false;
        self.before.clear();
        self.before.extend(self.rows.iter().map(|(item, ..)| *item));
        self.rows.clear();
        self.listed.clear();
        self.ends.clear();
        self.laid.clear();
        #[cfg(feature = "offscreen")]
        super::flash_frames::spans_began();
    }

    /// The row `at` of the list was drawn in this frame, and is `height` points tall.
    fn note_row(&mut self, at: usize, height: f32) {
        self.laid.push((at, height));
    }

    /// The rows that were drawn in this frame, to be told to the list: they are given once.
    pub(super) fn take_laid(&mut self) -> Vec<(usize, f32)> {
        std::mem::take(&mut self.laid)
    }

    /// The rows have all said where they are, and the list says where it puts each row that it has measured (`ChatView::told`): a row that the list has and no row said is told here, at
    /// the place that the list keeps for it, and the first row in sight is read from them all. Where a row did say, it is as it said (it was painted there, to the point), and so is the
    /// last item of the list, whose box has the room under it in the list's measure and not in its own. Whether one more frame is wanted, as `note_part` says it, for a first row in sight
    /// that the rows that said did not give.
    ///
    /// `over` are the rows that stand over the list's first row, in the band that its padding leaves at the top of the box (`MessageScrollerState::over`): an engine that keeps what it
    /// painted shows them there in every frame, and a row that it kept says nothing, as any it kept. They are rows in sight like the rest, so that a card that is shown in one frame by the
    /// row that drew it is not out of sight in the next, which kept it. They are told after the first row in sight is read (`first`: the strip over the field that goes by it, the drawer of the
    /// to-dos, does not change with them), and a row that is told in the table by an item already is left as that said it.
    pub(super) fn complete(&mut self, mut listed: Vec<(usize, f32, f32)>, over: &[(usize, f32, f32)], last: Option<usize>) -> bool {
        if listed.is_empty() {
            #[cfg(feature = "offscreen")]
            super::flash_frames::spans_completed(&[], 0, &[], &self.rows);
            return false;
        }
        #[cfg(feature = "offscreen")]
        let before = self.rows.len();
        if let Some(drawn) = last.and_then(|item| self.rows.iter().find(|(at, ..)| *at == item).copied()) {
            if let Some(entry) = listed.iter_mut().find(|(at, ..)| *at == drawn.0) {
                *entry = drawn;
            }
        }
        for &row in &listed {
            if self.rows.iter().all(|(at, ..)| *at != row.0) {
                self.rows.push(row);
            }
        }
        self.rows.sort_by_key(|&(item, ..)| item);
        #[cfg(feature = "offscreen")]
        let added = self.rows.len() - before;
        let first = self.rows.iter().find(|&&(_, _, bottom)| bottom > self.top + 1.0).map(|&(item, ..)| item);
        let told: Vec<(usize, f32, f32)> = over.iter().filter(|row| self.rows.iter().all(|(at, ..)| *at != row.0)).copied().collect();
        if !told.is_empty() {
            self.rows.extend_from_slice(&told);
            self.rows.sort_by_key(|&(item, ..)| item);
        }
        #[cfg(feature = "offscreen")]
        super::flash_frames::spans_completed(&listed, added, &told, &self.rows);
        let wanted = first != self.first && first != self.shown;
        self.first = first;
        self.listed = listed;
        let fire = wanted && !self.asked;
        self.asked |= fire;
        fire
    }

    /// The rows that say where the list stands, from the one at its top: the list's own, where it said (`complete`), and else the rows that were drawn. Where the message that sticks is
    /// chosen from, and where its row and the next message's are read, so that it is a function of where the list is and not of which rows the frame laid out.
    pub(super) fn standing(&self) -> &[(usize, f32, f32)] {
        if self.listed.is_empty() { &self.rows } else { &self.listed }
    }

    /// Whether the row of the item `item` was drawn in the last frame that drew the list, or in the one that is being drawn: a row that was in the box of the list then is no row that came.
    pub(super) fn was_drawn(&self, item: usize) -> bool {
        self.rows.iter().any(|(at, ..)| *at == item) || self.before.contains(&item)
    }

    /// The row `ix` was drawn from `top` to `bottom`. Whether one more frame is wanted: the row is the first that reaches below the top of
    /// the list, and it is not the one that the card on show was made for.
    #[cfg(test)]
    fn note(&mut self, ix: usize, top: f32, bottom: f32) -> bool {
        self.note_part(ix, top, bottom, true)
    }

    fn note_part(&mut self, ix: usize, top: f32, bottom: f32, is_end: bool) -> bool {
        if let Some((_, prev_top, prev_bottom)) = self.rows.last_mut().filter(|(at, ..)| *at == ix) {
            *prev_top = prev_top.min(top);
            *prev_bottom = prev_bottom.max(bottom);
        } else {
            self.rows.push((ix, top, bottom));
        }
        if is_end {
            self.ends.push((ix, top, bottom));
        }
        let mut wanted = false;
        if self.first.is_none() && bottom > self.top + 1.0 {
            self.first = Some(ix);
            if self.first != self.shown {
                wanted = true;
            }
        }
        let fire = wanted && !self.asked;
        self.asked |= fire;
        fire
    }

    /// Whether the card of the item `ix` is in sight, as the last frame drew the list, when it was out of sight before: `COMES_IN` points of it, or all of it where it is lower, are over the
    /// list. A row that was not drawn at all is further away than the rows that are built round the screen reach.
    #[cfg(test)]
    fn in_sight(&self, ix: usize) -> bool {
        self.sight_of(ix, false)
    }

    /// The same, for a card that was in sight before when `was`: it stays in sight while `STAYS_IN` points of it, or all of it where it is lower, are over the list.
    fn sight_of(&self, ix: usize, was: bool) -> bool {
        let least = if was { STAYS_IN } else { COMES_IN };
        self.rows.iter().any(|(at, top, bottom)| {
            let over = bottom.min(self.bottom) - top.max(self.top);
            *at == ix && over > 0.0 && over >= least.min(bottom - top)
        })
    }

    /// What the window last took the item `ix` to be: in sight, or not (`watch`, `watch_line`). An item that was never watched was out of sight.
    fn was_sighted(&self, ix: usize) -> bool {
        self.latch.iter().find(|(at, _)| *at == ix).is_some_and(|(_, seen)| *seen)
    }

    /// The window took the item `ix` to be in sight, or not, and keeps what it took (the newest `LATCHED`).
    fn take(&mut self, ix: usize, seen: bool) {
        if let Some(entry) = self.latch.iter_mut().find(|(at, _)| *at == ix) {
            entry.1 = seen;
            return;
        }
        if self.latch.len() >= LATCHED {
            self.latch.remove(0);
        }
        self.latch.push((ix, seen));
    }

    /// Whether the item `ix` is in sight, and where nothing was drawn yet that it is: what is not known is taken as seen, so that
    /// something that is said instead of it is not said for a frame that has no rows yet. The card of an item that came after the last frame
    /// is not known either (`drawn`): the commit pill over the field was drawn for one frame at the end of every turn that changed files, in
    /// the frame that made the card and before any frame had drawn it, and went with the next. The frame that draws the card says where it is,
    /// and `card_moved` asks for one more where it is not in sight. A card that was in sight stays in it until none of it is over the list, and one that was out of it comes in at forty points.
    pub(super) fn sighted(&self, ix: usize) -> bool {
        self.rows.is_empty() || self.sight_of(ix, self.was_sighted(ix)) || self.drawn.is_some_and(|items| ix >= items)
    }

    /// The window is deciding what a line over the field says, and it stands in for the card of the item `ix`: whether that card is in
    /// sight, as the last frame drew the list (`sighted`: a line is not shown for what is not known).
    pub(super) fn watch(&mut self, ix: usize) -> bool {
        let seen = self.sighted(ix);
        self.card = Some((ix, seen));
        self.take(ix, seen);
        seen
    }

    /// The head of the pane leaves the word `Stopped` to the line that ends the turn at the item `ix` while it is in sight.
    pub(super) fn watch_line(&mut self, ix: usize) {
        let seen = self.sighted(ix);
        self.line = Some((ix, seen));
        self.take(ix, seen);
    }

    /// Nothing stands in for a card, and no line is watched, on this frame.
    pub(super) fn unwatch(&mut self) {
        self.card = None;
        self.line = None;
    }

    /// The rows of the list have all said where they are: whether what was watched is in sight otherwise than the window took it to be,
    /// so that one more frame is wanted (once for a frame).
    fn card_moved(&mut self) -> bool {
        let moved = [self.card, self.line].into_iter().flatten().any(|(ix, was)| self.sighted(ix) != was);
        let fire = moved && !self.asked;
        self.asked |= fire;
        fire
    }

    /// How far the end of the conversation is below the bottom of the list, and how high its last row is, as the last frame drew them
    /// (`last` is the last item): `None` when the last row was not drawn, which is when it is further away than the rows that are built
    /// round the screen reach. What is above the bottom is no distance (0).
    pub(super) fn end_of(&self, last: usize) -> Option<(f32, f32)> {
        self.ends.iter().rfind(|(ix, ..)| *ix == last).map(|(_, top, bottom)| ((bottom - self.bottom).max(0.0), bottom - top))
    }

    /// How far the bottom of the last row of the item `last` is below the bottom of the list, as the last frame drew them: the same number as
    /// `end_of`'s first, except that where the room under the row is in view it is less than nothing and says how much of it there is.
    pub(super) fn end_gap(&self, last: usize) -> Option<f32> {
        self.ends.iter().rfind(|(ix, ..)| *ix == last).map(|(_, _, bottom)| bottom - self.bottom)
    }

    /// Where the top of the list is, in the window, as the last frame drew it.
    pub(super) fn top(&self) -> f32 {
        self.top
    }

    /// The stand has put the card of the message `item` at the top of the list in this frame, or none.
    pub(super) fn set_pinned(&mut self, item: Option<usize>) {
        self.pinned = item;
    }

    /// The message whose card stood at the top of the list in the last frame, if one did.
    #[cfg(test)]
    pub(super) fn pinned(&self) -> Option<usize> {
        self.pinned
    }

    /// How high the list was drawn the last time.
    pub(super) fn height(&self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    /// How many frames of the list were begun (`begin`).
    pub(super) fn frames(&self) -> u64 {
        self.frames
    }

    /// Every row that was drawn, as the item it is and the heights it reaches from and to (what the strip at the side finds the message
    /// that is read from: `history_rail`).
    pub(super) fn rows(&self) -> &[(usize, f32, f32)] {
        &self.rows
    }

    /// The pointer was let go over the list at `at`: where a selection that the keyboard makes puts its bar (`ChatView::select_by_key`).
    pub(super) fn note_up(&mut self, at: Point<Pixels>) {
        self.up = Some(at);
    }

    /// Where the pointer was last let go over the list, if it was.
    pub(super) fn last_up(&self) -> Option<Point<Pixels>> {
        self.up
    }

    /// The pointer was pressed over the list at `at`: the item whose row it is on, as the rows stand now, is where a drag begins.
    pub(super) fn note_down(&mut self, at: Point<Pixels>) {
        self.down = self.row_at(f32::from(at.y));
    }

    /// The item that the last press was on, once: a selection that the keyboard makes comes after no press of its own, and finds none.
    pub(super) fn take_down(&mut self) -> Option<usize> {
        self.down.take()
    }

    /// Where the left and the right of the list were drawn the last time, in the window's points: none before it has been drawn.
    pub(super) fn sides(&self) -> Option<(f32, f32)> {
        self.sides
    }

    /// Where the bottom right corner of the list was drawn the last time, in the window's points: what a small bar that floats over the end of the list stands against. None before the list has
    /// been drawn.
    pub(super) fn corner(&self) -> Option<(f32, f32)> {
        self.sides.filter(|_| self.bottom > self.top).map(|(_, right)| (right, self.bottom))
    }

    /// How far down the rows that were drawn of the item `ix` the height `y` of the window is, from 0 to 1: none where none of its rows was drawn or they have no height. It is a guess for an item that is
    /// only partly in sight, and only a tie-break for what is read from it (`read_aloud::chosen`).
    pub(super) fn fraction_of(&self, ix: usize, y: f32) -> Option<f32> {
        let (top, bottom) = self.rows.iter().filter(|(at, ..)| *at == ix).fold(None, |span: Option<(f32, f32)>, (_, top, bottom)| {
            Some(span.map_or((*top, *bottom), |(from, to)| (from.min(*top), to.max(*bottom))))
        })?;
        (bottom - top > 1.0).then(|| ((y - top) / (bottom - top)).clamp(0.0, 1.0))
    }

    /// The item whose row was drawn over this height of the window, as the last frame drew the list.
    pub(super) fn row_at(&self, y: f32) -> Option<usize> {
        self.rows.iter().find(|(_, top, bottom)| *top <= y && y < *bottom).map(|(ix, ..)| *ix)
    }

    /// Where the row of the item `ix` was drawn the last time: from what height to what height.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn span_of(&self, ix: usize) -> Option<(f32, f32)> {
        self.rows.iter().find(|(at, ..)| *at == ix).map(|(_, top, bottom)| (*top, *bottom))
    }

    /// Whether the row of the item `ix` was drawn the last time: a row that the list has scrolled away from by more than its overdraw is not.
    pub(super) fn shows(&self, ix: usize) -> bool {
        self.rows.iter().any(|(at, ..)| *at == ix)
    }

    /// The first row in sight, as the last frame drew the list, and nothing else done: what `first_shown` says, for what only wants to know.
    pub(super) fn first_in_sight(&self) -> Option<usize> {
        self.first
    }

    /// The first row in sight, as the last frame drew the list; what is made of it in this frame's render pass is the one on show.
    pub(super) fn first_shown(&mut self) -> Option<usize> {
        self.shown = self.first;
        self.first
    }
}

pub(super) type Seen = std::rc::Rc<std::cell::RefCell<Spans>>;

/// A mark at the corner of the list, with nothing to see, that says where its top is before its rows are drawn (and where its sides are).
pub(super) fn top_of_list(seen: &Seen) -> AnyElement {
    let seen = seen.clone();
    gpui_kit::canvas(
        move |bounds, _, _| {
            let mut spans = seen.borrow_mut();
            spans.begin(f32::from(bounds.top()), f32::from(bounds.bottom()));
            spans.sides = Some((f32::from(bounds.left()), f32::from(bounds.right())));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
    .into_any_element()
}

/// A mark after the rows of the list, with nothing to see: when it is reached every row has said where it is, so it is where one more
/// frame is asked for when a card that a line over the field stands in for has come into sight or gone out of it (`Spans::watch`).
pub(super) fn end_of_list(seen: &Seen, view: &WeakEntity<ChatView>) -> AnyElement {
    let (seen, view) = (seen.clone(), view.clone());
    let painted = view.clone();
    gpui_kit::canvas(
        move |_, _, cx| {
            // A row that was not drawn in the frame has no say any more: the list was not where the search took it.
            seen.borrow_mut().aim = None;
            seen.borrow_mut().held = None;
            // Every item that the Thread has now was there for this frame to draw: a card that is made after it is new to the next (`Spans::sighted`).
            let items = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.items.len())).ok().flatten();
            seen.borrow_mut().drawn = items;
            // The rows that the engine kept as they were painted said nothing of where they are: the list says it of all of them.
            let laid = seen.borrow_mut().take_laid();
            let (listed, over, last) = view
                .read_with(cx, |this, cx| {
                    this.list.read(cx).drew(laid);
                    let (listed, over) = this.told(cx);
                    (listed, over, this.rows.last().map(|entry| entry.ix))
                })
                .unwrap_or_default();
            let first_moved = seen.borrow_mut().complete(listed, &over, last);
            if seen.borrow_mut().card_moved() || first_moved {
                let view = view.clone();
                cx.defer(move |cx| {
                    view.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        },
        // The frame that is painted tells the record of what stands over the Thread whether the card at the end of the answer was drawn in it.
        move |_, _, _, cx| {
            painted
                .read_with(cx, |this, cx| {
                    let on = this.pills.card().is_some_and(|card| this.spans.borrow().shows(card));
                    this.watch_pin(super::pin_flips::Element::End, on.then_some(0), 0.0, cx);
                })
                .ok();
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

/// A row of the list that says where it is drawn, and asks for one more frame when it is the first in sight and the card is not made of it.
pub(super) fn recorded(row: AnyElement, ix: usize, at: usize, seen: &Seen, view: &WeakEntity<ChatView>) -> AnyElement {
    recorded_part(row, ix, at, true, seen, view)
}

/// The same for a row that is a part of the item `ix`: `at` is the row's number in the list, which the list is told the height of (`take_laid`).
pub(super) fn recorded_part(row: AnyElement, ix: usize, at: usize, is_end: bool, seen: &Seen, view: &WeakEntity<ChatView>) -> AnyElement {
    let (seen, view) = (seen.clone(), view.clone());
    div()
        .relative()
        .w_full()
        .child(row)
        .child(
            gpui_kit::canvas(
                move |bounds, window, cx| {
                    // A search took the list to this row (`ChatView::show_hit`): the list is asked to put the row a third of the way down. It
                    // does it at once and lays itself out again, and this pass, which it throws away, says nothing of where the rows are.
                    let up = seen.borrow_mut().take_aim(ix, f32::from(bounds.top()));
                    if let Some(up) = up {
                        window.request_autoscroll(gpui_kit::Bounds::from_corners(point(bounds.left(), bounds.top() - gpui_kit::px(up)), bounds.bottom_right()));
                        return;
                    }
                    // Rows were built over the row that was read (`ChatView::widen_to`) and the list stands on it: the rows over it were measured in this pass (the list measures what is over
                    // its top, as far as its overdraw), so the list is taken back over them by the room that the row stood under the top, and the row stands where it stood.
                    if let Some(back) = seen.borrow_mut().take_hold(ix, f32::from(bounds.top())) {
                        let view = view.clone();
                        cx.defer(move |cx| {
                            view.update(cx, |this, cx| this.list.update(cx, |list, cx| list.nudge(-back, cx))).ok();
                        });
                    }
                    seen.borrow_mut().note_row(at, f32::from(bounds.size.height));
                    if seen.borrow_mut().note_part(ix, f32::from(bounds.top()), f32::from(bounds.bottom()), is_end) {
                        let view = view.clone();
                        cx.defer(move |cx| {
                            view.update(cx, |this, cx| {
                                if this.from > 0 && ix <= this.from + 4 && this.list.read(cx).is_scrolled_up() {
                                    let len = this.terminal.read(cx).chat().map_or(0, |log| log.items.len());
                                    let to = chat_msgs::window(len, this.from, chat_msgs::STEP).start;
                                    this.widen_to(to, cx);
                                } else {
                                    cx.notify();
                                }
                            })
                            .ok();
                        });
                    }
                },
                |_, _, _, _| {},
            )
            // At the corner of the row. An absolute child with no inset stands where it would have stood in the flow, which is under the row,
            // and every row was recorded one row's height too low (`row_at` could not find the one line of his message).
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .into_any_element()
}

impl ChatView {
    /// Where the list puts each item that it has measured, from the row at the top of its box down to a little under its foot: the item and from what height to what height its rows reach
    /// in the window, each item once and in the order of the list (`MessageScrollerState::places`; a long answer is several rows of the list). Beside it, the items of the rows that stand
    /// over its first row in the band that its padding leaves at the top of the box (`MessageScrollerState::over`), in the same places, from the row nearest the top of the list down.
    /// Nothing of either where the list's box is not the one that the rows were told of (`top_of_list`): then what the list says is of another place than the one that the rows are read at.
    pub(super) fn told(&self, cx: &App) -> (Vec<(usize, f32, f32)>, Vec<(usize, f32, f32)>) {
        let state = self.list.read(cx);
        let (head, foot, places) = state.places();
        let (top, height) = {
            let spans = self.spans.borrow();
            (spans.top(), spans.height())
        };
        #[cfg(feature = "offscreen")]
        super::flash_frames::spans_box(head - top, (foot - head) - height);
        if (head - top).abs() > BOX_SAME || ((foot - head) - height).abs() > BOX_SAME {
            return (Vec::new(), Vec::new());
        }
        (self.items_of(places), self.items_of(state.over()))
    }

    /// The items of rows of the list, each item once where its rows follow one another, from the first top to the last bottom of them.
    fn items_of(&self, rows: Vec<(usize, f32, f32)>) -> Vec<(usize, f32, f32)> {
        let built = self.from;
        let lead = usize::from(built > 0);
        let mut items: Vec<(usize, f32, f32)> = Vec::new();
        for (row, top, bottom) in rows {
            let Some(at) = row.checked_sub(lead) else { continue };
            let Some(item) = self.rows.get(at).map(|entry| entry.ix).or_else(|| chat_msgs::item_at(row, built)) else { continue };
            match items.last_mut().filter(|(last, ..)| *last == item) {
                Some(last) => {
                    last.1 = last.1.min(top);
                    last.2 = last.2.max(bottom);
                }
                None => items.push((item, top, bottom)),
            }
        }
        items
    }

    /// The card that sticks to the top of the conversation while the answer to the message of the user at `at` is read: what was asked (`words`), in the box and at the size of the message where it
    /// stands (`rows::user_row`), at most two lines of it (`user_box::PINNED_LINES`) and a quiet `more` that opens the rest in the card, and a way back to before it (`chat-sticky-revert`, which is
    /// what the arrow on the message does). One calm surface: the rows that pass under it are hidden by its foot (`Trimmed`, and the ground of a solid pane), never faded, and no gradient is laid
    /// over its words. Whether it stands, and where, is not its business: the stand makes it in the frame that has drawn the rows and puts it by them (`stand::Stand`). `card_width` is how wide
    /// the column is, in points of the design.
    pub(super) fn pinned_card(&mut self, at: usize, words: &str, card_width: f32, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        // What is shown of the words is cut at the card's own lines before it is laid out (`user_box::pinned`): `line_clamp` counts only the lines that a wrap makes and never the lines that
        // a `\n` ends, so a message of forty short lines had no wrap to count and was a card of forty lines (b562). The words are as wide as the column of the Thread less the card's padding and the
        // room of the arrow at its right, which is what `more` is counted at.
        let key = sticky_key(at);
        let text_width = card_width - 2.0 * user_box::TEXT_IN - STICKY_CORNER;
        let said = user_box::pinned(words, text_width, self.is_open(&key, false), &|line| wrapped_lines(window, line, text_width - STICKY_SLACK));
        let open = said.more && self.is_open(&key, false);
        // The card of what was said is the box of a message in the flow (`rows::user_row`): the same corner, the same fill, no line round it, the same room at its sides and over and under its
        // words, and the words the same size. The pointer on it lights it as it lights a message that can be edited: a press on it goes to the message.
        let ground = user_box::ground(&theme);
        let pointed = user_box::card_pointed(&theme);
        let view = cx.entity().downgrade();
        let back = view.clone();
        let go = view.clone();
        let flip = view.clone();
        let ways = self.ways_at(at, cx);
        let revert = named(
            div()
                .id("chat-sticky-revert-button")
                .size(px(STRIP))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Press)
                .cursor_pointer()
                .map(|arrow| crate::controls::fade_fill(arrow, pointed))
                .tooltip(widgets::tip(Action::Revert.label(), Action::Revert.about_in(ways.as_ref()), None, theme))
                .on_click(move |_: &ClickEvent, window, cx| {
                    // The arrow lies over the card, which goes to its message on a press: a press on the arrow is the arrow's alone.
                    cx.stop_propagation();
                    back.update(cx, |this, cx| this.begin_revert(at, window, cx)).ok();
                })
                .child(glyph(assets::UNDO, 12.0, dim(theme))),
            || "chat-sticky-revert".to_string(),
        );
        let spoken = div().w_full().pr(px(STICKY_CORNER)).text_size(px(PROSE)).line_height(relative(PROSE_LINE)).text_color(theme.text).whitespace_normal();
        let spoken: AnyElement = if open {
            // Open, the words are as tall as they are up to `PINNED_OPEN_ROOM` and scroll their own lines past that, the wheel the box's first, with no edge laid on them: a line cut through at the
            // foot is what says that they go on.
            let handle = self.nested.handle(STICKY_BOX + at);
            let scroller = div()
                .id(("chat-sticky-open", at))
                .w_full()
                .max_h(px(user_box::PINNED_OPEN_ROOM * PROSE_LINE_DRAWN))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(spoken.child(SharedString::from(said.shown.clone())));
            nested_scroll::listen_with(scroller.into_any_element(), handle, view.clone(), "chat-sticky-open".to_string(), nested_scroll::Wheel::Own)
        } else {
            spoken
                .max_h(px(user_box::PINNED_LINES as f32 * PROSE_LINE_DRAWN))
                .line_clamp(user_box::PINNED_LINES)
                .text_ellipsis()
                .child(SharedString::from(said.shown.clone()))
                .into_any_element()
        };
        // `more` stands at the text edge in the foot of the card, and the arrow at the right end of the same row: a row of its own under the last line (`STICKY_FOOT`), so that the word is not
        // read as one more line of what he said.
        let more_word = said.more.then(|| {
            let stop = self.stop_handle("chat-sticky-more", cx);
            let word = div()
                .id(("chat-sticky-more-word", at))
                .flex_none()
                .h(px(STRIP))
                .px(px(S2))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .cursor_pointer()
                .map(|word| crate::controls::fade_fill_inked(word, design::wash(&theme), theme.text))
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    flip.update(cx, |this, cx| this.toggle_sticky_more(at, cx)).ok();
                })
                .child(tr!(if open { chat_states::words::LESS } else { chat_states::words::MORE }));
            named(crate::controls::key_stop(word, &stop, "chat-sticky-more", &theme), || "chat-sticky-more".to_string())
        });
        let card = div()
            .id("chat-sticky-prompt-card")
            .relative()
            .w_full()
            .min_w_0()
            .shaped(Form::Card)
            .bg(ground)
            .px(px(user_box::TEXT_IN))
            .pt(px(S2))
            .pb(px(if said.more { STICKY_FOOT } else { S2 }))
            // A press on the card takes the list to the message it shows (the way the rows of the strip do). It is the card's own: no selection starts in the row that
            // is under the card and no message there opens for editing, and the keyboard stays where it was (in the field it would be the field's own keys that come
            // next, and the person who went on with the keys between messages would find them gone).
            .cursor_pointer()
            .hover(move |style| style.bg(pointed))
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_: &ClickEvent, _, cx| {
                go.update(cx, |this, cx| this.go_to_message(at, cx)).ok();
            })
            .child(spoken)
            .map(|card| match more_word {
                Some(word) => card.child(div().absolute().left(px(user_box::TEXT_IN - S2)).right(px(CORNER_RIGHT)).bottom(px(0.0)).h(px(STRIP)).flex().items_center().justify_between().child(word).child(revert)),
                // With no foot the arrow stands at the end of the last line, as the corner of a message does.
                None => card.child(div().absolute().right(px(CORNER_RIGHT)).bottom(px(CORNER_BOTTOM)).child(revert)),
            });
        named(card, || "chat-sticky-prompt".to_string()).into_any_element()
    }

    /// `more` of the pinned card of the message at `at` was pressed: the card opens to the rest of the words, or is shut to its two lines again and its words go back to their first line.
    fn toggle_sticky_more(&mut self, at: usize, cx: &mut Context<Self>) {
        let key = sticky_key(at);
        if !self.flipped.remove(&key) {
            self.flipped.insert(key);
        } else {
            self.nested.rest(STICKY_BOX + at);
        }
        cx.notify();
    }
}

// ---- what the card stands on, where the pane is see-through -----------------------------------------------------------------------

/// Where the foot of the stand (the air over the card that sticks, the card, and the drawer of to-dos under it) was laid out in this frame: the stand says it as it is put (`stand::Stand`),
/// which every row has been before the first of them is painted, so the rows read where the foot is now and not where it was a frame ago. It is made for each frame, so a frame that has
/// no stand leaves it none.
pub(super) type Foot = std::rc::Rc<std::cell::Cell<Option<Pixels>>>;

/// What of the list is painted. The stand stands on the pane's own ground where the pane is solid: the list scrolls under all of it and nothing of the answer shows in the air
/// over the card. Where the pane is see-through (`Theme::pane_is_see_through`: the glass lets the desktop through, and a card that is a part of itself, as in every plain look,
/// lets the window under it through) no ground can be painted, a solid fill shows as a square at the corners of the card and in the air round it, so what must not show is cut away
/// and not covered: the rows from the foot of the stand up (`stand`, in the window's own measure, none while nothing sticks), and the `rise` points over the foot of the list where
/// the way back to the latest stands on clear ground. `shown` is the list's own box. Only what is painted changes: every row is laid out where it was.
///
/// The box never turns over: where the stand reaches lower than the ground begins, nothing of the list is left.
pub(super) fn shown_rows(shown: gpui_kit::Bounds<Pixels>, stand: Option<Pixels>, rise: Pixels) -> gpui_kit::Bounds<Pixels> {
    let bottom = if rise > px(0.0) { (shown.bottom() - rise).max(shown.top()) } else { shown.bottom() };
    let top = match stand {
        Some(foot) if foot > shown.top() => foot.min(bottom),
        _ => shown.top(),
    };
    gpui_kit::Bounds::from_corners(point(shown.left(), top), point(shown.right(), bottom))
}

/// The list, painted inside `shown_rows`: one cut for the whole list, made where the list is painted, and none in any of its rows. A cut that a row makes for itself is made in the
/// frame that paints that row. Where the window keeps the rows of a long list as they were painted and only moves them in the frames that scroll (the GPUI Fast renderer holds
/// them in a layer that reaches a long way past the pane), such a cut is not at the pane's edge at all: a row painted into the layer is cut at the layer's own far edge, and a
/// cut that was made at the edge goes on with the row when the row is moved. The paint of the list itself is where its frame meets the window, and the mask there is the pane's
/// whatever the renderer does with the rows, so the way back and the card that sticks have the same edge in every frame.
pub(super) fn trimmed(list: AnyElement, stand: &Foot, rise: &std::rc::Rc<std::cell::Cell<f32>>) -> AnyElement {
    Trimmed { list, stand: stand.clone(), rise: rise.clone() }.into_any_element()
}

struct Trimmed {
    list: AnyElement,
    stand: Foot,
    rise: std::rc::Rc<std::cell::Cell<f32>>,
}

impl IntoElement for Trimmed {
    type Element = Trimmed;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl gpui_kit::Element for Trimmed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui_kit::LayoutId, ()) {
        (self.list.request_layout(window, cx), ())
    }

    fn prepaint(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, _bounds: gpui_kit::Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.list.prepaint(window, cx);
    }

    fn paint(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, bounds: gpui_kit::Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        // The list's own box where it can be seen: the box of this element is the list's, and what is outside the mask is not seen whatever it is cut to.
        let shown = bounds.intersect(&window.content_mask().bounds);
        let kept = shown_rows(shown, self.stand.get(), px(self.rise.get()));
        if kept == shown {
            self.list.paint(window, cx);
        } else {
            window.with_content_mask(Some(gpui_kit::ContentMask { bounds: kept }), |window| self.list.paint(window, cx));
        }
    }
}

/// How many lines of the card a line of his words takes in `width` points, as the window's own face lays it out (`shape_text` wraps as the card's text does, and keeps what it laid out from one
/// frame to the next): the count that `more` goes by, so that the card has its `more` where it cuts the words and never where it does not. Where the face cannot lay the line out, the estimate of
/// the words and the width stands (`user_box::pinned_estimate`).
fn wrapped_lines(window: &Window, line: &str, width: f32) -> usize {
    let width = if width.is_finite() { width.max(1.0) } else { 1.0 };
    let run = window.text_style().to_run(line.len());
    match window.text_system().shape_text(SharedString::from(line.to_string()), px(PROSE), &[run], Some(px(width)), Some(user_box::PINNED_OPEN_LINES + 1)) {
        Ok(laid) => laid.iter().map(|part| part.wrap_boundaries.len() + 1).sum::<usize>().max(1),
        Err(_) => user_box::pinned_estimate(width)(line),
    }
}

/// How much narrower than the card's own text the lines are laid out when `more` is counted, so that a line that only just fits is counted as cut: a `more` that opens a little more costs
/// a glance, and a cut with no `more` costs him his words.
const STICKY_SLACK: f32 = 2.0;

/// What the pinned card keeps clear at its right for the arrow that goes back: the arrow's own width (`cards::STRIP`) and a point of air, so that the words never run under it.
pub(super) const STICKY_CORNER: f32 = STRIP + S1;

/// How much room the card keeps under its last line while it has a `more`: the row of the word and of the arrow, `STRIP` high, with nothing of the words in it.
pub(super) const STICKY_FOOT: f32 = STRIP;

/// Where the scroll handle of the words of an open pinned card is kept among those of the Thread's boxes (`ChatView::nested`, which is by item): past every item there is, so that it is
/// never the handle of the message's own box, which is open or shut on its own.
const STICKY_BOX: usize = 1 << 40;

/// The name by which the open state of the pinned card of the message at `at` is kept among what the user opened (`ChatView::flipped`).
fn sticky_key(at: usize) -> String {
    format!("sticky-{at}")
}

// ---- the bar over a selection of the conversation ------------------------------------------------------------------------------

/// What was selected, in what the agent said or in what the user said, and where the pointer was when it was let go: the bar comes up
/// there. `text` is read from the selection in every frame that holds it, and is empty until one has: what the kit's selection says it
/// holds is what it has painted, so a drag with no frame between its last move and its release (a script's, or a quick flick) has no words
/// yet at the release and has them in the next frame. `seen` is whether the window has been seen to hold the selection: a bar whose
/// selection was seen and is gone is gone with it, except while a press is on the bar itself (`pressed`: that press cleared the selection,
/// and the click that it begins is not lost).
/// `row` is the item that it was let go in and where the top of its row was then: the list moving the row means that the words are
/// somewhere else, and the bar, which is a point of the window, says nothing of them any more.
pub(super) struct Picked {
    pub text: String,
    pub at: Point<Pixels>,
    pub seen: bool,
    pub pressed: bool,
    pub row: Option<(usize, f32)>,
    pub actions: Vec<selection::BarAction>,
    /// The item and whose message it is, where what was selected lies in ONE message (the drag began and ended in it): the only words that the lines of a plugin are offered for (`plugin_acts`).
    pub one: Option<(usize, crate::plugin_message::Role)>,
    /// The words that `selection_lies_in` was last asked of, and what it said: the bar asks again only when the selected words change.
    pub more_checked: Option<(String, bool)>,
}

impl Picked {
    /// The bar over `text` at `at`, as it is when the pointer is let go: with the two buttons that every bar has (the row it was let go in
    /// gives the rest, `selection::bar_actions`), in no row yet (the first frame that draws it says which), and not seen to be held.
    pub(super) fn new(text: impl Into<String>, at: Point<Pixels>) -> Self {
        Picked { text: text.into(), at, seen: false, pressed: false, row: None, actions: vec![selection::BarAction::Quote, selection::BarAction::Copy], one: None, more_checked: None }
    }
}

impl Spans {
    /// A search took the list to the item `ix`: the first of its rows that is drawn is put where a found message stands (`take_aim`). Where the list was put back over
    /// the rows that came over a row that was read (`hold_at`), the search has the say.
    pub(super) fn aim_at(&mut self, ix: usize) {
        self.aim = Some(ix);
        self.held = None;
    }

    /// How far under the top of the list the item `ix` was drawn the last time (negative where it began over it): none where it was not drawn.
    pub(super) fn place_of(&self, ix: usize) -> Option<f32> {
        self.rows.iter().find(|(at, ..)| *at == ix).map(|(_, top, _)| top - self.top)
    }

    /// Rows were built over the item `ix`, which stood `y` under the top of the list: the first row of it that is drawn is told how far it stands from there (`take_hold`).
    pub(super) fn hold_at(&mut self, ix: usize, y: f32) {
        self.held = Some((ix, y));
    }

    /// The row of the item `ix` is being drawn, its top `top` from the top of the window: how far the list is to be taken back over the rows that came, so that the item
    /// stands where it stood, and none if it is not the item that is held, or if it stands there already. It is spent by the first row of its item that is drawn, whatever
    /// is answered, and by the end of the frame.
    pub(super) fn take_hold(&mut self, ix: usize, top: f32) -> Option<f32> {
        let (item, y) = self.held?;
        if item != ix {
            return None;
        }
        self.held = None;
        let back = y - (top - self.top);
        (back > 0.5).then_some(back)
    }

    /// The row of the item `ix` is being drawn, its top `top` from the top of the window: how far the list is to be taken back over the row
    /// (`view_find::found_up`) if a search put the row at the top edge, and none if it did not, or if the list stands so that it need not be
    /// moved. The aim is spent by the first row of its item that is drawn, whatever is answered, and by the end of the frame.
    pub(super) fn take_aim(&mut self, ix: usize, top: f32) -> Option<f32> {
        if self.aim != Some(ix) {
            return None;
        }
        self.aim = None;
        view_find::found_up(self.bottom - self.top, top - self.top)
    }

    /// Where the top of the row of the item `ix` was drawn the last time.
    fn top_of(&self, ix: usize) -> Option<f32> {
        self.rows.iter().find(|(at, ..)| *at == ix).map(|(_, top, _)| *top)
    }
}

/// What the selection bar is made of: its actions in a row, in a list of step 1 (`design::POP.list()`: a control's corner, `BAR_PAD` round the actions, the tight shadow and the one
/// ring, 12 per cent of the text).
pub(super) fn bar_frame(theme: &Theme) -> gpui_kit::Div {
    div().elevated(theme, design::POP.list()).flex().items_center()
}

/// Whether the list has moved the row that a bar was put over (a row that is no longer drawn has moved), by more than a thing that is
/// laid out again to the same place can differ.
fn row_moved(was: f32, now: Option<f32>) -> bool {
    now.is_none_or(|now| (now - was).abs() > 0.5)
}

impl ChatView {
    /// The pointer was let go over the conversation. Whether what is selected gets a bar, and which buttons it has, is decided by the row
    /// that it was let go in (`selection::bar_actions`): a drag over several rows is judged by where it ends, as a drag that began there
    /// would be, so that one that ends in a tool's row has none whatever it took on the way. The selection is the window's: it is asked
    /// once the text has had its say in the matter.
    pub(super) fn look_at_selection(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.spans.borrow_mut().note_up(at);
        let began_in = self.spans.borrow_mut().take_down();
        let view = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            view.update(cx, |this, cx| {
                this.let_go_of_his_pick_not_there(cx);
                // Whatever the drag took, the window's selection that is there is made here: the list is held for it (`selection_holds_the_list`).
                this.selection_holds = gpui_kit::base::TextSelection::has_selection(window, cx);
                let row = this.spans.borrow().row_at(f32::from(at.y));
                let mut actions = row
                    .and_then(|ix| this.terminal.read(cx).chat().and_then(|log| log.items.get(ix).filter(|item| selection::bar_for(item)).map(selection::bar_actions)))
                    .unwrap_or_default();
                // What the lines of a plugin are given is the words of ONE message that a person selected: a drag that began in the row where it ends, over a message that is complete. The bar has the one
                // button `More` for them only where a plugin that runs offers a line for those words.
                let one = row.filter(|ix| began_in == Some(*ix)).and_then(|ix| {
                    let log = this.terminal.read(cx).chat()?;
                    if chat_msgs::in_flight(log, ix) {
                        return None;
                    }
                    match log.items.get(ix)? {
                        Item::Said(_) => Some((ix, crate::plugin_message::Role::Agent)),
                        Item::User { queued: false, .. } => Some((ix, crate::plugin_message::Role::User)),
                        _ => None,
                    }
                });
                let one = one.filter(|(_, role)| !actions.is_empty() && !this.act_lines(plugin_acts::ActWhat::Message(crate::plugin_host::actions::OnMessage::Selection, *role), cx).is_empty());
                if one.is_some() {
                    actions.push(selection::BarAction::More);
                }
                // What the window selects is an answer's; his words are selected by themselves (`selection::HisWords`), and the one that is
                // newer has the bar: a window's selection that is there has been made after the press that let go of his. Its words are
                // read by the frames (`Picked`): the kit has not painted the end of the drag yet.
                let selected = if actions.is_empty() {
                    false
                } else if gpui_kit::base::TextSelection::has_selection(window, cx) {
                    this.his_pick = None;
                    this.code_pick = None;
                    true
                } else {
                    this.own_selects()
                };
                this.picked = selected.then(|| {
                    let top = row.and_then(|ix| this.spans.borrow().top_of(ix).map(|top| (ix, top)));
                    Picked { actions, row: top, one, ..Picked::new("", at) }
                });
                cx.notify();
            })
            .ok();
        });
    }

    /// Select-all by the keyboard over the words of an answer that has the keyboard (a block of the Thread's text; not a field, which selects its own): the block makes the selection when this
    /// returns, and the bar that a drag brings over a selection comes over this one too, where the pointer was last let go in the list. Without a place to put it there is no bar, as before.
    pub(super) fn select_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.context_stack().iter().any(|context| context.contains("Input")) {
            return;
        }
        // The list's notes are let go of before the bar is asked for: it writes to them.
        let up = self.spans.borrow().last_up();
        if let Some(at) = up {
            self.look_at_selection(at, window, cx);
        }
    }

    /// Whether the list stands where it is for a selection of the Thread's words that was made here and that the window still has. The list follows the end of an answer that is written, and
    /// the window keeps the ends of a selection only while the rows that have them are drawn, so a selection taken over answers was lost in a few chunks of an answer that went on (`MessageScroller::with_hold`).
    /// A list that followed its end when the words were selected follows it again in the first frame after they are let go (`MessageScrollerState::keep_selected`).
    pub(super) fn selection_holds_the_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.selection_holds && !gpui_kit::base::TextSelection::has_selection(window, cx) {
            self.selection_holds = false;
        }
        self.selection_holds
    }

    /// What was done with the selection is done: nothing is selected and the bar is gone. The keyboard, which the press that selected put on the
    /// words, goes back to the field to write in: words take no letters, and a letter typed after Escape would be lost there.
    pub(super) fn let_go_of_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        gpui_kit::base::TextSelection::clear(window, cx);
        self.picked = None;
        self.his_pick = None;
        self.code_pick = None;
        self.step_back_to_field(window, cx);
        cx.notify();
    }

    /// Escape, while the bar is up, takes it away and is nothing else (it is not the stop of the agent). Whether it was up: a selection
    /// that has no words yet has no bar, and Escape is then the field's.
    pub(super) fn close_selection_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.picked.as_ref().is_none_or(|picked| picked.text.is_empty()) {
            return false;
        }
        self.let_go_of_selection(window, cx);
        true
    }

    /// What an action of the bar does with the words that it holds: quote them in the field and put the keyboard there, or put them on the
    /// clipboard. The buttons and the keys (`quote_by_key`, `copy_by_key`) all go through here, so that a key puts the words where its button does.
    fn run_bar_action(&mut self, action: selection::BarAction, text: String, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            selection::BarAction::Quote => {
                // The words become a chip of a citation where they are one passage of this Thread (`view_cite`); any other words are quoted in the field, as they always were.
                if !self.cite_selection(&text, window, cx) {
                    self.add_text(&chat_msgs::quote(&text), window, cx);
                }
                window.focus(&self.focus, cx);
            }
            selection::BarAction::Copy => cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text)),
            selection::BarAction::Read => self.read_from_selection(&text, cx),
            selection::BarAction::More => self.open_selection_acts(text, window, cx),
        }
    }

    /// The words that the bar holds, while one is up: a bar that is not drawn (no words yet, or gone) holds none, and takes no key. They are what is selected in
    /// the Thread, so the window reads them too, for the menu of the pane and for the key that asks an agent (`Workspace::selected_in`).
    pub(crate) fn bar_words(&self) -> Option<String> {
        self.picked.as_ref().filter(|picked| !picked.actions.is_empty()).map(|picked| picked.text.clone()).filter(|text| !text.is_empty())
    }

    /// Whether a bar is up now: the Thread's key context has the bar's in it for as long (`selection::key_context`), and Quote's key with it.
    pub(super) fn bar_is_up(&self) -> bool {
        self.bar_words().is_some()
    }

    /// Quote's key: what the bar's button does, and the bar is let go of with the selection, as it is after the button. Not a key of the
    /// bar when none is up, which is the key context's to say (`BAR_CONTEXT`); this refuses it again.
    pub(super) fn quote_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(words) = self.bar_words() else {
            return;
        };
        self.run_bar_action(selection::BarAction::Quote, words, window, cx);
        self.let_go_of_selection(window, cx);
    }

    /// Copy's key while a bar is up: the words that the bar holds go on the clipboard, and the bar and the selection stay (the button is
    /// what lets go of them, as the system's copy lets go of nothing). Whether it was the bar's: a field that has the keyboard copies what is
    /// selected in it, as it always did. The bar takes the key from the two fields that write in the Thread (the one for the reply, the one
    /// that edits his message) only while nothing is selected in them; any other field (the box of the find, the answer to a question, the
    /// search of a menu) keeps Copy whole. Without this the key would reach nothing of the words on the bar: a field with the keyboard and
    /// nothing selected takes Copy and does nothing with it, and his own words are not the window's selection that the window's Copy reads.
    pub(super) fn copy_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(words) = self.bar_words() else {
            return false;
        };
        let in_a_field = window.context_stack().iter().any(|context| context.contains("Input"));
        let nothing_selected = |field: &Entity<TextareaState>| gpui_kit::Focusable::focus_handle(field, cx).is_focused(window) && !field.read(cx).is_copyable();
        if in_a_field && !(nothing_selected(&self.composer) || self.editing.as_ref().is_some_and(|edit| nothing_selected(&edit.field))) {
            return false;
        }
        self.run_bar_action(selection::BarAction::Copy, words, window, cx);
        true
    }

    /// Control and C where it is also the copy, which is Windows: with nothing to copy it is the stop of the agent, as it is on the screen of a program in a pane and as
    /// it is on a Mac, where the copy is Command and C and Control and C is only the stop. Nothing to copy is no bar, no words of his selected, nothing selected in the
    /// conversation, and, when a field has the keyboard, nothing selected in it (the two fields that write in the Thread; any other keeps Copy whole, as `copy_by_key` has
    /// it). The field takes Copy before the key reaches the stop of `render`, so without this the key would stop nothing. Whether it stopped.
    #[cfg(windows)]
    pub(super) fn stop_by_copy_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let at_work = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if !at_work || self.bar_is_up() || self.own_selects() || gpui_kit::base::TextSelection::has_selection(window, cx) {
            return false;
        }
        let in_a_field = window.context_stack().iter().any(|context| context.contains("Input"));
        let nothing_selected = |field: &Entity<TextareaState>| gpui_kit::Focusable::focus_handle(field, cx).is_focused(window) && !field.read(cx).is_copyable();
        if in_a_field && !(nothing_selected(&self.composer) || self.editing.as_ref().is_some_and(|edit| nothing_selected(&edit.field))) {
            return false;
        }
        self.stop(cx);
        true
    }

    /// The bar that floats over the end of a selection of the conversation, with what it can do with it: quote it in the reply, copy it. It is
    /// one list of step 1 (`bar_frame`: a control's corners, the tight shadow and the one ring of what floats), each
    /// action its word and its key as small key caps, a hairline between them. It stays inside the pane that the words are in: the caps are
    /// given up before the bar is cut. It goes when nothing is selected any more, when the list moves under it (the words are not where it
    /// was put), when a button was used and on Escape (`close_selection_bar`).
    pub(super) fn selection_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.let_go_of_his_pick_not_there(cx);
        let in_window = gpui_kit::base::TextSelection::has_selection(window, cx);
        let held = in_window || self.own_selects();
        // What is selected now, asked only while there is a bar to give words to.
        let live = (held && self.picked.is_some())
            .then(|| if in_window { gpui_kit::base::TextSelection::selected_text(window, cx) } else { self.own_words().unwrap_or_default() })
            .and_then(|live| selection::words(&live));
        if let Some(picked) = self.picked.as_mut() {
            if held {
                picked.seen = true;
                if let Some(words) = live {
                    picked.text = words;
                }
            } else if picked.seen && !picked.pressed {
                self.picked = None;
            }
        }
        let moved = match self.picked.as_mut() {
            Some(picked) => {
                let spans = self.spans.borrow();
                match picked.row {
                    // The first frame that draws it: the row is where the last frame drew it, which is where the pointer was let go.
                    None => {
                        picked.row = spans.row_at(f32::from(picked.at.y)).and_then(|ix| spans.top_of(ix).map(|top| (ix, top)));
                        false
                    }
                    Some((ix, was)) => row_moved(was, spans.top_of(ix)),
                }
            }
            None => false,
        };
        if moved {
            self.picked = None;
        }
        // The button for the lines of plugins is on the bar only while the words that are selected lie, all of them, in the one message that the drag was in: a selection that reaches into the rows next to it
        // (a shift-click, select-all) is words of more than one message, and a plugin is given the words of one.
        let more_ok = match self.picked.as_ref().map(|picked| (picked.one, picked.text.clone(), picked.more_checked.clone())) {
            Some((Some((ix, _)), text, checked)) if !text.is_empty() => match checked {
                Some((words, ok)) if words == text => ok,
                _ => {
                    let ok = self.selection_lies_in(ix, &text, cx);
                    if let Some(picked) = self.picked.as_mut() {
                        picked.more_checked = Some((text, ok));
                    }
                    ok
                }
            },
            _ => false,
        };
        let Some(Picked { text, at, actions, .. }) = self.picked.as_ref().filter(|picked| !picked.text.is_empty()) else {
            // A script that is told the controls is told what was drawn last, and a bar that is gone is not where it was.
            crate::probe::forget_named("chat-selection-");
            return None;
        };
        let (text, at) = (text.clone(), *at);
        let actions: Vec<selection::BarAction> = actions.iter().copied().filter(|action| *action != selection::BarAction::More || more_ok).collect();
        let theme = self.theme;
        let view = cx.entity().downgrade();
        // The pane that the words are in gives the bar its room: it keeps `S2` from the pane's edges and is never wider than the pane, and
        // the key caps go before the words are cut. Where the list has not been drawn yet the room is not known, and the window's own edges
        // are all there are.
        let pane = self.spans.borrow().sides();
        let parts: Vec<(f32, usize)> = actions
            .iter()
            .map(|action| {
                let word = selection::measure(window, action.label(), THREAD_ROW, FontWeight::NORMAL);
                (crate::scale::design(word), action.keys().map_or(0, |keys| crate::controls::key_caps(keys).len()))
            })
            .collect();
        let room = pane.map(|(left, right)| crate::scale::design(right - left) - 2.0 * S2);
        let caps = selection::keys_fit(&parts, room);
        let wide = selection::bar_width(&parts, caps);
        let cut = room.is_some_and(|room| wide > room);
        let left = selection::left_edge(f32::from(at.x), crate::scale::lens(wide), pane, crate::scale::lens(S2));
        let (cap_fill, cap_lit) = (design::hover(&theme, Tone::Floating), design::selected(&theme, Tone::Floating));
        let button = |action: selection::BarAction| {
            let (view, text) = (view.clone(), text.clone());
            let id = action.name();
            // Its key, as the key caps of the window draw it: lit a step while the pointer is on the action.
            let keys = action.keys().filter(|_| caps).map(crate::controls::key_caps).unwrap_or_default();
            // Each action is a stop of the Tab key, pressed by Enter and Space as by a click: an action that has no key of its own (`Read from here`) is still done without the pointer.
            let stop = self.stop_handle(id, cx);
            named(
                crate::controls::key_stop(
                    div()
                    .id(id)
                    .group(id)
                    .h(px(selection::ACTION_H))
                    .px(px(selection::ACTION_PAD))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(selection::ACTION_GAP))
                    .shaped(Form::Chip)
                    .text_size(px(THREAD_ROW))
                    .text_color(theme.text)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Menu)
                    .on_click(move |_: &ClickEvent, window, cx| {
                        let text = text.clone();
                        view.update(cx, |this, cx| {
                            this.run_bar_action(action, text, window, cx);
                            // `More` opens a menu that has the keyboard and lets go of the selection itself: the step back to the field would take the keyboard from the menu.
                            if action != selection::BarAction::More {
                                this.let_go_of_selection(window, cx);
                            }
                        })
                        .ok();
                    })
                    .child(action.label())
                    .when(!keys.is_empty(), |this| {
                        this.child(named(
                            div().flex().flex_none().items_center().gap(px(selection::CAPS_GAP)).children(
                                keys.into_iter().map(|key| crate::controls::key_cap_over(key, theme.text_faint, cap_fill).group_hover(id, move |style| style.bg(cap_lit))),
                            ),
                            move || format!("{id}-keys"),
                        ))
                    }),
                    &stop,
                    id,
                    &theme,
                ),
                move || id.to_string(),
            )
        };
        let hairline = || div().flex_none().w(px(1.0)).h(px(selection::HAIR_H)).mx(px(selection::HAIR_GAP)).bg(design::line(&theme, Tone::Floating));
        let mut drawn: Vec<AnyElement> = Vec::new();
        for (ix, action) in actions.into_iter().enumerate() {
            if ix > 0 {
                drawn.push(hairline().into_any_element());
            }
            drawn.push(button(action).into_any_element());
        }
        let card = bar_frame(&theme)
            .when(cut, |this| this.max_w(px(room.unwrap_or_default())).overflow_hidden())
            // The press that clears the selection is the one that begins a click on a button: the bar waits for it, and takes nothing
            // under it.
            .occlude()
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _: &gpui_kit::MouseDownEvent, _, cx| {
                    if let Some(picked) = this.picked.as_mut() {
                        picked.pressed = true;
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_up_out(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _: &gpui_kit::MouseUpEvent, _, cx| {
                    if let Some(picked) = this.picked.as_mut() {
                        picked.pressed = false;
                    }
                    cx.notify();
                }),
            )
            .children(drawn);
        Some(
            deferred(
                anchored()
                    .position(point(crate::scale::raw(left), at.y - px(selection::LIFT)))
                    .anchor(Anchor::BottomLeft)
                    .snap_to_window_with_margin(px(S2))
                    .child(named(card, || "chat-selection-menu".to_string())),
            )
            .with_priority(crate::layers::Layer::Menu.level())
            .into_any_element(),
        )
    }
}

// ---- the pills over the field ------------------------------------------------------------------------------------------------

/// What the conversation changed in all: how many files (one that was changed in more than one turn counts once), the lines that went in
/// and the lines that came out. Only the turns that have ended count: the card of a turn is not there before. The agent's own files are not
/// counted (`turn_counts`), and `cwd` is the folder of the Thread. The pills fold the turns in one by one as they end (`Pills::walk`); this walks all of them, and the tests hold the one to the other.
#[cfg(test)]
pub(super) fn session_changes(items: &[Item], cwd: &str) -> (usize, usize, usize) {
    let mut files: HashSet<&str> = HashSet::new();
    let (mut added, mut removed) = (0, 0);
    for (at, item) in items.iter().enumerate() {
        if !matches!(item, Item::Footer { .. }) {
            continue;
        }
        for (path, more, less) in turn_counts(items, at, cwd) {
            files.insert(path);
            added += more;
            removed += less;
        }
    }
    (files.len(), added, removed)
}

/// The files that the conversation changed, in the order they were first changed, as the agent said them (one that was changed in more than one
/// turn is listed once). The same turns that `session_changes` counts: the line over the field that offers to commit asks git about these.
pub(super) fn session_paths(items: &[Item], cwd: &str) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut paths = Vec::new();
    for (at, item) in items.iter().enumerate() {
        if !matches!(item, Item::Footer { .. }) {
            continue;
        }
        for (path, _, _) in turn_counts(items, at, cwd) {
            if seen.insert(path) {
                paths.push(path.to_string());
            }
        }
    }
    paths
}

/// The footer of the last turn that changed files, which is the item whose row has the card of the changes (`edits_card`): what the offer
/// to commit over the field stands in for.
#[cfg(test)]
pub(super) fn last_changes_card(items: &[Item], cwd: &str) -> Option<usize> {
    (0..items.len()).rev().find(|at| matches!(items[*at], Item::Footer { .. }) && turn_touches_files(items, *at, cwd))
}

/// What the pills over the field know: the changes of the conversation as they were when it had this many items (the changes of a turn
/// are final once its footer is there, and a conversation that is cut back has fewer items, so the number of them says when to look
/// again), and the changes that a commit was asked for, which the pills do not offer again.
#[derive(Default)]
pub(super) struct Pills {
    seen: Option<usize>,
    changes: (usize, usize, usize),
    /// The item whose row has the card of the last changes, looked at when `changes` was.
    card: Option<usize>,
    asked: Option<(usize, usize, usize)>,
    /// What the turns that ended came to, folded in as far as they were looked at (`due`).
    walked: Walked,
    /// What the chain in the bar's foot asks the window, and where it was drawn (`branch_chip`).
    pub(super) branch: super::branch_chip::BranchHold,
    /// What the line that offers the next step of git asks the window (`git_bar`), and the files it asks about, looked at when `changes` was.
    pub(super) git: super::git_bar::GitHold,
    paths: Vec<String>,
    /// How many rows of the Thread were looked at for links to issues and pull requests (`issue_chip::scan`).
    pub(super) links: usize,
    /// Which card of the row of chips is open over it (`foot_row`), and where the row was drawn (a press on the row is the chips' own, and does not
    /// shut the card as a press outside it does).
    pub(super) foot: super::foot_chips::FootHold,
}

/// The turns that ended and what they changed, folded in one footer after the other (`Pills::due`): a turn is final once its footer is there, so the footers before `to` are not
/// walked again while the rows before them are the ones they were made of (`Rows::first_changed_since`), and a Thread of a day that grows by a row is not read from its first row
/// for each of them.
#[derive(Default)]
struct Walked {
    /// The rows it was made of, and the folder it was made for.
    mark: Option<RowsMark>,
    cwd: String,
    /// The rows before it were all looked at: each footer among them is folded in.
    to: usize,
    /// The files that were changed (the list in the order of their first change is `Pills::paths`), and the lines that went in and came out.
    known: HashSet<String>,
    added: usize,
    removed: usize,
    card: Option<usize>,
}

/// What stands over the field once the agent has ended, as the pieces that the row of chips takes (`ChatView::pills_above`): for each, the words that the
/// planner of the row measures (`foot_row`) and the element, which keeps the names that a script knows it by.
#[derive(Default)]
pub(super) struct Acts {
    pub changes: Option<(String, AnyElement)>,
    pub ports: Option<(String, AnyElement)>,
}

impl Acts {
    /// What the row did not take (a piece folded behind `+N` while the card of `+N` is shut, or no row at all) was not drawn in this frame, so the names
    /// INSIDE it are the ones of an earlier frame, and a script's `ctl` on one presses where the piece stood then. The row forgets the name of each chip
    /// itself (`chat-foot-chip-`) every frame, but the names that the pieces carry are their own: the line `Not pushed yet · Push` that was folded behind a `+1`
    /// of 37 kept its box, and a `ctl` on it clicked the empty place beside the `+1` (b708). A name is a promise that the thing is there to be pressed. (The chip
    /// of the branch that stood among them is the chain in the bar's foot now, `branch_chip`.)
    pub(super) fn forget_unplaced(&self) {
        if self.changes.is_some() {
            forget_named("chat-above-commit");
            forget_named("chat-git-");
        }
        if self.ports.is_some() {
            forget_named("chat-above-localhost");
        }
    }
}

impl Pills {
    /// The changes to offer to commit: none where there are none, or where they are those that a commit was asked for. Every turn is walked from the first row: the rows of a Thread go through
    /// `due_in`, and this is what that is held to.
    #[cfg(test)]
    pub(super) fn due(&mut self, items: &[Item], cwd: &str) -> Option<(usize, usize, usize)> {
        self.due_after(items, cwd, 0, None)
    }

    /// `due` for the rows of a Thread: the turns that ended before the first row that was changed since the last look are not walked again (`Walked`).
    pub(super) fn due_in(&mut self, rows: &Rows, cwd: &str) -> Option<(usize, usize, usize)> {
        let unchanged = self.walked.mark.map_or(0, |mark| rows.first_changed_since(mark));
        self.due_after(rows, cwd, unchanged, Some(rows.mark()))
    }

    /// The rows before `unchanged` are as they were when the last walk was made.
    fn due_after(&mut self, items: &[Item], cwd: &str, unchanged: usize, mark: Option<RowsMark>) -> Option<(usize, usize, usize)> {
        if self.seen != Some(items.len()) {
            self.seen = Some(items.len());
            self.walk(items, cwd, unchanged);
            self.walked.mark = mark;
        }
        (self.changes.0 > 0 && self.asked != Some(self.changes)).then_some(self.changes)
    }

    /// The lines that the turns that ended put in and took out and that no commit was asked for, for the head of the pane to say beside the branch (the number that the offer to
    /// commit reads, not a count of its own): none while there are none, and none once a commit was asked for them.
    pub(super) fn lines(&self) -> Option<(usize, usize)> {
        let (files, added, removed) = self.changes;
        (files > 0 && added + removed > 0 && self.asked != Some(self.changes)).then_some((added, removed))
    }

    /// Folds in the turns whose footers are not folded yet: what `session_changes`, `last_changes_card` and `session_paths` say of all the rows, said of the new ones and put to what
    /// the others came to.
    fn walk(&mut self, items: &[Item], cwd: &str, unchanged: usize) {
        let walked = &mut self.walked;
        if walked.cwd != cwd || walked.to > unchanged.min(items.len()) {
            *walked = Walked { cwd: cwd.to_string(), ..Walked::default() };
            self.paths.clear();
        }
        for at in walked.to..items.len() {
            if !matches!(items[at], Item::Footer { .. }) {
                continue;
            }
            #[cfg(test)]
            TURNS_COUNTED.with(|turns| turns.set(turns.get() + 1));
            let counts = turn_counts(items, at, cwd);
            if !counts.is_empty() {
                walked.card = Some(at);
            }
            for (path, more, less) in counts {
                if !walked.known.contains(path) {
                    walked.known.insert(path.to_string());
                    self.paths.push(path.to_string());
                }
                walked.added += more;
                walked.removed += less;
            }
            walked.to = at + 1;
        }
        self.changes = (walked.known.len(), walked.added, walked.removed);
        self.card = walked.card;
    }

    /// The item whose row has the card of the changes that `due` is about, as it was looked at.
    pub(super) fn card(&self) -> Option<usize> {
        self.card
    }

    /// The files that the conversation changed, as `due` last looked.
    pub(super) fn paths(&self) -> &[String] {
        &self.paths
    }

    /// A commit was asked for what is changed now.
    pub(super) fn ask(&mut self) {
        self.asked = Some(self.changes);
    }
}

/// What the menu of the commit pill offers, as what the agent is asked: the label, the name that a script knows it by, and the words.
const COMMIT_ASKS: [(&str, &str, &str); 2] = [
    (
        tr_const!("Create branch and commit"),
        "chat-above-commit-branch",
        tr_const!("Create a new git branch for the changes you made in this Thread, and commit them there with a clear message."),
    ),
    (
        tr_const!("Commit to this branch"),
        "chat-above-commit-here",
        tr_const!("Commit the changes you made in this Thread to the current branch with a clear message."),
    ),
];

/// The menu of the commit pill: a commit is something that the agent does, so each way to it is a message to the agent, and the other
/// way is to look at the changes first.
fn commit_menu(theme: Theme, view: WeakEntity<ChatView>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, _, _| {
        menu = menu.min_w(px(220.0)).max_w(px(300.0));
        for (label, key, words) in COMMIT_ASKS {
            let view = view.clone();
            menu = menu.item(
                crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(12.5)).text_color(theme.text).child(tr!(label)), move || key.to_string())).on_click(
                    move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.pills.ask();
                            this.say_again(tr!(words).to_string(), Vec::new(), cx);
                        })
                        .ok();
                    },
                ),
            );
        }
        menu = menu.item(PopupMenuItem::separator());
        let view = view.clone();
        menu.item(
            crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(12.5)).text_color(dim(theme)).child(tr!("Review changes first")), || "chat-above-commit-review".to_string()))
                .on_click(move |_, _, cx| {
                    view.update(cx, |_, cx| cx.emit(ChatEvent::Review)).ok();
                }),
        )
    }
}

// ---- what the session stands in ----------------------------------------------------------------------------------------------

/// What the chip of the computer in the strip says: the name of the computer (as the settings call it) that the agent is on, and Remote where
/// the name is not known. The strip has this chip only for a session that is NOT on this Mac and whose link is not up (`strip::stands`: with the link up the pane's head names the
/// computer), so there is no word here for this Mac (b962: its arm had no caller); where a Thread runs here the row over the field says it (`newroom::room_row`).
pub(super) fn computer_words(machine: Option<&str>) -> String {
    machine.map(str::trim).filter(|name| !name.is_empty()).unwrap_or(tr!("Remote")).to_string()
}

/// Where the session works and how it is doing: what the card's bar and the strip under the card say of the session (`strip::strip_items`).
pub(super) struct Surroundings {
    /// How many servers of tools the session has used (`ChatView::tool_calls` has them, as the agent's calls name them).
    pub servers_called: usize,
    pub link: super::strip::LinkState,
}

/// What the tip of the pill of tools says for a level of the thread's tools: the groups of tools that `cursio mcp` is started with for it,
/// and whether it can only look. None where the level gives no tools.
pub(super) fn tools_words(level: crate::config::ChatTools) -> Option<String> {
    use crate::mcp::Group;
    let flags: Vec<String> = level.serve()?.iter().map(|flag| flag.to_string()).collect();
    let options = crate::mcp::Options::parse(&flags).ok()?;
    let groups: Vec<&str> = options
        .groups
        .iter()
        .map(|group| match group {
            Group::Panes => "panes",
            Group::Browser => "browser",
            Group::Screen => "screen",
            Group::Project => "project",
            Group::Publish => "publish",
            Group::Plugins => "plugins",
        })
        .collect();
    let groups = groups.join(", ");
    Some(if options.read_only { tr_f!("{groups} (read only)", groups = groups) } else { groups })
}

/// Finds the latest localhost / 127.0.0.1 URL mentioned in tool outputs or assistant messages so the user can open it in the built-in Browser in 1 click.
pub(super) fn session_localhost_url(items: &[Item]) -> Option<(String, String)> {
    let extract = |text: &str| -> Option<(String, String)> {
        if !text.contains("://") {
            return None;
        }
        for prefix in ["http://127.0.0.1:", "http://localhost:", "https://localhost:", "http://0.0.0.0:"] {
            if let Some(start) = text.find(prefix) {
                let tail = &text[start..];
                let end = tail
                    .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '"' | '\'' | '>' | ',' | ';'))
                    .unwrap_or(tail.len());
                let raw = tail[..end].trim_end_matches('.');
                let after_scheme = raw.split("://").nth(1).unwrap_or(raw);
                let port_part = after_scheme.split(':').nth(1).unwrap_or("");
                let digits: String = port_part.chars().take_while(|c| c.is_ascii_digit()).collect();
                if digits.len() >= 2 {
                    let normalized = raw.replace("0.0.0.0:", "127.0.0.1:");
                    let host_port = format!("127.0.0.1:{digits}");
                    return Some((normalized, host_port));
                }
            }
        }
        None
    };
    for item in items.iter().rev() {
        match item {
            Item::Said(text) => {
                if let Some(found) = extract(text) {
                    return Some(found);
                }
            }
            Item::Tool(tool) => {
                for detail in tool.details.iter().rev() {
                    if let Detail::Output(line) = detail
                        && let Some(found) = extract(line)
                    {
                        return Some(found);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

impl ChatView {
    /// The folder that the branch is read of, as the words it is kept under (`cached_branch`): the Thread's folder as a path of the disk (`ChatLog::folder`: what the
    /// agent says, `~/proj`, is no folder that the disk or git can be asked about, b713), else the pane's own. The row of the room reads the branch by the same words.
    pub(super) fn branch_folder(&self, cx: &App) -> String {
        let term = self.terminal.read(cx);
        term.chat().and_then(chat::ChatLog::folder).or_else(|| term.cwd.clone()).map(|folder| folder.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Where the session works and how it is doing. The branch is asked of git once for each folder, and the servers of tools are read
    /// from the rows that the log has gained or changed since the last time.
    pub(super) fn surroundings(&mut self, cx: &mut Context<Self>) -> Option<Surroundings> {
        let cwd = self.branch_folder(cx);
        let link = {
            let term = self.terminal.read(cx);
            let log = term.chat()?;
            let mending = term.link_says() == Some(crate::terminal::LinkWord::Mending);
            super::strip::LinkState::from_flags(term.lost, mending, log.over, log.working.is_some())
        };
        if self.local && !cwd.is_empty() {
            match &self.cached_branch {
                Some((cached_cwd, _)) if cached_cwd == &cwd => {}
                _ => {
                    let resolved = crate::handoff::branch_of(Path::new(&cwd));
                    self.cached_branch = Some((cwd.clone(), resolved));
                }
            }
        }
        // The rows that were put in or changed since the last frame are read, wherever in the Thread they are.
        if let Some(log) = self.terminal.read(cx).chat() {
            self.tool_calls.read(&log.items);
        }
        Some(Surroundings { servers_called: self.tool_calls.seen().len(), link })
    }

    /// The footer of the last turn when that turn was stopped and nothing has been said since: its line (`chat-stopped-line`) is the one
    /// place that says `Stopped` while it can be seen.
    fn stopped_footer(&self, cx: &App) -> Option<usize> {
        let log = self.terminal.read(cx).chat()?;
        if log.working.is_some() {
            return None;
        }
        let start = log.turn_start();
        let at = start + log.items[start..].iter().rposition(|item| matches!(item, Item::Footer { .. }))?;
        matches!(log.items[at], Item::Footer { how: chat::How::Stopped, .. }).then_some(at)
    }

    /// The window is about to say what it says: the line that ends a stopped turn is watched, so that one more frame is asked for when it
    /// goes out of sight or comes back, and the head of the pane (which says `Stopped` only while the line cannot be seen) is made again.
    pub(super) fn watch_end(&mut self, cx: &App) {
        if let Some(footer) = self.stopped_footer(cx) {
            self.spans.borrow_mut().watch_line(footer);
        }
    }

    /// Whether the line that ends the last turn is in sight, as the last frame drew the list. The head of the pane asks: it says
    /// `Stopped` only for a thread whose line that says it is not in sight. Where the turn was not stopped, or nothing is known yet,
    /// it is taken to be (the head has nothing to say for it).
    pub(crate) fn end_in_sight(&self, cx: &App) -> bool {
        self.stopped_footer(cx).is_none_or(|footer| self.spans.borrow().sighted(footer))
    }

    /// What stands over the field once the agent has ended, as the pieces of the row of chips (`foot_row`): the changes, which are the next step of git where
    /// git has said how the folder stands (`git_bar`: the line is the place of the old offer to ask the agent to commit, which would be a second one, and,
    /// once the files are committed by hand, a stale one) and else `Commit`, a menu of what to ask the agent, when the conversation has changed files that
    /// nothing has been asked to commit and the card of the changes is out of sight (the card has the files, the numbers and the way to look at them, and
    /// is not said a second time here; `strip_wants`); and the pill of a server that the session has started. (The chip of the branch stood here until the chain
    /// `folder > branch` took its place in the bar's foot, `branch_chip`.) Nothing is there while the agent works: a commit is for when it has ended.
    pub(super) fn pills_above(&mut self, working: bool, cx: &mut Context<Self>) -> Acts {
        let theme = self.theme;
        let Some((due_changes, card, localhost)) = self.terminal.read(cx).chat().map(|log| {
            let localhost = if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                self.render_summary.localhost_url.clone()
            } else {
                // The rows are read for it once and again only after they change: this is asked in every frame, and in a Thread of many rows that is every word of text in it.
                log.items.memo("localhost_url", session_localhost_url)
            };
            let due = self.pills.due_in(&log.items, &govern::folder_of(&log.cwd));
            (due, self.pills.card(), localhost)
        }) else {
            return Acts::default();
        };
        if working {
            forget_named("chat-above-");
            forget_named("chat-git-");
            self.watch_pin(super::pin_flips::Element::Chip, None, 0.0, cx);
            return Acts::default();
        }
        let card_in_view = card.is_some_and(|card| self.spans.borrow_mut().watch(card));
        let git = self.git_view_now(cx);
        let wants = super::strip::strip_wants(card_in_view, false, due_changes.is_some() && !git.known);
        self.watch_pin(super::pin_flips::Element::Chip, wants.commit.then_some(0), 0.0, cx);
        if !wants.commit {
            forget_named("chat-above-commit");
        }
        if git.bar.is_none() {
            // The whole family: the bar, and the button of each step (`chat-git-commit`, `-push`, `-pr`).
            forget_named("chat-git-");
        }
        let mut acts = Acts::default();
        let ground = field_ground(theme);
        let view = cx.entity().downgrade();
        if let Some(bar) = git.bar.as_ref() {
            // The words of the line and its one step are ONE pill of the row over the card, in the frame that the others have (`git_bar::git_line`, `foot_chips::pill_frame`).
            acts.changes = Some((format!("{} {}", bar.words, bar.step.label()), self.git_line(bar, cx)));
        }
        if wants.commit {
            // An outline pill as the others of the row (`foot_chips`): no fill at rest, the one wash of a lit pill under the pointer and while it is pressed, the rim of the row, the quiet ink of
            // the others, and the room of the row's frame less the point that its border takes. The library's button has one ink for all its states, so the words come up under the pointer from
            // the group (`group_hover`), as the words of the other pills do.
            let wash = super::foot_chips::chip_wash(&theme);
            let rest = super::foot_chips::chip_ink(theme, false);
            let look = ButtonCustomVariant::new(cx).color(gpui_kit::Hsla { a: 0.0, ..ground }).foreground(rest).hover(wash).active(wash);
            let pill = Button::new("chat-above-commit-pill")
                .custom(look)
                .compact()
                .with_size(Size::XSmall)
                .h(px(super::foot_chips::POD))
                .px(px(super::foot_row::SIDE - 1.0))
                .shaped(Form::Control)
                .text_size(px(super::foot_row::LABEL))
                .border_1()
                .border_color(super::foot_chips::pill_rim(theme))
                .dropdown_caret(true);
            let halfway = self.halfway_now(cx);
            if halfway.is_none() {
                forget_named("chat-above-commit-off");
            }
            let commit = match halfway {
                // A folder that holds the files of another branch under this one (a switch that a hook of the person's stopped halfway): a commit would put
                // them on this branch. The pill stays where it is, opens nothing and is no stop of the Tab key; its tooltip says why (b381).
                Some(why) => named(
                    div()
                        .id("chat-above-commit-off")
                        .opacity(crate::controls::DISABLED)
                        .cursor_default()
                        .tooltip(widgets::tip_with(why, tr!("The note in the Changes panel has the command that puts the files back").to_string(), theme))
                        .child(pill.disabled(true).child(tr!("Commit"))),
                    || "chat-above-commit-off".to_string(),
                )
                .into_any_element(),
                None => pill
                    .tab_stop(true)
                    .key_context(crate::controls::stop_context("chat-above-commit"))
                    .child(div().text_color(rest).group_hover("chat-above-commit-group", move |words| words.text_color(theme.text)).child(tr!("Commit")))
                    .dropdown_framed(Anchor::BottomLeft, commit_menu(theme, view.clone()))
                    .into_any_element(),
            };
            let commit = named(div().flex_none().group("chat-above-commit-group").child(commit), || "chat-above-commit".to_string());
            if acts.changes.is_none() {
                acts.changes = Some((tr!("Commit").to_string(), commit.into_any_element()));
            }
        }
        // The chip is for a server that is there: one that the session started and that has stopped keeps no chip (b2653). The port is asked of a task (`port_watch`), so the frame is not held up, and
        // until the answer comes the chip is not offered.
        let localhost = localhost.filter(|(_, host_port)| self.server_listens(host_port, cx));
        if localhost.is_none() {
            forget_named("chat-above-localhost");
        }
        if let Some((url, host_port)) = localhost {
            let open_browser = view.clone();
            let stop = self.stop_handle("chat-above-localhost", cx);
            // What a reader hears is what the pill says: the address and the word that opens it. The pill shows the address alone, with the globe before it, as any pill of the row shows its
            // one thing: the tip says what a press does.
            let heard = SharedString::from(tr_f!("{host_port} Open", host_port = host_port));
            let pill = super::foot_chips::pill(theme, "chat-above-localhost-pill", Some(super::foot_chips::Lead::Glyph(assets::GLOBE, super::foot_chips::chip_ink(theme, false))), heard, SharedString::from(host_port.clone()), false)
                .tooltip(widgets::tip_with(tr!("Open in built-in Browser").to_string(), url.clone(), theme))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let url = url.clone();
                    open_browser.update(cx, |_, cx| cx.emit(ChatEvent::OpenBrowser(url))).ok();
                });
            // A stop of the Tab key as the other pills are.
            let preview = named(crate::controls::key_stop(pill, &stop, "chat-above-localhost", &theme), || "chat-above-localhost".to_string());
            acts.ports = Some((host_port.clone(), preview.into_any_element()));
        }
        acts
    }

    /// What the strip rule says of this Thread now (`strip::strip_items`): the chips of the card's bar (`given_entries`) and the strip under the card (`footer_bar`) are made from it.
    /// None where the Thread has no conversation.
    fn strip_now(&mut self, cx: &mut Context<Self>) -> Option<Vec<super::strip::StripItem>> {
        let Surroundings { servers_called, link } = self.surroundings(cx)?;
        let facts = super::strip::StripFacts {
            local: self.local,
            machine: self.machine.clone(),
            link,
            tools: self.tools.clone(),
            allowed: self.session_allowed_tools.len(),
            plain_tools: self.plain_tools.clone(),
            servers_called,
            quiet: self.terminal.read(cx).chat().map(|log| log.quiet.iter().map(|(key, _)| *key).collect()).unwrap_or_default(),
        };
        let mut items = super::strip::strip_items(&facts);
        // What started the Thread, when an Automation's run made it, is the first thing the strip says (`started_by.rs`).
        if let Some(started) = self.started_item(cx) {
            items.insert(0, started);
        }
        Some(items)
    }

    /// The chips of what the Thread was given (`strip::stands`): what was allowed for the session and the words of what it has off. Each is a control of the card's row
    /// (`slots::Slot::Given`), in the order of `strip::strip_items`, and a row of the overflow's list where the row has no room for it, so nothing the Thread was given is left unsaid and no
    /// strip hangs under the card for it. The Cursio tools are no chip: a chip of them made a card of one line of words two rows high, so they are rows of the `+` list (`tools_in_plus`).
    /// Empty where the Thread has nothing of the kind.
    pub(super) fn given_entries(&mut self, cx: &mut Context<Self>) -> Vec<slots::Entry> {
        let Some(items) = self.strip_now(cx) else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        for item in items {
            let super::strip::Stands::FootRow(place) = super::strip::stands(&item) else {
                continue;
            };
            match item {
                super::strip::StripItem::Allowing(_) => entries.extend(self.allow_entry(place, cx)),
                super::strip::StripItem::Quiet(key) => entries.extend(self.quiet_entry(place, key, cx)),
                // The tools stand in the `+` list (`Stands::Plus`, never `FootRow`), and a computer is never a chip of the row: the head names it.
                super::strip::StripItem::Tools | super::strip::StripItem::Computer { .. } | super::strip::StripItem::StartedBy(_) => {}
            }
        }
        entries
    }

    /// The button of a chip of what the Thread was given: a chip of the card's row as the others are (24 high, the quiet ink, the wash of the pointer under it), `parts` in it, known to the Tab key as `stop`.
    pub(super) fn given_button(&self, id: impl Into<gpui_kit::ElementId>, stop: String, parts: Vec<AnyElement>, cx: &mut Context<Self>) -> Button {
        let theme = self.theme;
        let look = ButtonCustomVariant::new(cx).color(theme.pill_hover.opacity(0.0)).foreground(dim(theme)).hover(theme.pill_hover).active(crate::design::press(&theme));
        Button::new(id)
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(slots::HEIGHT))
            .px(px(field::CARD_CHIP_SIDE))
            .shaped(field::chip_form())
            .text_size(px(META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context(stop))
            .children(parts)
    }

    /// What the `+` list says of the tools: the servers THIS Thread has and what a Thread started NOW would be given (`tools_list::plus_rows`), where the tools of this Thread are worth saying
    /// (`strip::tools_to_say`: they are not the plain ones of the Tools page, or the agent has called a server's tools). None where they are not, and the list has no rows for them. What the next
    /// Threads are given is read from the page of the tools as it is now, not as it was when this Thread began (`initial_chat_tools`).
    pub(super) fn tools_in_plus(&self, cx: &App) -> Option<super::tools_list::PlusTools> {
        let called = self.tool_calls.seen();
        if !super::strip::tools_to_say(self.tools.as_deref(), self.plain_tools.as_deref(), called.len()) {
            return None;
        }
        Some(self.tools_snapshot(cx))
    }

    pub(super) fn tools_snapshot(&self, cx: &App) -> super::tools_list::PlusTools {
        let called = self.tool_calls.seen();
        let term = self.terminal.read(cx);
        // What the engine said of Cursio's tools not reaching the agent, if it did (`chat::QuietKey::Tools`): the list says it on Cursio's row instead of the count of tools it would give.
        let left_out = term.chat().and_then(|log| log.quiet_of(chat::QuietKey::Tools)).map(|quiet| quiet.reason.clone());
        let who = term.chat().map(|log| log.who.clone()).unwrap_or_default();
        let folder = if self.local { term.cwd.clone() } else { None };
        let assistant = term.assistant_worker.is_none() && self.assistant_page.target.is_some();
        let mut rows = super::tools_list::tool_rows(self.tools_level, called, left_out.as_deref());
        if assistant { super::tools_list::include_handoff(&mut rows) }
        super::tools_list::PlusTools {
            assistant,
            rows,
            next: super::initial_chat_tools(folder.as_deref(), &who).1,
            live: self.card_theme.clone(),
        }
    }

    /// The strip under the card, with no card and no rule, only while it has something to say. What the Thread was given is a chip of the card's row (`given_entries`), a computer whose link is up is
    /// named by the head and how full the context is is the ring in the row (`slots`); the strip has the computer of a Thread that is not on this Mac while its link is not up, where the Thread
    /// came from, and the subscription. Empty where there is nothing of the kind.
    pub(super) fn footer_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let items = self.strip_now(cx)?;
        let dim = dim(theme);
        let items: Vec<super::strip::StripItem> = items.into_iter().filter(|item| matches!(super::strip::stands(item), super::strip::Stands::Strip)).collect();
        // The computer is a chip of the strip only while its link is not up: where it is not drawn its name is forgotten, and the one drawn now makes it again.
        if items.is_empty() {
            forget_named("chat-footer-env");
        }
        if !items.iter().any(|item| matches!(item, super::strip::StripItem::StartedBy(_))) {
            forget_named("chat-footer-started");
        }
        let mut chips: Vec<AnyElement> = Vec::with_capacity(items.len() + 1);
        for item in items {
            // What started the Thread is one muted line, quiet as the subscription's: no chip, no colour, and it gives way (cut with `…`) before anything else of the strip does.
            if let super::strip::StripItem::StartedBy(words) = item {
                chips.push(
                    named(div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(words)), || "chat-footer-started".to_string()).into_any_element(),
                );
                continue;
            }
            // What the Thread was given is a chip of the card's row (`given_entries`), and a computer whose link is up is named by the head: only a computer whose link is not up stands here.
            let super::strip::StripItem::Computer { name, link } = item else {
                continue;
            };
            let (ink, dot_color) = match link {
                super::strip::LinkState::Reconnecting => (legible(theme.warn, theme), theme.warn),
                _ => (dim, theme.text_faint),
            };
            // The name gives way to a narrow strip (cut with `…`) and the state after it never does: the chip is there to say the state.
            let (place, state) = super::strip::computer_words_apart(&name, link);
            let state = state.map(|state| SharedString::from(format!("\u{b7} {state}")));
            let place = SharedString::from(place.to_string());
            let chip = named(
                div()
                    .id("chat-footer-env-pill")
                    .flex_none()
                    .max_w(px(COMPUTER_MAX))
                    .overflow_hidden()
                    .h(px(CHIP))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .shaped(Form::Chip)
                    .bg(theme.chip)
                    .text_size(px(META))
                    .text_color(ink)
                    .child(glyph(assets::SERVER, crate::controls::ICON_SMALL, ink))
                    .child(div().min_w_0().truncate().child(place))
                    .children(state.map(|state| div().flex_none().child(state)))
                    .child(div().w(px(6.0)).h(px(6.0)).shaped(Form::Round).bg(dot_color).flex_none()),
                || "chat-footer-env".to_string(),
            );
            chips.push(chip.into_any_element());
        }
        // The subscription, quietly, where the chip of the bar does not say it and the Thread is not empty (`limits_strip`).
        match self.limits_strip(cx) {
            Some(strip) => chips.push(strip),
            None => forget_named("chat-limits"),
        }
        // What plugins put under the field (`composer.line`), the last of the strip: one quiet line each, none in the empty Thread (`plugin_line`).
        chips.extend(self.plugin_line_chips(cx));
        if chips.is_empty() {
            forget_named("chat-footer-bar");
            return None;
        }
        Some(
            named(
                div()
                    .w_full()
                    .min_w_0()
                    .mt(px(field::FOOT_GAP))
                    .h(px(CHIP + 4.0))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .gap(px(S1))
                            .children(chips),
                    ),
                || "chat-footer-bar".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(path: &str, added: usize, removed: usize) -> Item {
        let mut details = vec![Detail::File(path.to_string())];
        details.extend((0..removed).map(|at| Detail::Removed(format!("old {at}"))));
        details.extend((0..added).map(|at| Detail::Added(format!("new {at}"))));
        Item::Tool(chat::Tool {
            id: path.into(),
            title: format!("Edited {path}"),
            kind: "edit".into(),
            state: chat::ToolState::Done,
            details,
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn user() -> Item {
        Item::User { text: "go".into(), queued: false, files: Vec::new() }
    }

    #[test]
    fn a_bar_goes_with_the_row_it_was_put_over_when_the_list_moves_it_or_stops_drawing_it() {
        assert!(!row_moved(120.0, Some(120.0)), "the row stands where it stood");
        assert!(!row_moved(120.0, Some(120.4)), "a row laid out again to the same place differs by less than half a point");
        assert!(row_moved(120.0, Some(121.0)), "a scroll of a point is a scroll");
        assert!(row_moved(120.0, Some(80.0)), "up as well as down");
        assert!(row_moved(120.0, None), "a row that is not drawn has moved out of the window");
    }

    fn footer() -> Item {
        Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 1 }
    }

    #[test]
    fn the_strip_names_the_computer_the_agent_is_on_and_remote_where_it_has_no_name() {
        // A session on this Mac has no chip in the strip at all (`strip_items` draws it only for `!local`), so there is no word for this Mac here.
        assert_eq!(computer_words(Some("devbox")), "devbox");
        assert_eq!(computer_words(Some("  build box  ")), "build box", "the blanks round a name are not part of it");
        assert_eq!(computer_words(None), "Remote", "a computer that is not named is not given a name");
        assert_eq!(computer_words(Some("   ")), "Remote");
    }

    #[test]
    fn what_a_conversation_changed_is_counted_once_for_each_file_and_only_where_a_turn_has_ended() {
        let items = vec![user(), tool("a.rs", 3, 1), footer(), user(), tool("a.rs", 1, 0), tool("b.rs", 2, 2), footer()];
        assert_eq!(session_changes(&items, ""), (2, 6, 3), "a file that two turns changed is one file; its lines are all of them");
        let running = vec![user(), tool("a.rs", 3, 1), footer(), user(), tool("b.rs", 5, 5)];
        assert_eq!(session_changes(&running, ""), (1, 3, 1), "a turn that has not ended has no card, and no pill");
        assert_eq!(session_changes(&[user(), footer()], ""), (0, 0, 0));
    }

    #[test]
    fn the_head_says_the_lines_of_the_changes_that_no_commit_was_asked_for_and_none_before_there_are_any() {
        let mut pills = Pills::default();
        assert_eq!(pills.lines(), None, "nothing was looked at yet");
        let mut items = vec![user(), tool("a.rs", 3, 1), footer()];
        pills.due(&items, "");
        assert_eq!(pills.lines(), Some((3, 1)), "the same lines that the offer to commit reads");
        pills.ask();
        assert_eq!(pills.lines(), None, "what a commit was asked for is not told again");
        items.extend([user(), tool("b.rs", 1, 0), footer()]);
        pills.due(&items, "");
        assert_eq!(pills.lines(), Some((4, 1)), "a turn that changes more brings them back, all of them");
    }

    #[test]
    fn the_pills_come_with_changes_stay_away_from_what_was_asked_to_commit_and_come_back_with_more() {
        let mut pills = Pills::default();
        let mut items = vec![user(), footer()];
        assert_eq!(pills.due(&items, ""), None, "no change, no pills");
        items = vec![user(), tool("a.rs", 3, 1), footer()];
        assert_eq!(pills.due(&items, ""), Some((1, 3, 1)));
        pills.ask();
        assert_eq!(pills.due(&items, ""), None, "what a commit was asked for is not offered again");
        items.extend([user(), tool("b.rs", 1, 0), footer()]);
        assert_eq!(pills.due(&items, ""), Some((2, 4, 1)), "a turn that changes more brings them back");
        items.truncate(2);
        assert_eq!(pills.due(&items, ""), None, "a conversation that is cut back to before its changes has none");
    }

    #[test]
    fn the_line_under_an_answer_counts_the_background_tasks_that_ended_well() {
        let child = |id: &str, state: chat::ToolState| {
            Item::Tool(chat::Tool {
                id: id.into(),
                title: format!("Task {id}"),
                kind: chat_tools::SUBAGENT.into(),
                state,
                details: Vec::new(),
                whole: Vec::new(),
                parent: None,
                agent: Some("explore".into()),
                args: None,
                purpose: None,
            })
        };
        let items = vec![
            user(),
            child("a", chat::ToolState::Done),
            tool("a.rs", 1, 0),
            child("b", chat::ToolState::Done),
            child("c", chat::ToolState::Running),
            child("d", chat::ToolState::Failed),
            footer(),
            user(),
            child("e", chat::ToolState::Done),
            footer(),
        ];
        assert_eq!(finished_children(&items, 0, 6), 2, "two ended well, one is at work and one failed");
        assert_eq!(finished_children(&items, 0, 9), 1, "the tasks of an earlier turn are not this turn's");
        assert_eq!(finished_children(&[user(), tool("a.rs", 1, 0), footer()], 0, 2), 0);
        assert_eq!(finished_words(0), None);
        // Mended to the new fact (b4870): the line is worded as Cursor words it, a verb and what it was done to, `Monitored` and `background task, 1 complete`.
        assert_eq!(finished_words(1), Some(("Monitored".to_string(), "background task, 1 complete".to_string())));
        assert_eq!(finished_words(3), Some(("Monitored".to_string(), "background tasks, 3 complete".to_string())));
    }

    #[test]
    fn the_pin_the_plan_and_the_strip_over_the_field_never_name_two_different_turns() {
        use crate::acp::StepStatus::{Doing, Done, Pending};
        let plan = |steps: &[crate::acp::StepStatus]| Item::Plan(steps.iter().map(|&status| chat::Step { what: "step".into(), status }).collect());
        // Rows 0 to 3: a turn with a plan that ended. Rows 4 to 6: a turn with no plan. Rows 7 to 12: the turn that goes on, in which a second
        // message of the person (row 10) was taken in, and its plan (row 8, said again in row 12) is the one that is at work.
        let items = vec![
            user(),
            plan(&[Done, Doing]),
            Item::Said("one".into()),
            footer(),
            user(),
            Item::Said("two".into()),
            footer(),
            user(),
            plan(&[Doing, Pending]),
            Item::Said("three".into()),
            user(),
            Item::Said("and a little more".into()),
            plan(&[Done, Doing]),
        ];
        let live = chat::run_start(&items, 0);
        assert_eq!(live, 7, "the turn that goes on begins after the last footer, not after the message that was taken into it");
        let strip = chat_tools::strip(&items, 0, true).expect("the plan of the turn that goes on is pinned over the field");
        assert_eq!(strip.item, 12, "the strip is of the plan at its last telling, which is the card of it (rows are told again in place)");
        assert_eq!(chat::plan_at_work_in(&items, 0), Some(strip.item), "and the card that is open is the same row");
        // Mended to the new fact (Cursor's rule, `stand::pinned_item`): the message that sticks is the last one that begins at or above the top of the list, with the rows from `first` on drawn,
        // the first of them begun above the top.
        let pinned_over = |first: usize| {
            let rows: Vec<(usize, f32, f32)> = (first..items.len()).map(|ix| (ix, (ix - first) as f32 * 100.0 - 50.0, (ix - first) as f32 * 100.0 + 50.0)).collect();
            stand::pinned_item(&items, &rows, 0.0)
        };
        for first in live..items.len() {
            if let Some(pinned) = pinned_over(first) {
                let (of_pin, of_strip) = (chat::run_of(&items, 0, pinned).unwrap(), chat::run_of(&items, 0, strip.item).unwrap());
                assert_eq!(of_pin.start, of_strip.start, "the message that sticks over row {first} is of the turn of the strip");
            }
        }
        // Over an older turn another message sticks, as it always did; the strip over the field is the live turn's still, and says so by being
        // where the field is, not by being under that message.
        assert_eq!(pinned_over(2), Some(0));
        assert_eq!(pinned_over(5), Some(4));
    }

    #[test]
    fn the_card_says_the_words_of_the_message_or_what_went_with_them() {
        assert_eq!(prompt_words("  fix the build \n", 0), "fix the build");
        assert_eq!(prompt_words("fix", 3), "fix");
        assert_eq!(prompt_words("", 1), "1 attached file");
        assert_eq!(prompt_words(" ", 4), "4 attached files");
        assert_eq!(prompt_words("", 0), "");
    }

    #[test]
    fn a_frame_is_asked_for_only_when_the_first_row_in_sight_is_not_the_one_the_card_was_made_for() {
        let mut spans = Spans::default();
        spans.begin(100.0, 600.0);
        assert!(!spans.note(3, 20.0, 90.0), "a row that ends above the top is not in sight");
        assert!(!spans.note(4, 90.0, 101.0), "a row that ends a point below the top is not in sight either");
        assert!(spans.note(5, 101.0, 160.0), "the first row below the top is not the one on show (there is none yet)");
        assert!(!spans.note(6, 160.0, 300.0), "the rows after it say nothing");
        assert_eq!(spans.first_shown(), Some(5));
        assert_eq!(spans.row_at(120.0), Some(5), "the row that a height is in");
        assert_eq!(spans.row_at(160.0), Some(6), "a row is as high as it reaches, and not a point more");
        assert_eq!(spans.row_at(500.0), None);
        // The same frame again: nothing is new.
        spans.begin(100.0, 600.0);
        assert!(!spans.note(3, 20.0, 90.0));
        assert!(!spans.note(5, 101.0, 160.0), "the card on show is made of this row");
        // The list moved by a row.
        spans.begin(100.0, 600.0);
        assert!(spans.note(6, 90.0, 150.0));
        assert!(!spans.note(7, 150.0, 400.0));
    }

    #[test]
    fn a_row_that_the_frame_before_drew_is_known_to_have_been_drawn_while_the_rows_of_this_frame_are_laid_out() {
        let mut spans = Spans::default();
        assert!(!spans.was_drawn(5), "nothing was drawn yet");
        spans.begin(100.0, 600.0);
        spans.note(5, 101.0, 160.0);
        assert!(spans.was_drawn(5), "a row that is drawn in this frame was drawn");
        // The next frame begins, and the rows of the one before are what it is told apart from a row that came by, though none is drawn in it yet.
        spans.begin(100.0, 600.0);
        assert!(spans.was_drawn(5), "the frame before drew it");
        assert!(!spans.was_drawn(6), "and it did not draw this one");
        spans.begin(100.0, 600.0);
        assert!(!spans.was_drawn(5), "two frames ago is no frame before: a row that has not been drawn since is one that comes");
    }

    #[test]
    fn a_card_is_in_sight_when_forty_points_of_it_are_over_the_list_or_all_of_it_where_it_is_lower() {
        // The list runs from 100 to 500. (where the card was drawn, whether it is in sight, why)
        let table = [
            ((200.0, 400.0), true, "all of it is over the list"),
            ((20.0, 140.0), true, "its last 40 points are over the top of the list"),
            ((20.0, 139.0), false, "39 points are not enough"),
            ((460.0, 700.0), true, "its first 40 points are over the bottom of the list"),
            ((470.0, 700.0), false, "30 points are not enough"),
            ((100.0, 124.0), true, "a card of 24 points that is all over the list is in sight"),
            ((90.0, 114.0), false, "a card of 24 points of which 14 are over the list is not"),
            ((510.0, 600.0), false, "under the list"),
            ((0.0, 90.0), false, "over the list"),
        ];
        for ((top, bottom), want, why) in table {
            let mut spans = Spans::default();
            spans.begin(100.0, 500.0);
            spans.note(4, top, bottom);
            assert_eq!(spans.in_sight(4), want, "{why}: drawn from {top} to {bottom}");
        }
        let mut spans = Spans::default();
        spans.begin(100.0, 500.0);
        spans.note(3, 120.0, 200.0);
        assert!(!spans.in_sight(4), "a card that was not drawn at all is further away than the rows that are built round the screen");
        // A card of two blocks (a long answer is cut into rows) is in sight by both of them together.
        spans.note_part(5, 440.0, 480.0, false);
        spans.note_part(5, 480.0, 560.0, true);
        assert!(spans.in_sight(5), "60 points of the two blocks are over the list");
    }

    #[test]
    fn a_card_that_is_in_sight_stays_in_it_until_none_of_it_is_over_the_list_and_one_that_is_out_comes_in_at_forty_points() {
        // The list runs from 100 to 500 and the card is 200 points tall, drawn from `top`: the part over the top of the list is `top + 200 - 100`.
        let frame = |spans: &mut Spans, top: f32| {
            spans.begin(100.0, 500.0);
            spans.note(4, top, top + 200.0);
        };
        let mut spans = Spans::default();
        frame(&mut spans, -70.0);
        assert!(!spans.watch(4), "30 points over the list are not enough for a card that was out of sight");
        frame(&mut spans, -60.0);
        assert!(spans.watch(4), "40 points are");
        frame(&mut spans, -90.0);
        assert!(spans.watch(4), "10 points are enough for a card that was in sight: the same card at the same place is not in sight and out of it by what it was before");
        frame(&mut spans, -99.0);
        assert!(spans.watch(4), "one point is the least that keeps it");
        assert!(!spans.card_moved(), "the card is where the window took it to be");
        frame(&mut spans, -100.0);
        assert!(!spans.watch(4), "none of it is over the list");
        frame(&mut spans, -90.0);
        assert!(!spans.watch(4), "10 points do not bring it back: it was out of sight");
        frame(&mut spans, -60.0);
        assert!(spans.watch(4), "40 do");
        // What is remembered is the newest few: a ninth card is the one that makes the oldest forgotten, and what was forgotten was out of sight.
        for ix in 10..10 + LATCHED {
            spans.take(ix, true);
        }
        assert!(!spans.was_sighted(4));
    }

    #[test]
    fn one_more_frame_is_asked_for_once_when_the_card_that_a_line_over_the_field_stands_in_for_comes_into_sight_or_goes_out_of_it() {
        let frame = |spans: &mut Spans, rows: &[(usize, f32, f32)]| {
            spans.begin(100.0, 500.0);
            for (ix, top, bottom) in rows {
                spans.note(*ix, *top, *bottom);
            }
        };
        let mut spans = Spans::default();
        assert!(spans.watch(4), "nothing was drawn yet: the card is taken to be in sight, and a line is not shown for what is not known");
        assert!(!spans.card_moved(), "no frame has said where the rows are");
        // The card on show is made of row 3 (`first_shown`), so that what the rows say of it is no reason for a frame; the card that is
        // watched is below the rows that were drawn, so it is not in sight after all.
        frame(&mut spans, &[(3, 101.0, 200.0)]);
        spans.first_shown();
        frame(&mut spans, &[(3, 101.0, 200.0)]);
        assert!(spans.card_moved(), "the card is out of sight, and the line was left out for it");
        assert!(!spans.card_moved(), "once for a frame");
        // The window draws again and watches the card as it is now.
        assert!(!spans.watch(4));
        frame(&mut spans, &[(3, 101.0, 200.0)]);
        assert!(!spans.card_moved(), "the card is where the window took it to be");
        // The list is scrolled and the card is over it.
        frame(&mut spans, &[(3, 101.0, 150.0), (4, 150.0, 300.0)]);
        assert!(spans.card_moved(), "the card came into sight");
        assert!(spans.watch(4));
        frame(&mut spans, &[(3, 101.0, 150.0), (4, 150.0, 300.0)]);
        assert!(!spans.card_moved());
        // No line stands in for a card on a frame: a card that moves says nothing.
        spans.unwatch();
        frame(&mut spans, &[(3, 101.0, 200.0)]);
        assert!(!spans.card_moved());
    }

    #[test]
    fn a_card_that_is_made_after_the_last_frame_is_taken_to_be_in_sight_for_the_frame_that_decides_and_a_frame_is_asked_for_where_it_is_not() {
        let frame = |spans: &mut Spans, items: usize, rows: &[(usize, f32, f32)]| {
            spans.begin(100.0, 500.0);
            // The first row that reaches into the list is the one that the sticky card on show was made for, as in the frame before, so that this frame does not ask for one more on that account
            // (`note`): only the card that is watched may ask.
            spans.shown = rows.iter().find(|(_, _, bottom)| *bottom > 101.0).map(|(ix, ..)| *ix);
            for (ix, top, bottom) in rows {
                spans.note(*ix, *top, *bottom);
            }
            spans.drawn = Some(items);
        };
        let mut spans = Spans::default();
        // The last frame drew six items (0 to 5). The turn ends and its card is the item 6, which no frame has drawn: the pill over the field must not be said for it.
        frame(&mut spans, 6, &[(4, 101.0, 200.0), (5, 200.0, 300.0)]);
        assert!(spans.watch(6), "a card that is later than every item of the last frame is not known to be out of sight");
        assert!(spans.watch(7), "and neither is one that is later still");
        assert!(!spans.in_sight(6), "what the rows say of it is that nothing was drawn");
        // The frame that has it draws it at the end of the list: the window took it to be in sight, and it is.
        spans.watch(6);
        frame(&mut spans, 7, &[(4, 101.0, 200.0), (5, 200.0, 300.0), (6, 300.0, 420.0)]);
        assert!(!spans.card_moved(), "no frame is asked for: the card is where the window took it to be");
        // The same card for a reader who is far up the Thread: the item 6 is made, the list is not drawn down to it, and the pill is to be said after all, in a frame of its own.
        let mut spans = Spans::default();
        frame(&mut spans, 6, &[(1, 101.0, 200.0), (2, 200.0, 300.0)]);
        assert!(spans.watch(6));
        frame(&mut spans, 7, &[(1, 101.0, 200.0), (2, 200.0, 300.0)]);
        assert!(spans.card_moved(), "the card is not in sight, so one more frame is asked for, and it says the pill");
        assert!(!spans.watch(6), "that frame takes it as it is");
        // A card that was there when the last frame was drawn and was not drawn is out of sight, as it always was.
        let mut spans = Spans::default();
        frame(&mut spans, 7, &[(1, 101.0, 200.0), (2, 200.0, 300.0)]);
        assert!(!spans.watch(6));
    }

    #[test]
    fn the_line_that_ends_a_stopped_turn_asks_for_a_frame_when_it_goes_out_of_sight_so_that_the_head_can_say_the_word() {
        let frame = |spans: &mut Spans, rows: &[(usize, f32, f32)]| {
            spans.begin(100.0, 500.0);
            for (ix, top, bottom) in rows {
                spans.note(*ix, *top, *bottom);
            }
        };
        let mut spans = Spans::default();
        frame(&mut spans, &[(8, 101.0, 140.0)]);
        spans.first_shown();
        // The line is the last row and it is in sight: the head leaves the word to it.
        frame(&mut spans, &[(8, 101.0, 140.0), (9, 440.0, 480.0)]);
        spans.watch_line(9);
        assert!(spans.sighted(9));
        frame(&mut spans, &[(8, 101.0, 140.0), (9, 440.0, 480.0)]);
        assert!(!spans.card_moved(), "the line is where the head took it to be");
        // The list is scrolled to the start of the thread: the line is not drawn, and the head is to say the word.
        frame(&mut spans, &[(8, 101.0, 140.0)]);
        assert!(spans.card_moved(), "the line went out of sight");
        spans.watch_line(9);
        assert!(!spans.sighted(9), "the head says Stopped now");
        frame(&mut spans, &[(8, 101.0, 140.0)]);
        assert!(!spans.card_moved());
        // A thread whose last turn was not stopped watches nothing.
        spans.unwatch();
        frame(&mut spans, &[(8, 101.0, 140.0), (9, 440.0, 480.0)]);
        assert!(!spans.card_moved());
    }

    #[test]
    fn the_card_of_the_changes_is_in_the_row_of_the_last_turn_that_changed_files() {
        let one = vec![user(), tool("a.rs", 1, 0), footer(), user(), footer()];
        assert_eq!(last_changes_card(&one, ""), Some(2), "a later turn that changed nothing has no card");
        let two = vec![user(), tool("a.rs", 1, 0), footer(), user(), tool("b.rs", 1, 0), footer()];
        assert_eq!(last_changes_card(&two, ""), Some(5));
        assert_eq!(last_changes_card(&[user(), tool("a.rs", 1, 0)], ""), None, "a turn that has not ended has no card");
        assert_eq!(last_changes_card(&[user(), footer()], ""), None);
        assert_eq!(last_changes_card(&[], ""), None);
    }

    #[test]
    fn the_end_of_the_conversation_is_as_far_below_the_list_as_its_last_row_reaches() {
        let mut spans = Spans::default();
        spans.begin(100.0, 600.0);
        spans.note(8, 450.0, 520.0);
        assert_eq!(spans.end_of(8), Some((0.0, 70.0)), "a last row that ends above the bottom is no distance away");
        spans.begin(100.0, 600.0);
        spans.note(8, 560.0, 640.0);
        assert_eq!(spans.end_of(8), Some((40.0, 80.0)), "40 points below the bottom, and 80 high");
        assert_eq!(spans.end_of(9), None, "a last row that was not drawn is far");
    }

    #[test]
    fn the_gap_to_the_end_keeps_the_room_that_the_distance_to_it_leaves_out() {
        let mut spans = Spans::default();
        spans.begin(100.0, 600.0);
        spans.note(8, 450.0, 520.0);
        assert_eq!(spans.end_gap(8), Some(-80.0), "a last row that ends 80 points above the bottom has 80 points of room under it");
        spans.begin(100.0, 600.0);
        spans.note(8, 560.0, 640.0);
        assert_eq!(spans.end_gap(8), Some(40.0), "and one that ends 40 points below it is that far from the end");
        assert_eq!(spans.end_gap(9), None, "a last row that was not drawn has none");
    }

    #[test]
    fn the_pill_of_tools_names_what_the_level_gives() {
        use crate::config::ChatTools;
        assert_eq!(tools_words(ChatTools::None), None, "no tools, no pill");
        // The tools of a plugin come with every level that has tools at all (read only: the ones the plugin says only read).
        assert_eq!(tools_words(ChatTools::Read).as_deref(), Some("panes, browser, project, plugins (read only)"));
        assert_eq!(tools_words(ChatTools::Panes).as_deref(), Some("panes, browser, project, plugins"));
        assert_eq!(tools_words(ChatTools::All).as_deref(), Some("panes, browser, screen, project, publish, plugins"));
    }

    #[test]
    fn a_file_is_known_by_its_bare_name_and_by_its_folder_only_where_two_would_be_the_same() {
        assert_eq!(dirs_shown(&["src/actions.rs", "src/browser_view.rs"]), ["", ""]);
        assert_eq!(dirs_shown(&["src/a/mod.rs", "src/b/mod.rs", "src/lib.rs"]), ["src/a/", "src/b/", ""]);
        assert_eq!(dirs_shown(&["mod.rs", "src/mod.rs"]), ["", "src/"]);
        assert!(dirs_shown(&[]).is_empty());
    }

    #[test]
    fn what_is_written_on_the_new_surfaces_is_read_on_them_in_every_scheme() {
        let mut wrong = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let (ground, field, chip) = (pane(theme), field_ground(theme), over(theme.chip, pane(theme)));
            let mut check = |what: &str, ink: gpui_kit::Hsla, on: gpui_kit::Hsla| {
                let got = contrast(ink, on);
                if got < READABLE {
                    wrong.push(format!("{}: {what} is {got:.2}", scheme.name));
                }
            };
            // The send: the arrow is the ground of the pane and the fill is the colour of the words, at rest, pointed at and pressed.
            let (hover, press) = crate::controls::deep_states(theme.text, ground);
            for (state, fill) in [("at rest", theme.text), ("pointed at", hover), ("pressed", press)] {
                check(&format!("the arrow of the send {state}"), ground, fill);
            }
            check("the strip under the field", dim(theme), ground);
            check("the tools pill", dim(theme), chip);
            check("the + counts on the pills", green(theme), field);
            check("the \u{2212} counts on the pills", red(theme), field);
            check("the words of the card that sticks", theme.text, field);
            check("the arrow of the card that sticks", dim(theme), field);
            check("the words of the menu of a selection", theme.text, field);
            check("the line of finished tasks", dim(theme), ground);
            check("the mark of finished tasks", legible_on(theme.ok, ground, theme), ground);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_words_of_the_card_of_a_turns_files_are_read_on_its_ground_in_every_scheme() {
        use super::thread_card::{Seat, figure_ink};
        let mut wrong = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let card = Seat::Turn.ground(theme);
            for (what, ink) in [
                ("the title, the names and the quiet words", dim(theme)),
                ("+ counts", figure_ink("+3", Seat::Turn, theme)),
                ("\u{2212} counts", figure_ink("\u{2212}2", Seat::Turn, theme)),
                ("the words of the row that says what is left", legible_on(theme.text_dim, card, theme)),
            ] {
                let got = contrast(ink, card);
                if got < READABLE {
                    wrong.push(format!("{}: {what} are {got:.2}", scheme.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn split_rows_merge_their_span_and_only_report_end_when_the_final_block_is_drawn() {
        let mut spans = Spans::default();
        spans.begin(100.0, 500.0);
        spans.note_part(1, 120.0, 220.0, false);
        spans.note_part(1, 230.0, 340.0, false);
        assert_eq!(spans.row_at(225.0), Some(1), "merged span covers the gap between blocks of the same item");
        assert_eq!(spans.end_of(1), None, "end_of is None when the final block of a split item is below the viewport");

        spans.note_part(1, 350.0, 480.0, true);
        assert_eq!(spans.end_of(1), Some((0.0, 130.0)), "end_of uses the final block's bounds once drawn");
    }
}

#[cfg(test)]
mod pick_tests;

#[cfg(test)]
mod complete_tests;
