//! The sheet as a way to find a colour in the window: while it is open, a press on a part of the window under it is not a press on that part (the sheet takes it, and nothing
//! under it is activated), it picks the colour of the look that the part is drawn with, in the sheet's own picker, and the parts that are drawn with the same colour are outlined.
//!
//! What a part is drawn with is what the part said when it was painted (`window_spots`), never what a pixel looks like. A part that is kept, a warning, a question that asks for
//! permission, a failure, is answered as kept wherever it lies over something else, and says that it keeps its colours; a colour that the program of a Terminal chose for itself is
//! told as such. The rules of what answers at a point, and of which parts share a colour, are `theme::custom::spots`; this is where the pointer reaches them and where they are drawn.

use super::*;
use crate::theme::custom::spots::{self, Owner, Spot};
use crate::window_spots::{self, Seen as Part};
use gpui_kit::{BorderStyle, Bounds, Hsla, MouseMoveEvent, canvas, point, quad, size, transparent_black};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What the pointer is over in the window under the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Over {
    /// What is drawn there: none where the colour is one that a program chose for itself.
    pub owner: Option<Owner>,
    /// Where, in points of the window: the part, or the cell of the Terminal that answers.
    pub area: [f32; 4],
}

/// The parts of the window that the last frame painted, and the number of the window that painted them. The sheet fills it as it paints, and a press reads it.
#[derive(Clone, Default)]
pub(super) struct Parts {
    seen: Rc<RefCell<Vec<Part>>>,
    window: Rc<Cell<u64>>,
}

impl Parts {
    /// What answers at a point of the window: the part that does, and for a part with more colours than one (a Terminal's pane) the one that is drawn at the point.
    fn answer_at(&self, x: f32, y: f32, cx: &gpui_kit::App) -> Option<Over> {
        let seen = self.seen.borrow();
        let all: Vec<Spot> = seen.iter().map(|part| part.spot).collect();
        let spot = spots::at(&all, self.window.get(), x, y)?;
        let finder = seen.iter().find(|part| part.spot == spot).and_then(|part| part.finder.clone());
        if let Some(found) = finder.and_then(|finder| finder(x, y, cx)) {
            return Some(Over { owner: found.owner, area: [found.x, found.y, found.w, found.h] });
        }
        Some(Over { owner: Some(spot.owner), area: [spot.x, spot.y, spot.w, spot.h] })
    }

    /// The parts of the window that are drawn with this colour.
    fn sharing(&self, slot: Slot) -> Vec<Spot> {
        let all: Vec<Spot> = self.seen.borrow().iter().map(|part| part.spot).collect();
        spots::sharing(&all, self.window.get(), slot)
    }
}

/// The colour whose parts are outlined: the one that the pointer is over where it is over one of the look's, else the one that was picked last.
fn outlined(over: Option<Over>, picked: Option<Slot>) -> Option<Slot> {
    match over {
        Some(Over { owner: Some(Owner::Colour(slot)), .. }) => Some(slot),
        _ => picked,
    }
}

/// What the sheet says when a press found a part that no colour of the look is the colour of.
const KEPT: &str = tr_const!("Warnings, permission questions and changes keep their own colors.");
const PROGRAMS: &str = tr_const!("A program chose this color, not the scheme.");

impl ThemeEditorView {
    /// The pointer moved over the window beside the card: what it is over is outlined.
    pub(super) fn point_at(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let over = self.parts.answer_at(f32::from(event.position.x), f32::from(event.position.y), cx);
        if over != self.over {
            self.over = over;
            cx.notify();
        }
    }

    /// The pointer is over the card: nothing in the window is pointed at.
    pub(super) fn point_at_the_card(&mut self, cx: &mut Context<Self>) {
        if self.over.take().is_some() {
            cx.notify();
        }
    }

    /// A press on the window beside the card. The sheet takes it: what is under it is not pressed. A colour of the look is picked, where it is the colour that answers; where it is
    /// a colour that is kept, or one that a program chose, the line over the buttons says so.
    pub(super) fn press_window(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let over = self.parts.answer_at(f32::from(event.position.x), f32::from(event.position.y), cx);
        self.over = over;
        self.found = None;
        match over.map(|over| over.owner) {
            Some(Some(Owner::Colour(slot))) => {
                self.pick_only(slot, window, cx);
                let focus = self.field_of(slot).read(cx).focus.clone();
                window.focus(&focus, cx);
                self.show_row_of(slot);
            }
            Some(Some(Owner::Kept)) => self.found = Some(KEPT),
            Some(None) => self.found = Some(PROGRAMS),
            None => {}
        }
        cx.notify();
    }

    /// The row of this colour is brought into view in the card: a colour of the terminal is under the rows of the wells.
    fn show_row_of(&self, slot: Slot) {
        let before = 1 + usize::from(!self.review_lines.is_empty()) + 1;
        let at = match slot {
            Slot::Well(well) => before + Well::ALL.iter().position(|each| *each == well).unwrap_or(0),
            Slot::Ansi(_) => before + Well::ALL.len(),
        };
        self.scroll.scroll_to_item(at);
    }

    /// What a script reads of the window under the sheet: what the pointer was over last, and how many parts are outlined with it.
    pub(super) fn describe_window(&self) -> String {
        let over = match self.over {
            None => "nothing".to_string(),
            Some(Over { owner: Some(Owner::Colour(slot)), .. }) => slot.word().to_string(),
            Some(Over { owner: Some(Owner::Kept), .. }) => "kept".to_string(),
            Some(Over { owner: None, .. }) => "program".to_string(),
        };
        let mut out = format!("  window: over {over}\n");
        if let Some(slot) = outlined(self.over, self.picked) {
            out.push_str(&format!("  window: {} parts drawn with {}\n", self.parts.sharing(slot).len(), slot.word()));
        }
        if let Some(found) = self.found {
            out.push_str(&format!("  window says: {}\n", tr!(found)));
        }
        out
    }

    /// What the footer line says of the last press on the window, in the words of the window.
    pub(super) fn found_words(&self) -> Option<SharedString> {
        self.found.map(|found| SharedString::from(tr!(found)))
    }

    /// The layer that reads the parts of the window as the frame is painted and outlines what is pointed at. It stands over the window and under the card, and takes no room.
    pub(super) fn outlines(&self) -> AnyElement {
        let parts = self.parts.clone();
        let (over, picked, theme) = (self.over, self.picked, self.theme);
        canvas(
            move |_, window, _| {
                let id = window.window_handle().window_id().as_u64();
                // What the window painted a moment ago is the frame that is on the screen. Parts that other windows painted in between are theirs, and are not taken for this one's.
                let seen = window_spots::take();
                if seen.iter().any(|part| part.spot.window == id) {
                    *parts.seen.borrow_mut() = seen;
                }
                parts.window.set(id);
                parts
            },
            move |_, parts, window, _| {
                let at = |[x, y, w, h]: [f32; 4]| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
                let ring = |area: [f32; 4], width: f32, colour: Hsla, window: &mut Window| {
                    window.paint_quad(quad(at(area), px(3.0), transparent_black(), width, colour, BorderStyle::Solid));
                };
                let soft = Hsla { a: theme.focus.a * 0.6, ..theme.focus };
                if let Some(slot) = outlined(over, picked) {
                    for spot in parts.sharing(slot) {
                        ring([spot.x, spot.y, spot.w, spot.h], 1.5, soft, window);
                    }
                }
                if let Some(over) = over {
                    ring(over.area, 2.0, theme.focus, window);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_that_is_outlined_is_the_one_pointed_at_or_else_the_one_picked() {
        let accent = Slot::Well(Well::Accent);
        let red = Slot::Ansi(1);
        let at = |owner| Some(Over { owner, area: [0.0; 4] });
        assert_eq!(outlined(at(Some(Owner::Colour(accent))), Some(red)), Some(accent));
        assert_eq!(outlined(at(Some(Owner::Kept)), Some(red)), Some(red), "a part that is kept is no colour to outline: the picked one stays");
        assert_eq!(outlined(at(None), Some(red)), Some(red));
        assert_eq!(outlined(None, Some(red)), Some(red));
        assert_eq!(outlined(None, None), None);
    }
}
