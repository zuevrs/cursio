//! The strip at the side of a Thread: a ruler of fine ticks at the pane's left edge, one for each message the person wrote. A pointer on it lights the
//! tick under it, which grows with its neighbours after it, and brings ONE small card beside it that says what the person wrote there and how the agent
//! began its answer; a press on a tick takes the Thread there (`ChatView::reveal`). It is Cursor's own strip, built from the owner's pictures of it (the
//! study `research39`, `build167`), and it took the place of a panel with the list of the messages in two tabs: the list of all of them is in Find and in the
//! Sessions panel. It stands at the left, which leaves the right edge to the scroll bar alone.
//!
//! What the strip shows comes from the items of the log (`log.items`) and never from the rows that are drawn: the list is virtual and a
//! long Thread is built from its last items only (`chat_msgs::FIRST`), so the messages of a Thread of 500 are all there for the strip to go along (it draws a window of them, one tick
//! for each, `window.rs`), and a press on one of the older ones builds the earlier rows first (`reveal` does). This file has four layers: the plain rules (no drawing: what counts as a
//! message, where the person is, when the strip hides, what a row says), which the unit tests of `tests/history_rail.rs` hold; the ticks as numbers
//! (`ticks.rs`, held by `tests/strip_ticks.rs`); which messages the ticks are for (`window.rs`, held by `tests/history_window.rs`); and the strip's own view, with its card (`card.rs`).

use super::*;
use gpui_kit::{ScrollEvent, canvas};
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

mod card;
mod ticks;
pub(super) mod window;

// The card's numbers and its text are for the drawing inside `card.rs` and for the tests, which reach them through this module.
#[cfg(test)]
pub(super) use card::*;
pub(super) use ticks::*;

// ---- the numbers -------------------------------------------------------------------------------------------------------------------

/// How far in from the pane's left edge the strip's frame stands: enough that its 28-point hit area is off the edge, and off the gap of a
/// divider where the pane is the second of a split. It was the width of the kit's scroll bar track (16 points, `gpui-base-0.7.3/src/scrollbar.rs`:
/// `WIDTH = 4 * 2 + 8`) when the strip stood beside the scroll bar at the right; the right edge is the scroll bar's alone now, and the rows keep
/// their own margin there (`S4`).
pub(super) const INSET: f32 = 8.0;
/// The one named frame of the strip: a press anywhere on it goes to the nearest tick, so the 24-point rule of controls holds for it.
pub(super) const FRAME: f32 = 28.0;
/// The air between the frame and the words where the margin is just wide enough for the strip (`MARGIN_LEAST`): 16, the margin of the rows, so the strip stands a margin
/// away from the words as the words stand from the pane's own edge.
pub(super) const AIR: f32 = 16.0;
/// How many messages there must be for the strip to be of any use: two, a message and the one to move to (a Thread of one has nowhere to go,
/// and a pane that holds no Thread has none). DSH Desktop, the program the owner named first, draws its strip from two messages as well.
pub(super) const LEAST: usize = 2;
/// How many ticks the strip has at most: a Thread of more messages is gone along through a window of this many (`window`). Cursor's strip has 31.
pub(super) const MOST: usize = 31;
/// The fewest ticks that the window of a Thread of more messages is cut to when the room is low: a message, the one before it and the one after. It is a rule of the room and not of how
/// many messages the strip needs (`LEAST`): a Thread of `LEAST` messages is drawn whole at any height.
const THINNEST: usize = 3;
/// How close to the end of the list the person is, in points, for the strip to say that the person is at the last message.
pub(super) const BOTTOM: f32 = 25.0;
/// How far under the point where `reveal` lands a row a message must begin, in points, to be the one that is read: a row that has
/// landed is a few tenths of a point off its place, and the message after it is a row and an answer further down.
pub(super) const SLACK: f32 = 4.0;

/// How much room the margin beside the column must hold for the strip to be drawn in it, and under it the strip is not drawn: the inset, the frame and the air before the words
/// (8 + 28 + 16 = 52, which is Cursor's number: its rail is hidden under 52 points of margin and stands in it as an absolute child, so that it moves nothing,
/// `m08602_conversation-minimap-room`). Ours took room from the words at the left from the first message on, and the column stepped aside for it; it stands in the room the column
/// leaves and takes none of it.
pub(super) const MARGIN_LEAST: f32 = INSET + FRAME + AIR;

/// How much room lies at the left of the column of a Thread `width` points wide, from the Thread's edge to the words: the margin of its class and, where the column is capped
/// (`column_cap`), half of what the cap leaves over, since the column stands in the middle. It is the room the strip stands in (`MARGIN_LEAST`), and nothing here depends on the
/// strip or on how many messages there are, so the column has the same two edges before the first message and after it.
pub(super) fn room_beside(width: f32) -> f32 {
    let column = (width - 2.0 * narrow::margin(narrow::class_of_thread(width))).clamp(0.0, column_cap());
    (width - column) / 2.0
}

// ---- what counts ------------------------------------------------------------------------------------------------------------------

/// The items that are messages of the person: the queued ones wait in a strip over the field and are not in the list yet, a prompt that
/// repeats a failed or stopped try before it (`Fold::Again`) has no row of its own in the Thread, and a prompt with neither words nor
/// attached files draws nothing. All of them, which is what the tests ask: the strip itself asks for what came after the last time
/// (`lists_from`).
#[cfg(test)]
pub(super) fn marks_of(items: &[Item]) -> Vec<usize> {
    marks_from(items, 0)
}

/// The items that are answers of the agent: what it said, with words or a block in it (what it did, thought or asked, or an empty fence
/// with no words inside, is not a message). All of them, as `marks_of`.
#[cfg(test)]
pub(super) fn answers_of(items: &[Item]) -> Vec<usize> {
    answers_from(items, 0)
}

/// The two lists for the items from `from` on, which is what `ChatLog::listed` asks for: the rest of each list is what it kept.
pub(super) fn lists_from(items: &[Item], from: usize) -> (Vec<usize>, Vec<usize>) {
    (marks_from(items, from), answers_from(items, from))
}

/// What the strip read, for a test to count: a frame that the Thread told it of, a time that the lists were made (the two are made together),
/// and an answer that was read to make the list of the agent's (the dear thing to read: a copy of its first words, a split into blocks and a
/// markdown strip). A strip that keeps its lists reads none of them at a frame at rest, and one answer for a token that grows it.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Scans {
    pub(super) frames: usize,
    pub(super) lists: usize,
    pub(super) answers: usize,
}

#[cfg(test)]
std::thread_local! {
    static SCANS: Cell<Scans> = const { Cell::new(Scans { frames: 0, lists: 0, answers: 0 }) };
}

/// What was counted since `reset_scans` (a window is one thread, so the count is of the window of the test).
#[cfg(test)]
pub(super) fn scans() -> Scans {
    SCANS.with(Cell::get)
}

#[cfg(test)]
pub(super) fn reset_scans() {
    SCANS.with(|scans| scans.set(Scans::default()));
}

#[cfg(test)]
fn scanned(count: impl FnOnce(&mut Scans)) {
    SCANS.with(|scans| {
        let mut now = scans.get();
        count(&mut now);
        scans.set(now);
    });
}

/// The numbers of the messages of the person among the items from `from` on (`marks_of` is all of them). Whether a prompt repeats the one
/// before it is told by that one and by what lies between them, so `chat::folds` is asked of the items from the last question before `from`:
/// it says the same of the questions after it as it does of all of them, and a stretch of an answer that grows (no question in it) is not read.
fn marks_from(items: &[Item], from: usize) -> Vec<usize> {
    #[cfg(test)]
    scanned(|scans| scans.lists += 1);
    let asks = |item: &Item| matches!(item, Item::User { queued: false, .. });
    if !items[from..].iter().any(asks) {
        return Vec::new();
    }
    let before = items[..from].iter().rposition(asks).unwrap_or(0);
    let folds = chat::folds(&items[before..]);
    items[from..]
        .iter()
        .enumerate()
        .filter(|(at, item)| {
            folds[from - before + at] != chat::Fold::Again
                && matches!(item, Item::User { text, queued: false, files } if !text.trim().is_empty() || !files.is_empty())
        })
        .map(|(at, _)| from + at)
        .collect()
}

/// The numbers of the answers of the agent among the items from `from` on (`answers_of` is all of them).
fn answers_from(items: &[Item], from: usize) -> Vec<usize> {
    items[from..]
        .iter()
        .enumerate()
        .filter(|(_, item)| match item {
            Item::Said(text) if !text.trim().is_empty() => {
                #[cfg(test)]
                scanned(|scans| scans.answers += 1);
                !answer_words(text).is_empty()
            }
            _ => false,
        })
        .map(|(at, _)| from + at)
        .collect()
}

/// Whether the message at the item `ix` is older than what the Thread has built (`from` is the first item it built): it has no row, it is
/// above every row there is, and a press on it widens the built part before it goes there.
pub(super) fn older_than_cut(ix: usize, from: usize) -> bool {
    ix < from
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
    /// Fewer than `LEAST` messages: a Thread of one message, or a pane that holds no Thread (a Terminal has none).
    Few,
    /// The pane's width is not known yet: the strip is drawn from the second frame on, so that a pane that is too narrow for it never
    /// shows it for one.
    Unmeasured,
    /// Less than `MARGIN_LEAST` of room beside the column (`room_beside`): a pane too narrow for the column to stand clear of the strip, or a column as wide as the pane.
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
        Some(width) if room_beside(width) < MARGIN_LEAST => Some(Hidden::Narrow),
        Some(_) if fits => Some(Hidden::Fits),
        Some(_) => None,
    }
}

// ---- what a row says ---------------------------------------------------------------------------------------------------------------

/// The most characters that a row keeps: it shows two lines of its message, and no row has room for more.
const WORDS: usize = 160;
/// How much of a long answer is read to find the words of its row: it can be tens of thousands of characters, and a row shows two lines.
const READ: usize = 1_000;

/// What a row puts between the two lines of a message: a row is one line of words and has no break, and the end of the first line run into
/// the start of the second read as one sentence (`...the chat_tools key It must read...`).
const LINE_BREAK: &str = " \u{b7} ";

/// The first two lines of `text` that have words in them, on one line with a dot between them, and cut to `WORDS` characters.
fn two_lines(text: &str) -> String {
    let mut out = String::new();
    let mut chars = 0;
    for (at, line) in text.lines().map(str::trim).filter(|line| !line.is_empty()).take(2).enumerate() {
        if chars >= WORDS {
            break;
        }
        if at > 0 {
            out.push_str(LINE_BREAK);
            chars += LINE_BREAK.chars().count();
        }
        for (n, word) in line.split_whitespace().enumerate() {
            if chars >= WORDS {
                break;
            }
            if n > 0 {
                out.push(' ');
                chars += 1;
            }
            out.push_str(word);
            chars += word.chars().count();
        }
    }
    crate::graphemes::head(&out, WORDS).to_string()
}

/// A run of the lines of an answer that a row reads from: the lines between two blank lines or two fences, which are a paragraph, a list
/// or a quote, or the lines inside one fence, which are code. Code is a block of its own so that it never joins the sentence before it.
struct Block<'a> {
    code: bool,
    lines: Vec<&'a str>,
}

/// The blocks of `markdown`, in order. A fence that is not shut (the text is cut where it is read) takes the rest of the text.
fn blocks_of(markdown: &str) -> Vec<Block<'_>> {
    let mut blocks = Vec::new();
    let mut prose: Vec<&str> = Vec::new();
    let mut code: Option<(String, Vec<&str>)> = None;
    for line in markdown.lines() {
        if let Some((fence, lines)) = code.as_mut() {
            if super::code_blocks::fence_close(line, fence) {
                blocks.push(Block { code: true, lines: std::mem::take(lines) });
                code = None;
            } else {
                lines.push(line);
            }
        } else if let Some((fence, _)) = fence_open(line) {
            if !prose.is_empty() {
                blocks.push(Block { code: false, lines: std::mem::take(&mut prose) });
            }
            code = Some((fence, Vec::new()));
        } else if line.trim().is_empty() {
            if !prose.is_empty() {
                blocks.push(Block { code: false, lines: std::mem::take(&mut prose) });
            }
        } else {
            prose.push(line);
        }
    }
    if let Some((_, lines)) = code {
        blocks.push(Block { code: true, lines });
    }
    if !prose.is_empty() {
        blocks.push(Block { code: false, lines: prose });
    }
    blocks
}

/// The lines of a block as a row says them: the words of a paragraph with the marks of a heading, a list, a quote and the emphasis taken
/// off, and the lines of code as they are. A block with nothing to say (a lone `-`, an empty fence) has none.
fn block_lines(block: &Block<'_>) -> Vec<String> {
    let lines: Vec<String> = if block.code {
        block.lines.iter().map(|line| line.to_string()).collect()
    } else {
        chat_msgs::plain_of(&block.lines.join("\n")).lines().map(|line| without_list_mark(line).to_string()).collect()
    };
    lines.into_iter().filter(|line| !line.trim().is_empty()).collect()
}

/// What the row of a message of the person says: its first two lines, or, for a message with no words, what went along with it (the
/// picture or the pictures, or how many files). A prompt that another agent sent has its mark in front of its words (`control::tagged`), which the row of the Thread leaves off, so the card does too.
pub(super) fn your_words(text: &str, files: &[String]) -> String {
    let words = two_lines(crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words));
    if !words.is_empty() {
        return words;
    }
    let pictures = files.iter().filter(|file| is_picture(Path::new(file))).count();
    match (pictures, files.len()) {
        (_, 0) => tr!("Empty message").to_string(),
        (1, 1) => tr!("Image").to_string(),
        (many, all) if many == all => tr_n!(many, "{n} image", "{n} images"),
        (_, all) => cursor::prompt_words("", all),
    }
}

/// What the row of an answer of the agent says: the first two lines of its first paragraph, list or quote with the marks of the words taken
/// off (a heading's mark, `**`, a link's brackets, a list's dash), and nothing from the block after it. A block of code is a block of its own:
/// an answer that begins with one says its lines, with no fence and no word after it (`rust`), and a sentence that comes before one never
/// has the first line of the code run on to it. A heading is the title of what is under it, so its row says both.
pub(super) fn answer_words(markdown: &str) -> String {
    let head = crate::graphemes::head(markdown, READ);
    let mut blocks = blocks_of(head).into_iter().peekable();
    while let Some(block) = blocks.next() {
        let mut lines = block_lines(&block);
        if lines.is_empty() {
            continue;
        }
        let heading = !block.code && block.lines.len() == 1 && heading_of(block.lines[0]).is_some();
        if heading && let Some(under) = blocks.next_if(|next| !next.code) {
            lines.extend(block_lines(&under));
        }
        return two_lines(&lines.join("\n"));
    }
    String::new()
}

/// A line without the mark of a list or a quote that it begins with (`- `, `* `, `+ `, `1. `, `2) `, `> `): a row says the words and not how
/// they were set out. A number that is not followed by the point and a blank (`3.14 is pi`) is not a mark.
fn without_list_mark(line: &str) -> &str {
    let line = line.trim();
    if matches!(line, "-" | "*" | "+" | ">") {
        return "";
    }
    for mark in ["- ", "* ", "+ ", "> "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return rest.trim_start();
        }
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=3).contains(&digits)
        && let Some(rest) = line[digits..].strip_prefix(". ").or_else(|| line[digits..].strip_prefix(") "))
    {
        return rest.trim_start();
    }
    line
}

// ---- the geometry ------------------------------------------------------------------------------------------------------------------

/// The room above the first tick and under the last, inside the frame.
const PAD: f32 = 6.0;
/// The least air between the frame and the top or the foot of the room it stands in.
const EDGE: f32 = 12.0;
/// The wash on the row of a message that a press went to while it was in sight (`go`): how long it takes to come and go, how much of the text's
/// own colour it is at the most, and how much of a tall message it covers (the first lines, which is where the eye is brought to).
pub(super) const FLASH: Duration = Duration::from_millis(700);
const FLASH_LEVEL: f32 = 0.10;
const FLASH_MAX: f32 = 72.0;

/// The height of the frame for `shown` ticks: the ticks, and the room above the first and under the last.
pub(super) fn frame_height(shown: usize) -> f32 {
    shown as f32 * PITCH + 2.0 * PAD
}

/// How many ticks a room `height` points tall holds, so that the stack, centred in it, never runs into its top or its foot (a card or a
/// strip that is docked over the composer takes room from the Thread, and the room is what is left): at most `MOST`, and never fewer
/// than `THINNEST` (and not `LEAST`): a stack of two is drawn whole at any height, and a longer one that is cut keeps its first, its last and
/// the one that is read at the least.
pub(super) fn fit_most(height: f32) -> usize {
    (((height - 2.0 * (PAD + EDGE)) / PITCH).floor().max(0.0) as usize).clamp(THINNEST, MOST)
}

/// Which of the `shown` ticks a point `y` points under the top of the frame is nearest to.
pub(super) fn nearest(y: f32, shown: usize) -> usize {
    (((y - PAD) / PITCH).floor().max(0.0) as usize).min(shown.saturating_sub(1))
}

/// The tick that a pointer `y` points under the top of the frame lights, and which half of it the pointer is in (the half that is on the tick's side
/// of the pointer is the one whose neighbours grow a little more, as in Cursor's picture).
pub(super) fn lit_at(y: f32, shown: usize) -> Lighted {
    let tick = nearest(y, shown);
    Lighted { tick, above: y <= PAD + (tick as f32 + 0.5) * PITCH }
}

/// How much of the lit tick's own distance from the pane a tick at rest keeps: Cursor's rest `#525252` over its `#141515`, against its lit `#f0f0f0`, is 28 per cent.
/// It replaces the 3 to 1 that the third audit asked for when the dashes were 12 wide and 3 thick (T3-7: 1.4 to 1 could not be found at rest): a tick is 2 thick and 6
/// long now and is a ruler, a texture, which is the owner's point (A613); the floor below keeps it findable in every scheme.
pub(super) const REST_SHARE: f32 = 0.28;
/// The least a tick at rest is from the pane, as the web counts contrast, in every scheme: where 28 per cent of the text's colour reads less than this (Cursio
/// Light does, 1.8 to 1), the tick has as much of it as makes this.
pub(super) const REST_FLOOR: f32 = 2.0;

/// How much of the text's colour, mixed into the pane (`ink`), is `ratio` to 1 against the pane in `theme`: as little as does it, found by halving
/// (the contrast grows with the part, as the text lies farther from the pane than the pane from itself). 1 where not even the plain text is as
/// far from the pane as that.
pub(super) fn reaching(theme: Theme, ratio: f32) -> f32 {
    let ground = pane(theme);
    if contrast(theme.text, ground) < ratio {
        return 1.0;
    }
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if contrast(ink(theme, middle), ground) >= ratio {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// How much of the text's colour a tick is, by what is true of it: the one that the pointer is on and the one that the person is at are the plain text
/// of the scheme (near white on a dark one); every other is at rest, `REST_SHARE` of the way there and never under `REST_FLOOR` against the pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Levels {
    pub(super) rest: f32,
    pub(super) lit: f32,
}

/// The two levels of a tick in `theme`.
pub(super) fn levels(theme: Theme) -> Levels {
    Levels { rest: REST_SHARE.max(reaching(theme, REST_FLOOR)), lit: 1.0 }
}

impl Levels {
    /// The level of a tick that is `lit` (the pointer is on it, or it is the message that is read).
    pub(super) fn of(self, lit: bool) -> f32 {
        if lit { self.lit } else { self.rest }
    }
}

/// The ink of a tick: the text of the theme over the pane at `level` (never the accent, never a box with some of it let through).
pub(super) fn ink(theme: Theme, level: f32) -> gpui_kit::Hsla {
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
    forget_named("history-tick-");
    crate::probe::forget_exact("history-card");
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

/// The strip's view. It keeps what it needs of the Thread (the items that are the person's messages, and the items that are the agent's answers: the card
/// says how the first of them began), what it measured of the transcript it lies over, and where the pointer is.
pub(super) struct HistoryRail {
    terminal: Entity<Terminal>,
    chat: WeakEntity<ChatView>,
    spans: cursor::Seen,
    list: Entity<MessageScrollerState>,
    told: Told,
    /// The items that are the person's messages, and the items that are the agent's answers, as of the last frame of the Thread.
    marks: Rc<Vec<usize>>,
    says: Rc<Vec<usize>>,
    reading: Reading,
    /// The transcript as last measured: width and height.
    room: Option<(f32, f32)>,
    /// The frame as last drawn: left, top, width and height in the window.
    frame: Rc<Cell<(f32, f32, f32, f32)>>,
    /// The pointer is on the frame, and where it was at its last move there: how far under the top of the frame (none before its first move).
    over_frame: bool,
    pointer: Option<f32>,
    /// How many ticks the last frame drew, which a move of the pointer is read against, and how the lengths of the ticks glide (`ticks::Growth`).
    drawn: usize,
    growth: Growth,
    /// Which message the first tick of the last frame was for (an index into `marks`): the window of ticks (`window`) goes on from where it was, and a tick of it is a message by this and its place.
    start: usize,
    /// Where the window is held while the pointer rests on the strip or the wheel has moved it: it does not move by itself under the pointer. None when the pointer is not on the strip.
    held: Option<usize>,
    /// What is left of the turns of the wheel that did not make a whole tick, in points (`window::wheel_ticks`).
    spin: f32,
    /// Escape shut the card: it stays shut until the pointer has left.
    shut: bool,
    /// Whether the card was up at the last frame, to know when it comes.
    was_open: bool,
    /// The keyboard: the frame is a stop of the Tab key (`focus`), `focused` is whether it has the keyboard as of the last frame, `cursor` the message
    /// that the arrow keys moved to or that was pressed (the marked one until the Thread moves on by itself), `pressed` whether `cursor` was set by a
    /// press that has not yet been settled by `measure`, and `seen` the message that was read at the last frame.
    focus: FocusHandle,
    focused: bool,
    cursor: Option<usize>,
    pressed: bool,
    seen: usize,
    /// The message that a press went to, until the Thread moves on by itself: the tick that is read is that one, also where the press moved
    /// nothing (the message was in sight and the list had nowhere to go), and `was` says what was read when the press was made, to tell when the
    /// Thread reads another message (the press took it there, or the reader moved it since).
    picked: Option<Picked>,
    /// The wash on the row of a message that was pressed while it was in sight, and where the strip's own box begins in the window as the last
    /// frame drew it (the wash is put from there).
    flash: Option<Flash>,
    origin: Rc<Cell<(f32, f32)>>,
    /// The size of the transcript as the last paint measured it, written by the paint itself: `room` is what the rail was told after the frame (an effect that
    /// waits for the frame to end), and the row over the field plans its chips by the width of the frame that was drawn last, not by the one before it.
    measured: Rc<Cell<Option<(f32, f32)>>>,
}

/// The message that a press went to, as an index into `marks`, and the message that was read when the press was made.
#[derive(Clone, Copy)]
struct Picked {
    at: usize,
    was: usize,
}

/// The wash on the row of the item `item`, since when it was pressed.
#[derive(Clone, Copy)]
struct Flash {
    item: usize,
    since: Instant,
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
        let focus = cx.focus_handle().tab_stop(true);
        cx.new(|_| Self {
            terminal,
            chat,
            spans,
            list,
            told: Told { theme, from: 0, inset: S4, first: None, last: None },
            marks: Rc::default(),
            says: Rc::default(),
            reading: Reading::default(),
            room: None,
            frame: Rc::default(),
            over_frame: false,
            pointer: None,
            drawn: 0,
            growth: Growth::default(),
            start: 0,
            held: None,
            spin: 0.0,
            shut: false,
            was_open: false,
            focus,
            focused: false,
            cursor: None,
            pressed: false,
            seen: 0,
            picked: None,
            flash: None,
            origin: Rc::default(),
            measured: Rc::default(),
        })
    }

    /// The Thread draws, and says what it knows. The two lists of messages are the log's to keep (`ChatLog::listed`): it makes them again only
    /// when something was told since the last frame, and then from the first item that changed, so a frame at rest reads no item (the lists
    /// are cheap to compare and dear to make: a message is a few numbers, an answer is read for its words). A frame is asked for only when they,
    /// or what else the Thread said, are not what they were.
    pub(super) fn tell(&mut self, told: Told, cx: &mut Context<Self>) {
        #[cfg(test)]
        scanned(|scans| scans.frames += 1);
        let mut changed = told != self.told;
        self.told = told;
        let (marks, says) = self.terminal.read(cx).chat().map_or_else(Default::default, |log| log.listed(lists_from));
        if !Rc::ptr_eq(&self.marks, &marks) {
            if *self.marks != *marks {
                // A message came, went or was cut: the numbers of the messages are not what they were, and what was pressed is not known by one.
                self.marks = marks;
                self.picked = None;
                changed = true;
            } else {
                self.marks = marks;
            }
        }
        if !Rc::ptr_eq(&self.says, &says) {
            changed |= *self.says != *says;
            self.says = says;
        }
        if changed {
            cx.notify();
        }
    }

    /// The two lists as the strip has them, for a test to read.
    #[cfg(test)]
    pub(super) fn lists(&self) -> (Vec<usize>, Vec<usize>) {
        (self.marks.to_vec(), self.says.to_vec())
    }

    /// How wide and how high the Thread's list was drawn at the last frame, in points: what the row over the field plans its chips by (`foot_chips`),
    /// and how high its card may stand. None before the first frame.
    pub(super) fn room(&self) -> Option<(f32, f32)> {
        self.measured.get().or(self.room)
    }

    /// The pointer came onto the frame or left it.
    fn over(&mut self, over: bool, cx: &mut Context<Self>) {
        self.over_frame = over;
        if !over {
            // Where it was is not known now, and Escape's word is over: the card comes again at the next visit. The window goes on after what is read again.
            self.pointer = None;
            self.shut = false;
            self.held = None;
            self.spin = 0.0;
        }
        cx.notify();
    }

    /// The pointer moved on the frame, `y` points under the top of the window. A frame is asked for only when it lights another tick or the other half of
    /// the one that was lit: the moves in between change nothing that is drawn.
    fn moved(&mut self, y: f32, cx: &mut Context<Self>) {
        let y = y - self.frame.get().1;
        let before = self.pointer.map(|before| lit_at(before, self.drawn));
        self.pointer = Some(y);
        if before != Some(lit_at(y, self.drawn)) {
            cx.notify();
        }
    }

    /// Whether the card is up: the pointer is on the strip or the keyboard is on it, and Escape has not shut it. What opens for the pointer opens for the keyboard.
    fn open(&self) -> bool {
        !self.shut && (self.over_frame || self.focused)
    }

    /// Escape: the card that is up goes, and stays shut until the pointer has left. False where there is none, so that the key goes on.
    pub(super) fn shut(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.open() {
            return false;
        }
        self.shut = true;
        cx.notify();
        true
    }

    /// The Thread goes to the item `item`, a message of the person.
    fn go(&mut self, item: usize, cx: &mut Context<Self>) {
        self.went_to(item, cx);
        self.chat.update(cx, |chat, cx| chat.glide_to(item, cx)).ok();
    }

    /// The Thread is taken to the message `item` by something that is not the strip's own press (the keys between messages): the strip marks it as it marks
    /// one that was pressed.
    pub(super) fn went_to(&mut self, item: usize, cx: &mut Context<Self>) {
        // A message of his that is pressed is the one that the strip marks, also where the press moves nothing: it was in sight and the Thread
        // is at its end, so the list has nowhere to go and the tick that is read would stay where it was. Where motion is wanted, and the row is
        // in sight, it flashes once, so that the press is seen to have gone somewhere.
        if let Some(at) = self.marks.iter().position(|&ix| ix == item) {
            self.cursor = Some(at);
            self.pressed = true;
            self.picked = Some(Picked { at, was: self.reading.you });
        }
        self.flash = (widgets::moves() && self.in_sight(item)).then(|| Flash { item, since: widgets::now() });
        cx.notify();
    }

    /// Whether the row of `item` is wholly in sight, as the last frame drew the list: a row that was not drawn is not.
    fn in_sight(&self, item: usize) -> bool {
        let spans = self.spans.borrow();
        let (top, height) = (spans.top(), self.room.map_or(0.0, |(_, height)| height));
        spans.rows().iter().any(|&(ix, from, to)| ix == item && from >= top - 0.5 && to <= top + height + 0.5)
    }

    /// The message that the strip marks: the one that a press went to while the Thread has not moved on, or else the one that is read.
    fn read_you(&self) -> usize {
        self.picked.map_or(self.reading.you, |picked| picked.at)
    }

    /// The message that is marked for the keys: the one that the arrow keys moved to, or else the one that is read.
    fn marked(&self) -> usize {
        self.cursor.unwrap_or_else(|| self.read_you()).min(self.marks.len().saturating_sub(1))
    }

    /// The tick that is lit while the card is up: the one under the pointer, or, where only the keyboard is on the strip, the one of the marked message
    /// (the window follows the marked message, so it is one of the ticks; the nearest is taken where the room is so low that it is not).
    fn lit(&self, shown: &[usize]) -> Lighted {
        match self.pointer.filter(|_| self.over_frame) {
            Some(y) => lit_at(y, shown.len()),
            None => {
                let marked = self.marked();
                let tick = shown.iter().enumerate().min_by_key(|(_, k)| k.abs_diff(marked)).map_or(0, |(tick, _)| tick);
                Lighted { tick, above: true }
            }
        }
    }

    /// Which message the first tick is for in this frame, the ticks being `size` of the `count` messages (`window`). Under a pointer that rests on the strip the window stands where it was when the
    /// pointer came, or where the wheel put it; otherwise it goes after the marked message (the one that is read, or the one the keys went to).
    fn window_start(&mut self, count: usize, size: usize) -> usize {
        let latest = count.saturating_sub(size);
        let hovered = self.over_frame && self.pointer.is_some();
        let start = if hovered { self.held.unwrap_or(self.start).min(latest) } else { window::follow(self.start, size, count, self.marked()) };
        self.held = hovered.then_some(start);
        start
    }

    /// The wheel on the strip moves its window along the messages, a tick for each `PITCH` points of it, and takes no part of the turn from the Thread under it: the Thread stays where it is.
    fn wheel(&mut self, event: &ScrollEvent, window: &Window, cx: &mut Context<Self>) {
        let by = window::wheel_points(event.delta, window.line_height(), self.drawn);
        let (ticks, spin) = window::wheel_ticks(self.spin, by);
        self.spin = spin;
        let (count, size) = (self.marks.len(), self.drawn);
        let from = self.held.unwrap_or(self.start);
        let to = window::moved(from, size, count, ticks);
        if ticks != 0 && to != from {
            self.held = Some(to);
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// Enter or Space on the frame: the Thread goes to the marked message.
    fn go_marked(&mut self, cx: &mut Context<Self>) {
        if let Some(&item) = self.marks.get(self.marked()) {
            self.go(item, cx);
        }
    }

    /// A key while the frame has the keyboard: Up and Down, Home and End move the marked message (round the ends, as every list of the window does:
    /// `controls::walk`). Enter and Space press the frame (`go_marked`), Escape is the Thread's (a step back to the field), and a key with a modifier is
    /// not ours.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.platform || keys.modifiers.alt || keys.modifiers.shift {
            return;
        }
        if matches!(keys.key.as_str(), "up" | "down" | "home" | "end" | "pageup" | "pagedown") {
            let (marked, count) = (self.marked(), self.marks.len());
            // A page is the ticks that the strip shows, and stops at the ends as the page keys of every list do.
            let to = crate::controls::walk(&keys.key, marked, count, event.is_held).or_else(|| crate::controls::walk_page(&keys.key, marked, count, self.drawn.max(1)));
            if let Some(to) = to {
                self.cursor = Some(to);
                self.pressed = false;
                // The keys have the strip now: the window goes after the marked message, and the pointer that rests on the strip does not light a tick against it.
                self.held = None;
                self.pointer = None;
                cx.notify();
            }
            cx.stop_propagation();
        }
    }

    /// A mark over the whole transcript, with nothing to see: it says how big the transcript is and where the person is reading, and
    /// asks for one more frame when either is not what the frame that is being drawn was made with (the first frame knows neither).
    fn measure(&self, cx: &mut Context<Self>) -> AnyElement {
        let (rail, spans, list) = (cx.entity().downgrade(), self.spans.clone(), self.list.clone());
        let (marks, told) = (self.marks.clone(), self.told);
        let (room_then, reading_then, this_pressed, origin) = (self.room, self.reading, self.pressed, self.origin.clone());
        let measured = self.measured.clone();
        canvas(
            move |bounds, _, cx| {
                let room = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                origin.set((f32::from(bounds.origin.x), f32::from(bounds.origin.y)));
                measured.set(Some(room));
                let scrolled_up = list.read(cx).is_scrolled_up();
                let reading = {
                    let spans = spans.borrow();
                    let below = told.last.and_then(|last| spans.end_of(last)).map(|(below, _)| below);
                    let line = spans.top() + told.inset + SLACK;
                    let end = at_end(scrolled_up, below);
                    Reading {
                        you: reading_at(&marks, told.from, spans.rows(), line, end).unwrap_or(0),
                        fits: fits_on_screen(told.from, told.first, spans.rows(), spans.top(), below),
                    }
                };
                let moved = room_then.is_none_or(|(width, height)| (width - room.0).abs() > 0.5 || (height - room.1).abs() > 0.5);
                if moved || reading != reading_then || this_pressed {
                    cx.defer(move |cx| {
                        rail.update(cx, |this, cx| {
                            this.room = Some(room);
                            this.reading = reading;
                            if this.pressed {
                                this.seen = reading.you;
                                this.pressed = false;
                            }
                            if this.picked.is_some_and(|picked| picked.was != reading.you) {
                                // The Thread reads another message than it did when the press was made (the press took it there, or the reader
                                // moved it since): the tick that is read is the tick of what is read again.
                                this.picked = None;
                            }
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

impl HistoryRail {
    /// The wash over the row of the message that a press went to while it was in sight, which says which one it was: the text's own colour at a
    /// tenth, coming in a moment and going slowly, over the first lines of the row. It is put from where the row was drawn at the last frame,
    /// so that it goes with the row if the press moved the list too. None when it is over, or where no motion is wanted.
    fn wash(&mut self, room: (f32, f32), window: &mut Window) -> Option<AnyElement> {
        let Flash { item, since } = self.flash?;
        let done = widgets::now().saturating_duration_since(since).as_secs_f32() / FLASH.as_secs_f32();
        if done >= 1.0 || !widgets::moves() {
            self.flash = None;
            return None;
        }
        if !widgets::step_mode() {
            window.request_animation_frame();
        }
        let (from, to) = self.spans.borrow().rows().iter().find(|(ix, ..)| *ix == item).map(|&(_, from, to)| (from, to))?;
        let top = (from - self.origin.get().1).max(0.0);
        let bottom = (to - self.origin.get().1).min(room.1).min(top + FLASH_MAX);
        if bottom - top < 1.0 {
            return None;
        }
        // The column stands in what the rows leave, the margin at each side, and in the middle of it where it is capped.
        let row = room.0 - 2.0 * S4;
        let width = row.clamp(0.0, column_cap());
        let tone = design::fade(self.told.theme.text, FLASH_LEVEL * widgets::Motion::clear(done, FLASH, widgets::Motion::FAST, widgets::Motion::SLOW));
        let wash = div().absolute().top(px(top)).left(px(S4 + (row - width) / 2.0)).w(px(width)).h(px(bottom - top)).shaped(Form::Chip).bg(tone);
        Some(named(wash, || "history-rail-flash".to_string()).into_any_element())
    }

}

/// The colour of the quiet words of the card and of a row: the quiet words of the theme where they can be read on the ground of what floats, and its plain text
/// where they cannot (`dim` is made for the pane, the chips and the cards, and what floats is a lighter ground than those).
pub(super) fn words_on(theme: Theme) -> gpui_kit::Hsla {
    let ground = design::fill(&theme, Tone::Floating);
    if contrast(dim(theme), ground) >= READABLE { dim(theme) } else { theme.text }
}

impl Render for HistoryRail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.told.theme;
        self.focused = self.focus.is_focused(window);
        let root = div().absolute().top_0().left_0().size_full().child(self.measure(cx));
        if hidden_for(self.marks.len(), self.room.map(|(width, _)| width), self.reading.fits).is_some() {
            // What the pointer was on is not there, and so it is not on it any more.
            self.over_frame = false;
            self.pointer = None;
            self.shut = false;
            self.was_open = false;
            self.cursor = None;
            self.picked = None;
            self.flash = None;
            self.growth = Growth::default();
            // A Thread that comes after this one is gone along from its first message.
            self.start = 0;
            self.held = None;
            self.spin = 0.0;
            if self.focused {
                // The stop the keyboard was on is gone (the window lets go of a focus that has no element in the frame): it goes back to the
                // field, where it came from, unless it has gone somewhere of its own in the meantime.
                let (chat, focus) = (self.chat.clone(), self.focus.clone());
                self.focused = false;
                cx.defer_in(window, move |_, window, cx| {
                    if window.focused(cx).is_none_or(|now| now == focus) {
                        chat.update(cx, |chat, cx| window.focus(&chat.focus, cx)).ok();
                    }
                });
            }
            return root;
        }
        let room = self.room.unwrap_or_default();
        let open = self.open();
        if open != self.was_open {
            // The card comes, or goes: it comes at the message that is read, and what the keys moved to before is forgotten.
            self.cursor = None;
            self.pressed = false;
        }
        self.was_open = open;
        // The Thread moved on by itself: the marked message is the one that is read again, wherever the arrow keys or a press had left it.
        let read = self.reading.you;
        if read != self.seen {
            self.seen = read;
            if !self.pressed && self.cursor != Some(read) {
                self.cursor = None;
            }
        }
        // The tick of the message that is read is the one that stays dark (a window that a pointer or the wheel holds may not have it).
        let at = self.read_you().min(self.marks.len() - 1);
        // One tick for each message of the window, which goes along the messages (`window`): the first of them is for the message `start`.
        let size = window::size(self.marks.len(), fit_most(room.1));
        let start = self.window_start(self.marks.len(), size);
        self.start = start;
        let shown: Vec<usize> = (start..start + size).collect();
        self.drawn = shown.len();
        // The tick that is lit, how long every tick is for it, and the lengths as they glide there (a frame is asked for while they do).
        let lit = open.then(|| self.lit(&shown));
        let (long, gliding) = self.growth.at(&lengths(shown.len(), lit), widgets::moves(), widgets::now());
        if gliding && !widgets::step_mode() {
            window.request_animation_frame();
        }
        let card = lit.and_then(|lit| self.card(lit, shown[lit.tick], room, shown.len(), cx));
        // What a press on the frame goes to: the item of the message of the tick that is nearest.
        let items: Vec<usize> = shown.iter().map(|&k| self.marks[k]).collect();
        let bounds = self.frame.clone();
        let frame = div()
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
                // At the frame's own corner, and not where the padding that is left for the ticks would put it.
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            // The pointer is on the strip whether or not a key was pressed since it moved: Escape shuts the card for as long as the pointer rests
            // there, and a key that is pressed does not count as the pointer leaving (the default of a hover listener).
            .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, over: &bool, _, cx| this.over(*over, cx)))
            .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.moved(f32::from(event.position.y), cx)))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| this.wheel(event, window, cx)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| match event.mouse_position() {
                Some(at) => {
                    let y = f32::from(at.y) - this.frame.get().1;
                    this.go(items[nearest(y, items.len())], cx);
                }
                // Enter or Space: the keyboard has no point to press at, so it is the message that is marked.
                None => this.go_marked(cx),
            }));
        // With more messages than ticks the wheel over the strip is the strip's. The Thread's own wheel takes the event in the capture phase wherever the pointer is over its box, before any
        // listener of the strip is asked, so what keeps the Thread from hearing it is a hitbox in front that blocks the mouse.
        let frame = if self.marks.len() > size { frame.occlude() } else { frame };
        let mut frame = crate::controls::key_stop(frame, &self.focus, "history-rail", &theme).on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.key(event, cx)));
        let levels = levels(theme);
        for (t, &k) in shown.iter().enumerate() {
            let (on, under) = (k == at, lit.is_some_and(|lit| lit.tick == t));
            // The tick of the message that is read, and the one that the pointer is on, are whole whatever end of the window they are at.
            let across = if on || under { long[t] } else { long[t] * window::reach(t, size, start, self.marks.len()) };
            let tick = div().w(px(across)).h(px(THICK)).shaped(Form::Round).bg(ink(theme, levels.of(on || under)));
            let tick = named(tick, move || format!("history-tick-{k}"));
            let tick = if on { named(tick, || "history-rail-active".to_string()) } else { tick };
            let tick = if under { named(tick, || "history-tick-lit".to_string()) } else { tick };
            frame = frame.child(div().flex_none().w_full().h(px(PITCH)).pl(px(LEFT)).flex().items_center().child(tick));
        }
        // Centred in the room, at the pane's left edge inside the inset.
        let mut side = div().absolute().top_0().bottom_0().left(px(INSET)).w(px(FRAME)).flex().flex_col().justify_center().child(named(frame, || "history-rail".to_string()));
        if let Some(card) = card {
            side = side.child(card);
        }
        match self.wash(room, window) {
            Some(wash) => root.child(wash).child(side),
            None => root.child(side),
        }
    }
}

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod cluster_cut_tests;
