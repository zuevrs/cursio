//! The title of a tab in the strip: a name and, quietly after it, where it is, on one line, and where the words are longer than the room they have their last letters fade out into
//! the chip, where a plain cut ended them with three dots. Words that fit are drawn as they are.
//!
//! The Sessions rows lay a veil of their own tone over the end of a title (`card::calm::covering_slot`), and that works where a row has ONE tone. A chip has none: the tab in front is a
//! gradient of two see-through tones (`design::picked_pill`), the one under the pointer is a wash that comes and goes (`controls::lit_on`), and on the Glass nothing under it is solid, so a
//! veil could not be told from the fill it lies on and showed as a patch in the moments between. The letters carry the fade themselves: each one that stands in the last stretch of the room
//! is drawn the less clear the nearer the end it is, which is the same on every fill and in every state. How much room the words have is known only to the layout, so the line measures itself
//! in the frame that draws it, as `overview::fit::Forms` does, and nothing is a frame late. It keeps the whole words (the tab's tip and card say them); only what is drawn is faded.

use super::*;
use gpui_kit::{App, Bounds, Element, FontWeight, GlobalElementId, InspectorElementId, LayoutId, Pixels, ShapedLine, Style, TextAlign, TextRun, relative, size};

/// How long the fade is, in points: about three letters of a title of 13.
pub(super) const FADE: f32 = 24.0;

/// How much of the room the fade may take at most: a third, so that words that have little room keep most of it in view.
const FADE_SHARE: f32 = 1.0 / 3.0;

/// What a width may be over the room by and still be said to fit: the half point that a layout rounds a box to.
const SLACK: f32 = 0.5;

/// How clear each letter of a line is, from where each stands (`stands`: the middle of each along the line), how wide the line is and how much room it has, all in points. A line that fits has
/// every letter whole. A line that does not has its letters in the last `FADE` points of the room (a third of it at most) the less clear the nearer the end of the room they stand: whole
/// where the fade begins and none at the end, and what stands beyond the end is not seen at all.
pub(super) fn clearness(stands: &[f32], width: f32, room: f32) -> Vec<f32> {
    if width <= room + SLACK {
        return vec![1.0; stands.len()];
    }
    let fade = FADE.min(room * FADE_SHARE);
    stands.iter().map(|stand| if fade > 0.0 { ((room - stand) / fade).clamp(0.0, 1.0) } else { 0.0 }).collect()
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

/// One piece of the line: words on one line that fade out where they have not the room, instead of ending with an ellipsis.
struct FadedLine {
    words: SharedString,
    size: f32,
    weight: FontWeight,
    ink: Hsla,
}

impl FadedLine {
    fn new(words: SharedString, size: f32, weight: FontWeight, ink: Hsla) -> Self {
        FadedLine { words, size, weight, ink }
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
        window.text_system().shape_line(self.words.clone(), px(self.size), runs, None)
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
        let letters: Vec<(usize, &str)> = crate::graphemes::clusters(&self.words).collect();
        let stands: Vec<f32> = letters
            .iter()
            .enumerate()
            .map(|(at, (from, _))| {
                let to = letters.get(at + 1).map_or(whole.width, |(next, _)| whole.x_for_index(*next));
                crate::scale::design(f32::from(whole.x_for_index(*from) + to) / 2.0)
            })
            .collect();
        let lens: Vec<usize> = letters.iter().map(|(_, letter)| letter.len()).collect();
        let runs: Vec<TextRun> = stretches(&lens, &clearness(&stands, width, room)).into_iter().map(|(len, clear)| self.run(window, len, clear)).collect();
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
            div().min_w_0().flex_shrink(1.0).overflow_hidden().child(FadedLine::new(name, size, weight, ink)),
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

    /// The middles of letters that are `seven` points wide each, in a line of `count` of them.
    fn stands(count: usize) -> Vec<f32> {
        (0..count).map(|at| 7.0 * at as f32 + 3.5).collect()
    }

    #[test]
    fn a_line_that_fits_its_room_has_every_letter_whole() {
        let stands = stands(10);
        assert_eq!(clearness(&stands, 70.0, 70.0), vec![1.0; 10], "as wide as the room is fitting");
        assert_eq!(clearness(&stands, 70.4, 70.0), vec![1.0; 10], "half a point over is the rounding of a layout, and no cut");
        assert_eq!(clearness(&stands, 70.0, 200.0), vec![1.0; 10]);
        assert_eq!(clearness(&[], 0.0, 0.0), Vec::<f32>::new());
    }

    #[test]
    fn a_line_that_does_not_fit_fades_its_last_letters_to_nothing_at_the_end_of_the_room_and_keeps_the_others() {
        let stands = stands(20);
        let clear = clearness(&stands, 140.0, 100.0);
        assert_eq!(clear.len(), 20);
        let end = clear.iter().position(|clear| *clear < 1.0).expect("some letter is faded");
        assert!(end > 0 && clear[..end].iter().all(|clear| *clear == 1.0), "the first letters are whole: {clear:?}");
        assert!(clear[end..].windows(2).all(|pair| pair[0] >= pair[1]), "the nearer the end of the room, the less clear: {clear:?}");
        assert!(clear[end] > 0.0 && clear[end] < 1.0, "the fade is a ramp and no step: {clear:?}");
        let beyond = stands.iter().position(|stand| *stand >= 100.0).expect("a letter is beyond the room");
        assert!(clear[beyond..].iter().all(|clear| *clear == 0.0), "what stands beyond the room is not seen: {clear:?}");
        assert!(clear[beyond - 1] > 0.0, "the last letter that stands in the room is still seen, faintly: {clear:?}");
    }

    #[test]
    fn a_room_that_has_little_keeps_its_first_letter_whole_and_no_room_is_no_letter() {
        let stands = stands(20);
        let clear = clearness(&stands, 140.0, 30.0);
        assert_eq!(clear[0], 1.0, "the fade does not take the whole of a small room: {clear:?}");
        assert_eq!(clearness(&stands, 140.0, 0.0), vec![0.0; 20], "no room is no letter");
    }

    #[test]
    fn letters_that_are_alike_are_one_stretch_and_the_stretches_hold_every_byte() {
        let lens = [1, 1, 2, 1, 3, 1];
        let stretches = stretches(&lens, &[1.0, 1.0, 1.0, 0.5, 0.5, 0.0]);
        assert_eq!(stretches, vec![(4, 1.0), (4, 0.5), (1, 0.0)]);
        assert_eq!(stretches.iter().map(|(len, _)| len).sum::<usize>(), lens.iter().sum::<usize>());
    }
}
