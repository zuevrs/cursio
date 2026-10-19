//! The strip at the side of a Thread: a short stack of faint dashes at the pane's right edge, one for each message the person wrote. A
//! pointer on it brings a panel with the list of the messages in two tabs (what the person wrote, what the agent answered), and a press
//! on a dash or on a row takes the Thread there (`ChatView::reveal`). It is variant B of the study of 2026-10-19, drawn after bb.
//!
//! What the strip shows comes from the items of the log (`log.items`) and never from the rows that are drawn: the list is virtual and a
//! long Thread is built from its last items only (`chat_msgs::FIRST`), so the dashes of a Thread of 500 are all there, and a press on
//! one of the older ones builds the earlier rows first (`reveal` does). This file has two layers: the plain rules (no drawing: what
//! counts as a message, where the person is, when the strip hides, what a row says), which the unit tests of
//! `tests/history_rail.rs` hold, and the strip's own view.

use super::*;
use gpui_kit::canvas;
use std::cell::Cell;
use std::rc::Rc;

// ---- the numbers -------------------------------------------------------------------------------------------------------------------

/// The kit's scrollbar track: 16 points at the pane's right edge (`gpui-base-0.7.3/src/scrollbar.rs`: `WIDTH = 4 * 2 + 8`); in it is the
/// thumb, 6 points wide (8 while it is pointed at), 4 points in from the edge. The strip ends where the track begins.
pub(super) const TRACK: f32 = 16.0;
/// The one named frame of the strip: a press anywhere on it goes to the nearest dash, so the 24-point rule of controls holds for it.
pub(super) const FRAME: f32 = 28.0;
/// A few points of air between the frame and the column of the Thread.
pub(super) const AIR: f32 = 4.0;
/// How many messages there must be for the strip to be of any use.
pub(super) const LEAST: usize = 3;
/// How many dashes the stack has at most: more messages are thinned (`thinned`).
pub(super) const MOST: usize = 20;
/// How close to the end of the list the person is, in points, for the strip to say that the person is at the last message.
pub(super) const BOTTOM: f32 = 25.0;
/// How far under the point where `reveal` lands a row a message must begin, in points, to be the one that is read: a row that has
/// landed is a few tenths of a point off its place, and the message after it is a row and an answer further down.
pub(super) const SLACK: f32 = 4.0;

/// The narrowest pane that shows the strip: the column of the Thread and, on each side of it, the scroll bar's track, the frame and some
/// air (780 + 2 x (16 + 28 + 4) = 876). A pane that is narrower has no free edge, and the strip would stand over the words.
pub(super) fn hides_below() -> f32 {
    COLUMN + 2.0 * (TRACK + FRAME + AIR)
}

// ---- what counts ------------------------------------------------------------------------------------------------------------------

/// The items that are messages of the person: the queued ones wait in a strip over the field and are not in the list yet.
pub(super) fn marks_of(items: &[Item]) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(ix, _)| ix).collect()
}

/// The items that are answers of the agent: what it said, with words in it (what it did, thought or asked is not a message).
pub(super) fn answers_of(items: &[Item]) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Said(text) if !text.trim().is_empty())).map(|(ix, _)| ix).collect()
}

/// Whether the message at the item `ix` is older than what the Thread has built (`from` is the first item it built): it has no row, it is
/// above every row there is, and a press on it widens the built part before it goes there.
pub(super) fn older_than_cut(ix: usize, from: usize) -> bool {
    ix < from
}

/// At most `most` of the `n` dashes, evenly spread, with the first, the last and the active one always among them.
pub(super) fn thinned(n: usize, active: usize, most: usize) -> Vec<usize> {
    if n <= most || most < 3 {
        return (0..n).collect();
    }
    let mut keep: Vec<usize> = (0..most).map(|i| (i * (n - 1) + (most - 1) / 2) / (most - 1)).collect();
    keep.dedup();
    if !keep.contains(&active) {
        // The nearest of the middle ones gives way: the first and the last never do.
        let last = keep.len() - 1;
        let at = (1..last).min_by_key(|&i| keep[i].abs_diff(active)).unwrap_or(1);
        keep[at] = active;
        keep.sort_unstable();
        keep.dedup();
    }
    keep
}

// ---- where the person is ----------------------------------------------------------------------------------------------------------

/// Where the rows of the list were drawn the last time: each as its item and the heights it reaches from and to (`cursor::Spans`).
pub(super) type Rows = [(usize, f32, f32)];

/// Whether the person is at the end of the list: it is not scrolled up (it follows the end, or all of it fits), or what ends the
/// conversation is no more than `BOTTOM` points under the bottom of the list (`distance`, from `Spans::end_of`: none where the last row
/// was not drawn, which is when it is further away than that).
pub(super) fn at_end(scrolled_up: bool, distance: Option<f32>) -> bool {
    !scrolled_up || distance.is_some_and(|below| below <= BOTTOM)
}

/// Which of `marks` (items, in order) the person is at: the last one that begins at or above `line` (a height in the window, a little
/// under where `reveal` lands a row), and the last of them when the list is at its end. A message that is older than the cut has no row
/// and is above all that are drawn, and so is one that is before the first row that was drawn. Where the first message is under the line
/// (the top of the Thread) the person is at the first. `None` where there is no message.
pub(super) fn reading_at(marks: &[usize], from: usize, rows: &Rows, line: f32, at_end: bool) -> Option<usize> {
    let last = marks.len().checked_sub(1)?;
    // Nothing drawn yet, or the end in sight: the person is where a Thread is read as it grows.
    let Some(&(first_drawn, ..)) = rows.first().filter(|_| !at_end) else { return Some(last) };
    let above = |ix: usize| {
        older_than_cut(ix, from) || ix < first_drawn || rows.iter().find(|(at, ..)| *at == ix).is_some_and(|(_, top, _)| *top <= line)
    };
    Some(marks.partition_point(|&ix| above(ix)).saturating_sub(1))
}

/// Whether the whole Thread is in view: nothing is left out before the built part (`from` is 0), the first row that was drawn is the first
/// row there is (`first`: the first item that has one; the list draws the rows that are in sight and no others, so a first row that begins
/// under the top of the list says nothing by itself), it begins at or under the top of the list, and the last row ends no lower than the
/// bottom of it (`below`, from `Spans::end_of`: none where the last row was not drawn).
pub(super) fn fits_on_screen(from: usize, first: Option<usize>, rows: &Rows, top: f32, below: Option<f32>) -> bool {
    let Some(&(drawn, row_top, _)) = rows.first() else { return false };
    from == 0 && first == Some(drawn) && row_top >= top - 0.5 && below.is_some_and(|below| below <= 0.5)
}

// ---- when it hides ----------------------------------------------------------------------------------------------------------------

/// Why the strip is not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hidden {
    /// Fewer than `LEAST` messages, which is what a pane that holds no Thread (a Terminal) has.
    Few,
    /// The pane's width is not known yet: the strip is drawn from the second frame on, so that a pane that is too narrow for it never
    /// shows it for one.
    Unmeasured,
    /// A pane narrower than `hides_below()`.
    Narrow,
    /// The whole Thread is in view: there is nothing to move through.
    Fits,
}

/// Why the strip is not drawn for a Thread of `messages` messages in a pane `width` points wide (`None`: not measured yet), the whole of
/// which is in view where `fits`; `None` where it is drawn.
pub(super) fn hidden_for(messages: usize, width: Option<f32>, fits: bool) -> Option<Hidden> {
    if messages < LEAST {
        return Some(Hidden::Few);
    }
    match width {
        None => Some(Hidden::Unmeasured),
        Some(width) if width < hides_below() => Some(Hidden::Narrow),
        Some(_) if fits => Some(Hidden::Fits),
        Some(_) => None,
    }
}

// ---- what a row says ---------------------------------------------------------------------------------------------------------------

/// The most characters that a row keeps: it shows two lines of its message, and no row has room for more.
const WORDS: usize = 160;
/// How much of a long answer is read to find the words of its row: it can be tens of thousands of characters, and a row shows two lines.
const READ: usize = 1_000;

/// The first two lines of `text` that have words in them, run together on one line and cut to `WORDS` characters.
fn two_lines(text: &str) -> String {
    let mut out = String::new();
    let mut chars = 0;
    for word in text.lines().map(str::trim).filter(|line| !line.is_empty()).take(2).flat_map(str::split_whitespace) {
        if chars >= WORDS {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
            chars += 1;
        }
        out.push_str(word);
        chars += word.chars().count();
    }
    out.chars().take(WORDS).collect()
}

/// What the row of a message of the person says: its first two lines, or, for a message with no words, what went along with it (the
/// picture or the pictures, or how many files).
pub(super) fn your_words(text: &str, files: &[String]) -> String {
    let words = two_lines(text);
    if !words.is_empty() {
        return words;
    }
    let pictures = files.iter().filter(|file| is_picture(Path::new(file))).count();
    match (pictures, files.len()) {
        (_, 0) => "Empty message".to_string(),
        (1, 1) => "Image".to_string(),
        (many, all) if many == all => format!("{many} images"),
        (_, all) => cursor::prompt_words("", all),
    }
}

/// What the row of an answer of the agent says: its first two lines with the marks of the words taken off (a heading's mark, `**`, a
/// link's brackets) and a block of code's fence and the word after it (`rust`) cut, so that a row never says "```rust pub fn".
pub(super) fn answer_words(markdown: &str) -> String {
    let head: String = markdown.chars().take(READ).collect();
    let words = two_lines(&chat_msgs::plain_of(&head));
    if words.is_empty() { two_lines(&head) } else { words }
}

// ---- the geometry ------------------------------------------------------------------------------------------------------------------

/// The room above the first dash and under the last, inside the frame.
const PAD: f32 = 6.0;
/// The distance between the middles of two dashes.
const PITCH: f32 = 11.0;
/// A dash is this wide and `THICK` high; the one that the person is at is `DASH_ON` wide.
const DASH: f32 = 12.0;
const DASH_ON: f32 = 20.0;
const THICK: f32 = 3.0;
/// The least air between the frame and the top or the foot of the room it stands in.
const EDGE: f32 = 12.0;

/// The height of the frame for `shown` dashes: the dashes, and the room above the first and under the last.
pub(super) fn frame_height(shown: usize) -> f32 {
    shown as f32 * PITCH + 2.0 * PAD
}

/// How many dashes a room `height` points tall holds, so that the stack, centred in it, never runs into its top or its foot (a card or a
/// strip that is docked over the composer takes room from the Thread, and the room is what is left): at most `MOST`, and never fewer
/// than `LEAST`.
pub(super) fn fit_most(height: f32) -> usize {
    (((height - 2.0 * (PAD + EDGE)) / PITCH).floor().max(0.0) as usize).clamp(LEAST, MOST)
}

/// Which of the `shown` dashes a press `y` points under the top of the frame is nearest to.
pub(super) fn nearest(y: f32, shown: usize) -> usize {
    (((y - PAD) / PITCH).floor().max(0.0) as usize).min(shown.saturating_sub(1))
}

/// How much of the text's colour a dash is: very little at rest, more for the one that the person is at, and more for all of them while
/// the pointer is in the strip's column, so that the strip is there to be found and out of the way otherwise.
pub(super) fn level(pointed: bool, at: bool) -> f32 {
    match (pointed, at) {
        (false, false) => 0.14,
        (false, true) => 0.42,
        (true, false) => 0.36,
        (true, true) => 0.90,
    }
}

/// The ink of a dash: the text of the theme over the pane at `level` (never the accent, never a box with some of it let through).
fn ink(theme: Theme, level: f32) -> gpui_kit::Hsla {
    mix(pane(theme), theme.text, level)
}

// ---- the strip's own view ----------------------------------------------------------------------------------------------------------

/// What the Thread tells the strip at every frame. The strip asks for a frame of its own only when what it is told, or what it measures,
/// is not what it was: a move of the pointer inside it asks for none.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Told {
    pub(super) theme: Theme,
    /// The first item that the Thread has built (`ChatView.from`).
    pub(super) from: usize,
    /// How far under the top of the list `reveal` lands a row: the list's padding, and the room of the drawer of to-dos where there is one.
    pub(super) inset: f32,
    /// The first and the last item that have a row: where the Thread begins and ends for the eye.
    pub(super) first: Option<usize>,
    pub(super) last: Option<usize>,
}

/// What the strip measures from the rows that were drawn.
#[derive(Clone, Copy, PartialEq, Default)]
struct Reading {
    /// Which of the person's messages is read: an index into `marks`.
    you: usize,
    /// The whole Thread is in view.
    fits: bool,
}

/// The strip for the frame that the Thread is making: the Thread tells it what it knows and gives the strip's view its place over the
/// transcript, above the composer, so that what is docked over the composer (an ask card, the plan) takes room from the transcript and
/// the strip, centred in what is left, goes up with it.
pub(super) fn draw(view: &ChatView, has_todos: bool, cx: &mut Context<ChatView>) -> AnyElement {
    forget_named("history-rail");
    let told = Told {
        theme: view.theme,
        from: view.from,
        inset: S4 + if has_todos { TODOS_ROOM } else { 0.0 },
        first: view.slots.iter().position(|slot| !matches!(slot.shown, Shown::Hidden)),
        last: last_drawn(&view.slots),
    };
    view.rail.update(cx, |rail, cx| rail.tell(told, cx));
    view.rail.clone().into_any_element()
}

/// The strip's view. It keeps what it needs of the Thread (the items that are the person's messages), what it measured of the
/// transcript it lies over, and where the pointer is.
pub(super) struct HistoryRail {
    terminal: Entity<Terminal>,
    chat: WeakEntity<ChatView>,
    spans: cursor::Seen,
    list: Entity<MessageScrollerState>,
    told: Told,
    /// The items that are the person's messages, as of the last frame of the Thread.
    marks: Rc<Vec<usize>>,
    /// How many items the Thread had then.
    items: usize,
    reading: Reading,
    /// The transcript as last measured: width and height.
    room: Option<(f32, f32)>,
    /// The frame as last drawn: left, top, width and height in the window.
    frame: Rc<Cell<(f32, f32, f32, f32)>>,
    /// The pointer is on the frame.
    over_frame: bool,
}

impl HistoryRail {
    pub(super) fn entity(
        terminal: &Entity<Terminal>,
        spans: &cursor::Seen,
        list: &Entity<MessageScrollerState>,
        chat: WeakEntity<ChatView>,
        theme: Theme,
        cx: &mut Context<ChatView>,
    ) -> Entity<Self> {
        let (terminal, spans, list) = (terminal.clone(), spans.clone(), list.clone());
        cx.new(|_| Self {
            terminal,
            chat,
            spans,
            list,
            told: Told { theme, from: 0, inset: S4, first: None, last: None },
            marks: Rc::default(),
            items: 0,
            reading: Reading::default(),
            room: None,
            frame: Rc::default(),
            over_frame: false,
        })
    }

    /// The Thread draws, and says what it knows. The messages are read again at each frame (they are a few hundred numbers); a frame is
    /// asked for only when they, or what else the Thread said, are not what they were.
    pub(super) fn tell(&mut self, told: Told, cx: &mut Context<Self>) {
        let mut changed = told != self.told;
        self.told = told;
        let (marks, items) = self.terminal.read(cx).chat().map_or((Vec::new(), 0), |log| (marks_of(&log.items), log.items.len()));
        if *self.marks != marks {
            self.marks = Rc::new(marks);
            changed = true;
        }
        self.items = items;
        if changed {
            cx.notify();
        }
    }

    /// The pointer came onto the frame or left it.
    fn over(&mut self, over: bool, cx: &mut Context<Self>) {
        if self.over_frame != over {
            self.over_frame = over;
            cx.notify();
        }
    }

    /// The Thread goes to the message at the item `item`.
    fn go(&mut self, item: usize, cx: &mut Context<Self>) {
        self.chat.update(cx, |chat, cx| chat.reveal(item, cx)).ok();
    }

    /// A mark over the whole transcript, with nothing to see: it says how big the transcript is and where the person is reading, and
    /// asks for one more frame when either is not what the frame that is being drawn was made with (the first frame knows neither).
    fn measure(&self, cx: &mut Context<Self>) -> AnyElement {
        let (rail, spans, list) = (cx.entity().downgrade(), self.spans.clone(), self.list.clone());
        let (marks, told) = (self.marks.clone(), self.told);
        let (room_then, reading_then) = (self.room, self.reading);
        canvas(
            move |bounds, _, cx| {
                let room = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let scrolled_up = list.read(cx).is_scrolled_up();
                let reading = {
                    let spans = spans.borrow();
                    let below = told.last.and_then(|last| spans.end_of(last)).map(|(below, _)| below);
                    let line = spans.top() + told.inset + SLACK;
                    Reading {
                        you: reading_at(&marks, told.from, spans.rows(), line, at_end(scrolled_up, below)).unwrap_or(0),
                        fits: fits_on_screen(told.from, told.first, spans.rows(), spans.top(), below),
                    }
                };
                let moved = room_then.is_none_or(|(width, height)| (width - room.0).abs() > 0.5 || (height - room.1).abs() > 0.5);
                if moved || reading != reading_then {
                    cx.defer(move |cx| {
                        rail.update(cx, |this, cx| {
                            this.room = Some(room);
                            this.reading = reading;
                            cx.notify();
                        })
                        .ok();
                    });
                }
            },
            |_, _, _, _| {},
        )
        // At the corner: an absolute child with no inset stands where it would have stood in the flow.
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

impl Render for HistoryRail {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.told.theme;
        let root = div().absolute().top_0().left_0().size_full().child(self.measure(cx));
        if hidden_for(self.marks.len(), self.room.map(|(width, _)| width), self.reading.fits).is_some() {
            // What the pointer was on is not there, and so it is not on it any more.
            self.over_frame = false;
            return root;
        }
        let room = self.room.unwrap_or_default();
        let at = self.reading.you.min(self.marks.len() - 1);
        let shown = thinned(self.marks.len(), at, fit_most(room.1));
        let items: Vec<usize> = shown.iter().map(|&k| self.marks[k]).collect();
        let bounds = self.frame.clone();
        let mut frame = div()
            .id("history-rail")
            .relative()
            .flex_none()
            .w(px(FRAME))
            .h(px(frame_height(shown.len())))
            .py(px(PAD))
            .flex()
            .flex_col()
            .cursor_pointer()
            .child(
                canvas(
                    move |now, _, _| bounds.set((f32::from(now.left()), f32::from(now.top()), f32::from(now.size.width), f32::from(now.size.height))),
                    |_, _, _, _| {},
                )
                // At the frame's own corner, and not where the padding that is left for the dashes would put it.
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_hover(cx.listener(|this, over: &bool, _, cx| this.over(*over, cx)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                let y = f32::from(event.position().y) - this.frame.get().1;
                this.go(items[nearest(y, items.len())], cx);
            }));
        for &k in &shown {
            let on = k == at;
            let dash = div().w(px(if on { DASH_ON } else { DASH })).h(px(THICK)).rounded_full().bg(ink(theme, level(self.over_frame, on)));
            let dash = named(dash, move || format!("history-rail-dash-{k}"));
            let dash = if on { named(dash, || "history-rail-active".to_string()) } else { dash };
            frame = frame.child(div().flex_none().w_full().h(px(PITCH)).flex().items_center().justify_center().child(dash));
        }
        // Centred in the room, at the edge of the pane beside the scroll bar's track.
        let side = div().absolute().top_0().bottom_0().right(px(TRACK)).w(px(FRAME)).flex().flex_col().justify_center().child(named(frame, || "history-rail".to_string()));
        root.child(side)
    }
}
