//! How tall the card of a side is once it has rows (fix113 p6, a loose end of `build48_side_thread`): as tall as its rows and its head and field need, up to
//! the room that `layout::place` gives it. A list that draws only the rows in view cannot say how tall its rows come to, so the card used to be given all
//! of that room as soon as there was a question, and a line of answer left the half of the pane empty under it.
//!
//! Now every row that is drawn tells its height (`Fit::measured` puts a canvas over it), the list tells how tall it is (`Fit::viewport`), and the card
//! reads what the last paint saw (`wanted`): what is not the list (head, field, the note, the edge) is the card's height less the list's, and the list
//! needs its padding and the sum of its rows. The list draws the rows in view and 400 points more, so a short answer is drawn whole and is measured whole;
//! when a row was not drawn the answer is longer than the room, and the card takes the room. It is always one frame behind its rows, and it asks for one
//! more frame only when what it saw moved (`Fit::wake`), so a card that has settled draws nothing of its own.

use super::*;
use crate::scale;
use gpui_kit::canvas;
use std::cell::{Cell, RefCell, RefMut};
use std::rc::Rc;

/// The least that a card with rows is high: its head, a row and its field, so that the field is in reach whatever the rows come to (a pane too low for
/// it gives the card the room it has, which is less).
pub(in crate::chat_ui) const LEAST: f32 = 180.0;
/// A little over what the rows come to, so that a height that falls between two pixels never leaves the list a hair short, which would scroll it.
const SLACK: f32 = 2.0;
/// Two heights that differ by no more than this are one: only the rounding of a frame moved them.
const SAME: f32 = 0.5;

/// What one paint of the card saw of its list.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::chat_ui) struct Sight {
    /// The number of the render of the card that was painted (the first is 1; 0 is a card that was never painted).
    pub(in crate::chat_ui) epoch: u64,
    /// How many rows the list had.
    pub(in crate::chat_ui) count: usize,
    /// How tall each row that was drawn is, by its place in the list; none for a row the list did not draw (it draws what is in view and more).
    pub(in crate::chat_ui) rows: Vec<Option<f32>>,
    /// How much of the card's height is not the list's: the head, what stands between, the field and the edge. None while the list had no height.
    pub(in crate::chat_ui) chrome: Option<f32>,
}

/// The height the card is asked to be: what its rows come to when every one of them was drawn, `before` (what it asked the time before, if it did)
/// while nothing has been seen, and `max`, the room it has, when a row was not drawn. Never more than `max`, never less than `LEAST` where the room has it.
pub(in crate::chat_ui) fn wanted(sight: &Sight, before: Option<f32>, max: f32) -> f32 {
    let least = LEAST.min(max);
    let kept = before.unwrap_or(least).clamp(least, max);
    if sight.count == 0 {
        return kept;
    }
    let rows: Option<Vec<f32>> = (0..sight.count).map(|at| sight.rows.get(at).copied().flatten()).collect();
    match (rows, sight.chrome) {
        (Some(rows), Some(chrome)) => (chrome + S1 + S3 + rows.iter().sum::<f32>() + SLACK).clamp(least, max),
        (None, _) => max,
        (Some(_), None) => kept,
    }
}

/// What the card knows of the height of its list: written by the canvases that the paint runs, read by the next render.
pub(in crate::chat_ui) struct Fit {
    /// The number of the render of the card that is the latest, and how many rows its list has.
    epoch: Cell<u64>,
    count: Cell<usize>,
    /// How tall the latest render asked the card to be.
    asked: Cell<Option<f32>>,
    /// What the latest paint saw, and what the one before it saw (to know whether anything moved).
    sight: RefCell<Sight>,
    before: RefCell<Sight>,
    /// Asks the card for one more frame.
    wake: Box<dyn Fn(&mut gpui_kit::App)>,
}

impl Fit {
    pub(in crate::chat_ui) fn new(wake: impl Fn(&mut gpui_kit::App) + 'static) -> Rc<Self> {
        Rc::new(Fit {
            epoch: Cell::new(0),
            count: Cell::new(0),
            asked: Cell::new(None),
            sight: RefCell::new(Sight::default()),
            before: RefCell::new(Sight::default()),
            wake: Box::new(wake),
        })
    }

    /// A render of the card begins, and its list has `count` rows: what is painted from now on is of this render.
    pub(in crate::chat_ui) fn render(&self, count: usize) {
        self.epoch.set(self.epoch.get() + 1);
        self.count.set(count);
    }

    /// The card's place with the height that its rows come to, for a card that has rows: the card at the right of the pane or the sheet over its lower
    /// half, each as high as its rows and no higher than the room that `place` gave it.
    pub(in crate::chat_ui) fn place(&self, place: layout::Place) -> layout::Place {
        match place {
            layout::Place::Card { width, height: Some(max) } => layout::Place::Card { width, height: Some(self.height(max)) },
            layout::Place::Sheet { height } => layout::Place::Sheet { height: self.height(height) },
            card => card,
        }
    }

    fn height(&self, max: f32) -> f32 {
        let height = wanted(&self.sight.borrow(), self.asked.get(), max);
        self.asked.set(Some(height));
        height
    }

    /// The card has the height that the person's hand gave it, which is not what its rows come to: the card asks for exactly that, so that what the paint
    /// sees of the list (`viewport_seen`: the card less the list is the room that is not the list's) is measured against the card that is drawn.
    pub(in crate::chat_ui) fn given(&self, height: f32) -> f32 {
        self.asked.set(Some(height));
        height
    }

    /// The sight of the paint that is being made: the first thing a paint tells begins it, when its render has a number the last sight does not.
    fn painting(&self) -> RefMut<'_, Sight> {
        let mut sight = self.sight.borrow_mut();
        if sight.epoch != self.epoch.get() {
            *self.before.borrow_mut() = std::mem::take(&mut *sight);
            sight.epoch = self.epoch.get();
            sight.count = self.count.get();
        }
        sight
    }

    /// A row of the list, `at` its place, was drawn `height` points tall: whether that is not what the paint before saw of it.
    pub(in crate::chat_ui) fn row_seen(&self, at: usize, height: f32) -> bool {
        let mut sight = self.painting();
        if sight.rows.len() <= at {
            sight.rows.resize(at + 1, None);
        }
        sight.rows[at] = Some(height);
        drop(sight);
        self.before.borrow().rows.get(at).copied().flatten().is_none_or(|was| (was - height).abs() > SAME)
    }

    /// The list was drawn `height` points tall, in a card that was asked to be what the render asked: whether that is not what the paint before saw.
    pub(in crate::chat_ui) fn viewport_seen(&self, height: f32) -> bool {
        let Some(asked) = self.asked.get() else { return false };
        let chrome = (height >= 1.0).then_some(asked - height);
        self.painting().chrome = chrome;
        match (chrome, self.before.borrow().chrome) {
            (Some(now), Some(was)) => (now - was).abs() > SAME,
            (None, None) => false,
            _ => true,
        }
    }

    /// A row of the list with a canvas over it that tells how tall the row is. It takes no room and no mouse.
    pub(in crate::chat_ui) fn measured(self: &Rc<Self>, row: AnyElement, at: usize) -> AnyElement {
        let fit = self.clone();
        div()
            .relative()
            .w_full()
            .child(row)
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if fit.row_seen(at, scale::design(f32::from(bounds.size.height))) {
                            (fit.wake)(cx);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .into_any_element()
    }

    /// A canvas over the list that tells how tall the list is.
    pub(in crate::chat_ui) fn viewport(self: &Rc<Self>) -> impl IntoElement {
        let fit = self.clone();
        canvas(
            move |bounds, _, cx| {
                if fit.viewport_seen(scale::design(f32::from(bounds.size.height))) {
                    (fit.wake)(cx);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}
