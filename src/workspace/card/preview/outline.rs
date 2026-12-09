//! The headings of a Markdown page, and the list of them that stands beside a page that is long (`b3389`): which lines of the text a page is made of
//! are headings, what each says, and where it is, so that the page's own view can be asked to bring that line into view. What is known of them with no
//! window is the first half of this file; the list that is drawn, and what a press on a row of it does, is the second (`Workspace::page_outline`).
//! The list is offered where the page is more than three screens tall, has at least three headings, and the card has the room for it beside the page:
//! it takes room that a page of its width leaves empty, and a page that is short or narrow keeps all of what it had.

use super::*;
use gpui_kit::component::text::TextViewState;
use std::ops::Range;
use crate::design::{Form, Shaped};

/// The width of the list.
pub(super) const WIDTH: f32 = 200.0;
/// A card narrower than this keeps all of its room for the page.
pub(super) const FROM_WIDTH: f32 = 900.0;
/// A page is long when it is more than this many screens tall.
pub(super) const SCREENS: f32 = 3.0;
/// A page with fewer headings than this has no list to look in.
pub(super) const AT_LEAST: usize = 3;
/// The most rows of the list; a page with more headings keeps its first ones in it.
const MOST: usize = 300;
/// The most chars of a heading's words that are read for its row, which is one line of a narrow column and cuts what does not fit.
const MOST_TITLE: usize = 1000;
/// The most links, one inside another, that a heading's words are cleaned of.
const MOST_INSIDE: usize = 6;
/// How far under the top of the view a heading is brought to stand: the room the page has over its first line, so that the first heading of a page that
/// is at its top is where it is.
pub(super) const AIR: f32 = 18.0;

/// One heading of a page: its level (`#` is 1), what it says as a reader sees it, and where its words are in the text of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Heading {
    pub(super) level: u8,
    pub(super) title: String,
    /// The bytes of the heading's words in the text of the page: what the page's view is asked to show.
    pub(super) at: Range<usize>,
}

/// The headings of `text`, in the order they stand: the lines that begin with one to six `#`, and a line that a row of `=` or `-` stands under. What is in a
/// fenced block of code is no heading, nor is a line that is indented as code, and a heading that says nothing is left out.
pub(super) fn headings(text: &str) -> Vec<Heading> {
    let mut found = Vec::new();
    // The fence that is open (its mark and how many it has), and the line before this one when a row under it would make it a heading.
    let mut fence: Option<(char, usize)> = None;
    let mut above: Option<(Range<usize>, &str)> = None;
    let mut at = 0;
    for raw in text.split_inclusive('\n') {
        let begins = at;
        at += raw.len();
        let line = raw.trim_end_matches(['\n', '\r']);
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let marks = |mark: char| trimmed.chars().take_while(|c| *c == mark).count();
        if let Some((mark, most)) = fence {
            if indent < 4 && marks(mark) >= most && trimmed.trim_start_matches(mark).trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if indent >= 4 {
            above = None;
            continue;
        }
        let opening = [('`', marks('`')), ('~', marks('~'))].into_iter().find(|(_, count)| *count >= 3);
        if opening.is_some() {
            fence = opening;
            above = None;
            continue;
        }
        if let Some((level, words)) = atx(trimmed) {
            above = None;
            let title = plain(&trimmed[words.clone()]);
            if !title.is_empty() {
                let from = begins + indent;
                found.push(Heading { level, title, at: from + words.start..from + words.end });
            }
            continue;
        }
        if let Some(level) = underline(trimmed)
            && let Some((range, words)) = above.take()
        {
            let title = plain(words);
            if !title.is_empty() {
                found.push(Heading { level, title, at: range });
            }
            continue;
        }
        above = is_a_paragraph_line(trimmed).then(|| (begins + indent..begins + line.len(), trimmed));
    }
    found
}

/// The level of a line that is a heading of the kind that begins with `#`, and where its words are in the line: one to six `#`, a space (or the end of the
/// line) after them, and the words, which do not take the closing `#`s that some write after them.
fn atx(trimmed: &str) -> Option<(u8, Range<usize>)> {
    let marks = trimmed.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&marks) {
        return None;
    }
    let mut end = trimmed.trim_end().len();
    if !(end == marks || trimmed[marks..].starts_with([' ', '\t'])) {
        return None;
    }
    // A row of `#` at the end is a closing one where a space stands before it (`## Two ##`); `C#` keeps its own.
    let closing = trimmed[..end].trim_end_matches('#').len();
    if closing < end && trimmed[..closing].ends_with([' ', '\t']) {
        end = closing;
    }
    let words = &trimmed[marks..end.max(marks)];
    let start = marks + (words.len() - words.trim_start().len());
    Some((marks as u8, start..start.max(marks + words.trim_end().len())))
}

/// The level of the heading that a row stands under: `=` is the first, `-` the second.
fn underline(trimmed: &str) -> Option<u8> {
    let row = trimmed.trim_end();
    let first = row.chars().next()?;
    if !row.chars().all(|c| c == first) {
        return None;
    }
    match first {
        '=' => Some(1),
        '-' if row.len() >= 2 => Some(2),
        _ => None,
    }
}

/// Whether a line is the kind of line that a row under it makes a heading: words, and not the start of a list, a quote, a table, a block of code or markup
/// of its own.
fn is_a_paragraph_line(trimmed: &str) -> bool {
    let first = trimmed.chars().next();
    let list = trimmed.starts_with(['-', '*', '+']) && trimmed[1..].starts_with([' ', '\t']);
    let numbered = trimmed.split_once(['.', ')']).is_some_and(|(digits, rest)| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && rest.starts_with(' '));
    // A row of dashes, stars or the like is a rule or an underline, and has no words to be the heading's.
    let row = trimmed.chars().all(|c| matches!(c, '-' | '=' | '*' | '_' | ' '));
    first.is_some() && !list && !numbered && !row && !matches!(first, Some('>' | '|' | '#' | '<' | '`' | '~'))
}

/// What a heading says as a reader sees it: the marks of emphasis are not in it, the words of code are what was written in the ticks, a link is its words and
/// a picture is its text. No more than `MOST_TITLE` chars of the words are read, and a link inside a link is cleaned as far as `MOST_INSIDE` of them: the list is made
/// again with every frame of the page, and a title of nothing but openers took the square of its length and, nested, the square of its memory.
fn plain(title: &str) -> String {
    plain_inside(crate::graphemes::head(title, MOST_TITLE), 0)
}

/// `plain` of words that stand inside `depth` links; what is deeper than `MOST_INSIDE` of them is left as it was written.
fn plain_inside(title: &str, depth: usize) -> String {
    if depth > MOST_INSIDE {
        return title.trim().to_string();
    }
    let chars: Vec<char> = title.chars().collect();
    let ends = Ends::of(&chars);
    let mut out = String::with_capacity(title.len());
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let (before, after) = (at.checked_sub(1).map(|ix| chars[ix]), chars.get(at + 1).copied());
        match c {
            '`' => match chars[at + 1..].iter().position(|next| *next == '`') {
                Some(len) => {
                    out.extend(&chars[at + 1..at + 1 + len]);
                    at += len + 2;
                }
                None => at += 1,
            },
            '\\' if after.is_some_and(|next| next.is_ascii_punctuation()) => {
                out.push(chars[at + 1]);
                at += 2;
            }
            '!' if after == Some('[') => at += 1,
            '[' => match link_in(&chars, &ends, at) {
                Some((words, next)) => {
                    out.push_str(&plain_inside(&words, depth + 1));
                    at = next;
                }
                None => {
                    out.push(c);
                    at += 1;
                }
            },
            // A star is a mark of emphasis unless it stands alone between spaces; an underscore only where a word begins or ends at it (`snake_case` is a name).
            '*' if !(before.is_none_or(char::is_whitespace) && after.is_none_or(char::is_whitespace)) => at += 1,
            '_' if before.is_some_and(char::is_alphanumeric) != after.is_some_and(char::is_alphanumeric) => at += 1,
            '~' if after == Some('~') || before == Some('~') => at += 1,
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
    out.trim().to_string()
}

/// The words of the link that opens at `at` (a `[`), and where the text goes on after it: `[words](where)` and `[words][name]`.
fn link_in(chars: &[char], ends: &Ends, at: usize) -> Option<(String, usize)> {
    let close = ends.shut.get(at).copied().flatten()?;
    let shut = match chars.get(close + 1)? {
        '(' => ')',
        '[' => ']',
        _ => return None,
    };
    let end = ends.next(shut, close + 2)?;
    Some((chars[at + 1..close].iter().collect(), end + 1))
}

/// Where the `[` of some chars are shut and where the `)` and `]` that end a link stand, found in one pass: a link that looked for its ends by reading to the end of the
/// title, from each `[`, made a title of openers take the square of its length.
struct Ends {
    /// For each char that is a `[` that a `]` shuts (with the `[` and `]` inside it paired), the place of that `]`.
    shut: Vec<Option<usize>>,
    parens: Vec<usize>,
    squares: Vec<usize>,
}

impl Ends {
    fn of(chars: &[char]) -> Ends {
        let mut ends = Ends { shut: vec![None; chars.len()], parens: Vec::new(), squares: Vec::new() };
        let mut open = Vec::new();
        for (at, ch) in chars.iter().enumerate() {
            match ch {
                '[' => open.push(at),
                ']' => {
                    ends.squares.push(at);
                    if let Some(from) = open.pop() {
                        ends.shut[from] = Some(at);
                    }
                }
                ')' => ends.parens.push(at),
                _ => {}
            }
        }
        ends
    }

    /// The first place at or after `from` where `shut` (a `)` or a `]`) stands.
    fn next(&self, shut: char, from: usize) -> Option<usize> {
        let places = if shut == ')' { &self.parens } else { &self.squares };
        places.get(places.partition_point(|at| *at < from)).copied()
    }
}

/// How far a row of the list is moved in for the level of its heading, against the shallowest level that the page has.
pub(super) fn indent_of(level: u8, shallowest: u8) -> f32 {
    f32::from(level.saturating_sub(shallowest).min(3)) * 10.0
}

/// Whether the page has its list beside it: it has headings enough, the card has the room, and the page is more than three screens tall (`most` is the
/// most that the page scrolls, as the view measured it the frame before, so the page is `viewport + most` tall). A page that has not been measured yet has
/// none.
pub(super) fn wanted(count: usize, width: f32, viewport: f32, most: f32) -> bool {
    count >= AT_LEAST && may_be_long(width, viewport, most) && viewport > 0.0
}

/// Whether the headings of the page are worth looking for: the card has the room and the page is not known to be short (one that has not been measured is
/// not), so that a page that cannot have a list is not read for headings with every frame.
pub(super) fn may_be_long(width: f32, viewport: f32, most: f32) -> bool {
    width >= FROM_WIDTH && (viewport <= 0.0 || most > (SCREENS - 1.0) * viewport)
}

/// Where the page is scrolled to (an offset: never over nothing, never past what the page scrolls) so that the line whose top is at `line` stands `AIR` under
/// the top of the view at `view` (both from the top of the window), the page being at `offset` now.
pub(super) fn offset_to_show(line: f32, view: f32, offset: f32, most: f32) -> f32 {
    (offset - (line - view - AIR)).clamp(-most.max(0.0), 0.0)
}

impl Workspace {
    /// The list of the headings of a page that stands at its right: a quiet row for each, moved in for its level, and a press on one takes the page to it.
    pub(super) fn page_outline(&self, found: &[Heading], state: &Entity<TextViewState>, page: &SharedString) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let shallowest = found.iter().map(|heading| heading.level).min().unwrap_or(1);
        let rows = found.iter().take(MOST).enumerate().map(|(ix, heading)| {
            let (state, page, at) = (state.clone(), page.clone(), heading.at.clone());
            probe::named(
                div()
                    .id(("file-preview-outline-row", ix))
                    .w_full()
                    .flex_none()
                    .pl(px(6.0 + indent_of(heading.level, shallowest)))
                    .pr(px(6.0))
                    .py(px(3.0))
                    .shaped(Form::Chip)
                    .truncate()
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(if heading.level == shallowest { theme.text_dim } else { theme.text_faint })
                    .hover(move |style| style.text_color(theme.text))
                    .on_click(move |_: &ClickEvent, _, cx| show(&state, &page, &at, cx))
                    .child(SharedString::from(heading.title.clone())),
                move || format!("file-preview-outline-{ix}"),
            )
        });
        probe::named(
            div()
                .id("file-preview-outline")
                .flex_none()
                .w(px(WIDTH))
                .overflow_y_scroll()
                .pr(px(14.0))
                .py(px(18.0))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .children(rows),
            || "file-preview-outline".to_string(),
        )
        .into_any_element()
    }
}

/// Asks the view of the page to bring the line at `at` of `page` into view. The bytes index the text of the page, and the view's own text is that once the
/// parse of the page has landed; before, a press does nothing, and the next one does.
fn show(state: &Entity<TextViewState>, page: &SharedString, at: &Range<usize>, cx: &mut gpui_kit::App) {
    state.update(cx, |state, cx| {
        let rendered = state.rendered_text();
        if rendered.source() != page.as_ref() {
            return;
        }
        if let Some(range) = rendered.range_for_source(at.clone()) {
            let _ = state.reveal_range(range, cx);
        }
    });
}

/// What the view of the page does when the line that it was asked to show is laid out and not in sight (`line` is its place in the window): the page
/// scrolls to stand it near its top, and another frame is asked for, in which it is seen and the asking is over.
pub(super) fn bring(scroll: &gpui_kit::ScrollHandle, line: gpui_kit::Bounds<gpui_kit::Pixels>, window: &mut Window) {
    let (view, now) = (scroll.bounds(), scroll.offset());
    let to = offset_to_show(f32::from(line.top()), f32::from(view.top()), f32::from(now.y), f32::from(scroll.max_offset().y));
    scroll.set_offset(point(now.x, px(to)));
    window.refresh();
}
