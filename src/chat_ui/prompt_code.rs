//! The keys of the field inside a block of code (a fence of backticks or tildes, `prompt_marks.rs`): Return writes a line that begins as the one it was pressed in does,
//! Tab and Shift and Tab put the lines that the selection touches in or out by one step, and the key that sends is the one that is no part of code (`view_code.rs`
//! says so on the button's tip). Code is read as it is: nothing but the whitespace at the start of a line is looked at, and no other byte of the draft is ever
//! rewritten, so that a pasted command or a program goes out as it was written.
//!
//! It is pure, text and a selection in and an `Edit` out, as `prompt_marks.rs` is; the window applies it as ONE step of undo. Every offset is a byte of the text, on
//! the edge of a character, as the kit counts them.

use std::ops::Range;

use super::prompt_marks::{Edit, break_for, clean, covered, fence_of, fences_of, line_of, line_ranges};

/// The most that a step of indentation made of spaces may be, and the least: two spaces are what a file of YAML or JSON has, eight is already a tab.
const LEAST_STEP: usize = 2;
const MOST_STEP: usize = 8;

/// What a block of code is when words are looked at in it: the lines of the text, and the rows of its opening fence and of its closing one. A block that is never closed
/// has no closing row: its words run to the last line.
struct Held {
    lines: Vec<Range<usize>>,
    open: usize,
    close: usize,
    closed: bool,
}

impl Held {
    /// The rows of the words of the block: the ones between the fences.
    fn body(&self) -> Range<usize> {
        self.open + 1..if self.closed { self.close } else { self.close + 1 }
    }

    /// Whether a place of the text is among the words of the block, which is from the end of the line of the opening fence, where the line break is, to the start of the line of the
    /// closing one: a line written there is a line of the block. The fences themselves are not code.
    fn holds(&self, at: usize) -> bool {
        self.lines[self.open].end <= at && (!self.closed || at <= self.lines[self.close].start)
    }
}

/// The block of code that holds the whole of the selection, if there is one.
fn held(text: &str, sel: &Range<usize>) -> Option<Held> {
    let lines = line_ranges(text);
    let fences = fences_of(text, &lines);
    let fence = fence_of(&fences, line_of(&lines, sel.start))?;
    let held = Held { lines, open: fence.open, close: fence.close, closed: fence.closed };
    (held.holds(sel.start) && held.holds(sel.end)).then_some(held)
}

/// Whether the selection is inside a block of code, so that the keys below are the code's: a caret between the fences, or words that are all between them.
pub(crate) fn in_code(text: &str, sel: Range<usize>) -> bool {
    // Code needs a fence, and most drafts have none: the words are not read line by line for them.
    (text.contains("```") || text.contains("~~~")) && held(text, &clean(text, &sel)).is_some()
}

/// The whitespace that begins a line, in bytes.
fn lead_len(words: &str) -> usize {
    words.len() - words.trim_start_matches([' ', '\t']).len()
}

/// Return inside a block of code: a line break, and after it the whitespace that the line began with, up to the caret where the caret is inside that whitespace. What is
/// selected is replaced by the break, as a letter would replace it. Nothing where the selection is not inside a block of code.
pub(crate) fn code_enter(text: &str, sel: Range<usize>) -> Option<Edit> {
    let sel = clean(text, &sel);
    let held = held(text, &sel)?;
    let line = &held.lines[line_of(&held.lines, sel.start)];
    let lead = line.start + lead_len(&text[line.clone()]);
    let insert = format!("{}{}", break_for(text, line), &text[line.start..lead.min(sel.start)]);
    let at = sel.start + insert.len();
    Some(Edit { range: sel, insert, select: at..at })
}

/// The step of indentation of a block: a tab where its first indented line begins with one, else as many spaces as the least that any of its lines is indented by (between two
/// and eight), and four where none is.
fn step_of(text: &str, held: &Held) -> String {
    let mut least = usize::MAX;
    for row in held.body() {
        let words = &text[held.lines[row].clone()];
        if words.trim().is_empty() {
            continue;
        }
        if words.starts_with('\t') {
            return "\t".to_string();
        }
        let spaces = words.len() - words.trim_start_matches(' ').len();
        if spaces > 0 {
            least = least.min(spaces);
        }
    }
    " ".repeat(if least == usize::MAX { 4 } else { least.clamp(LEAST_STEP, MOST_STEP) })
}

/// Tab inside a block of code puts it in by one step, and Shift and Tab (`outdent`) takes it out by one. A caret that is Tab's goes on to the next step of its line (a tab is a tab); words
/// that are selected put every line that they touch one step in, and Shift and Tab takes a step off every such line, or off the line of the caret. The words of the lines stay as they
/// were, the empty lines stay empty, and what is selected stays selected. Nothing where the selection is not among the words of a block (the fences are no code), or where
/// Shift and Tab finds no line to take a step off, so that the key goes on to what it is otherwise.
pub(crate) fn code_tab(text: &str, sel: Range<usize>, outdent: bool) -> Option<Edit> {
    let sel = clean(text, &sel);
    let held = held(text, &sel)?;
    let (first, last) = covered(&held.lines, &sel);
    let body = held.body();
    if first < body.start || last >= body.end {
        return None;
    }
    let step = step_of(text, &held);
    if !outdent && sel.is_empty() {
        let line = &held.lines[first];
        let insert = if step == "\t" { step } else { " ".repeat(step.len() - text[line.start..sel.start].chars().count() % step.len()) };
        let at = sel.start + insert.len();
        return Some(Edit { range: sel, insert, select: at..at });
    }
    // For each row: the whitespace that is taken off, or the step that is put on, at its start.
    let width = if step == "\t" { 4 } else { step.len() };
    let mut new = String::new();
    let mut moved = Vec::new();
    for row in first..=last {
        let line = &held.lines[row];
        let words = &text[line.clone()];
        let (cut, put) = if outdent {
            let cut = if words.starts_with('\t') { 1 } else { words.len() - words.trim_start_matches(' ').len() };
            (cut.min(if words.starts_with('\t') { 1 } else { width }), "")
        } else if words.is_empty() {
            (0, "")
        } else {
            (0, step.as_str())
        };
        if row > first {
            // The break between the two lines is the one that stood there (`\n`, or the `\r\n` of a Windows text): no byte of the code but its indent is rewritten.
            new.push_str(&text[held.lines[row - 1].end..line.start]);
        }
        let new_start = held.lines[first].start + new.len();
        moved.push((line.start, cut, put.len(), new_start));
        new.push_str(put);
        new.push_str(&words[cut..]);
    }
    if text[held.lines[first].start..held.lines[last].end] == new {
        return None;
    }
    // Where a place of the old text is in the new: after what was put at the start of its line, or at the start of the line where it stood in what was taken off.
    let map = |at: usize, start: bool| {
        let (line_start, cut, put, new_start) = moved[line_of(&held.lines, at).clamp(first, last) - first];
        if at <= line_start + cut {
            if start || cut > 0 { new_start } else { new_start + put }
        } else {
            new_start + put + (at - line_start - cut)
        }
    };
    let range = held.lines[first].start..held.lines[last].end;
    let select = map(sel.start, true)..map(sel.end, false);
    Some(Edit { range, insert: new, select })
}
