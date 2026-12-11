//! The words that the find of a Thread looks for, lit in an answer one place at a time: every place that says them has a faint ground behind it and the place that is looked at a stronger one,
//! and the row of an answer that is lit so is not washed or ringed as a whole (`Find::row_hit` is only for the rows that cannot be lit by their words). The library's text view keeps the state
//! of what it draws by its id and lights nothing from outside, so a view that is lit is drawn from a state of its own (`LitView`), as the page of a file is (`page_find`): the places are looked
//! for in the text that the state renders, and lit in it with the library's text ranges. The lines of a block of code are lit in their own runs (`merge_runs`). A view that is no longer lit
//! is drawn from the library's own state again, which has none of the lights, so nothing has to be put out when the bar is shut.

use super::*;
use super::find::Find;
use crate::find_kit::Matcher;
use gpui_kit::component::text::{RangeHighlight, RenderedText, TextViewState};
use gpui_kit::{ElementId, Hsla, RenderOnce};
use std::ops::Range;

/// The most places that one view lights: a view can say a short word many thousand times, and the frame of what is lit is kept for every one of them.
const MOST_LIT: usize = 2000;

/// What a view of an answer is told to light: the words, the colours, and which place of the view is the one that is looked at.
#[derive(Clone)]
pub(super) struct Lights {
    pub(super) matcher: Matcher,
    faint: Hsla,
    bright: Hsla,
    /// Which of the places of the view is the one that is looked at, counted from its first place; none where the view has no such place.
    pub(super) strong: Option<usize>,
    /// What the words and the way they are read are: a view that was lit by the same, with the same place looked at, has its lights already.
    pub(super) key: u64,
}

impl Lights {
    pub(super) fn new(find: &Find, theme: Theme, strong: Option<usize>) -> Lights {
        Lights { matcher: find.matcher().clone(), faint: theme.find_match, bright: theme.find_current, strong, key: find.light_key() }
    }

    /// The lights of a view that has `count` places of the words, and the lights of what comes after it: the place that is looked at is in the first when it is one of its places, and in the
    /// second, counted from its own first place, when it is further on.
    pub(super) fn split(self, count: usize) -> (Lights, Lights) {
        let (here, after) = match self.strong {
            Some(strong) if strong < count => (Some(strong), None),
            Some(strong) => (None, Some(strong - count)),
            None => (None, None),
        };
        let mut next = self.clone();
        next.strong = after;
        (Lights { strong: here, ..self }, next)
    }

    /// How many places the words say in a text that a view of the library draws from `markdown`.
    pub(super) fn count_in(&self, markdown: &str) -> usize {
        self.matcher.places(&chat_msgs::plain_seen(markdown)).len()
    }
}

/// The lights for the views that an answer is drawn in, one after the other in the order of the answer: each takes the places that are its own, and what is left goes on to the next. `count` says
/// how many places the view that takes them has; it is asked only when the place that is looked at is among the places that are left, for the lights of the others do not depend on it.
pub(super) fn share(rest: &RefCell<Option<Lights>>, count: impl FnOnce(&Lights) -> usize) -> Option<Lights> {
    let lights = rest.borrow_mut().take()?;
    let places = if lights.strong.is_some() { count(&lights) } else { 0 };
    let (mine, after) = lights.split(places);
    *rest.borrow_mut() = Some(after);
    Some(mine)
}

/// The lights of the part `part` of an answer that has a row of the list for each of its parts: the place that is looked at is one of the places of this part when the parts before it have
/// fewer places than it.
pub(super) fn part_lights(mut lights: Lights, cached: &CachedSaid, part: usize) -> Lights {
    if let Some(strong) = lights.strong {
        let counts = cached.place_counts(&lights);
        let before: usize = counts.iter().take(part).sum();
        lights.strong = strong.checked_sub(before).filter(|here| counts.get(part).is_some_and(|count| here < count));
    }
    lights
}

/// The part of an answer that has the place number `place` of the answer, when the places of the parts are counted one part after the other; none where the answer has no such place.
pub(super) fn part_of_place(counts: &[usize], place: usize) -> Option<usize> {
    let mut before = 0;
    counts.iter().position(|count| {
        before += count;
        place < before
    })
}

/// The places of the lines of a block of code that say the words, lit in the runs of their lines: the colours of the words stay, and the background of a place is the light. A line has the
/// places of its own text (the tabs are spread to spaces in it, as it is drawn).
pub(super) fn lit_lines(lines: &mut [CodeLine], lights: &Lights) {
    let mut nth = 0;
    for line in lines.iter_mut() {
        let places = lights.matcher.places(&line.text);
        if places.is_empty() {
            continue;
        }
        let marks: Vec<(Range<usize>, Hsla)> = places
            .into_iter()
            .map(|place| {
                let colour = if lights.strong == Some(nth) { lights.bright } else { lights.faint };
                nth += 1;
                (place, colour)
            })
            .collect();
        line.runs = merge_runs(&line.runs, &marks).into();
    }
}

/// How many places of the lines of a block of code say the words, as they are lit (`lit_lines`): the lines that are shown first, and the places of each line by itself.
pub(super) fn count_lines(code: &str, matcher: &Matcher) -> usize {
    code.split('\n')
        .take(CODE_FIRST)
        .map(|line| if line.contains('\t') { matcher.places(&line.replace('\t', "    ")).len() } else { matcher.places(line).len() })
        .sum()
}

/// The runs of a line of code with the backgrounds of `marks` laid over them: each run keeps its colour, and the part of it that is in a mark has the mark's colour behind it. Both are in the
/// order of the line and none is inside another; the result is in that order too, which is what the text that is drawn needs.
pub(super) fn merge_runs(runs: &[(Range<usize>, HighlightStyle)], marks: &[(Range<usize>, Hsla)]) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = runs.iter().flat_map(|(range, _)| [range.start, range.end]).chain(marks.iter().flat_map(|(range, _)| [range.start, range.end])).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut out: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(edges.len());
    let (mut run_at, mut mark_at) = (0, 0);
    for pair in edges.windows(2) {
        let piece = pair[0]..pair[1];
        while runs.get(run_at).is_some_and(|(range, _)| range.end <= piece.start) {
            run_at += 1;
        }
        while marks.get(mark_at).is_some_and(|(range, _)| range.end <= piece.start) {
            mark_at += 1;
        }
        let run = runs.get(run_at).filter(|(range, _)| range.start <= piece.start).map(|(_, style)| *style);
        let mark = marks.get(mark_at).filter(|(range, _)| range.start <= piece.start).map(|(_, colour)| *colour);
        if run.is_none() && mark.is_none() {
            continue;
        }
        let mut style = run.unwrap_or_default();
        if let Some(colour) = mark {
            style.background_color = Some(colour);
        }
        // Two pieces that touch and are set alike are one run.
        match out.last_mut() {
            Some((last, before)) if last.end == piece.start && *before == style => last.end = piece.end,
            _ => out.push((piece, style)),
        }
    }
    out
}

/// What the lit state of a view was last put for: the text that was searched, the words and the way they are read (`Lights::key`), and the place that was looked at.
#[derive(Clone, PartialEq)]
struct Marked {
    text: RenderedText,
    key: u64,
    strong: Option<usize>,
}

/// A view of the library's text that the find lights: it is drawn from a state of its own, which the places that say the words are put on, in place of the one that the library keeps by the id of the
/// view. `set` is everything that is told of the view (its style, the chips, the menu of a link, the fade of what is written).
#[derive(IntoElement)]
pub(super) struct LitView {
    pub(super) id: ElementId,
    pub(super) words: SharedString,
    pub(super) lights: Lights,
    pub(super) set: Box<dyn FnOnce(TextView) -> TextView>,
}

impl RenderOnce for LitView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let LitView { id, words, lights, set } = self;
        let state = window.use_keyed_state(SharedString::from(format!("{id}/lit")), cx, |_, cx| TextViewState::markdown(words.as_ref(), cx));
        // The words are the answer's as they are now; a state keeps what it has when the text is the same, and takes what is added to it as it is written.
        state.update(cx, |state, cx| state.set_text(words.as_ref(), cx));
        let marked = window.use_keyed_state(SharedString::from(format!("{id}/lit-for")), cx, |_, _| None::<Marked>);
        let now = Marked { text: state.read(cx).rendered_text(), key: lights.key, strong: lights.strong };
        if marked.read(cx).as_ref() != Some(&now) {
            let marks: Vec<RangeHighlight> = lights
                .matcher
                .places(now.text.as_str())
                .into_iter()
                .take(MOST_LIT)
                .enumerate()
                .map(|(nth, place)| RangeHighlight::new(place, if lights.strong == Some(nth) { lights.bright } else { lights.faint }))
                .collect();
            #[cfg(test)]
            SEEN.with(|seen| seen.borrow_mut().insert(id.to_string(), (marks.len(), lights.strong)));
            // A range that the state does not take (the text changed under it) lights nothing: the next look lights what is there.
            state.update(cx, |state, cx| {
                if state.set_range_highlights(marks, cx).is_err() {
                    state.clear_range_highlights(cx);
                }
            });
            marked.update(cx, |marked, _| *marked = Some(now));
        }
        set(TextView::new(&state))
    }
}

impl ChatView {
    /// What the views of the item at `ix` are told to light, when the bar lights the words of that item one by one: none where it lights the whole row (`Find::words_of`).
    pub(super) fn lights_of(&self, ix: usize, theme: Theme) -> Option<Lights> {
        let words = self.find.words_of(ix)?;
        Some(Lights::new(&self.find, theme, words.strong))
    }
}

#[cfg(test)]
thread_local! {
    /// What each view that the find lit had lit at its last look: how many places, and which of them is the one that is looked at, by the id of the view.
    static SEEN: RefCell<std::collections::BTreeMap<String, (usize, Option<usize>)>> = const { RefCell::new(std::collections::BTreeMap::new()) };
}

/// What the views that the find lit have lit since `forget_seen` (a window test reads it, for the lights are in the library's state and not on a box that a script can see).
#[cfg(test)]
pub(super) fn seen() -> std::collections::BTreeMap<String, (usize, Option<usize>)> {
    SEEN.with(|seen| seen.borrow().clone())
}

#[cfg(test)]
pub(super) fn forget_seen() {
    SEEN.with(|seen| seen.borrow_mut().clear());
}

#[cfg(test)]
mod tests;
