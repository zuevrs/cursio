//! Finding words in the change that is looked at in the panel (Command-F with a change open, as the diff of Cursor has it): which places of the
//! change say the words, which one of them is looked at as Enter goes through them, the bar that holds the field, and what a row does with the
//! words that stand in its line. The words are read as the bar of a Thread and the bar of a Terminal read them (`find_kit`: `Aa`, `ab` and `.*`), so
//! a switch means the same in all three.
//!
//! Only the lines of the pieces are looked in, the text that is drawn as the change: the lines that `Show 20 more lines` opened around them are the
//! file's and not the change's, and the lines past the ones that are drawn (`MOST_DRAWN`) are not on the screen to be found. A place is a line, told
//! by its piece and its place in the piece (`At`, the two numbers that the rows are named by) and where in its text the words stand, so that a change
//! that is read again keeps the match that was looked at while its words are still where they were.

use super::*;
use crate::field::{Field, FieldEvent};
use crate::find_kit::{self, Bar, Matcher, Options, Switch};
use gpui_kit::{Entity, HighlightStyle, StyledText, Subscription};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// The place of a line of the change: its piece, and its place in the piece.
pub(super) type At = (usize, usize);

/// Where the words are said: the line, and the bytes of its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Hit {
    pub(super) at: At,
    pub(super) span: Range<usize>,
}

/// What a row is told of the find: where in the text of its line, as the row draws it (a tab is four spaces), the words stand, and which of those
/// places is the one that is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Marks {
    pub(super) spans: Vec<Range<usize>>,
    pub(super) current: Option<usize>,
}

impl Marks {
    /// What one row of a line that goes on in several rows is told: the places that touch the bytes `part` of the text, cut to them and counted from the start of the row, with `shift`
    /// columns put before them (the indent of a row that continues a line). None where no place touches the row.
    pub(super) fn within(&self, part: Range<usize>, shift: usize) -> Option<Marks> {
        let (mut spans, mut current) = (Vec::new(), None);
        for (ix, span) in self.spans.iter().enumerate() {
            let (from, to) = (span.start.max(part.start), span.end.min(part.end));
            if from >= to {
                continue;
            }
            if self.current == Some(ix) {
                current = Some(spans.len());
            }
            spans.push(from - part.start + shift..to - part.start + shift);
        }
        (!spans.is_empty()).then_some(Marks { spans, current })
    }
}

/// The find of one change that is looked at. It is made with the change and goes with it: another file, or none, has none of it.
#[derive(Default)]
pub(super) struct Find {
    open: bool,
    query: String,
    options: Options,
    matcher: Matcher,
    /// Every place that says the words, in the order of the change.
    hits: Vec<Hit>,
    /// Which of `hits` is looked at.
    current: usize,
    /// The body is to go to the place that is looked at: set when a person asked for it (Enter, the arrows, words that are typed), and taken by the row
    /// of that place when it is drawn (`reveal`). A change that is read again does not set it: the body is the reader's.
    reveal: Rc<Cell<bool>>,
    field: Option<Entity<Field>>,
    _typing: Option<Subscription>,
    /// The rest of the change is drawn (`Show the rest`, b5170): every line of it is on the screen to be found, not only the first `MOST_DRAWN`.
    all: bool,
}

/// Words that are only blanks ask for nothing.
fn blank(query: &str) -> bool {
    query.trim().is_empty()
}

/// Where the words stand in `text`: the places the matcher gives, and for a line that it says the words in but gives no place for (a letter that is
/// made small into more than one), the whole line.
fn places_in(matcher: &Matcher, text: &str) -> Vec<Range<usize>> {
    let spans = matcher.spans(text);
    if spans.is_empty() && matcher.says(text) { std::iter::once(0..text.len()).collect() } else { spans }
}

/// A byte place of the text as it is stored, as the row that draws it has it: each tab before it became four spaces.
fn shown_place(text: &str, at: usize) -> usize {
    at + 3 * text[..at].matches('\t').count()
}

impl Find {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    pub(super) fn query(&self) -> &str {
        &self.query
    }

    /// How the words are read now (the bar shows the switches lit by it, and keeps them for the next time it opens).
    pub(super) fn options(&self) -> Options {
        self.options
    }

    /// The field that the words are typed in, once the bar has been opened.
    pub(super) fn field(&self) -> Option<&Entity<Field>> {
        self.field.as_ref()
    }

    /// The field and the listening to it, kept while the change is looked at.
    pub(super) fn keep_field(&mut self, field: Entity<Field>, typing: Subscription) {
        self.field = Some(field);
        self._typing = Some(typing);
    }

    /// What the rows are to be told when the body is to go to the place that is looked at.
    pub(super) fn reveal_flag(&self) -> Rc<Cell<bool>> {
        self.reveal.clone()
    }

    /// Something is asked and it is a pattern that does not parse: nothing is looked for, and the bar says so.
    pub(super) fn pattern_is_invalid(&self) -> bool {
        !blank(&self.query) && self.matcher.is_invalid()
    }

    /// How many places say the words.
    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.hits.len()
    }

    /// Which place is looked at, counted from one as the bar counts them (a test reads it instead of the words of the bar).
    #[cfg(test)]
    pub(super) fn number(&self) -> usize {
        self.current + 1
    }

    /// The place that is looked at.
    pub(super) fn current_hit(&self) -> Option<&Hit> {
        self.hits.get(self.current)
    }

    /// The bar opens: what was asked last is looked for again, as the change is now.
    pub(super) fn open(&mut self, looked: &Looked) {
        self.open = true;
        self.look(looked, None);
        self.reveal.set(!self.hits.is_empty());
    }

    /// The bar shuts: nothing is lit any more, and the words stay for the next time.
    pub(super) fn close(&mut self) {
        self.open = false;
        self.hits = Vec::new();
        self.current = 0;
        self.reveal.set(false);
    }

    /// What is looked for is another. The place that was looked at stays the one that is looked at while it still says the words, so that the body does
    /// not jump away as the words are typed on; when it does not, it is the next one after it.
    pub(super) fn ask(&mut self, looked: &Looked, query: &str) {
        let was = self.current_hit().cloned();
        self.query = query.to_string();
        self.matcher = Matcher::new(&self.query, self.options);
        self.look(looked, was);
        self.reveal.set(!self.hits.is_empty());
    }

    /// A switch is turned the other way, and the places are looked for again as it reads the words; the one that was looked at stays so while it still says them.
    pub(super) fn turn(&mut self, switch: Switch, looked: &Looked) {
        let was = self.current_hit().cloned();
        self.options = switch.flipped(self.options);
        self.matcher = Matcher::new(&self.query, self.options);
        if self.open {
            self.look(looked, was);
            self.reveal.set(!self.hits.is_empty());
        }
    }

    /// The change was read again under an open bar: the places are looked for again, and the one that was looked at stays where it was while it can.
    pub(super) fn refresh(&mut self, looked: &Looked) {
        if self.open {
            let was = self.current_hit().cloned();
            self.look(looked, was);
        }
    }

    /// The rest of the change is drawn now (`Show the rest`): the places are looked for again in all of it, and the one that was looked at stays so.
    pub(super) fn draws_all(&mut self, looked: &Looked) {
        self.all = true;
        self.refresh(looked);
    }

    /// Enter, the arrows and Command-G: the next place, or the one before it; at an end it goes round to the other. Whether there was a place to go to.
    pub(super) fn step(&mut self, forward: bool) -> bool {
        let count = self.hits.len();
        if count == 0 {
            return false;
        }
        self.current = if forward { (self.current + 1) % count } else { (self.current + count - 1) % count };
        self.reveal.set(true);
        true
    }

    /// Looks for the words in the lines that are drawn. `was` is the place that was looked at: the same one when it is still there, else the first one after it.
    fn look(&mut self, looked: &Looked, was: Option<Hit>) {
        self.hits.clear();
        if blank(&self.query) || self.matcher.is_invalid() {
            self.current = 0;
            return;
        }
        if let Looked::Shown(shown) = looked {
            let mut left = if self.all { usize::MAX } else { MOST_DRAWN };
            for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
                if left == 0 {
                    break;
                }
                for (line_ix, line) in hunk.lines.iter().enumerate().take(left) {
                    if line.side == diff::Side::Note {
                        continue;
                    }
                    for span in places_in(&self.matcher, &line.text) {
                        self.hits.push(Hit { at: (hunk_ix, line_ix), span });
                    }
                }
                left = left.saturating_sub(hunk.lines.len());
            }
        }
        self.current = match was {
            Some(was) => self.hits.partition_point(|hit| (hit.at, hit.span.start) < (was.at, was.span.start)).min(self.hits.len().saturating_sub(1)),
            None => 0,
        };
    }

    /// What the row of the line `at`, whose text is `text`, is to light: none when no place of the line says the words.
    pub(super) fn marks(&self, at: At, text: &str) -> Option<Marks> {
        if !self.open || self.hits.is_empty() {
            return None;
        }
        let first = self.hits.partition_point(|hit| hit.at < at);
        let mine: Vec<&Hit> = self.hits[first..].iter().take_while(|hit| hit.at == at).collect();
        if mine.is_empty() {
            return None;
        }
        let spans = mine.iter().map(|hit| shown_place(text, hit.span.start.min(text.len()))..shown_place(text, hit.span.end.min(text.len()))).collect();
        let current = (self.current >= first && self.current < first + mine.len()).then(|| self.current - first);
        Some(Marks { spans, current })
    }

    /// Whether nothing says the words that were asked for: the count says so in the colour of a warning.
    pub(super) fn nothing_found(&self) -> bool {
        !blank(&self.query) && (self.pattern_is_invalid() || self.hits.is_empty())
    }

    /// What the bar says where the count stands: nothing while nothing is asked, and else how many places say the words and which of them is looked at.
    pub(super) fn label(&self) -> String {
        if blank(&self.query) {
            String::new()
        } else if self.pattern_is_invalid() {
            tr!("Invalid pattern").to_string()
        } else if self.hits.is_empty() {
            tr!("No matches").to_string()
        } else {
            tr_f!("{} of {}", self.current + 1, self.hits.len())
        }
    }
}

/// The text of a line as a row draws it, with the places that say the words lit: the places of every match in the find's colour, the one that is looked
/// at in the colour of the current one. A line that says none is plain text.
fn lit_text(shown: String, marks: Option<&Marks>, theme: Theme) -> gpui_kit::AnyElement {
    let shown = SharedString::from(shown);
    let Some(marks) = marks else { return shown.into_any_element() };
    let runs: Vec<(Range<usize>, HighlightStyle)> = marks
        .spans
        .iter()
        .enumerate()
        .map(|(ix, span)| {
            let ground = if marks.current == Some(ix) { theme.find_current } else { theme.find_match };
            (span.clone(), HighlightStyle { background_color: Some(ground), ..Default::default() })
        })
        .collect();
    StyledText::new(shown).with_highlights(runs).into_any_element()
}

/// The cell of a row that holds the text of a line of the change (`line` is its place and what the find told of it, none for a line that is no line of a
/// piece): the text, with the words of the find lit in it. Each row of the line is a box `row` points high; a line that is wider than `columns` goes on in the rows
/// under its first, moved in as `wrap` says (`columns` 0 is a cell that does not break its line), and one that fits is a single row. A cell that has some words lit is
/// known by a name (`peek-find-hit-PIECE-LINE`, and `peek-find-current` for the one that is looked at), and the one that is looked at carries what takes the body to it.
pub(super) fn in_cell(cell: gpui_kit::Div, text: &str, (columns, row): (usize, f32), line: Option<(At, Lit)>, theme: Theme) -> gpui_kit::Div {
    let shown = wrap::expand(text);
    let (place, told) = match line {
        Some((place, told)) => (Some(place), Some(told)),
        None => (None, None),
    };
    let marks = told.as_ref().and_then(|told| told.marks.as_ref());
    let pieces = if columns == 0 { vec![wrap::Piece { from: 0, to: shown.len(), indent: 0 }] } else { wrap::rows(&shown, columns) };
    let mut cell = pieces.iter().fold(cell.flex().flex_col(), |cell, piece| {
        let lit = marks.and_then(|marks| marks.within(piece.from..piece.to, piece.indent));
        let words = lit_text(format!("{}{}", " ".repeat(piece.indent), &shown[piece.from..piece.to]), lit.as_ref(), theme);
        cell.child(div().flex_none().h(px(row)).flex().items_center().whitespace_nowrap().child(words))
    });
    let Some((piece, at)) = place else { return cell };
    let current = marks.is_some_and(|marks| marks.current.is_some());
    if marks.is_some() {
        cell = probe::named(cell, move || format!("peek-find-hit-{piece}-{at}"));
    }
    if current {
        cell = probe::named(cell, || "peek-find-current".to_string());
    }
    cell.children(told.and_then(|told| told.go_to))
}

/// How far from its start the body is to be scrolled so that a row is in view, or none where it is in view already (with two rows of air round it, so
/// that a match at the very edge is not left there). `view` is the top and the height of what the body shows, `row` the top and the height of the row, both as
/// they stand in the window now; `scrolled` is how far the body is scrolled now, and `most` how far it can be. The row is put a third of the way down.
pub(super) fn scroll_to(view: (f32, f32), row: (f32, f32), scrolled: f32, most: f32) -> Option<f32> {
    let (view_top, view_height) = view;
    let (row_top, row_height) = row;
    if view_height <= 0.0 || row_height <= 0.0 {
        return None;
    }
    let air = row_height * 2.0;
    if row_top >= view_top + air && row_top + row_height <= view_top + view_height - air {
        return None;
    }
    let to = (scrolled + row_top - (view_top + view_height / 3.0)).clamp(0.0, most.max(0.0));
    ((to - scrolled).abs() > 0.5).then_some(to)
}

/// Put in the row of the place that is looked at: when the find asked for the list to go there (`Find::reveal_flag`), the list is moved once the row has found its place in the frame, and the
/// frame after it is drawn from there. `head` is how tall the head is that stays at the top of the list, which covers the top of what the list shows. It takes no room and draws nothing.
fn reveal(list: gpui_kit::ListState, asked: Rc<Cell<bool>>, head: f32) -> gpui_kit::AnyElement {
    gpui_kit::canvas(
        move |bounds, window, cx| {
            if !asked.replace(false) {
                return;
            }
            let row = (f32::from(bounds.origin.y), f32::from(bounds.size.height));
            let list = list.clone();
            // The list is held while the cards are built: it is moved when they are.
            window.defer(cx, move |window, _| {
                let view = list.viewport_bounds();
                let scrolled = -f32::from(list.scroll_px_offset_for_scrollbar().y);
                let moved = scroll_to(
                    (f32::from(view.origin.y) + head, (f32::from(view.size.height) - head).max(0.0)),
                    row,
                    scrolled,
                    f32::from(list.max_offset_for_scrollbar().y),
                );
                if let Some(to) = moved {
                    // Where the list is scrolled to is a place in the window, as `scroll_to` worked it out: the interface's scale is not put on it.
                    list.scroll_by(crate::scale::raw(to - scrolled));
                    window.refresh();
                }
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// What a row that draws a line of the change is told of the find: what it lights, and the part that takes the body to it when it is the one that is looked at.
pub(super) struct Lit {
    pub(super) marks: Option<Marks>,
    pub(super) go_to: Option<gpui_kit::AnyElement>,
}

impl Workspace {
    /// What the row of the line `at` is told of the find of the change that is looked at (`Lit`); nothing while no bar is open.
    pub(super) fn peek_find_row(&self, at: At, text: &str) -> Lit {
        let Some(peek) = self.files.card.peek.as_ref().filter(|peek| peek.find.is_open()) else {
            return Lit { marks: None, go_to: None };
        };
        let marks = peek.find.marks(at, text);
        let go_to = marks.as_ref().filter(|marks| marks.current.is_some()).and_then(|_| {
            self.files.card.pile.as_ref().map(|pile| {
                let head = f32::from(crate::scale::px(Self::card_head_height(&pile.entries[pile.at])));
                reveal(pile.list.clone(), peek.find.reveal_flag(), head)
            })
        });
        Lit { marks, go_to }
    }

    /// Command-F with a change in the panel: the bar of the find opens under its head, with the keyboard in the field and what was looked for last
    /// selected, so that typing replaces it; where it is open already, the keyboard comes back to it. Whether the change was the one to ask: one that is being read,
    /// one with no text to look in and one that stands as the line that says it was viewed leave the key to what is behind.
    pub(crate) fn peek_find_open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A change that waits (the panel is shut, shows the files, or has no room in a window this narrow) is not in front of the person, and a bar that opened on it would take the keyboard to
        // a field that is not in the frame: the key is left to what is in front.
        if !self.change_is_in_panel(window) {
            return false;
        }
        let Some(peek) = self.files.card.peek.as_ref() else { return false };
        let drawn = match &peek.state {
            Looked::Shown(shown) => self.viewed_fold(peek, shown).is_none(),
            _ => false,
        };
        if !drawn {
            return false;
        }
        let theme = self.theme;
        let made = self.files.card.peek.as_ref().is_some_and(|peek| peek.find.field().is_none());
        if made {
            let field = cx.new(|cx| Field::new(tr!("Find in this change"), theme, 12.5, window, cx));
            let typing = cx.subscribe(&field, |this, _, _: &FieldEvent, cx| this.peek_find_changed(cx));
            if let Some(peek) = self.files.card.peek.as_mut() {
                peek.find.keep_field(field, typing);
            }
        }
        let Some(peek) = self.files.card.peek.as_mut() else { return false };
        if !peek.find.is_open() {
            peek.find.open(&peek.state);
        }
        let Some(field) = peek.find.field().cloned() else { return false };
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
        true
    }

    /// Whether the bar of the find is open over the change that is looked at.
    pub(crate) fn peek_find_is_open(&self) -> bool {
        self.files.card.peek.as_ref().is_some_and(|peek| peek.find.is_open())
    }

    /// Whether the keys of the find belong to the change that is looked at in the panel: its bar is open, or it is drawn so that the key would open one (`peek_find_open` asks the same of it). What is
    /// behind the change is not in front of the person, so a key that has another meaning for a shell leaves it to the bar.
    pub(crate) fn peek_takes_find(&self) -> bool {
        let Some(peek) = self.files.card.peek.as_ref() else { return false };
        peek.find.is_open()
            || match &peek.state {
                Looked::Shown(shown) => self.viewed_fold(peek, shown).is_none(),
                _ => false,
            }
    }

    /// Whether the keyboard is in the field of the bar: what the keys of the change leave alone, as they do for the place of a comment.
    pub(super) fn peek_find_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.files.card.peek.as_ref().is_some_and(|peek| {
            peek.find.is_open() && peek.find.field().is_some_and(|field| field.read(cx).focus.is_focused(window))
        })
    }

    /// Types into the field of the bar when the keyboard is there, as the `type` step of a script does (its keys make no text): false when the bar is shut or the keyboard is elsewhere, and the
    /// text is for what has it.
    pub(in crate::workspace) fn peek_find_type(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.files.card.peek.as_ref().filter(|peek| peek.find.is_open()).and_then(|peek| peek.find.field().cloned()) else { return false };
        if !field.read(cx).focus.is_focused(window) {
            return false;
        }
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        true
    }

    /// Shuts the bar: the lines that it lit are as they were, and the keyboard goes back to the change.
    pub(super) fn peek_find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        if !peek.find.is_open() {
            return;
        }
        peek.find.close();
        let focus = self.peek_focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What is typed in the bar is another: the places are looked for again, and the body goes to the one that is looked at.
    fn peek_find_changed(&mut self, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Some(field) = peek.find.field() else { return };
        let query = field.read(cx).text().to_string();
        if peek.find.is_open() && query != peek.find.query() {
            peek.find.ask(&peek.state, &query);
            cx.notify();
        }
    }

    /// A switch of the bar is turned, by a press on it or by Option with its letter.
    pub(super) fn peek_find_switch(&mut self, switch: Switch, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        peek.find.turn(switch, &peek.state);
        cx.notify();
    }

    /// A press on a switch: it turns as it does for its key, and the keyboard is in the field, where it was or where the press took it from, to type on.
    fn peek_find_switch_pressed(&mut self, switch: Switch, window: &mut Window, cx: &mut Context<Self>) {
        self.peek_find_switch(switch, cx);
        if let Some(focus) = self.files.card.peek.as_ref().and_then(|peek| peek.find.field()).map(|field| field.read(cx).focus.clone()) {
            window.focus(&focus, cx);
        }
    }

    /// The button at the end of the field: the field is emptied, and the keyboard stays in it to type the next words.
    fn peek_find_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.files.card.peek.as_ref().and_then(|peek| peek.find.field()).cloned() else { return };
        field.update(cx, |field, cx| field.clear(window, cx));
        self.peek_find_changed(cx);
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Enter, the arrows and Command-G: the next place, or the one before it. Where no bar is open, Command-G opens it, as the find of a terminal does.
    /// Whether the change took the key.
    pub(crate) fn peek_find_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.peek_find_is_open() {
            return self.peek_find_open(window, cx);
        }
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.find.step(forward);
        }
        cx.notify();
        true
    }

    /// The bar of the find, a row under the head of the change like that of a review: the field, how many places say the words and which of them is
    /// looked at, the three switches that the other two bars have, the arrows that go through them and the way to shut it. Enter and Down go on, Shift
    /// and Enter and Up go back, Escape shuts it, and Option with C, W or R turns a switch (`find_kit`).
    pub(super) fn peek_find_bar(&self, peek: &Peek, width: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !peek.find.is_open() {
            return None;
        }
        let field = peek.find.field()?.clone();
        let theme = self.theme;
        let wide = width >= WORDS_FROM;
        let count = div()
            .flex_none()
            .px(px(controls::SM))
            .text_size(px(SECOND))
            // A pattern that does not parse says so where the count stands, as the other two bars do.
            .text_color(if peek.find.nothing_found() { theme.warn } else { theme.text_dim })
            .child(SharedString::from(peek.find.label()));
        let step = |id: &'static str, icon: &'static str, label: &'static str, key: &'static str, forward: bool| {
            probe::named(
                round_button(id, icon, theme, 22.0)
                    .tooltip(widgets::tip(label, None, Some(key.to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(peek) = this.files.card.peek.as_mut() {
                            peek.find.step(forward);
                        }
                        cx.notify();
                    })),
                move || id.to_string(),
            )
        };
        let switches = find_kit::strip(Bar::Diff, peek.find.options(), theme, |switch| {
            cx.listener(move |this, _: &ClickEvent, window, cx| this.peek_find_switch_pressed(switch, window, cx))
        });
        let empty = (!field.read(cx).text().is_empty())
            .then(|| find_kit::empty_button(Bar::Diff, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.peek_find_empty(window, cx))));
        Some(
            probe::named(
                div()
                    .id("peek-find-bar")
                    .flex_none()
                    .h(px(BAR))
                    .pl(px(controls::MD))
                    .pr(px(controls::SM))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .border_b_1()
                    .border_color(theme.overlay_border)
                    // Enter and the arrows go through the places and Escape shuts the bar, as they do in the find of a Thread; the field leaves them to
                    // whoever holds it, and none of them gets on to the keys of the change while the bar has the keyboard.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let keys = &event.keystroke;
                        if let Some(switch) = find_kit::switch_for(keys) {
                            this.peek_find_switch(switch, cx);
                            cx.stop_propagation();
                            return;
                        }
                        match keys.key.as_str() {
                            "escape" => this.peek_find_close(window, cx),
                            "enter" => {
                                this.peek_find_step(!keys.modifiers.shift, window, cx);
                            }
                            "down" => {
                                this.peek_find_step(true, window, cx);
                            }
                            "up" => {
                                this.peek_find_step(false, window, cx);
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .child(probe::named(div().flex_1().min_w_0().child(field), || "peek-find-input".to_string()))
                    .children(empty)
                    .child(probe::named(count, || "peek-find-count".to_string()))
                    .child(switches)
                    .when(wide, |bar| {
                        bar.child(step("peek-find-prev", assets::CHEVRON_UP, tr!("Previous match"), tr!("Shift Enter"), false))
                            .child(step("peek-find-next", assets::CHEVRON_DOWN, tr!("Next match"), tr!("Enter"), true))
                    })
                    .child(probe::named(
                        round_button("peek-find-close", assets::CLOSE, theme, 22.0)
                            .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.peek_find_close(window, cx))),
                        || "peek-find-close".to_string(),
                    )),
                || "peek-find-bar".to_string(),
            )
            .into_any_element(),
        )
    }
}
