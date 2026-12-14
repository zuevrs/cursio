//! The title of a tab in the strip: a name and, quietly after it, where it is, on one line, and where the words are longer than the room they have their last letters fade out into
//! the chip, where a plain cut ended them with three dots. Words that fit are drawn as they are.
//!
//! A veil of a tone laid over the end of a title does not work on a row whose fill is see-through (the tab in front is a gradient of two see-through tones, `design::picked_pill`, the one
//! under the pointer is a wash that comes and goes, `controls::lit_on`, and on the Glass nothing under it is solid), so it could not be told from the fill it lies on and showed as a patch in the
//! moments between; the Sessions rows had one and now draw their titles by this line too. The letters carry the fade themselves: each one that stands in the last stretch of the room
//! is drawn the less clear the nearer the end it is, which is the same on every fill and in every state. How much room the words have is known only to the layout, so the line measures itself
//! in the frame that draws it, and nothing is a frame late. It keeps the whole words (the tab's tip and card say them); only what is drawn is faded. A name that ends in a number
//! (`Claude Code 2`) keeps the number whole at its end and fades the letters before it (`number_tail`): in a strip of twelve tabs the room of each is a few letters, and the end is
//! the only part of the name that tells one tab of an agent from another.

use super::*;
use crate::design::motion::{Curve, SLOWER};
use gpui_kit::{App, Bounds, Element, FontWeight, GlobalElementId, InspectorElementId, LayoutId, Pixels, ShapedLine, Style, TextAlign, TextRun, relative, size};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How big the title of a tab in the strip is and how far its name stands from the folder after it, in points: what the strip sets the title in (`bar.rs`) and what the room for the word
/// beside it is measured in (`tab_words::title_width`), so that the two cannot part.
pub(super) const SIZE: f32 = 13.0;
pub(super) const GAP: f32 = 6.0;

/// How long the fade is, in points: about three letters of a title of 13.
pub(super) const FADE: f32 = 24.0;

/// How much of the room the fade may take at most: a third, so that words that have little room keep most of it in view.
const FADE_SHARE: f32 = 1.0 / 3.0;

/// What a width may be over the room by and still be said to fit: the half point that a layout rounds a box to.
const SLACK: f32 = 0.5;

/// How clear each letter of a line is, from where each ENDS (`ends`: the right edge of each along the line), how wide the line is and how much room it has, all in points. A line that fits has
/// every letter whole. A line that does not has its letters whole as long as they end `FADE` points (a third of the room at most) before the end of the room, and the less clear the nearer to
/// the end they end: none by the time a letter's end is the end of the room. So a letter that the room cannot hold whole is not seen at all, and the line is never cut in the middle of one (his
/// A1176a: «Russian Greeting And C», the last C cut in half by the edge and only grey, which the middle of a letter as its place let stand in the room).
pub(super) fn clearness(ends: &[f32], width: f32, room: f32) -> Vec<f32> {
    if width <= room + SLACK {
        return vec![1.0; ends.len()];
    }
    let fade = FADE.min(room * FADE_SHARE);
    ends.iter().map(|end| if fade > 0.0 { ((room - end) / fade).clamp(0.0, 1.0) } else { 0.0 }).collect()
}

/// The letters' lengths in bytes (`lens`) with how clear each is, as the stretches that a text is drawn in: neighbours that are alike are one stretch.
pub(super) fn stretches(lens: &[usize], clear: &[f32]) -> Vec<(usize, f32)> {
    let mut stretches: Vec<(usize, f32)> = Vec::new();
    for (len, clear) in lens.iter().zip(clear) {
        match stretches.last_mut() {
            Some((total, last)) if (*last - clear).abs() < f32::EPSILON => *total += len,
            _ => stretches.push((*len, *clear)),
        }
    }
    stretches
}

/// How high a line of this size (in design points) is in the window's text style: the height that the layout gives a text of it.
fn line_height(window: &Window, size: f32) -> Pixels {
    let mut style = window.text_style();
    style.font_size = px(size).into();
    style.line_height_in_pixels(window.rem_size())
}

/// How many bytes at the end of `name` are a number that tells tabs of one name apart: the last word when it is only digits (`2`, `12`, `#3` or `(4)` too), with the space before it, so that
/// `Claude Code 2` has ` 2`. None (0) where the name does not end so, or where the number is all there is of it, since there is nothing to keep it apart from.
pub(super) fn number_tail(name: &str) -> usize {
    let trimmed = name.trim_end();
    let Some((head, last)) = trimmed.rsplit_once(char::is_whitespace) else { return 0 };
    let digits = last.trim_start_matches('#').trim_start_matches('(').trim_end_matches(')');
    let is_number = !digits.is_empty() && digits.chars().all(|letter| letter.is_ascii_digit());
    if !is_number || head.trim().is_empty() {
        return 0;
    }
    // The space that stood before the word, and any other white space after it that the name ends in, belong to the tail: the line is drawn as the name is.
    name.len() - head.trim_end().len()
}

/// The clearness of the letters of the head of a name whose tail stays whole at the end of the line: `ends` is where each letter of the head ENDS and `head_width` how wide the head is, in points,
/// in a line that has `room` and a tail `tail_width` wide. The head has the room that the tail leaves; the letters that room cannot hold are not drawn at all (the tail follows the last that
/// is), and the last that are drawn fade as the end of any line does (`clearness`). One value for each letter that is drawn.
pub(super) fn head_before_tail(ends: &[f32], head_width: f32, room: f32, tail_width: f32) -> Vec<f32> {
    let head_room = (room - tail_width).max(0.0);
    let clear = clearness(ends, head_width, head_room);
    let drawn = clear.iter().take_while(|clear| **clear > 0.0).count();
    clear[..drawn].to_vec()
}

/// One piece of the line: words on one line that fade out where they have not the room, instead of ending with an ellipsis.
struct FadedLine {
    words: SharedString,
    size: f32,
    weight: FontWeight,
    ink: Hsla,
    /// Whether a number that ends the words stays whole at the end where the line is cut (`number_tail`): the name of a tab does, a folder after it does not.
    keep_number: bool,
}

impl FadedLine {
    fn new(words: SharedString, size: f32, weight: FontWeight, ink: Hsla) -> Self {
        FadedLine { words, size, weight, ink, keep_number: false }
    }

    /// The same line where a number that ends it stays whole at the end when the line is cut (`number_tail`).
    fn keeping_number(mut self) -> Self {
        self.keep_number = true;
        self
    }

    /// A stretch of `len` bytes of the words in this clearness of the ink.
    fn run(&self, window: &Window, len: usize, clear: f32) -> TextRun {
        let mut style = window.text_style();
        style.font_weight = self.weight;
        let mut run = style.to_run(len);
        run.color = Hsla { a: self.ink.a * clear, ..self.ink };
        run
    }

    fn shaped(&self, window: &Window, runs: &[TextRun]) -> ShapedLine {
        self.shaped_words(window, self.words.clone(), runs)
    }

    fn shaped_words(&self, window: &Window, words: SharedString, runs: &[TextRun]) -> ShapedLine {
        window.text_system().shape_line(words, px(self.size), runs, None)
    }

    /// The line cut so that the number that ends its words stays whole: the letters before it that the room leaves are drawn (the last of them fading), then the number. `room` and the widths
    /// are in points of the design; `whole` is the line as it would be drawn with no cut. None where the words have no number at their end or no letter would be left of them.
    fn with_number(&self, window: &Window, whole: &ShapedLine, room: f32) -> Option<ShapedLine> {
        let tail = number_tail(&self.words);
        if tail == 0 {
            return None;
        }
        let head_len = self.words.len() - tail;
        let head = &self.words[..head_len];
        let design_x = |at: usize| crate::scale::design(f32::from(whole.x_for_index(at)));
        let head_width = design_x(head_len);
        let tail_width = crate::scale::design(f32::from(whole.width)) - head_width;
        let letters: Vec<(usize, &str)> = crate::graphemes::clusters(head).collect();
        let ends: Vec<f32> = (0..letters.len()).map(|at| design_x(letters.get(at + 1).map_or(head_len, |(next, _)| *next))).collect();
        let clear = head_before_tail(&ends, head_width, room, tail_width);
        let mut lens: Vec<usize> = letters[..clear.len()].iter().map(|(_, letter)| letter.len()).collect();
        let drawn: usize = lens.iter().sum();
        // Where none of the head has room, the number stands alone and not after a space.
        let number = if drawn == 0 { self.words[head_len..].trim_start() } else { &self.words[head_len..] };
        let mut clear = clear;
        lens.push(number.len());
        clear.push(1.0);
        let runs: Vec<TextRun> = stretches(&lens, &clear).into_iter().map(|(len, clear)| self.run(window, len, clear)).collect();
        Some(self.shaped_words(window, SharedString::from(format!("{}{number}", &head[..drawn])), &runs))
    }
}

impl IntoElement for FadedLine {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for FadedLine {
    type RequestLayoutState = ();
    /// The line as it is drawn: whole, or with its last letters faded.
    type PrepaintState = ShapedLine;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, _: &mut App) -> (LayoutId, ()) {
        // As wide as the words are when the row asks how wide it must be, and the room that the row gave when it has given one: how much of the words is seen is for `prepaint`. The width is
        // a whole number of pixels up, as a plain text is laid: a chip that hugs its words holds the stack, the words and the x in its middle, and a fraction here would stand them off by half a pixel.
        let height = line_height(window, self.size);
        let whole = if self.words.is_empty() { px(0.0) } else { self.shaped(window, &[self.run(window, self.words.len(), 1.0)]).width.ceil() };
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.min_size.width = relative(0.0).into();
        let layout = window.request_measured_layout(style, move |known, _, _, _| size(known.width.unwrap_or(whole), known.height.unwrap_or(height)));
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, _: &mut App) -> ShapedLine {
        if self.words.is_empty() {
            return ShapedLine::default();
        }
        let whole = self.shaped(window, &[self.run(window, self.words.len(), 1.0)]);
        let (room, width) = (crate::scale::design(f32::from(bounds.size.width)), crate::scale::design(f32::from(whole.width)));
        if width <= room + SLACK {
            return whole;
        }
        if self.keep_number
            && let Some(kept) = self.with_number(window, &whole, room)
        {
            return kept;
        }
        let letters: Vec<(usize, &str)> = crate::graphemes::clusters(&self.words).collect();
        // Where each whole letter (a cluster of `graphemes`: a letter with its accents, a flag, a family of emoji) ENDS: a letter is faded by its right edge, so none is cut by the edge of the room.
        let ends: Vec<f32> = (0..letters.len())
            .map(|at| crate::scale::design(f32::from(letters.get(at + 1).map_or(whole.width, |(next, _)| whole.x_for_index(*next)))))
            .collect();
        let lens: Vec<usize> = letters.iter().map(|(_, letter)| letter.len()).collect();
        let runs: Vec<TextRun> = stretches(&lens, &clearness(&ends, width, room)).into_iter().map(|(len, clear)| self.run(window, len, clear)).collect();
        self.shaped(window, &runs)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        line: &mut ShapedLine,
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = line_height(window, self.size);
        let origin = gpui_kit::point(bounds.origin.x, bounds.origin.y + (bounds.size.height - height) / 2.0);
        let _ = line.paint(origin, height, TextAlign::Left, None, window, cx);
    }
}

/// How long a name that changed takes to cross into the new words: 300 ms, ease in and out, which is how the session titles of Cursor's list change their words (b3419).
pub(super) const CROSSFADE: Duration = SLOWER;

/// How many names are kept in mind at most: a window has a few dozen tabs, and what is kept only decides whether a change is a change.
const MOST_KEPT: usize = 256;

/// What one place that says the name of a tab said last, the words before them, how many times they have changed and when they did.
struct Said {
    shown: SharedString,
    was: Option<SharedString>,
    changes: u32,
    since: Instant,
}

/// Looks at `name`, which a place says now, against what that place said before (`said`), and tells, for `time` after a change (a title crossfades for `CROSSFADE`, the words under a name
/// are exchanged for `EXCHANGE`), the words that were said before and which change this is. The first time a name is seen is no change (a tab that has just come, a window that has just
/// opened), and the same words again are none.
fn remember_for(said: &mut Option<Said>, name: &SharedString, now: Instant, time: Duration) -> Option<(SharedString, u32)> {
    let said = said.get_or_insert_with(|| Said { shown: name.clone(), was: None, changes: 0, since: now });
    if said.shown != *name {
        said.was = Some(std::mem::replace(&mut said.shown, name.clone()));
        said.changes += 1;
        said.since = now;
    }
    said.was.clone().filter(|_| now.saturating_duration_since(said.since) < time).map(|was| (was, said.changes))
}

std::thread_local! {
    /// What each place that says a tab's name said last, by the place and the tab (`remember`). A window is one thread.
    static SAID: RefCell<HashMap<(&'static str, u64), Option<Said>>> = RefCell::new(HashMap::new());
}

/// The words that the place `place` said for the tab `tab` before `name`, and which change this is, for as long as one crosses into the other; none where motion is not wanted. The memory is
/// kept for every call, so that the words are known when motion comes back.
fn crossfade(place: &'static str, tab: u64, name: &SharedString) -> Option<(SharedString, u32)> {
    crossfade_for(place, tab, name, CROSSFADE)
}

/// `crossfade` for a change that takes `time`.
fn crossfade_for(place: &'static str, tab: u64, name: &SharedString, time: Duration) -> Option<(SharedString, u32)> {
    let before = SAID.with(|all| {
        let mut all = all.borrow_mut();
        if all.len() > MOST_KEPT {
            all.clear();
        }
        remember_for(all.entry((place, tab)).or_default(), name, widgets::now(), time)
    });
    before.filter(|_| widgets::moves())
}

/// The line that says the name of a tab (`line(words, with_rest)`: the same line for any words, with what is quietly said after the name only where `with_rest`), as the tab's title in the strip
/// and in the list. `tab` is the tab's id where its name may change in front of the eye (a Thread, whose agent names the session) and none where it may not, and then the line is drawn as it
/// is. When the name has just changed the new words come in and the old ones go out together, the old laid over the new in the same place (b3419); the old are named `PLACE-old-IX`.
pub(super) fn crossing(
    place: &'static str,
    tab: Option<u64>,
    name: &SharedString,
    ix: usize,
    line: impl Fn(SharedString, bool) -> gpui_kit::Div,
) -> gpui_kit::AnyElement {
    let before = tab.and_then(|tab| crossfade(place, tab, name).map(|(was, changes)| (tab, was, changes)));
    let Some((tab, was, changes)) = before else {
        probe::forget_exact(&format!("{place}-old-{ix}"));
        return line(name.clone(), true).into_any_element();
    };
    // A change in the middle of a crossing is another crossing: the animations start again from their ends.
    let key = tab.wrapping_add(u64::from(changes) << 40);
    let coming = line(name.clone(), true).with_animation(("title-in", key), Animation::new(CROSSFADE), |line, done| line.opacity(Curve::EASE_IN_OUT.at(done)));
    let going = probe::named(div().absolute().top_0().left_0().size_full().overflow_hidden().child(line(was, false)), move || format!("{place}-old-{ix}"))
        .with_animation(("title-out", key), Animation::new(CROSSFADE), |line, done| line.opacity(1.0 - Curve::EASE_IN_OUT.at(done)));
    div().relative().min_w_0().flex_shrink(1.0).child(coming).child(going).into_any_element()
}

/// How long the words under a tab's name take to give way to the next ones: 350 ms, ease in and out (Rex Beta's `TabActivityMessageCapsuleView`, the duration at 0x1006bc48c).
pub(super) const EXCHANGE: Duration = crate::design::motion::ms(350);

/// The words under a tab's name, as `line(words)` draws them for any words, in the frame of a line `height` points high. `tab` is the tab's id. When the words have just changed the old ones go
/// up by the height of the line and fade out while the new ones come up from under it and fade in, over `EXCHANGE`, the line cutting both where it ends (Rex Beta's `0x1006bb8ec`: the old
/// ticker slides by the height of its body, and a window that asks for less motion has none of it). The old words are named `PLACE-old-IX`. The words that were there when the window
/// began, and the same words again, are no change.
pub(super) fn exchanging(place: &'static str, tab: u64, words: &SharedString, ix: usize, height: f32, line: impl Fn(SharedString) -> gpui_kit::Div) -> gpui_kit::AnyElement {
    let Some((was, changes)) = crossfade_for(place, tab, words, EXCHANGE) else {
        probe::forget_exact(&format!("{place}-old-{ix}"));
        return line(words.clone()).into_any_element();
    };
    // A change in the middle of an exchange is another one: the animations start again from their ends.
    let key = tab.wrapping_add(u64::from(changes) << 40);
    let coming = line(words.clone()).relative().with_animation(("said-in", key), Animation::new(EXCHANGE), move |line, done| {
        let way = Curve::EASE_IN_OUT.at(done);
        line.opacity(way).top(px(height * (1.0 - way)))
    });
    let going = probe::named(div().absolute().top_0().left_0().size_full().child(line(was)), move || format!("{place}-old-{ix}"))
        .with_animation(("said-out", key), Animation::new(EXCHANGE), move |layer, done| {
            let way = Curve::EASE_IN_OUT.at(done);
            layer.opacity(1.0 - way).top(px(-height * way))
        });
    div().relative().min_w_0().flex_shrink(1.0).h(px(height)).overflow_hidden().child(coming).child(going).into_any_element()
}

/// One line of words that fades out over its last letters where the room it is given is short, for a place that sets and names a title of its own (a session's row): the room is the box it
/// stands in, so a box that is made shorter (the buttons of a row come over its end) takes letters from the end of the words and covers nothing.
pub(super) fn faded(words: SharedString, size: f32, weight: FontWeight, ink: Hsla) -> gpui_kit::AnyElement {
    FadedLine::new(words, size, weight, ink).into_any_element()
}

/// The line of a name and what is quietly said after it, `size` points high, `gap` points apart, as `name_and_rest::name_and_rest` draws it, and the same pieces by the same names
/// (`PREFIX-name-IX` and `PREFIX-rest-IX`, from `id`): the name keeps its room when there is little (the rest is cut first) and each piece that is cut fades out over its last letters.
pub(super) fn title(
    size: f32,
    gap: f32,
    (name, ink, weight): (SharedString, Hsla, FontWeight),
    rest: Option<(SharedString, Hsla)>,
    id: (&'static str, usize),
) -> gpui_kit::Div {
    let (prefix, ix) = id;
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(gap))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(size))
        .child(probe::named(
            div().min_w_0().flex_shrink(1.0).overflow_hidden().child(FadedLine::new(name, size, weight, ink).keeping_number()),
            move || format!("{prefix}-name-{ix}"),
        ))
        .when_some(rest, |this, (words, ink)| {
            this.child(probe::named(
                div().min_w_0().flex_shrink(2.0).overflow_hidden().child(FadedLine::new(words, size, FontWeight::NORMAL, ink)),
                move || format!("{prefix}-rest-{ix}"),
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `remember_for` for the time of a title's crossfade, which is what the tests below are about.
    fn remember(said: &mut Option<Said>, name: &SharedString, now: Instant) -> Option<(SharedString, u32)> {
        remember_for(said, name, now, CROSSFADE)
    }

    /// Where letters that are `seven` points wide each END, in a line of `count` of them.
    fn ends(count: usize) -> Vec<f32> {
        (0..count).map(|at| 7.0 * (at + 1) as f32).collect()
    }

    #[test]
    fn a_line_that_fits_its_room_has_every_letter_whole() {
        let ends = ends(10);
        assert_eq!(clearness(&ends, 70.0, 70.0), vec![1.0; 10], "as wide as the room is fitting");
        assert_eq!(clearness(&ends, 70.4, 70.0), vec![1.0; 10], "half a point over is the rounding of a layout, and no cut");
        assert_eq!(clearness(&ends, 70.0, 200.0), vec![1.0; 10]);
        assert_eq!(clearness(&[], 0.0, 0.0), Vec::<f32>::new());
    }

    #[test]
    fn a_line_that_does_not_fit_fades_its_last_letters_to_nothing_by_the_end_of_the_room_and_keeps_the_others() {
        let ends = ends(20);
        let clear = clearness(&ends, 140.0, 100.0);
        assert_eq!(clear.len(), 20);
        let begins = clear.iter().position(|clear| *clear < 1.0).expect("some letter is faded");
        assert!(begins > 0 && clear[..begins].iter().all(|clear| *clear == 1.0), "the first letters are whole: {clear:?}");
        assert!(clear[begins..].windows(2).all(|pair| pair[0] >= pair[1]), "the nearer the end of the room, the less clear: {clear:?}");
        assert!(clear[begins] > 0.0 && clear[begins] < 1.0, "the fade is a ramp and no step: {clear:?}");
        let beyond = ends.iter().position(|end| *end >= 100.0).expect("a letter ends at or beyond the room");
        assert!(clear[beyond..].iter().all(|clear| *clear == 0.0), "what the room cannot hold whole is not seen: {clear:?}");
        assert!(clear[beyond - 1] > 0.0, "the last letter that ends in the room is still seen, faintly: {clear:?}");
    }

    #[test]
    fn no_letter_that_the_edge_of_the_room_would_cut_is_seen_at_any_width_and_any_room() {
        // MENDED to the new fact (his A1176a: the title ended on half a letter): the old test said that the letter whose middle stood in the room was still seen, faintly, and it was the half letter that
        // the edge cut. A letter is faded by where it ENDS, so whatever the widths are, a letter that ends past the room is none, and one that ends inside is the clearer the further inside.
        for letter in [5.5, 7.0, 9.25, 13.0] {
            let ends: Vec<f32> = (1..=40).map(|n| letter * n as f32).collect();
            let width = *ends.last().expect("letters");
            for room in [24.0, 57.5, 100.0, 150.25, 199.0] {
                let clear = clearness(&ends, width, room);
                for (end, clear) in ends.iter().zip(&clear) {
                    assert!(*end < room || *clear == 0.0, "a letter that ends at {end} past a room of {room} is cut by its edge, and must not be seen: {clear}");
                }
                assert!(clear.windows(2).all(|pair| pair[0] >= pair[1]), "the nearer the end, the less clear: {clear:?}");
            }
        }
    }

    #[test]
    fn a_room_that_has_little_keeps_its_first_letter_whole_and_no_room_is_no_letter() {
        let ends = ends(20);
        let clear = clearness(&ends, 140.0, 30.0);
        assert_eq!(clear[0], 1.0, "the fade does not take the whole of a small room: {clear:?}");
        assert_eq!(clearness(&ends, 140.0, 0.0), vec![0.0; 20], "no room is no letter");
    }

    #[test]
    fn a_name_that_changes_is_said_with_the_words_before_it_for_the_time_of_a_crossfade_and_not_at_first_sight() {
        let start = Instant::now();
        let mut said = None;
        let first: SharedString = "New Thread".into();
        assert_eq!(remember(&mut said, &first, start), None, "the first sight of a name is no change");
        assert_eq!(remember(&mut said, &first, start + Duration::from_secs(5)), None, "the same words again are none");
        let named: SharedString = "Fix the login".into();
        let at = start + Duration::from_secs(9);
        assert_eq!(remember(&mut said, &named, at), Some((first.clone(), 1)), "the agent named the session: the words before it are given");
        assert_eq!(remember(&mut said, &named, at + CROSSFADE / 2), Some((first.clone(), 1)), "and still are half way through");
        assert_eq!(remember(&mut said, &named, at + CROSSFADE), None, "when the time has gone the crossing is over");
        assert_eq!(remember(&mut said, &named, at + CROSSFADE * 5), None, "and it stays over");
        let again: SharedString = "Fix the login redirect".into();
        let later = at + CROSSFADE * 6;
        assert_eq!(remember(&mut said, &again, later), Some((named.clone(), 2)), "another change is the second, from what was shown last");
        let third: SharedString = "Fix the login loop".into();
        assert_eq!(remember(&mut said, &third, later + CROSSFADE / 3), Some((again, 3)), "a change in the middle of a crossing crosses from the words that were on the way in");
    }

    #[test]
    fn the_words_under_a_name_that_change_are_given_with_the_words_before_them_for_the_time_of_an_exchange() {
        let start = Instant::now();
        let mut said = None;
        let first: SharedString = "Reading the tests".into();
        assert_eq!(remember_for(&mut said, &first, start, EXCHANGE), None, "the first sight of the words is no change");
        let next: SharedString = "Editing lib.rs".into();
        let at = start + Duration::from_secs(4);
        assert_eq!(remember_for(&mut said, &next, at, EXCHANGE), Some((first.clone(), 1)), "new words: the old ones go out as they come in");
        assert_eq!(remember_for(&mut said, &next, at + EXCHANGE - Duration::from_millis(1), EXCHANGE), Some((first.clone(), 1)), "and are there until the time is out");
        assert_eq!(remember_for(&mut said, &next, at + EXCHANGE, EXCHANGE), None, "after it the words stand alone");
        let third: SharedString = "Running cargo test".into();
        assert_eq!(remember_for(&mut said, &third, at + EXCHANGE * 3, EXCHANGE), Some((next, 2)), "the next change goes out from what was shown last");
    }

    #[test]
    fn what_each_place_said_for_each_tab_is_kept_apart() {
        let start = Instant::now();
        let (mut strip, mut list): (Option<Said>, Option<Said>) = (None, None);
        let (short, long): (SharedString, SharedString) = ("Fix".into(), "Fix the login".into());
        assert_eq!(remember(&mut strip, &short, start), None);
        assert_eq!(remember(&mut list, &long, start), None, "the list said other words from the first: that is no change of its own");
        assert_eq!(remember(&mut list, &long, start + Duration::from_millis(10)), None, "and the strip's words do not touch it");
        assert_eq!(remember(&mut strip, &short, start + Duration::from_millis(10)), None);
    }

    #[test]
    fn a_number_that_ends_a_name_is_the_part_of_it_that_is_kept() {
        assert_eq!(number_tail("Claude Code 2"), " 2".len());
        assert_eq!(number_tail("Claude Code 12"), " 12".len());
        assert_eq!(number_tail("Claude Code #3"), " #3".len());
        assert_eq!(number_tail("Fix the tests (4)"), " (4)".len());
        assert_eq!(number_tail("Claude Code 2 "), " 2 ".len(), "what trails the number is the number's");
        for name in ["Claude Code", "2", "  7", "", "Claude2", "Claude 2b", "Version 2.1", "Fix 2 tests"] {
            assert_eq!(number_tail(name), 0, "{name:?} has no number to keep");
        }
    }

    #[test]
    fn a_name_that_is_cut_keeps_its_number_whole_and_fades_the_letters_before_it_in_the_room_that_is_left() {
        // Letters 7 points wide: `Claude Code` is eleven of them and ` 2` two more, in a room of 60.
        let ends = ends(11);
        let clear = head_before_tail(&ends, 77.0, 60.0, 14.0);
        assert!(!clear.is_empty() && clear.len() < 11, "some letters of the head are drawn and not all: {clear:?}");
        assert!(clear.iter().all(|clear| *clear > 0.0), "and each of them is seen: {clear:?}");
        assert!(clear.windows(2).all(|pair| pair[0] >= pair[1]), "the nearer the number, the less clear: {clear:?}");
        let drawn = clear.len() as f32 * 7.0;
        assert!(drawn + 14.0 <= 60.0, "the letters that are drawn and the number are no wider than the room: {drawn}");
        // A name that needs no cut is no business of this: the whole line is whole.
        assert_eq!(head_before_tail(&ends, 77.0, 200.0, 14.0), vec![1.0; 11]);
        // A room that the number takes whole leaves no letter of the head: the number stands alone.
        assert_eq!(head_before_tail(&ends, 77.0, 14.0, 14.0), Vec::<f32>::new());
        assert_eq!(head_before_tail(&ends, 77.0, 5.0, 14.0), Vec::<f32>::new(), "and where it is more than the room, the head has none either");
    }

    #[test]
    fn letters_that_are_alike_are_one_stretch_and_the_stretches_hold_every_byte() {
        let lens = [1, 1, 2, 1, 3, 1];
        let stretches = stretches(&lens, &[1.0, 1.0, 1.0, 0.5, 0.5, 0.0]);
        assert_eq!(stretches, vec![(4, 1.0), (4, 0.5), (1, 0.0)]);
        assert_eq!(stretches.iter().map(|(len, _)| len).sum::<usize>(), lens.iter().sum::<usize>());
    }
}
