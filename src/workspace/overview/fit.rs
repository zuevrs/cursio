//! What is drawn of a line of words when the room it has is less than it needs. The owner's rule since r42 is that a word a person has to
//! read is never drawn cut and left at that: a line is said whole; or, where it is the second line of a lane, it is its own beginning to
//! a whole word and an ellipsis, with the whole of it in the tooltip of the lane; or, where it is the head's hint, it is another form that
//! is a whole sentence too, and when no form fits nothing is drawn (a hint is not worth a cut). The rest of the Timeline and of the head
//! only draws what is decided here.
//!
//! The functions are arithmetic on widths that the caller measures (`width`), so that the rule is tested with a width of its own making;
//! `Forms` is the one element, for what has to be decided by the room that the layout gives and not by a number that is known
//! beforehand.

use super::*;
use gpui_kit::{
    App, Bounds, Element, ElementId, FontWeight, GlobalElementId, InspectorElementId, LayoutId, Pixels, ShapedLine, Style, TextAlign, point, relative, size,
};

/// What a width may be over the room by and still be said to fit: the half point that a layout rounds a box to.
const SLACK: f32 = 0.5;

/// How wide `text` is when it is set on one line in the window's font at this size (in design points) and weight, in the real points that
/// it is drawn at. The room that a line has is worked out in real points as well (`scale::lens` of each length that makes it), so that
/// nothing is converted, and rounded to the half point, twice.
pub(super) fn width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width)
}

/// `line` cut to a room of `room` points, where `width` measures a string as it is set. It is `None` when the line fits as it is. Else it is
/// the line's own beginning, to the last whole word that leaves room for the ellipsis ("Drop the legacy…", not "Drop the legacy t…"), or,
/// when not even the first word does, to as many letters as do: a line is cut at its tail and never at its head or in the middle, so that
/// what is seen is what the line begins with. Nothing that is returned is wider than the room, but for the ellipsis alone.
pub(super) fn tail(line: &str, room: f32, width: impl Fn(&str) -> f32) -> Option<String> {
    if width(line) <= room + SLACK {
        return None;
    }
    let fits = |kept: &str| {
        let cut = format!("{}\u{2026}", kept.trim_end());
        (width(&cut) <= room + SLACK).then_some(cut)
    };
    // The ends of the words, from the last: each is a place to cut at that leaves a whole word before the ellipsis.
    let mut ends: Vec<usize> = line.char_indices().filter(|(at, ch)| *at > 0 && ch.is_whitespace()).map(|(at, _)| at).collect();
    ends.reverse();
    if let Some(cut) = ends.into_iter().find_map(|end| fits(&line[..end])) {
        return Some(cut);
    }
    let letters: Vec<usize> = line.char_indices().map(|(at, _)| at).filter(|at| *at > 0).collect();
    if let Some(cut) = letters.into_iter().rev().find_map(|end| fits(&line[..end])) {
        return Some(cut);
    }
    Some("\u{2026}".to_string())
}

/// Which of `forms` (each a whole sentence, the longest first) is the first to fit a room of `room` points, if any does: the long form
/// when the room has it, then each shorter one, and none when not even the shortest fits, which is no form to be drawn.
pub(super) fn first_that_fits(forms: &[String], room: f32, width: impl Fn(&str) -> f32) -> Option<usize> {
    forms.iter().position(|form| width(form) <= room + SLACK)
}

/// How high a line of this size (in design points) is in the window's text style: the height that the layout gives a text of it.
fn line_height(window: &Window, size: f32) -> Pixels {
    let mut style = window.text_style();
    style.font_size = px(size).into();
    style.line_height_in_pixels(window.rem_size())
}

/// A sentence in the forms that it can be said in, drawn as the first of them that fits the room that the layout gave it: the longest
/// when it has the room, a shorter one that is a whole sentence too when it has less, and nothing when it has not room for the least. It
/// takes the rest of the row, and its words stand at the left of it. It is for the lines that are decided by the room that is left, and the
/// room is known only to the layout (the head's hint has a button and a switch of its own width at its two sides); it is measured in the
/// frame that draws it, so that nothing is a frame late and nothing is guessed. Which form was drawn (none, for no room) is put in `shown`
/// each time, for `describe`.
pub(super) struct Forms {
    forms: Vec<SharedString>,
    size: f32,
    weight: FontWeight,
    colour: Hsla,
    shown: Rc<Cell<Option<usize>>>,
}

impl Forms {
    pub(super) fn new(forms: &[String], size: f32, weight: FontWeight, colour: Hsla, shown: Rc<Cell<Option<usize>>>) -> Self {
        Forms { forms: forms.iter().map(|form| SharedString::from(form.clone())).collect(), size, weight, colour, shown }
    }

    /// The form as a line of text, shaped as it is drawn.
    fn shaped(&self, form: &SharedString, window: &Window) -> ShapedLine {
        let mut style = window.text_style();
        style.font_weight = self.weight;
        let mut run = style.to_run(form.len());
        run.color = self.colour;
        window.text_system().shape_line(form.clone(), px(self.size), &[run], None)
    }
}

impl IntoElement for Forms {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Forms {
    type RequestLayoutState = ();
    /// The form that fits the room, shaped, or none.
    type PrepaintState = Option<ShapedLine>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, _: &mut App) -> (LayoutId, ()) {
        // All the room that is left in the row, and as high as a line of its size: how much of it is words is for `prepaint`, which is told
        // how wide it is.
        let height = line_height(window, self.size);
        let mut style = Style::default();
        style.flex_grow = 1.0;
        style.flex_shrink = 1.0;
        style.flex_basis = relative(0.0).into();
        style.min_size.width = relative(0.0).into();
        let layout = window.request_measured_layout(style, move |known, _, _, _| size(known.width.unwrap_or_default(), known.height.unwrap_or(height)));
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, _: &mut App) -> Option<ShapedLine> {
        let room = f32::from(bounds.size.width);
        for (at, form) in self.forms.iter().enumerate() {
            let line = self.shaped(form, window);
            if f32::from(line.width) <= room + SLACK {
                self.shown.set(Some(at));
                return Some(line);
            }
        }
        self.shown.set(None);
        None
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        line: &mut Option<ShapedLine>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(line) = line {
            let height = line_height(window, self.size);
            let origin = point(bounds.origin.x, bounds.origin.y + (bounds.size.height - height) / 2.0);
            let _ = line.paint(origin, height, TextAlign::Left, None, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seven points a letter: what a face of this size would be, and a width that is the same on every machine.
    fn seven(text: &str) -> f32 {
        7.0 * text.chars().count() as f32
    }

    #[test]
    fn a_line_that_fits_the_room_is_said_as_it_is() {
        assert_eq!(tail("Cursor Agent", 84.0, seven), None, "twelve letters are 84 points");
        assert_eq!(tail("Cursor Agent", 83.6, seven), None, "the half point that a layout rounds a box to is not a cut");
        assert_eq!(tail("", 10.0, seven), None);
    }

    #[test]
    fn a_line_that_does_not_fit_is_cut_at_the_last_whole_word_that_leaves_room_for_the_ellipsis() {
        let line = "Drop the legacy table?";
        assert_eq!(tail(line, 150.0, seven).as_deref(), Some("Drop the legacy\u{2026}"), "'Drop the legacy' and the dots are 16 letters, 112 points");
        assert_eq!(tail(line, 111.0, seven).as_deref(), Some("Drop the\u{2026}"), "a point less and the last word goes, whole");
        assert_eq!(tail(line, 62.0, seven).as_deref(), Some("Drop\u{2026}"));
        // Never a half of a word where a whole one is the way to say less: "Cursor", not "Cursor A".
        assert_eq!(tail("Cursor Agent", 70.0, seven).as_deref(), Some("Cursor\u{2026}"));
    }

    #[test]
    fn a_first_word_that_does_not_fit_is_cut_to_the_letters_that_do_and_never_leaves_a_blank_before_the_ellipsis() {
        assert_eq!(tail("Researcher", 50.0, seven).as_deref(), Some("Resear\u{2026}"), "six letters and the dots are seven, 49 points");
        assert_eq!(tail("OpenCode CLI", 42.0, seven).as_deref(), Some("OpenC\u{2026}"), "the first word is 63 points with its dots, more than the room");
        // A blank that the cut leaves at the end is not kept: "Cursor …" is a cut that says nothing more than "Cursor…".
        assert_eq!(tail("ab  cd", 21.0, seven).as_deref(), Some("ab\u{2026}"));
        // Nothing fits but the ellipsis: that much is said.
        assert_eq!(tail("Researcher", 3.0, seven).as_deref(), Some("\u{2026}"));
    }

    #[test]
    fn what_is_cut_is_never_wider_than_the_room_and_is_the_beginning_of_the_line() {
        let line = "Trace session restore edge cases in the resume flow";
        for tenths in 70..=seven(line) as u32 * 10 {
            let room = tenths as f32 / 10.0;
            match tail(line, room, seven) {
                None => assert!(seven(line) <= room + SLACK, "the whole line fits {room}"),
                Some(cut) => {
                    assert!(seven(&cut) <= room + SLACK, "{cut:?} is {} points in a room of {room}", seven(&cut));
                    let kept = cut.strip_suffix('\u{2026}').expect("a cut ends with the ellipsis");
                    assert!(line.starts_with(kept) && !kept.ends_with(' '), "{cut:?} is the line's own beginning");
                    assert!(seven(line) > room + SLACK, "a line that fits is not cut ({room})");
                }
            }
        }
    }

    #[test]
    fn the_form_that_is_drawn_is_the_first_of_them_that_fits_and_none_when_none_does() {
        let forms: Vec<String> = ["Nothing waits for you", "Nothing needs you"].iter().map(|form| form.to_string()).collect();
        assert_eq!(first_that_fits(&forms, 148.0, seven), Some(0), "the long form has 21 letters, 147 points");
        assert_eq!(first_that_fits(&forms, 146.0, seven), Some(1), "the short one, 17 letters and 119 points, when the long one has not the room");
        assert_eq!(first_that_fits(&forms, 119.0, seven), Some(1));
        assert_eq!(first_that_fits(&forms, 118.0, seven), None, "no form that fits is nothing drawn, not a form that is cut");
        assert_eq!(first_that_fits(&[], 500.0, seven), None);
    }
}
