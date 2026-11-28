//! Finding words in a Markdown file that is set as a page (Command-F with the page in front, as the find of a change and of a Thread has it): the words are looked for in the text that the
//! page draws, every place that says them is lit in the page, Enter goes to the next one, Shift and Enter to the one before it, and Escape puts the bar away. The library's text view keeps
//! the state of a page by its id and lights nothing from outside, so once the bar has been asked for the page is drawn from a state that the find owns (`TextViewState`): the find asks it
//! for the text that is drawn, and tells it which ranges to light and which to bring into view. A page that is shown as the text it is written in has no bar: that is the lines of the
//! file, which its numbers and the keys of the viewer pick.

use super::*;
use crate::field::{Field, FieldEvent};
use crate::find_kit::{Matcher, Options};
use crate::theme::Theme;
use gpui_kit::component::text::{RangeHighlight, RenderedText, TextViewState};
use gpui_kit::{App, Entity, ScrollHandle, Subscription, point};
use std::ops::Range;

/// The height of the bar: the one of the bars that the find of a change and the go-to-line field have under a head.
const BAR: f32 = 32.0;

/// The most places that are lit: a page can say a short word many thousand times, and the frame of what is lit is kept for every one of them.
const MOST_HITS: usize = 2000;

/// The find of the page that is looked at. It is made when the bar is first asked for and goes with the file: another file has none of it.
pub(super) struct PageFind {
    /// The page's own text view state, which the page is drawn from (`preview_page`) while this exists.
    pub(super) state: Entity<TextViewState>,
    field: Entity<Field>,
    open: bool,
    query: String,
    matcher: Matcher,
    /// Every place of the page's text that says the words, in the order of the page.
    hits: Vec<Range<usize>>,
    /// Which of `hits` is looked at.
    current: usize,
    /// The text of the page that `hits` were looked for in: when the page is another (the file was read again), they are looked for again.
    looked: Option<RenderedText>,
    _typing: Subscription,
    _watching: Subscription,
}

/// Words that are only blanks ask for nothing.
fn blank(query: &str) -> bool {
    query.trim().is_empty()
}

/// Every place of the page's `text` that says the words, in the order of the text: where each is (`Matcher::spans`), and for a line that says them with a letter written the other way (a letter and
/// its mark apart in the page, together in the words: `says` reads both as one letter and `spans` compares letter for letter, so the line has no place of its own) the whole line, as the find of
/// a file lights it (`find::look`). A line that has a place of its own is lit there and nowhere else.
fn places(matcher: &Matcher, text: &str) -> Vec<Range<usize>> {
    let mut found = matcher.spans(text);
    let mut whole = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        // The places are in order and none is inside another, so the first that ends after the line begins is the one that could be in it.
        let at = found.partition_point(|place| place.end <= start);
        if found.get(at).is_none_or(|place| place.start >= end) && matcher.says(line) {
            whole.push(start..end);
        }
        start = end + 1;
    }
    found.extend(whole);
    found.sort_by_key(|place| place.start);
    found
}

impl PageFind {
    /// The words are another, or the bar opens on the words that were asked for last: the places are looked for in the page as it is, and the page goes to the one that is looked at (the
    /// first one at or after the place that was looked at, so that the page does not jump away as the words are typed on).
    fn ask(&mut self, query: &str, theme: Theme, cx: &mut App) {
        self.query = query.to_string();
        self.matcher = Matcher::new(query, Options::default());
        self.look(theme, true, cx);
    }

    fn look(&mut self, theme: Theme, reveal: bool, cx: &mut App) {
        let rendered = self.state.read(cx).rendered_text();
        let was = self.hits.get(self.current).map(|hit| hit.start);
        self.hits = if blank(&self.query) {
            Vec::new()
        } else {
            let mut hits = places(&self.matcher, rendered.as_str());
            hits.truncate(MOST_HITS);
            hits
        };
        self.current = was.map_or(0, |at| self.hits.partition_point(|hit| hit.start < at)).min(self.hits.len().saturating_sub(1));
        self.looked = Some(rendered);
        self.light(theme, reveal, cx);
    }

    /// The places are lit in the page, the one that is looked at in the colour of the current one; with `reveal` the page is also asked to bring that one into view.
    fn light(&self, theme: Theme, reveal: bool, cx: &mut App) {
        let marks: Vec<RangeHighlight> = self
            .hits
            .iter()
            .enumerate()
            .map(|(ix, hit)| RangeHighlight::new(hit.clone(), if ix == self.current { theme.find_current } else { theme.find_match }))
            .collect();
        let to = if reveal { self.hits.get(self.current).cloned() } else { None };
        self.state.update(cx, |state, cx| {
            // A range that the page does not take (the text changed under it) lights nothing: the next look lights what is there.
            if state.set_range_highlights(marks, cx).is_err() {
                state.clear_range_highlights(cx);
            }
            if let Some(range) = to {
                let _ = state.reveal_range(range, cx);
            }
        });
    }

    /// Enter, the arrows and Command-G: the next place, or the one before it; at an end it goes round to the other. Whether there was a place to go to.
    fn step(&mut self, forward: bool, theme: Theme, cx: &mut App) -> bool {
        let count = self.hits.len();
        if count == 0 {
            return false;
        }
        self.current = if forward { (self.current + 1) % count } else { (self.current + count - 1) % count };
        self.light(theme, true, cx);
        true
    }

    /// What the bar says where the count stands: nothing while nothing is asked, and else how many places say the words and which of them is looked at.
    fn label(&self) -> String {
        if blank(&self.query) {
            String::new()
        } else if self.hits.is_empty() {
            tr!("No matches").to_string()
        } else {
            tr_f!("{} of {}", self.current + 1, self.hits.len())
        }
    }

    /// What the harness says of the bar.
    pub(super) fn describe(&self) -> String {
        if !self.open {
            return "closed".to_string();
        }
        if blank(&self.query) {
            return "open".to_string();
        }
        if self.hits.is_empty() { "none".to_string() } else { format!("{}/{}", self.current + 1, self.hits.len()) }
    }
}

/// How far from its start the page is to be scrolled so that a line is in view, or none where it is in view already (with two lines of air round it, so that a match at the very edge is
/// not left there). `view` is the top and the height of what the page shows, `line` the top and the height of the line, both as they stand in the window now; `scrolled` is how far the
/// page is scrolled now, and `most` how far it can be. The line is put a third of the way down.
fn scroll_to(view: (f32, f32), line: (f32, f32), scrolled: f32, most: f32) -> Option<f32> {
    let (view_top, view_height) = view;
    let (line_top, line_height) = line;
    if view_height <= 0.0 || line_height <= 0.0 {
        return None;
    }
    let air = line_height * 2.0;
    if line_top >= view_top + air && line_top + line_height <= view_top + view_height - air {
        return None;
    }
    let to = (scrolled + line_top - (view_top + view_height / 3.0)).clamp(0.0, most.max(0.0));
    ((to - scrolled).abs() > 0.5).then_some(to)
}

/// What the page's text view does when it is asked to bring a line into view and the scroller is not its own: `line` is the line's place in the window.
pub(super) fn bring_into_view(scroll: &ScrollHandle, line: gpui_kit::Bounds<gpui_kit::Pixels>, window: &mut Window) {
    let view = scroll.bounds();
    let moved = scroll_to(
        (f32::from(view.origin.y), f32::from(view.size.height)),
        (f32::from(line.origin.y), f32::from(line.size.height)),
        -f32::from(scroll.offset().y),
        f32::from(scroll.max_offset().y),
    );
    if let Some(to) = moved {
        // Where the page is scrolled to is a place in the window, as `scroll_to` worked it out: the interface's scale is not put on it.
        scroll.set_offset(point(crate::scale::raw(0.0), crate::scale::raw(-to)));
        window.refresh();
    }
}

impl Preview {
    /// The text of a Markdown file as the page that is in front draws it: none for a file that is shown as the lines it is written in, for one that is not read, for a plugin's picture, and for a
    /// file with no line.
    pub(super) fn page_text(&self) -> Option<SharedString> {
        match self.file() {
            Shown::Text { page: Some(text), rows, .. } if self.page == Page::Rendered && self.on_file() && !rows.is_empty() => Some(text.clone()),
            _ => None,
        }
    }
}

impl Workspace {
    /// Command-F with a Markdown page in front: the bar opens under the head with the keyboard in its field and what was looked for last selected, so that typing replaces it; where it is open
    /// already, the keyboard comes back to it. Whether the page took the key: a file that is shown as its lines, or is not text, leaves it to what is behind.
    pub(crate) fn page_find_open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let theme = self.theme;
        let Some(text) = self.files.card.preview.as_ref().and_then(|preview| preview.page_text()) else { return false };
        if self.files.card.preview.as_ref().is_some_and(|preview| preview.aids.find.is_none()) {
            let state = cx.new(|cx| TextViewState::markdown(&text, cx).selectable(true));
            let field = cx.new(|cx| Field::new(tr!("Find in this page"), theme, 12.5, window, cx));
            let typing = cx.subscribe(&field, |this, _, _: &FieldEvent, cx| this.page_find_changed(cx));
            let watching = cx.observe(&state, |this, _, cx| this.page_find_page_changed(cx));
            if let Some(preview) = self.files.card.preview.as_mut() {
                preview.aids.find = Some(PageFind {
                    state,
                    field,
                    open: false,
                    query: String::new(),
                    matcher: Matcher::default(),
                    hits: Vec::new(),
                    current: 0,
                    looked: None,
                    _typing: typing,
                    _watching: watching,
                });
            }
        }
        let Some(find) = self.files.card.preview.as_mut().and_then(|preview| preview.aids.find.as_mut()) else { return false };
        let field = find.field.clone();
        if !find.open {
            find.open = true;
            let query = field.read(cx).text().to_string();
            find.ask(&query, theme, cx);
        }
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
        true
    }

    /// Whether the bar is open over the page that is in front.
    pub(in crate::workspace) fn page_find_is_open(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(|preview| preview.page_text().is_some() && preview.aids.find.as_ref().is_some_and(|find| find.open))
    }

    /// Whether the keyboard is in the field of the bar: what the keys of the viewer leave alone (a space is a space there, and an arrow moves the caret).
    pub(in crate::workspace) fn page_find_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.page_find_is_open()
            && self
                .files
                .card
                .preview
                .as_ref()
                .and_then(|preview| preview.aids.find.as_ref())
                .is_some_and(|find| find.field.read(cx).focus.is_focused(window))
    }

    /// Escape and the cross: the bar is put away, nothing is lit any more, the words stay in the field for the next time, and the keyboard goes back to the viewer.
    pub(in crate::workspace) fn page_find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let Some(find) = self.files.card.preview.as_mut().and_then(|preview| preview.aids.find.as_mut()).filter(|find| find.open) else { return };
        find.open = false;
        find.query = String::new();
        find.matcher = Matcher::default();
        find.look(theme, false, cx);
        let focus = self.peek_focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What is typed in the bar is another: the places are looked for again, and the page goes to the one that is looked at.
    fn page_find_changed(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        let Some(find) = self.files.card.preview.as_mut().and_then(|preview| preview.aids.find.as_mut()) else { return };
        let query = find.field.read(cx).text().to_string();
        if find.open && query != find.query {
            find.ask(&query, theme, cx);
            cx.notify();
        }
    }

    /// The page's text was set again (the file was read again, or its first parse came in): the places are looked for again in it, and the page stays where it is.
    fn page_find_page_changed(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        let Some(find) = self.files.card.preview.as_mut().and_then(|preview| preview.aids.find.as_mut()) else { return };
        let now = find.state.read(cx).rendered_text();
        if find.open && find.looked.as_ref() != Some(&now) {
            find.look(theme, false, cx);
            cx.notify();
        }
    }

    /// Enter, the arrows and Command-G: the next place, or the one before it. Where no bar is open, Command-G opens it, as the find of a terminal does. Whether the page took the key.
    pub(crate) fn page_find_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.page_find_is_open() {
            return self.page_find_open(window, cx);
        }
        let theme = self.theme;
        if let Some(find) = self.files.card.preview.as_mut().and_then(|preview| preview.aids.find.as_mut()) {
            find.step(forward, theme, cx);
        }
        cx.notify();
        true
    }

    /// The bar of the find, a row under the head of the file like the one that asks for a line: the field, how many places say the words and which of them is looked at, the arrows that go
    /// through them and the way to put it away. Enter and Down go on, Shift and Enter and Up go back, and Escape puts it away.
    pub(super) fn page_find_bar(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.page_find_is_open() {
            return None;
        }
        let find = self.files.card.preview.as_ref()?.aids.find.as_ref()?;
        let theme = self.theme;
        let count = div()
            .flex_none()
            .px(px(controls::SM))
            .text_size(px(11.5))
            .text_color(if !blank(&find.query) && find.hits.is_empty() { theme.warn } else { theme.text_dim })
            .child(SharedString::from(find.label()));
        let step = |id: &'static str, icon: &'static str, label: &'static str, key: &'static str, forward: bool| {
            probe::named(
                widgets::round_button(id, icon, theme, 22.0)
                    .tooltip(widgets::tip(label, None, Some(key.to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.page_find_step(forward, window, cx);
                    })),
                move || id.to_string(),
            )
        };
        Some(
            probe::named(
                div()
                    .id("page-find-bar")
                    .flex_none()
                    .h(px(BAR))
                    .pl(px(controls::MD))
                    .pr(px(controls::SM))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .border_b_1()
                    .border_color(theme.overlay_border)
                    // Enter and the arrows go through the places and Escape puts the bar away, as they do in the find of a change; the field leaves them to whoever holds it, and none of them gets on
                    // to the keys of the viewer while the bar has the keyboard.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let keys = &event.keystroke;
                        match keys.key.as_str() {
                            "escape" => this.page_find_close(window, cx),
                            "enter" => {
                                this.page_find_step(!keys.modifiers.shift, window, cx);
                            }
                            "down" => {
                                this.page_find_step(true, window, cx);
                            }
                            "up" => {
                                this.page_find_step(false, window, cx);
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .child(probe::named(div().flex_1().min_w_0().child(find.field.clone()), || "page-find-input".to_string()))
                    .child(probe::named(count, || "page-find-count".to_string()))
                    .child(step("page-find-prev", assets::CHEVRON_UP, tr!("Previous match"), tr!("Shift Enter"), false))
                    .child(step("page-find-next", assets::CHEVRON_DOWN, tr!("Next match"), tr!("Enter"), true))
                    .child(probe::named(
                        widgets::round_button("page-find-close", assets::CLOSE, theme, 22.0)
                            .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.page_find_close(window, cx))),
                        || "page-find-close".to_string(),
                    )),
                || "page-find-bar".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{blank, scroll_to};

    #[test]
    fn a_line_in_view_is_left_where_it_is_and_one_out_of_view_is_put_a_third_of_the_way_down() {
        // The page shows 100 to 700 (600 high), and 20 high lines.
        assert_eq!(scroll_to((100.0, 600.0), (300.0, 20.0), 0.0, 5000.0), None, "in the middle of the view: no move");
        // A line below the view: the page goes down so that the line is at a third (100 + 200 = 300).
        assert_eq!(scroll_to((100.0, 600.0), (900.0, 20.0), 50.0, 5000.0), Some(650.0));
        // A line above the view, the page scrolled to 1000: it comes up to the third.
        assert_eq!(scroll_to((100.0, 600.0), (20.0, 20.0), 1000.0, 5000.0), Some(1000.0 + 20.0 - 300.0));
        // A line at the very edge is not left there: two lines of air are kept.
        assert!(scroll_to((100.0, 600.0), (105.0, 20.0), 400.0, 5000.0).is_some());
        assert!(scroll_to((100.0, 600.0), (680.0, 20.0), 400.0, 5000.0).is_some());
    }

    #[test]
    fn the_move_stays_inside_the_page_and_nothing_is_moved_for_a_view_or_a_line_with_no_size() {
        // Near the top the page cannot go above its start, and near the end not past it.
        assert_eq!(scroll_to((100.0, 600.0), (20.0, 20.0), 100.0, 5000.0), Some(0.0));
        assert_eq!(scroll_to((100.0, 600.0), (5000.0, 20.0), 4900.0, 5000.0), Some(5000.0));
        assert_eq!(scroll_to((100.0, 0.0), (20.0, 20.0), 0.0, 5000.0), None);
        assert_eq!(scroll_to((100.0, 600.0), (20.0, 0.0), 0.0, 5000.0), None);
        // A move of less than half a point is no move.
        assert_eq!(scroll_to((100.0, 600.0), (900.0, 20.0), 0.0, 0.0), None, "a page that cannot scroll is not moved");
    }

    #[test]
    fn words_that_are_only_blanks_ask_for_nothing() {
        assert!(blank(""));
        assert!(blank("  \t "));
        assert!(!blank(" a "));
    }
}
