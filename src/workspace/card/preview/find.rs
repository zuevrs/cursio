//! Find in the text of a file that is read in the panel (b3562): `⌘F` opens a row under the head with a field in it, and the words are looked
//! for in the lines as they are drawn. Every place that says them is lit, the one that is looked at is lit more, `Enter` or `⌘G` goes on to the next
//! place and `⇧Enter` or `⇧⌘G` to the one before it (round at the ends), and `Esc` shuts the row and gives the keyboard back to the lines. The three
//! switches are the ones the find bars of a terminal and of a Thread have (`find_kit`: capitals count, a match stands by itself, the words are a
//! pattern), and the count says what theirs say. What is found, and where the look goes next, needs no window and is the first half of this file; the
//! row and the keys are the second.
//!
//! Only the file's own text is looked in, and only the lines that are drawn: not a table, a picture, a PDF, a Markdown file that is set as a page, nor
//! a plugin's document. A long line is cut by the card, as it always was, so a place past its edge is counted and is not seen.

use super::*;
use crate::field::{Field, FieldEvent};
use crate::find_kit::{self, Bar, Matcher, Options, Switch};
use crate::palette::Command;
use std::ops::Range;

/// The most places that are kept. A file of twenty thousand lines looked in for one letter says it a hundred thousand times over; past this many the
/// count says `10000+` and the places are not lit.
const MOST: usize = 10_000;

/// The height of the row under the head: the same as the bar of a page, of a line to go to and of a change.
const BAR: f32 = 32.0;

/// One place that says the words: the line (from 0, as the rows of the text are) and the bytes of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Hit {
    pub(super) line: usize,
    pub(super) bytes: Range<usize>,
}

/// What looking for some words in the lines came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// Every place that says them, in the order of the file.
    pub(super) hits: Vec<Hit>,
    /// The words are a pattern that does not parse.
    pub(super) invalid: bool,
    /// There were more places than `MOST`.
    pub(super) more: bool,
}

/// Every place in `rows` that says `words`, read under the switches as the bars of a terminal, a Thread and a change read them (`find_kit::Matcher`: a match that has
/// nothing in it is none, and with the switch for a whole word a match counts where it stands by itself). Nothing asked finds nothing.
pub(super) fn look(rows: &[Row], words: &str, options: Options) -> Found {
    let matcher = Matcher::new(words, options);
    if matcher.is_invalid() {
        return Found { invalid: true, ..Found::default() };
    }
    let mut found = Found::default();
    for (line, row) in rows.iter().enumerate() {
        let mut places = matcher.spans(&row.text);
        // A line that says the words with a letter written the other way (a letter and its mark apart) has no place of its own: the whole line is lit, as the find of a terminal does.
        if places.is_empty() && matcher.says(&row.text) {
            places.push(0..row.text.len());
        }
        for bytes in places {
            if found.hits.len() == MOST {
                found.more = true;
                return found;
            }
            found.hits.push(Hit { line, bytes });
        }
    }
    found
}

/// The place that comes after `at` (before it when `forward` is false) among `count`, round at the ends. With none looked at it is the first (the last
/// when going back); where there are none it is none.
pub(super) fn step(count: usize, at: Option<usize>, forward: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (at.map(|at| at.min(count - 1)), forward) {
        (None, true) => 0,
        (None, false) => count - 1,
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
    })
}

/// Where the look stands among `hits` once they were found again (a letter was typed, a switch was turned, the file was read anew): at the first place
/// that is at or after where it stood in the file (`from`: a line and a byte of it), which is the same place for as long as the words still say it;
/// round to the first when every place lies before it; at the first when it stood nowhere.
pub(super) fn keep(hits: &[Hit], from: Option<(usize, usize)>) -> Option<usize> {
    if hits.is_empty() {
        return None;
    }
    let Some(from) = from else { return Some(0) };
    let at = hits.partition_point(|hit| (hit.line, hit.bytes.start) < from);
    Some(if at == hits.len() { 0 } else { at })
}

/// What the count says: `2 of 5`, with a `+` after the five where more were left unkept; `No matches` where something is asked and nothing says it;
/// `Invalid pattern` where the words are a pattern that does not parse; nothing while nothing is asked. The same words as the bar of a Thread.
pub(super) fn label(words: &str, found: &Found, at: Option<usize>) -> String {
    if words.is_empty() {
        return String::new();
    }
    if found.invalid {
        return tr!("Invalid pattern").to_string();
    }
    let Some(at) = at else { return tr!("No matches").to_string() };
    let total = if found.more { format!("{}+", found.hits.len()) } else { found.hits.len().to_string() };
    tr_f!("{} of {}", at + 1, total)
}

/// The places of `found` that lie on `line`, each with whether it is the one that is looked at (`at` is an index among all of them).
pub(super) fn on_line(found: &Found, at: Option<usize>, line: usize) -> impl Iterator<Item = (Range<usize>, bool)> + '_ {
    let first = found.hits.partition_point(|hit| hit.line < line);
    found.hits[first..].iter().enumerate().take_while(move |(_, hit)| hit.line == line).map(move |(ix, hit)| (hit.bytes.clone(), at == Some(first + ix)))
}

/// The runs of one line as they are drawn: the colours of its words (`syntax`, in order, none over another) with the places of the find laid over them as a ground of their
/// own, the one that is looked at in the stronger one. A line that has none of them keeps its colours as they were.
pub(super) fn lit(
    syntax: impl Iterator<Item = (Range<usize>, gpui_kit::HighlightStyle)>,
    found: Option<&(Arc<Found>, Option<usize>)>,
    line: usize,
    theme: &Theme,
) -> Vec<(Range<usize>, gpui_kit::HighlightStyle)> {
    let Some((found, at)) = found else { return syntax.collect() };
    let places: Vec<_> = on_line(found, *at, line)
        .map(|(bytes, current)| {
            let ground = if current { theme.find_current } else { theme.find_match };
            (bytes, gpui_kit::HighlightStyle { background_color: Some(ground), ..Default::default() })
        })
        .collect();
    if places.is_empty() {
        return syntax.collect();
    }
    gpui_kit::combine_highlights(syntax, places).collect()
}

/// The line that is at the top of the view. The lines are alike in height, so it is how far the list is scrolled over the height of one (the keys that
/// scroll the file work it out the same way).
pub(super) fn top_row(scroll: &UniformListScrollHandle, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let state = scroll.0.borrow();
    let Some(row) = state.last_item_size.map(|size| f32::from(size.contents.height) / count as f32).filter(|row| *row > 0.0) else { return 0 };
    ((-f32::from(state.base_handle.offset().y)) / row).round().clamp(0.0, (count - 1) as f32) as usize
}

/// The row of the find while it is open.
pub(super) struct Finding {
    pub(super) field: Entity<Field>,
    pub(super) options: Options,
    /// What the field says, as the last look at the lines was made of it.
    pub(super) words: String,
    pub(super) found: Arc<Found>,
    /// The place that is looked at: an index among `found.hits`.
    pub(super) at: Option<usize>,
}

impl Preview {
    /// Whether the find can look in what is shown: the file's own text as lines, and not a page that a Markdown file is set as.
    pub(super) fn finds_in(&self) -> bool {
        self.page == Page::Raw && self.on_file() && self.edit.is_none() && matches!(self.file(), Shown::Text { rows, .. } if !rows.is_empty())
    }

    /// The lines are looked in again for what the field says, and the look stays where it stood (the first line in view when it stood nowhere). Called when
    /// the words change, when a switch is turned and when the file was read anew.
    pub(super) fn find_again(&mut self, cx: &gpui_kit::App) {
        if self.finding.is_none() {
            return;
        }
        let rows = match self.file() {
            Shown::Text { rows, .. } if self.page == Page::Raw => rows.clone(),
            _ => Arc::new(Vec::new()),
        };
        let top = top_row(&self.scroll, rows.len());
        let Some(finding) = self.finding.as_mut() else { return };
        finding.words = finding.field.read(cx).text().to_string();
        let was = finding.at.and_then(|at| finding.found.hits.get(at)).map_or((top, 0), |hit| (hit.line, hit.bytes.start));
        let found = look(&rows, &finding.words, finding.options);
        finding.at = keep(&found.hits, Some(was));
        finding.found = Arc::new(found);
    }

    /// The place that is looked at is brought into view: the line goes to the middle when it is out of sight, and the view stays where it is when it is in.
    fn find_reveal(&self) {
        if let Some(finding) = &self.finding
            && let Some(hit) = finding.at.and_then(|at| finding.found.hits.get(at))
        {
            self.scroll.scroll_to_item(hit.line, ScrollStrategy::Center);
        }
    }

    /// What the harness says of the find of the lines: the words, what they came to and the switches that are on. The line has a name of its own, `preview lines find`:
    /// the find of a page says `preview find` (`page_find.rs`), and what reads that one must not read this.
    pub(super) fn find_describe(&self, out: &mut String) {
        let Some(finding) = self.finding.as_ref().filter(|_| self.finds_in()) else { return };
        let on: Vec<&str> = Switch::ALL
            .iter()
            .filter(|switch| switch.is_on(finding.options))
            .map(|switch| match switch {
                Switch::Case => "case",
                Switch::Word => "word",
                Switch::Regex => "pattern",
            })
            .collect();
        out.push_str(&format!(
            "preview lines find: {:?} {}{}\n",
            finding.words,
            label(&finding.words, &finding.found, finding.at),
            if on.is_empty() { String::new() } else { format!(" ({})", on.join(", ")) },
        ));
    }
}

impl Workspace {
    /// Whether the find is what `⌘F`, `⌘G` and `⇧⌘G` mean now: the file in front is text that it can look in, and the keyboard is in the file's place (the
    /// lines or the field of the find). Where it is not they are the pane's, as they were.
    fn preview_find_owns(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.files.card.preview.as_ref().is_some_and(Preview::finds_in) && self.peek_focus.contains_focused(window, cx)
    }

    /// Whether the row of the find is open over the lines of the file: where it is, `⇧⌘G` steps through it and does not list the folders of a shell (`go_to_directory.rs`),
    /// as it does not for the bar of a page or of a change.
    pub(in crate::workspace) fn preview_find_is_open(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(|preview| preview.finding.is_some() && preview.finds_in())
    }

    /// Whether the field of the find has the keyboard: the keys are its own, and the keys of the file (the arrows, the space) do not move the file.
    pub(in crate::workspace) fn preview_find_in_field(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.files.card.preview.as_ref().and_then(|preview| preview.finding.as_ref()).is_some_and(|finding| finding.field.read(cx).focus.is_focused(window))
    }

    /// A command of the Find group, taken by the find of the file when the file is in front. False when it is the pane's.
    pub(in crate::workspace) fn preview_command(&mut self, command: &Command, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !matches!(command, Command::Find | Command::FindNext | Command::FindPrevious) || !self.preview_find_owns(window, cx) {
            return false;
        }
        match command {
            Command::Find => self.preview_find_open(window, cx),
            Command::FindNext => self.preview_find_step(true, cx),
            _ => self.preview_find_step(false, cx),
        }
        true
    }

    /// The row of the find opens under the head and the keyboard goes to its field, with what was looked for last chosen in it, so that typing replaces it.
    fn preview_find_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, remembered) = (self.theme, self.last_find.clone());
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let field = match preview.finding.as_ref() {
            Some(finding) => finding.field.clone(),
            None => {
                let field = cx.new(|cx| Field::new(tr!("Find in file"), theme, 12.5, window, cx));
                cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| this.preview_find_changed(cx)).detach();
                field.update(cx, |field, cx| field.preset(&remembered, window, cx));
                preview.finding = Some(Finding { field: field.clone(), options: Options::default(), words: String::new(), found: Arc::default(), at: None });
                field
            }
        };
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        self.preview_find_changed(cx);
    }

    /// The words or a switch changed: the lines are looked in again as they are typed, and the place that is looked at is brought into view.
    fn preview_find_changed(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        preview.find_again(cx);
        preview.find_reveal();
        if let Some(finding) = preview.finding.as_ref() {
            self.last_find = finding.words.clone();
        }
        cx.notify();
    }

    /// The cross in the field: the words are taken out of it, and the keyboard is in the field again.
    fn preview_find_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.files.card.preview.as_ref().and_then(|preview| preview.finding.as_ref()).map(|finding| finding.field.clone()) else { return };
        field.update(cx, |field, cx| field.clear(window, cx));
        self.preview_find_changed(cx);
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The next place, or the one before it.
    fn preview_find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Some(finding) = preview.finding.as_mut() else { return };
        finding.at = step(finding.found.hits.len(), finding.at, forward);
        preview.find_reveal();
        cx.notify();
    }

    /// A switch of the row is turned.
    fn preview_find_turn(&mut self, switch: Switch, cx: &mut Context<Self>) {
        let Some(finding) = self.files.card.preview.as_mut().and_then(|preview| preview.finding.as_mut()) else { return };
        finding.options = switch.flipped(finding.options);
        self.preview_find_changed(cx);
    }

    /// The row shuts, the lit places go out and the keyboard goes back to the lines.
    pub(in crate::workspace) fn preview_find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.preview.as_mut().is_some_and(|preview| preview.finding.take().is_some()) {
            window.focus(&self.peek_focus, cx);
            cx.notify();
        }
    }

    /// A key in the field of the find: `Enter` goes to the next place (`Shift` to the one before), the arrows down and up do too, `Esc` shuts the row, and
    /// the keys of the switches (`⌥C`, `⌥W`, `⌥R`) turn them. The rest is the field's own.
    fn preview_find_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(switch) = find_kit::switch_for(&event.keystroke) {
            self.preview_find_turn(switch, cx);
        } else {
            match event.keystroke.key.as_str() {
                "escape" => self.preview_find_close(window, cx),
                "enter" => self.preview_find_step(!event.keystroke.modifiers.shift, cx),
                "down" => self.preview_find_step(true, cx),
                "up" => self.preview_find_step(false, cx),
                _ => return,
            }
        }
        cx.stop_propagation();
    }

    /// The row of the find under the head, while it is open and the file is shown as lines: the field, what it found, the three switches, the way to the place before and to
    /// the one after, and the cross. It is drawn as the bars of a page and of a change are (`page_find.rs`, `peek/find.rs`), so that the same row stands under the head
    /// of every file and change, and its keys are theirs: Enter and Down go on, Shift Enter and Up go back, Esc shuts it, and Option with C, W or R turns a switch.
    pub(super) fn preview_find_bar(&self, preview: &Preview, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let finding = preview.finding.as_ref().filter(|_| preview.finds_in())?;
        let theme = self.theme;
        let said = label(&finding.words, &finding.found, finding.at);
        // Words that say nothing, or that are no pattern, tell it where the count stands, as the other bars do.
        let refused = finding.found.invalid || (!finding.words.is_empty() && finding.at.is_none());
        let count = div().flex_none().px(px(controls::SM)).text_size(px(11.5)).text_color(if refused { theme.warn } else { theme.text_dim }).child(SharedString::from(said));
        let step = |id: &'static str, icon: &'static str, label: &'static str, key: &'static str, forward: bool| {
            probe::named(
                widgets::round_button(id, icon, theme, 22.0)
                    .tooltip(widgets::tip(label, None, Some(key.to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.preview_find_step(forward, cx))),
                move || id.to_string(),
            )
        };
        let switches = find_kit::strip(Bar::File, finding.options, theme, |switch| cx.listener(move |this, _: &ClickEvent, _, cx| this.preview_find_turn(switch, cx)));
        let empty = (!finding.words.is_empty())
            .then(|| find_kit::empty_button(Bar::File, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.preview_find_empty(window, cx))));
        Some(
            probe::named(
                div()
                    .id("preview-find-bar")
                    .flex_none()
                    .h(px(BAR))
                    .pl(px(controls::MD))
                    .pr(px(controls::SM))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .border_b_1()
                    .border_color(theme.overlay_border)
                    // The keys of the row are the row's: the field leaves Enter, the arrows, Escape and the switches' keys to whoever holds it, and none of them gets on to the keys of the file.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.preview_find_key(event, window, cx)))
                    .child(probe::named(div().flex_1().min_w_0().child(finding.field.clone()), || "preview-find".to_string()))
                    .children(empty)
                    .child(probe::named(count, || "preview-find-count".to_string()))
                    .child(switches)
                    .child(step("preview-find-prev", assets::CHEVRON_UP, tr!("Previous match"), tr!("Shift Enter"), false))
                    .child(step("preview-find-next", assets::CHEVRON_DOWN, tr!("Next match"), tr!("Enter"), true))
                    .child(probe::named(
                        widgets::round_button("preview-find-close", assets::CLOSE, theme, 22.0)
                            .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.preview_find_close(window, cx))),
                        || "preview-find-close".to_string(),
                    )),
                || "preview-find-bar".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
