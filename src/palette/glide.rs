//! How the list of the one search changes height as its results change. It used to jump at every key; it glides from the height it had to the height it is asked for, in the time
//! and on the curve of Rex's panel (`design::motion::PANEL_RESIZE`). Only the height moves: the card is as wide as its longest title whatever is typed, and its top stays where it is,
//! so the foot goes down and up with the end of the list. Where motion is not wanted (`widgets::moves`), and in a scripted run, the list has the height it is asked for at once.

use crate::design::motion::PANEL_RESIZE;
use crate::scale::px;
use gpui_kit::{AnyElement, Div, Stateful, Styled};
use std::cell::Cell;
use std::rc::Rc;

/// A height asked for again that is no further than this from the one asked for before is the same height: the sums of the rows are in halves of a point.
const SAME: f32 = 0.5;

/// A glide of one height to another: where it begins and where it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    from: f32,
    to: f32,
}

impl Way {
    /// The height when `done` of the time is gone: on the curve of the panel, from `from` to `to`.
    fn at(self, done: f32) -> f32 {
        self.from + (self.to - self.from) * PANEL_RESIZE.curve.at(done)
    }
}

/// The height of the list, and the glide it is on.
pub(super) struct Glide {
    way: Way,
    /// How many times a new height was asked for: each glide is its own, so that it starts anew from where the list is when it is asked.
    turn: usize,
    /// The height that the list was laid out at last (the step of the glide writes it), which a glide that is asked for before the one before is over begins from.
    shown: Rc<Cell<f32>>,
    /// The window the height was asked in, and whether there was a list: a height asked for in another window, or after a time with no list (the words of an empty search
    /// stood in its place), is taken at once, as a card that has just come is.
    view: (f32, f32),
    listed: bool,
}

impl Glide {
    pub(super) fn new() -> Glide {
        Glide { way: Way { from: 0.0, to: 0.0 }, turn: 0, shown: Rc::new(Cell::new(0.0)), view: (0.0, 0.0), listed: false }
    }

    /// The list is asked to be `height` tall in a window of size `view`. `listed` is whether there is a list at all.
    pub(super) fn ask(&mut self, height: f32, listed: bool, view: (f32, f32)) {
        let at_once = !listed || !self.listed || self.view != view;
        self.listed = listed;
        self.view = view;
        if at_once {
            self.way = Way { from: height, to: height };
            self.shown.set(height);
        } else if (self.way.to - height).abs() > SAME {
            self.way = Way { from: self.shown.get(), to: height };
            self.turn += 1;
        }
    }

    /// The list, which has the height it is asked for, taken there on the way that was asked for last. A step writes where it stands, for the next one to begin from.
    pub(super) fn of(&self, list: Stateful<Div>) -> AnyElement {
        let (way, shown) = (self.way, self.shown.clone());
        crate::widgets::eased(crate::widgets::moves(), list, ("palette-list-size", self.turn), PANEL_RESIZE.time, move |list, done| {
            let height = way.at(done);
            shown.set(height);
            list.h(px(height))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: (f32, f32) = (1000.0, 800.0);

    #[test]
    fn the_first_height_is_there_at_once_and_a_new_one_is_glided_to_from_where_the_list_stands() {
        let mut glide = Glide::new();
        glide.ask(300.0, true, VIEW);
        assert_eq!((glide.way.at(0.0), glide.way.at(1.0)), (300.0, 300.0), "the first height is there at once");
        let turn = glide.turn;
        glide.ask(300.5, true, VIEW);
        assert_eq!(glide.turn, turn, "the same height asked for again is not a new glide");
        glide.ask(180.0, true, VIEW);
        assert_eq!(glide.turn, turn + 1);
        assert_eq!((glide.way.at(0.0), glide.way.at(1.0)), (300.0, 180.0), "from where the list stood to where it is asked to stand");
        // It was drawn part of the way when it was asked again: the glide that follows begins there, and not where the one before began or ended.
        glide.shown.set(240.0);
        glide.ask(400.0, true, VIEW);
        assert_eq!((glide.way.at(0.0), glide.way.at(1.0)), (240.0, 400.0));
    }

    #[test]
    fn a_glide_goes_one_way_between_its_ends_whichever_way_it_goes() {
        for (from, to) in [(300.0_f32, 180.0_f32), (180.0, 300.0)] {
            let way = Way { from, to };
            let heights: Vec<f32> = (0..=20).map(|step| way.at(step as f32 / 20.0)).collect();
            let (low, high) = (from.min(to), from.max(to));
            assert!(heights.iter().all(|height| (low..=high).contains(height)), "{heights:?}");
            assert!(heights.windows(2).all(|pair| (pair[1] - pair[0]) * (to - from) >= 0.0), "{heights:?}");
        }
    }

    #[test]
    fn a_height_asked_for_where_there_was_no_list_or_in_another_window_is_taken_at_once() {
        let mut glide = Glide::new();
        glide.ask(300.0, true, VIEW);
        // The words of an empty search stood where the list was.
        glide.ask(0.0, false, VIEW);
        glide.ask(200.0, true, VIEW);
        assert_eq!((glide.way.at(0.0), glide.way.at(1.0)), (200.0, 200.0), "a list that comes after none begins as tall as it is asked");
        // The window was resized while it was open.
        glide.ask(260.0, true, (1200.0, 900.0));
        assert_eq!((glide.way.at(0.0), glide.way.at(1.0)), (260.0, 260.0), "a window that is being resized is followed, not glided after");
    }
}
