//! The strip at the side of a Thread: a short stack of faint dashes at the pane's left edge, one for each message the person wrote. A
//! pointer on it brings a panel with the list of the messages in two tabs (what the person wrote, what the agent answered), and a press
//! on a dash or on a row takes the Thread there (`ChatView::reveal`). It is variant B of the study of 2026-10-19, drawn after bb. It stands
//! at the left, as Cursor's own strip does, which leaves the right edge to the scroll bar alone.
//!
//! What the strip shows comes from the items of the log (`log.items`) and never from the rows that are drawn: the list is virtual and a
//! long Thread is built from its last items only (`chat_msgs::FIRST`), so the dashes of a Thread of 500 are all there, and a press on
//! one of the older ones builds the earlier rows first (`reveal` does). This file has two layers: the plain rules (no drawing: what
//! counts as a message, where the person is, when the strip hides, what a row says), which the unit tests of
//! `tests/history_rail.rs` hold, and the strip's own view.

use super::*;
use gpui_kit::{ScrollStrategy, UniformListScrollHandle, canvas, uniform_list};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

// ---- the numbers -------------------------------------------------------------------------------------------------------------------

/// How far in from the pane's left edge the strip's frame stands: enough that its 28-point hit area is off the edge, and off the gap of a
/// divider where the pane is the second of a split. It was the width of the kit's scroll bar track (16 points, `gpui-base-0.7.3/src/scrollbar.rs`:
/// `WIDTH = 4 * 2 + 8`) when the strip stood beside the scroll bar at the right; the right edge is the scroll bar's alone now, and the rows keep
/// their own margin there (`S4`).
pub(super) const INSET: f32 = 8.0;
/// The one named frame of the strip: a press anywhere on it goes to the nearest dash, so the 24-point rule of controls holds for it.
pub(super) const FRAME: f32 = 28.0;
/// A few points of air between the frame and the column of the Thread.
pub(super) const AIR: f32 = 4.0;
/// How many messages there must be for the strip to be of any use: two, a message and the one to move to (a Thread of one has nowhere to go,
/// and a pane that holds no Thread has none). DSH Desktop, the program the owner named first, draws its strip from two messages as well.
pub(super) const LEAST: usize = 2;
/// How many dashes the stack has at most: more messages are thinned (`thinned`).
pub(super) const MOST: usize = 20;
/// The fewest dashes that a thinned stack is cut to: the first, the last and the one that is read. It is a rule of thinning and not of how
/// many messages the strip needs (`LEAST`): a stack cut to fewer could not keep all of them, and a Thread of `LEAST` messages is never cut.
const THINNEST: usize = 3;
/// How close to the end of the list the person is, in points, for the strip to say that the person is at the last message.
pub(super) const BOTTOM: f32 = 25.0;
/// How far under the point where `reveal` lands a row a message must begin, in points, to be the one that is read: a row that has
/// landed is a few tenths of a point off its place, and the message after it is a row and an answer further down.
pub(super) const SLACK: f32 = 4.0;

/// How far from the pane's left edge the words have to stop for the strip to stand clear of them: the inset, the frame and some air
/// (8 + 28 + 4 = 40).
pub(super) const REACH: f32 = INSET + FRAME + AIR;

/// The narrowest pane that has the strip (the owner's call of the third audit, T3-1: it stands in a narrow pane, and goes only where the words
/// would be crowded). A pane of 400 points keeps 344 of them (the strip's reach at the left and the column's margin at the right) which is a
/// line of about 45 characters; a pane of 320, the least that the window leaves a pane (`fit_docks`), would keep 264.
pub(super) const NARROWEST: f32 = 400.0;

/// The pane's width from which the column of the Thread, in the middle of it, has the strip's reach free at its left with no help (it has the
/// same at its right): the column and twice the reach (780 + 2 x 40 = 860). A pane that is narrower has not that free edge, and the words
/// give way (`gutter`).
pub(super) fn roomy_from() -> f32 {
    COLUMN + 2.0 * REACH
}

/// How much room the words give up at the left of a pane `width` points wide, so that the strip stands in the edge and never over them. The
/// column is centred in what is left, so it slides right by half of what is given up: the gutter is twice what the column's free edge lacks
/// of the strip's reach (a pane of 850 gives up 10, and the column, 780 wide, begins at the reach). It stops at 24, the reach less the margin
/// of the rows (`S4`): from 836 points down the column is the whole row, with the margin at the right and the margin and the gutter at the
/// left. So from 400 to 860 the words begin at the reach, and nothing is given up at the right, which is the scroll bar's edge.
pub(super) fn gutter(width: f32) -> f32 {
    (roomy_from() - width).clamp(0.0, REACH - S4)
}

/// The gutter for a Thread of `messages` messages in a pane `width` points wide (`None`: not measured yet): none where the strip is not
/// to be drawn for want of messages or of width. It does not depend on whether the whole Thread is in view: that is a thing of how the
/// words are laid out, and the gutter must not move with it (a Thread that just fits would then come and go between two layouts).
pub(super) fn gutter_for(messages: usize, width: Option<f32>) -> f32 {
    match width {
        Some(width) if messages >= LEAST && width >= NARROWEST => gutter(width),
        _ => 0.0,
    }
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

/// At most `most` of the `n` dashes, evenly spread, with the first, the last and the active one always among them.
pub(super) fn thinned(n: usize, active: usize, most: usize) -> Vec<usize> {
    if n <= most || most < THINNEST {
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

// ---- the panel's two lists --------------------------------------------------------------------------------------------------------

/// The panel's two lists: what the person wrote, and what the agent answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    You,
    Agent,
}

/// The tab that is shown for the one that was asked for: the agent's list only where the agent has said something (`answers` of them), as the
/// tab cannot be pressed without; the panel opens on the person's own.
pub(super) fn tab_shown(asked: Tab, answers: usize) -> Tab {
    if answers == 0 { Tab::You } else { asked }
}

/// How many rows the panel is made tall for: the longer of the two lists, so that a press on the other tab does not make the panel taller or
/// shorter, which, as it stands centred, would move the tabs from under the pointer that pressed one.
pub(super) fn panel_rows(you: usize, agent: usize) -> usize {
    you.max(agent)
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
    /// A pane narrower than `NARROWEST`.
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
        Some(width) if width < NARROWEST => Some(Hidden::Narrow),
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
/// The panel: how wide it is, how tall a row and the head (the tabs) are, how far it stands from the frame, and how high the fade is where its
/// list goes on past an end.
pub(super) const PANEL: f32 = 292.0;
pub(super) const ROW_H: f32 = 40.0;
pub(super) const HEAD: f32 = 44.0;
pub(super) const GAP: f32 = 8.0;
const PANEL_FADE: f32 = 18.0;
/// How long the panel stays when the pointer has left it and its frame, where motion is wanted: long enough for a hand that slipped.
const LINGER: Duration = Duration::from_millis(150);
/// The wash on the row of a message that a press went to while it was in sight (`go`): how long it takes to come and go, how much of the text's
/// own colour it is at the most, and how much of a tall message it covers (the first lines, which is where the eye is brought to).
pub(super) const FLASH: Duration = Duration::from_millis(700);
const FLASH_LEVEL: f32 = 0.10;
const FLASH_MAX: f32 = 72.0;

/// The height of the frame for `shown` dashes: the dashes, and the room above the first and under the last.
pub(super) fn frame_height(shown: usize) -> f32 {
    shown as f32 * PITCH + 2.0 * PAD
}

/// How many dashes a room `height` points tall holds, so that the stack, centred in it, never runs into its top or its foot (a card or a
/// strip that is docked over the composer takes room from the Thread, and the room is what is left): at most `MOST`, and never fewer
/// than `THINNEST` (and not `LEAST`): a stack of two is drawn whole at any height, and a longer one that is cut keeps its first, its last and
/// the one that is read at the least.
pub(super) fn fit_most(height: f32) -> usize {
    (((height - 2.0 * (PAD + EDGE)) / PITCH).floor().max(0.0) as usize).clamp(THINNEST, MOST)
}

/// Which of the `shown` dashes a press `y` points under the top of the frame is nearest to.
pub(super) fn nearest(y: f32, shown: usize) -> usize {
    (((y - PAD) / PITCH).floor().max(0.0) as usize).min(shown.saturating_sub(1))
}

/// How tall the panel's list is for `rows` rows in a room `height` tall: all of them, or as many as the room leaves air round the panel for,
/// and never less than one row.
pub(super) fn body_height(rows: usize, height: f32) -> f32 {
    let cap = (height - 112.0).max(200.0) - HEAD - 2.0 * S1;
    (rows as f32 * ROW_H).min(cap).max(ROW_H)
}

/// How far from the pane a dash at rest is, as the web counts it: 3 to 1, the least that a mark which is no words is asked to be. It was 1.4 to 1
/// (0.14 of the text's colour, in every scheme alike): the strip was there in the first look at it and could not be found at rest in Dark, Light
/// or Tokyo Night (the third audit, T3-7). It is still three points thick and twelve wide: it is the colour that was too faint, not the size.
pub(super) const REST_CONTRAST: f32 = 3.0;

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

/// How much of the text's colour a dash is, by what is true of it: at rest (the stack is there to be found, 3 to 1 against the pane in every
/// scheme: `REST_CONTRAST`), the one that the person is at, and any of them while the pointer is in the strip's column. What lies above the
/// rest level is shared out of the scheme's own room (how far its text is from its pane), so that the order is the same in every one of them,
/// and the one that is read, with the pointer on the strip or without it, is the strongest: it is plain with the pointer there (7 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Levels {
    pub(super) rest: f32,
    pub(super) pointed: f32,
    pub(super) read: f32,
    pub(super) pointed_read: f32,
}

/// The four levels of a dash in `theme`.
pub(super) fn levels(theme: Theme) -> Levels {
    let rest = reaching(theme, REST_CONTRAST);
    let room = 1.0 - rest;
    Levels { rest, pointed: rest + 0.35 * room, read: rest + 0.65 * room, pointed_read: rest + 0.92 * room }
}

impl Levels {
    /// The level of a dash that is `pointed` (the pointer is in the strip's column) and `at` (it is the message that is read).
    pub(super) fn of(self, pointed: bool, at: bool) -> f32 {
        match (pointed, at) {
            (false, false) => self.rest,
            (false, true) => self.read,
            (true, false) => self.pointed,
            (true, true) => self.pointed_read,
        }
    }
}

/// The ink of a dash: the text of the theme over the pane at `level` (never the accent, never a box with some of it let through).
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
    /// Which of the agent's answers: an index into `says`.
    said: usize,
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
    /// The items that are the person's messages, and the items that are the agent's answers, as of the last frame of the Thread.
    marks: Rc<Vec<usize>>,
    says: Rc<Vec<usize>>,
    reading: Reading,
    /// The transcript as last measured: width and height.
    room: Option<(f32, f32)>,
    /// The frame as last drawn: left, top, width and height in the window.
    frame: Rc<Cell<(f32, f32, f32, f32)>>,
    /// The pointer is on the frame, or on the panel.
    over_frame: bool,
    over_panel: bool,
    /// The pointer has left both and the panel stays a moment (see `LINGER`), and the timer that ends it.
    lingering: bool,
    linger: Option<gpui_kit::Task<()>>,
    /// Escape shut the panel: it stays shut until the pointer has left.
    shut: bool,
    /// Whether the panel was drawn at the last frame, to know when it opens.
    was_open: bool,
    /// The keyboard: the frame is a stop of the Tab key (`focus`), `focused` is whether it has the keyboard as of the last frame, `cursor` the row
    /// that the arrow keys moved to or that was pressed (the marked row until the Thread moves on by itself), `pressed` whether `cursor` was set by a
    /// press that has not yet been settled by `measure`, and `seen` the row that was read at the last frame.
    focus: FocusHandle,
    focused: bool,
    cursor: Option<usize>,
    pressed: bool,
    seen: usize,
    /// The tab that was asked for (the panel opens on the person's own list), the panel's list, and whether it was brought to the message that
    /// is read since the panel opened or the tab changed.
    tab: Tab,
    handle: UniformListScrollHandle,
    centred: bool,
    /// The message the panel's list was last brought to (an index into `marks`): when the marked row changes while the panel is up (a press took the
    /// Thread to another message, a new message came), the list shows it with as little scrolling as it takes.
    shown_at: Option<usize>,
    /// The message that a press went to, until the Thread moves on by itself: the dash that is drawn long is that one, also where the press moved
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

/// Where the pointer came onto or left.
#[derive(Clone, Copy)]
enum Place {
    Frame,
    Panel,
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
            over_panel: false,
            lingering: false,
            linger: None,
            shut: false,
            was_open: false,
            focus,
            focused: false,
            cursor: None,
            pressed: false,
            seen: 0,
            tab: Tab::You,
            handle: UniformListScrollHandle::new(),
            centred: false,
            shown_at: None,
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
                let gutter = self.gutter();
                self.marks = marks;
                self.picked = None;
                changed = true;
                if self.gutter() != gutter {
                    self.lay_out_again(cx);
                }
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

    /// How much room the words of the Thread give up at their left for the strip, as of the last frame (`gutter_for`): the Thread sets its
    /// rows in by it.
    pub(super) fn gutter(&self) -> f32 {
        gutter_for(self.marks.len(), self.room.map(|(width, _)| width))
    }

    /// How wide and how high the Thread's list was drawn at the last frame, in points: what the row over the field plans its chips by (`foot_chips`),
    /// and how high its card may stand. None before the first frame.
    pub(super) fn room(&self) -> Option<(f32, f32)> {
        self.measured.get().or(self.room)
    }

    /// The Thread lays its rows out again, because the room they give the strip is not what it was. Asked for after the frame that is being
    /// drawn, since it is the Thread that draws it (a view cannot be updated while it is drawing).
    fn lay_out_again(&self, cx: &mut Context<Self>) {
        let chat = self.chat.clone();
        cx.defer(move |cx| {
            chat.update(cx, |_, cx| cx.notify()).ok();
        });
    }

    /// The pointer came onto the frame or the panel, or left it.
    fn over(&mut self, place: Place, over: bool, cx: &mut Context<Self>) {
        match place {
            Place::Frame => self.over_frame = over,
            Place::Panel => self.over_panel = over,
        }
        if self.over_frame || self.over_panel {
            // It is on one of the two: whatever was about to close the panel is called off.
            self.lingering = false;
            self.linger = None;
        } else {
            // It left both: Escape's word is over. The panel goes at once where there is no motion, and after a moment where there is.
            self.shut = false;
            if widgets::moves() && self.was_open {
                self.lingering = true;
                self.linger = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(LINGER).await;
                    this.update(cx, |this, cx| {
                        this.lingering = false;
                        this.linger = None;
                        cx.notify();
                    })
                    .ok();
                }));
            }
        }
        cx.notify();
    }

    /// Whether the panel is up: the pointer is on the strip or its panel (or has just left) or the keyboard is on the strip, and Escape has not
    /// shut it. What opens for the pointer opens for the keyboard.
    fn open(&self) -> bool {
        !self.shut && (self.over_frame || self.over_panel || self.lingering || self.focused)
    }

    /// Escape: the panel that is up goes, and stays shut until the pointer has left. False where there is none, so that the key goes on.
    pub(super) fn shut(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.open() {
            return false;
        }
        self.shut = true;
        self.lingering = false;
        self.linger = None;
        cx.notify();
        true
    }

    /// One more frame after the one that is being drawn: what the panel's list does with a scroll that was asked for in a frame is known
    /// only when the frame is over, and the fades at its ends are drawn from it.
    fn again(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    /// The Thread goes to the item `item`: a message of the person or an answer of the agent.
    fn go(&mut self, item: usize, cx: &mut Context<Self>) {
        let list = if self.tab_now() == Tab::You { &self.marks } else { &self.says };
        if let Some(at) = list.iter().position(|&ix| ix == item) {
            self.cursor = Some(at);
            self.pressed = true;
        }
        // A message of his that is pressed is the one that the strip marks, also where the press moves nothing: it was in sight and the Thread
        // is at its end, so the list has nowhere to go and the dash that is read would stay where it was. Where motion is wanted, and the row is
        // in sight, it flashes once, so that the press is seen to have gone somewhere.
        if let Some(at) = self.marks.iter().position(|&ix| ix == item) {
            self.picked = Some(Picked { at, was: self.reading.you });
        }
        self.flash = (widgets::moves() && self.in_sight(item)).then(|| Flash { item, since: widgets::now() });
        self.chat.update(cx, |chat, cx| chat.reveal(item, cx)).ok();
        cx.notify();
    }

    /// Whether the row of `item` is wholly in sight, as the last frame drew the list: a row that was not drawn is not.
    fn in_sight(&self, item: usize) -> bool {
        let spans = self.spans.borrow();
        let (top, height) = (spans.top(), self.room.map_or(0.0, |(_, height)| height));
        spans.rows().iter().any(|&(ix, from, to)| ix == item && from >= top - 0.5 && to <= top + height + 0.5)
    }

    /// The message that is marked in his list: the one that a press went to while the Thread has not moved on, or else the one that is read.
    fn read_you(&self) -> usize {
        self.picked.map_or(self.reading.you, |picked| picked.at)
    }

    /// A tab was pressed: the list it holds is brought to where the person is.
    fn pick(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            self.centred = false;
            self.shown_at = None;
            self.cursor = None;
            self.pressed = false;
        }
        cx.notify();
    }

    /// The list that the panel shows, and the row in it that is marked: the one that the arrow keys moved to, or else the one that is read.
    fn shown_list(&self) -> (Rc<Vec<usize>>, usize) {
        let (list, read) = if self.tab_now() == Tab::You { (self.marks.clone(), self.read_you()) } else { (self.says.clone(), self.reading.said) };
        let at = self.cursor.unwrap_or(read).min(list.len().saturating_sub(1));
        (list, at)
    }

    /// Enter or Space on the frame: the Thread goes to the marked row.
    fn go_marked(&mut self, cx: &mut Context<Self>) {
        let (list, at) = self.shown_list();
        if let Some(&item) = list.get(at) {
            self.go(item, cx);
        }
    }

    /// A key while the frame has the keyboard: Up and Down, Home and End move the marked row (round the ends, as every list of the window does:
    /// `controls::walk`), Left and Right change the tab. Enter and Space press the frame (`go_marked`), Escape is the Thread's (a step back to the
    /// field), and a key with a modifier is not ours.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.platform || keys.modifiers.alt || keys.modifiers.shift {
            return;
        }
        match keys.key.as_str() {
            "up" | "down" | "home" | "end" => {
                let (list, at) = self.shown_list();
                if let Some(to) = crate::controls::walk(&keys.key, at, list.len(), event.is_held) {
                    self.cursor = Some(to);
                    self.pressed = false;
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" | "right" => {
                if !self.says.is_empty() {
                    self.pick(if keys.key == "left" { Tab::You } else { Tab::Agent }, cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    /// A mark over the whole transcript, with nothing to see: it says how big the transcript is and where the person is reading, and
    /// asks for one more frame when either is not what the frame that is being drawn was made with (the first frame knows neither).
    fn measure(&self, cx: &mut Context<Self>) -> AnyElement {
        let (rail, spans, list) = (cx.entity().downgrade(), self.spans.clone(), self.list.clone());
        let (marks, says, told) = (self.marks.clone(), self.says.clone(), self.told);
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
                        said: reading_at(&says, told.from, spans.rows(), line, end).unwrap_or(0),
                        fits: fits_on_screen(told.from, told.first, spans.rows(), spans.top(), below),
                    }
                };
                let moved = room_then.is_none_or(|(width, height)| (width - room.0).abs() > 0.5 || (height - room.1).abs() > 0.5);
                if moved || reading != reading_then || this_pressed {
                    cx.defer(move |cx| {
                        rail.update(cx, |this, cx| {
                            let gutter = this.gutter();
                            this.room = Some(room);
                            this.reading = reading;
                            if this.gutter() != gutter {
                                // The pane crossed a width where the words give the strip room (or take it back).
                                this.lay_out_again(cx);
                            }
                            if this.pressed {
                                this.seen = if this.tab_now() == Tab::You { reading.you } else { reading.said };
                                this.pressed = false;
                            }
                            if this.picked.is_some_and(|picked| picked.was != reading.you) {
                                // The Thread reads another message than it did when the press was made (the press took it there, or the reader
                                // moved it since): the dash that is read is the dash of what is read again.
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
    /// The tab that is shown: the one asked for, where the agent has said something to list.
    fn tab_now(&self) -> Tab {
        tab_shown(self.tab, self.says.len())
    }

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
        // The column stands in what the rows leave, the margin at each side and the gutter at the left (none where the pane is wide).
        let (gutter, row) = (self.gutter(), room.0 - 2.0 * S4);
        let width = (row - gutter).clamp(0.0, COLUMN);
        let tone = design::fade(self.told.theme.text, FLASH_LEVEL * widgets::Motion::clear(done, FLASH, widgets::Motion::FAST, widgets::Motion::SLOW));
        let wash = div().absolute().top(px(top)).left(px(S4 + gutter + (row - gutter - width) / 2.0)).w(px(width)).h(px(bottom - top)).rounded(px(design::R_SMALL)).bg(tone);
        Some(named(wash, || "history-rail-flash".to_string()).into_any_element())
    }

    /// The panel: the head with its two tabs, and the list of the tab that is shown, one row for each message or answer, of which only the rows
    /// in sight are built. The row of the one that is read is marked and the list is brought to it when the panel opens or the tab changes. The
    /// panel opens to the right of the frame with a bridge of its own (no gap between them for the pointer to fall through) and is opaque, so that
    /// what is under it is not pointed at. It is as tall for one tab as for the other.
    fn panel(&mut self, room: (f32, f32), cx: &mut Context<Self>) -> AnyElement {
        let theme = self.told.theme;
        let tab = self.tab_now();
        let (list, at) = self.shown_list();
        let body = body_height(panel_rows(self.marks.len(), self.says.len()), room.1);
        let panel_h = HEAD + body + 2.0 * S1;
        let top = ((room.1 - panel_h) / 2.0).max(S2);
        let handle = self.handle.clone();
        let scrolls = list.len() as f32 * ROW_H > body;
        if !self.centred {
            handle.scroll_to_item_strict(at, ScrollStrategy::Center);
            self.centred = true;
            self.shown_at = Some(at);
            if scrolls {
                self.again(cx);
            }
        } else if self.shown_at != Some(at) {
            handle.scroll_to_item(at, ScrollStrategy::Nearest);
            self.shown_at = Some(at);
            if scrolls {
                self.again(cx);
            }
        }
        let ground = design::fill(&theme, Tone::Floating);
        let rail = cx.entity().downgrade();
        let terminal = self.terminal.clone();
        let words = words_on(theme);
        let rows = uniform_list("history-rail-list", list.len(), {
            let (rail, list) = (rail.clone(), list.clone());
            move |range: Range<usize>, _window, cx| {
                let texts: Vec<String> = terminal.read(cx).chat().map_or_else(Vec::new, |log| {
                    range
                        .clone()
                        .map(|n| match log.items.get(list[n]) {
                            Some(Item::User { text, files, .. }) => your_words(text, files),
                            Some(Item::Said(text)) => answer_words(text),
                            _ => String::new(),
                        })
                        .collect()
                });
                range
                    .zip(texts)
                    .map(|(n, text)| {
                        let (rail, to, on) = (rail.clone(), list[n], n == at);
                        let row = div()
                            .id(("history-rail-row", n))
                            .w_full()
                            .h(px(ROW_H))
                            .px(px(S2 + 2.0))
                            .flex()
                            .items_center()
                            .rounded(px(design::R_SMALL))
                            .cursor_pointer()
                            .when(on, |this| this.bg(design::selected(&theme, Tone::Floating)))
                            .hover(move |style| style.bg(design::hover(&theme, Tone::Floating)))
                            .child(div().min_w_0().text_size(px(ROW)).line_height(px(16.0)).text_color(if on { theme.text } else { words }).line_clamp(2).text_ellipsis().child(text))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                rail.update(cx, |this, cx| this.go(to, cx)).ok();
                            });
                        let row = named(row, move || format!("history-rail-row-{n}"));
                        if on { named(row, || "history-rail-marked".to_string()) } else { row }.into_any_element()
                    })
                    .collect()
            }
        })
        .track_scroll(&handle)
        .w_full()
        .h(px(body));
        let (scrolled, to_end) = {
            let state = handle.0.borrow();
            let (offset, max) = (state.base_handle.offset().y, state.base_handle.max_offset().y);
            (f32::from(offset) < -0.5, f32::from(-offset) < f32::from(max) - 0.5)
        };
        let tab_of = |label: &'static str, mine: Tab, name: &'static str| {
            let rail = rail.clone();
            let on = tab == mine;
            let segment = crate::controls::segment(name, label, on, theme).on_click(move |_: &ClickEvent, _, cx| {
                rail.update(cx, |this, cx| this.pick(mine, cx)).ok();
            });
            let segment = named(segment, move || name.to_string());
            if on { named(segment, || "history-rail-tab-active".to_string()).into_any_element() } else { segment.into_any_element() }
        };
        // The agent's tab is there to be pressed where it has a list; where it has none it is greyed, and says why when it is rested on.
        let agent_tab = if self.says.is_empty() {
            named(dead_tab("Agent messages", theme), || "history-rail-tab-agent".to_string()).into_any_element()
        } else {
            tab_of("Agent messages", Tab::Agent, "history-rail-tab-agent")
        };
        let tabs = crate::controls::segmented(theme).child(tab_of("Your messages", Tab::You, "history-rail-tab-you")).child(agent_tab);
        let inner = named(div(), || "history-rail-panel".to_string())
            .relative()
            .w(px(PANEL))
            .h(px(panel_h))
            .overflow_hidden()
            .flex()
            .flex_col()
            .rounded(px(design::R_PANEL))
            .tone(&theme, Tone::Floating)
            .edge(&theme, Tone::Floating)
            .child(div().flex_none().h(px(HEAD)).px(px(S3)).flex().items_center().child(tabs))
            .child(div().flex_1().min_h_0().px(px(S1)).pb(px(S1)).child(rows))
            .when(scrolls && scrolled, |this| this.child(panel_fade(ground, true)))
            .when(scrolls && to_end, |this| this.child(panel_fade(ground, false)));
        let bridge = div()
            .id("history-rail-panel")
            .absolute()
            .top(px(top))
            .left(px(FRAME))
            .h(px(panel_h))
            .pl(px(GAP))
            .occlude()
            .child(inner)
            .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, over: &bool, _, cx| this.over(Place::Panel, *over, cx)));
        bridge.into_any_element()
    }
}

/// The colour of the words of a row: the quiet words of the theme where they can be read on the panel's ground, and its plain text where
/// they cannot (`dim` is made for the pane, the chips and the cards, and the panel is a lighter ground than those).
pub(super) fn words_on(theme: Theme) -> gpui_kit::Hsla {
    let ground = design::fill(&theme, Tone::Floating);
    if contrast(dim(theme), ground) >= READABLE { dim(theme) } else { theme.text }
}

/// A tab that cannot be pressed (the agent has said nothing yet): the same shape as a tab, in the faint ink of what is off, and when it is rested
/// on it says why.
fn dead_tab(label: &'static str, theme: Theme) -> gpui_kit::Stateful<Div> {
    div()
        .id("history-rail-tab-off")
        .h(px(crate::controls::ICON_BUTTON))
        .px(px(design::MD))
        .mx(px(1.0))
        .flex()
        .items_center()
        .rounded(px(crate::controls::RADIUS))
        .text_size(px(12.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(crate::controls::ink(crate::controls::State::Disabled, &theme))
        .tooltip(widgets::tip("No answers yet", None, None, theme))
        .child(label)
}

/// A fade at one end of the panel's list, under the tabs or at its foot, where the list goes on past it.
fn panel_fade(ground: gpui_kit::Hsla, top: bool) -> Div {
    let (solid, clear) = (ground, design::fade(ground, 0.0));
    let (from, to) = if top { (solid, clear) } else { (clear, solid) };
    let shade = div().absolute().left_0().right_0().h(px(PANEL_FADE)).bg(gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0)));
    if top { shade.top(px(HEAD)) } else { shade.bottom(px(S1)) }
}

impl Render for HistoryRail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.told.theme;
        self.focused = self.focus.is_focused(window);
        let root = div().absolute().top_0().left_0().size_full().child(self.measure(cx));
        if hidden_for(self.marks.len(), self.room.map(|(width, _)| width), self.reading.fits).is_some() {
            // What the pointer was on is not there, and so it is not on it any more.
            self.over_frame = false;
            self.over_panel = false;
            self.lingering = false;
            self.linger = None;
            self.shut = false;
            self.was_open = false;
            self.centred = false;
            self.cursor = None;
            self.picked = None;
            self.flash = None;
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
            // The panel opens at the message that is read, on the list of the person's own, and what it was closed by is forgotten.
            self.centred = false;
            self.tab = Tab::You;
            self.shown_at = None;
            self.cursor = None;
            self.pressed = false;
        }
        self.was_open = open;
        if !open {
            self.over_panel = false;
        }
        // The Thread moved on by itself: the marked row is the one that is read again, wherever the arrow keys or a press had left it.
        let read = if self.tab_now() == Tab::You { self.reading.you } else { self.reading.said };
        if read != self.seen {
            self.seen = read;
            if !self.pressed && self.cursor != Some(read) {
                self.cursor = None;
            }
        }
        let at = self.read_you().min(self.marks.len() - 1);
        let shown = thinned(self.marks.len(), at, fit_most(room.1));
        // What a press on the frame goes to: the item of the message of the dash that is nearest.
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
                // At the frame's own corner, and not where the padding that is left for the dashes would put it.
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            // The pointer is on the strip whether or not a key was pressed since it moved: Escape shuts the panel for as long as the pointer rests
            // there, and a key that is pressed does not count as the pointer leaving (the default of a hover listener).
            .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, over: &bool, _, cx| this.over(Place::Frame, *over, cx)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| match event.mouse_position() {
                Some(at) => {
                    let y = f32::from(at.y) - this.frame.get().1;
                    this.go(items[nearest(y, items.len())], cx);
                }
                // Enter or Space: the keyboard has no point to press at, so it is the row that is marked.
                None => this.go_marked(cx),
            }));
        let mut frame = crate::controls::key_stop(frame, &self.focus, "history-rail", &theme).on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.key(event, cx)));
        let levels = levels(theme);
        for &k in &shown {
            let on = k == at;
            let dash = div().w(px(if on { DASH_ON } else { DASH })).h(px(THICK)).rounded_full().bg(ink(theme, levels.of(open, on)));
            let dash = named(dash, move || format!("history-rail-dash-{k}"));
            let dash = if on { named(dash, || "history-rail-active".to_string()) } else { dash };
            frame = frame.child(div().flex_none().w_full().h(px(PITCH)).flex().items_center().justify_center().child(dash));
        }
        // Centred in the room, at the pane's left edge inside the inset.
        let mut side = div().absolute().top_0().bottom_0().left(px(INSET)).w(px(FRAME)).flex().flex_col().justify_center().child(named(frame, || "history-rail".to_string()));
        if open {
            side = side.child(self.panel(room, cx));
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
