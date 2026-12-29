//! omp's composer: the box of what is typed, drawn in one of eight shapes (`composer.shape` in omp's settings; `Edge::Composer`).
//!
//! `band` has been the default since omp 19.0.0, so a person who never chose a shape draws it; `claude` is the one that the card was first read on (omp 18.16.0). The shape is
//! not the card's to say, so each is told by what it draws, from the foot of the screen up, and the first that is there whole is the box. omp's own list of shapes says what each
//! puts around the rows of the words, and the real screens of omp 19.4.9 in each of them (`omp_shapes/`, four states each) say how that looks:
//!
//! - `claude`: a rule over the words and one under them, `\u{276f}` and a space before the first row and two spaces before the rest, and one row of the agent's own under the lower rule.
//!   It is read as every box between two rules is (`ruled`), by the card's own `marks` and `indent`.
//! - `pi`: the same two rules, no mark, and ONE space before every row.
//! - `box`: a top border with the status in it (`\u{256d}\u{2500}...\u{256e}`), every row between a bar and two spaces and two spaces and a bar, and the last row of the words merged into the
//!   bottom border (`\u{2570}\u{2500} words \u{2500}\u{256f}`).
//! - `band`: the status as a row over the words, the first row after `\u{2570}\u{2500} ` and the rest indented by as much, and nothing under the last.
//! - `borderless`: `\u{276f}` and a space before the first row, two spaces before the rest, and under the last row one row of status.
//! - `rule`: ONE rule over the words, the rows of `borderless`, a blank row and the row of status.
//! - `field`: every row between `\u{2590}` and `\u{258c}`, a space inside each, then a blank row and the row of status.
//! - `rail`: every row after `\u{258e}` and a space, then a blank row and the row of status.
//!
//! The empty box of all eight carries a hint at its right end (`shift-tab to change thinking effort`, drawn with the two glyphs of those keys) that the text of the screen does not tell from
//! words, so omp stays `ghost`: its words are read only up to the cursor, which stands at the start of an empty box and after the last typed word.
//!
//! Every shape stands at the foot of the screen with nothing but its own rows under it, so a menu that opens under the box (omp draws its completions there) or a row of an extension
//! is not the foot, and the screen is not read.

use super::{DraftFrame, Found, MOST_ROWS, after_mark, rule_width, ruled};

/// The heavy angle that begins the first row of the words in `claude`, `borderless` and `rule`.
const ANGLE: &str = "\u{276f}";
/// What begins the first row of the words in `band`, and the last row of the words in `box`: a corner and a dash.
const CORNER: &str = "\u{2570}\u{2500}";
/// The corners and the sides of `box`.
const TOP_LEFT: char = '\u{256d}';
const TOP_RIGHT: char = '\u{256e}';
const SIDE: &str = "\u{2502}";
const BOTTOM_RIGHT: &str = "\u{2500}\u{256f}";
/// The accents at the left of every row of `rail` and `field`, and the cap at the right of `field`.
const RAIL: char = '\u{258e}';
const FIELD_LEFT: char = '\u{2590}';
const FIELD_RIGHT: char = '\u{258c}';

/// The box of `frame` on the screen whose rows are `rows`, in whichever of omp's shapes is there whole.
pub(super) fn find<'a>(frame: &DraftFrame, rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    between_rules(frame, rows, columns)
        .or_else(|| rounded_box(rows, columns))
        .or_else(|| band(rows, columns))
        .or_else(|| accent_rows(rows, columns, RAIL, None))
        .or_else(|| accent_rows(rows, columns, FIELD_LEFT, Some(FIELD_RIGHT)))
        .or_else(|| under_a_rule(rows, columns))
        .or_else(|| angle_rows(rows, columns))
}

/// The finders that read `rows`, each asked alone and named: a screen shows the box of ONE shape, so a second name is a finder that is too loose (the tests ask).
#[cfg(any(test, test_support))]
pub(super) fn readers(frame: &DraftFrame, rows: &[&str], columns: usize) -> Vec<&'static str> {
    let asked = [
        ("between_rules", between_rules(frame, rows, columns).is_some()),
        ("rounded_box", rounded_box(rows, columns).is_some()),
        ("band", band(rows, columns).is_some()),
        ("rail", accent_rows(rows, columns, RAIL, None).is_some()),
        ("field", accent_rows(rows, columns, FIELD_LEFT, Some(FIELD_RIGHT)).is_some()),
        ("under_a_rule", under_a_rule(rows, columns).is_some()),
        ("angle_rows", angle_rows(rows, columns).is_some()),
    ];
    asked.into_iter().filter(|(_, read)| *read).map(|(name, _)| name).collect()
}

/// `claude` and `pi`: two rules as wide as each other. The first row says which: `claude` begins it with the card's mark, and is returned as `ruled` found it, to be read by the
/// card's `marks` and `indent` as it was when it was the only shape; `pi` has a space before every row, which is taken off here.
fn between_rules<'a>(frame: &DraftFrame, rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    let found = ruled(frame, rows, None)?;
    let first = found.rows.first().copied()?;
    if after_mark(frame, first).is_some() {
        return Some(found);
    }
    let mut words = Vec::with_capacity(found.rows.len());
    for row in found.rows.iter() {
        words.push(if row.is_empty() { "" } else { row.strip_prefix(' ')? });
    }
    // Two rules with nothing between them are every program's, and a space before the words is the only mark of this shape: at least one row says something.
    if found.rows.iter().all(|row| row.is_empty()) {
        return None;
    }
    Some(Found { rows: words, left: 1, width: columns.saturating_sub(2), words_only: true, ..found })
}

/// `box`: found from its last row, which holds the last row of the words between a corner and a dash at the left and a dash and a corner at the right, and the rows above it up to the
/// top border. The status that stands in the top border is the agent's and says whatever it likes, so only its two ends are looked at. A row of the words is not measured against the
/// others: a person's text may have characters that are as wide to one program as they are narrow to another.
fn rounded_box<'a>(rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    let last = rows.len().checked_sub(1)?;
    let inner = rows[last].strip_prefix(CORNER)?.strip_suffix(BOTTOM_RIGHT)?;
    let mut words = vec![inner.strip_prefix(' ')?.trim_end()];
    let mut at = last;
    let top = loop {
        if at == 0 || last - at >= MOST_ROWS {
            return None;
        }
        at -= 1;
        if rows[at].starts_with(TOP_LEFT) {
            break at;
        }
        let inner = rows[at].strip_prefix(SIDE)?.strip_prefix("  ")?.strip_suffix(SIDE)?.strip_suffix("  ")?;
        words.push(inner.trim_end());
    };
    if !rows[top].starts_with("\u{256d}\u{2500}") || !rows[top].ends_with(TOP_RIGHT) {
        return None;
    }
    words.reverse();
    Some(Found { rows: words, first_row: top + 1, barred: false, left: 3, width: columns.saturating_sub(6), words_only: true })
}

/// `band`: the first row of the words begins with the corner and a dash, the rows under it with three spaces, and the last of them is the last row of the screen. The row over the
/// corner is the band of the agent's status, which begins with one space: a row that does not is something else of the screen's (a shell's own two-line prompt has a corner of its own
/// at the start of the row over the one that begins with `\u{2570}\u{2500}`).
fn band<'a>(rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    let last = rows.len().checked_sub(1)?;
    let first = (last.saturating_sub(MOST_ROWS)..=last).rev().find(|&at| rows[at].starts_with(CORNER))?;
    let status = rows[first.checked_sub(1)?];
    if !status.starts_with(' ') || status.starts_with("  ") {
        return None;
    }
    let rest = rows[first].strip_prefix(CORNER)?;
    let mut words = Vec::with_capacity(last + 1 - first);
    words.push(if rest.is_empty() { "" } else { rest.strip_prefix(' ')? });
    for row in &rows[first + 1..=last] {
        words.push(indented_by(row, "   ")?);
    }
    Some(Found { rows: words, first_row: first, barred: false, left: 3, width: columns.saturating_sub(3), words_only: true })
}

/// `rail` and `field`: every row of the words begins with the accent (`field` shuts each with its cap) and a space, a blank row stands under the last, and under that the row of
/// status.
fn accent_rows<'a>(rows: &[&'a str], columns: usize, accent: char, cap: Option<char>) -> Option<Found<'a>> {
    let bar = rows.len().checked_sub(1)?;
    let gap = bar.checked_sub(1)?;
    let end = gap.checked_sub(1)?;
    if rows[bar].is_empty() || !rows[gap].is_empty() {
        return None;
    }
    let mut first = end + 1;
    while first > 0 && end + 1 - first < MOST_ROWS && rows[first - 1].starts_with(accent) {
        first -= 1;
    }
    if first > end {
        return None;
    }
    let mut words = Vec::with_capacity(end + 1 - first);
    for row in &rows[first..=end] {
        let inner = row.strip_prefix(accent)?;
        let inner = match cap {
            Some(cap) => inner.strip_suffix(cap)?,
            None => inner,
        };
        words.push(if inner.is_empty() { "" } else { inner.strip_prefix(' ')?.trim_end() });
    }
    let sides = if cap.is_some() { 4 } else { 2 };
    Some(Found { rows: words, first_row: first, barred: false, left: 2, width: columns.saturating_sub(sides), words_only: true })
}

/// `rule`: ONE rule over the words, which are the rows of `borderless`, then a blank row and the row of status.
fn under_a_rule<'a>(rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    let bar = rows.len().checked_sub(1)?;
    let gap = bar.checked_sub(1)?;
    let end = gap.checked_sub(1)?;
    if rows[bar].is_empty() || !rows[gap].is_empty() || rows[end].is_empty() {
        return None;
    }
    let first = (end.saturating_sub(MOST_ROWS)..=end).rev().find(|&at| after_angle(rows[at]).is_some())?;
    rule_width(rows[first.checked_sub(1)?])?;
    angle_box(rows, first, end, columns)
}

/// `borderless`: the angle and its space, the rows under it, and the row of status that is the last of the screen. That is little to go by, so the row of status must look like one
/// (`is_bar`), and the last row of the words is not blank (a blank row over the status is the gap of `rule`, `field` and `rail`).
fn angle_rows<'a>(rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    let bar = rows.len().checked_sub(1)?;
    let end = bar.checked_sub(1)?;
    if !is_bar(rows[bar]) || rows[end].is_empty() {
        return None;
    }
    let first = (end.saturating_sub(MOST_ROWS)..=end).rev().find(|&at| after_angle(rows[at]).is_some())?;
    angle_box(rows, first, end, columns)
}

/// The rows from `first` to `end` as `claude`, `rule` and `borderless` draw them: the angle and its space, then two spaces before each row under it.
fn angle_box<'a>(rows: &[&'a str], first: usize, end: usize, columns: usize) -> Option<Found<'a>> {
    let mut words = Vec::with_capacity(end + 1 - first);
    words.push(after_angle(rows[first])?);
    for row in &rows[first + 1..=end] {
        words.push(indented_by(row, "  ")?);
    }
    Some(Found { rows: words, first_row: first, barred: false, left: 2, width: columns.saturating_sub(2), words_only: true })
}

/// What a row has after the angle and its space; the angle alone is an empty box with no hint.
fn after_angle(row: &str) -> Option<&str> {
    let rest = row.strip_prefix(ANGLE)?;
    if rest.is_empty() { Some("") } else { rest.strip_prefix(' ') }
}

/// A row under the first: blank, or the words after `indent`.
fn indented_by<'a>(row: &'a str, indent: &str) -> Option<&'a str> {
    if row.is_empty() { Some("") } else { row.strip_prefix(indent) }
}

/// Whether `row` is the row of status that omp draws under its box in `borderless`: one space before it, and the parts of the status cut apart by ` \u{b7} ` or ` > ` (or by one of
/// the arrows of a patched font, `\u{e0b0}` to `\u{e0bf}`). A row of any program's output is not likely to be that.
fn is_bar(row: &str) -> bool {
    row.starts_with(' ')
        && !row.starts_with("  ")
        && (row.contains(" \u{b7} ") || row.contains(" > ") || row.chars().any(|ch| ('\u{e0b0}'..='\u{e0bf}').contains(&ch)))
}
