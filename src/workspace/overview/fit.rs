//! What is drawn of a line of words when the room it has is less than it needs. The owner's rule since r42 is that a word a person has to
//! read is never drawn cut and left at that: a line is said whole; or, where it is the head's hint, it is another form that is a whole
//! sentence too, and when no form fits nothing is drawn (a hint is not worth a cut). The rest of the head only draws what is decided here.
//!
//! The decisions are arithmetic on widths that the caller measures, so that the rule is tested with a width of its own making;
//! `Forms` is the one element, for what has to be decided by the room that the layout gives and not by a number that is known beforehand.

use super::*;
use gpui_kit::{App, Bounds, Element, ElementId, FontWeight, GlobalElementId, InspectorElementId, LayoutId, Pixels, ShapedLine, Style, TextAlign, point, relative, size};
use std::cell::RefCell;

/// What a width may be over the room by and still be said to fit: the half point that a layout rounds a box to.
const SLACK: f32 = 0.5;

/// Which of the forms of a line is the first to fit a room of `room` points, by the width of each (the whole sentence first, then each
/// shorter one): the long form when the room has it, then each shorter one, and none when not even the shortest fits, which is no form to
/// be drawn. A form that is cut is never an answer: it is a sentence that is whole or it is nothing.
pub(super) fn first_that_fits(room: f32, widths: impl IntoIterator<Item = f32>) -> Option<usize> {
    widths.into_iter().position(|width| width <= room + SLACK)
}

/// What `Forms` drew in its last frame, for `describe` and so for a test and a script: nothing but the layout knows the room that a form
/// had, since the room is what is left of a row when its other parts have taken theirs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    /// The form that was drawn, as its place among the forms and its words; none when no form fitted and nothing was drawn.
    pub(super) form: Option<(usize, String)>,
    /// How wide the one that was drawn is (nothing is 0), how much room there was, and how wide each form is when it is set (the longest
    /// first), all in real points: what a test or a script needs to say that the form that was drawn is the first that fits.
    pub(super) width: f32,
    pub(super) room: f32,
    pub(super) widths: Vec<f32>,
}

impl Shown {
    /// `Nothing needs you | form 2 of 2 | width 98.3 in 114.0 | forms 130.1 98.3`, or `- | none of 2 | room 30.0 | forms 130.1 98.3`: the
    /// line that a script reads.
    pub(super) fn describe(&self) -> String {
        let forms: Vec<String> = self.widths.iter().map(|width| format!("{width:.1}")).collect();
        let forms = forms.join(" ");
        match &self.form {
            Some((at, words)) => format!("{words} | form {} of {} | width {:.1} in {:.1} | forms {forms}", at + 1, self.widths.len(), self.width, self.room),
            None => format!("- | none of {} | room {:.1} | forms {forms}", self.widths.len(), self.room),
        }
    }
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
/// frame that draws it, so that nothing is a frame late and nothing is guessed. What it drew is put in `shown` each time.
pub(super) struct Forms {
    forms: Vec<SharedString>,
    size: f32,
    weight: FontWeight,
    colour: Hsla,
    shown: Rc<RefCell<Shown>>,
}

impl Forms {
    pub(super) fn new(forms: &[String], size: f32, weight: FontWeight, colour: Hsla, shown: Rc<RefCell<Shown>>) -> Self {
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
        let mut style = Style { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: relative(0.0).into(), ..Style::default() };
        style.min_size.width = relative(0.0).into();
        let layout = window.request_measured_layout(style, move |known, _, _, _| size(known.width.unwrap_or_default(), known.height.unwrap_or(height)));
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, _: &mut App) -> Option<ShapedLine> {
        let room = f32::from(bounds.size.width);
        let mut lines: Vec<ShapedLine> = self.forms.iter().map(|form| self.shaped(form, window)).collect();
        let widths: Vec<f32> = lines.iter().map(|line| f32::from(line.width)).collect();
        let at = first_that_fits(room, widths.iter().copied());
        let width = at.map_or(0.0, |at| widths[at]);
        *self.shown.borrow_mut() = Shown { form: at.map(|at| (at, self.forms[at].to_string())), width, room, widths };
        at.map(|at| lines.swap_remove(at))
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
    fn the_form_that_is_drawn_is_the_first_of_them_that_fits_and_none_when_none_does() {
        let forms = ["Nothing waits for you", "Nothing needs you"];
        let drawn = |room: f32| first_that_fits(room, forms.iter().map(|form| seven(form)));
        assert_eq!(drawn(148.0), Some(0), "the long form has 21 letters, 147 points");
        assert_eq!(drawn(146.0), Some(1), "the short one, 17 letters and 119 points, when the long one has not the room");
        assert_eq!(drawn(119.0), Some(1));
        assert_eq!(drawn(118.0), None, "no form that fits is nothing drawn, not a form that is cut");
        assert_eq!(drawn(0.0), None);
        assert_eq!(drawn(-5.0), None, "a row with less than no room for it (the switch and the button took it all) draws nothing");
        assert_eq!(first_that_fits(500.0, []), None);
    }

    #[test]
    fn a_form_that_is_half_a_point_over_the_room_is_still_whole_and_one_that_is_more_is_not() {
        assert_eq!(first_that_fits(100.0, [100.4]), Some(0), "the half point that a layout rounds a box to is not a cut");
        assert_eq!(first_that_fits(100.0, [100.6, 90.0]), Some(1));
    }

    #[test]
    fn what_a_line_of_forms_drew_is_said_for_a_script_in_one_line() {
        let drawn = Shown { form: Some((1, "Nothing needs you".to_string())), width: 98.3, room: 114.0, widths: vec![130.1, 98.3] };
        assert_eq!(drawn.describe(), "Nothing needs you | form 2 of 2 | width 98.3 in 114.0 | forms 130.1 98.3");
        let none = Shown { form: None, width: 0.0, room: 30.0, widths: vec![130.1, 98.3] };
        assert_eq!(none.describe(), "- | none of 2 | room 30.0 | forms 130.1 98.3");
    }
}
