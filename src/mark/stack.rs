//! The stack of cards that stands for the panes of a tab (`build147`, t3: ONE component for the strip, the pinned chip, the vertical list and the corner of
//! an overview card, as Rex Beta and MonoCode draw it). The tab's front card is the pane that has the keyboard; the cards behind it are the other panes, each
//! one `peek` further to the right and `SHRINK` smaller on each axis, whole and opaque, with a rim of their own and a ground a shade deeper (`stack_card::DEEPER`).
//! A tab of more panes than the count (`count`, `tab_icon_count`, b3483: three until the file says another number, up to five) draws that many cards and a quiet `+N` for the rest
//! (`more_words`); a place that has not the room for so many (the list at the side has room for three, `Shape::room`) draws what it has room for and says `+N` for the rest.
//!
//! This file is the GEOMETRY of a stack and the box that holds it. What a card is made of is `widgets::stack_card`; how one card is drawn is
//! `widgets::tile_card`; what a press on a card does is the caller's (the strip's front card and its slivers, `workspace/bar.rs`; the list and the overview
//! only show the pile). A place that stands for ONE pane (a pane's head, a Park card, the process card) is no stack and draws a card by `widgets::brand_tile_in`.

use crate::scale::px;
use crate::widgets::{self, Place};
use gpui_kit::{Div, Styled, div};

/// How many cards are drawn for a tab until the file says otherwise (`tab_icon_count`): Rex and MonoCode both draw three, and the stack has always had three. It is also
/// all that a row of the list at the side has room for.
pub const MOST: usize = 3;

/// The most cards that any place has room for (b3483; Rex Beta's strip shows up to five pane icons): what the strip, the pinned chip and the overview's corner can hold, and the
/// largest number that `tab_icon_count` says.
pub const WIDEST: usize = 5;
const _: () = assert!(WIDEST as i32 == crate::config::TabIconCount::MOST, "the widest stack is the most that `tab_icon_count` says");
const _: () = assert!(MOST as i32 == 3 && MOST <= WIDEST, "the stack that every tab has always had is three, and it fits where five do");

/// How much smaller each card behind is, on each axis: Rex's heights fall about 2 and then 1, MonoCode's by 2 each; the card shrinks about its middle.
pub const SHRINK: f32 = 2.0;

/// How a stack is shaped in one place: the front card's width and height, how far each card behind peeks out to the right of the one before it, and the most cards the place has room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub w: f32,
    pub h: f32,
    pub peek: f32,
    /// The most cards this place can hold, whatever `count` says (b3483): along the top a card is `peek` more, and five fit; in the list the mark's column holds three.
    pub room: usize,
}

/// The strip and the pinned chip: a card a touch wider than tall (24 x 20, MonoCode's own; Rex's is 1.3), and a peek of 5 (Rex's right edges stand 5 and 6 apart; MonoCode's is 4). Three
/// cards are 34 wide. It stands in the capsule of a tab, which is why it is the one holder that is not a rounded square (`corner_of`).
pub const STRIP: Shape = Shape { w: 24.0, h: 20.0, peek: 5.0, room: WIDEST };

/// The mark of a card on the Board: the holder is a SQUARE of 24, the one the Settings list and the rest of the window give a mark of that size (corner `Form::of_side`), and its cards behind
/// peek 5 as the strip's do. It was the strip's 24 x 20, which a card that stands in no capsule drew as an oval beside every other place's rounded square.
pub const BOARD: Shape = Shape { w: 24.0, h: 24.0, peek: 5.0, room: WIDEST };

/// The vertical list: the row's mark column is 20 wide and the title stands 37 from the row's edge whatever the mark is (the one row of the list, `workspace::card::calm::row_boxes`: the mark 10 in,
/// the title 7 after it), so the front card is 20 x 20 and the pile peeks 2: 10 + 20 + 2 x 2 = 34, three points before the title, and no row grows or moves its text for a stack. It peeked 3 and stood
/// one point before the title when the gap after the mark was made the one that tabs and sessions share (and 4, two points before it, when the title stood at 42: the last card touched the title's first
/// letter, b991 at 3 and 5 agents); the room is taken from the peek and not from the row's gap, so that no other row's mark or title moves.
pub const LIST: Shape = Shape { w: 20.0, h: 20.0, peek: 2.0, room: MOST };

/// How many cards a tab shows at the most, as `tab_icon_count` says it (b3483): kept as `mark::set_shell_icons` is, so that the strip, the list, the pinned chip and the overview's corner follow it without
/// being handed it, and a test has one for each thread. Three until the window says otherwise.
#[cfg(not(test))]
static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(MOST);

#[cfg(test)]
std::thread_local! {
    static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(MOST) };
}

/// The window says what the file says, when it starts and whenever the file changes: a number from one to `WIDEST`, and the nearest end of them for another.
pub fn set_count(cards: usize) {
    let cards = cards.clamp(1, WIDEST);
    #[cfg(not(test))]
    COUNT.store(cards, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    COUNT.with(|slot| slot.set(cards));
}

/// How many cards a tab shows at the most, before the room of a place is asked.
pub fn count() -> usize {
    #[cfg(not(test))]
    let cards = COUNT.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let cards = COUNT.with(std::cell::Cell::get);
    cards.clamp(1, WIDEST)
}

/// How many cards a place of this `shape` holds at the most: what the person chose, and no more than the place has room for.
fn room(shape: Shape) -> usize {
    count().min(shape.room)
}

/// How many cards are drawn for a tab of `panes` panes in a place of this `shape`.
pub fn shown(shape: Shape, panes: usize) -> usize {
    panes.min(room(shape))
}

/// How many cards stand behind the front one.
pub fn behind(shape: Shape, panes: usize) -> usize {
    shown(shape, panes).saturating_sub(1)
}

/// How many panes the cards do not stand for: what the quiet `+N` says.
pub fn more(shape: Shape, panes: usize) -> usize {
    panes.saturating_sub(room(shape))
}

/// What a tab says after its stack when it has more panes than cards: `+N` for N panes more than the place holds, nothing otherwise.
pub fn more_words(shape: Shape, panes: usize) -> Option<String> {
    (more(shape, panes) > 0).then(|| format!("+{}", more(shape, panes)))
}

/// How wide the box of a stack of `panes` panes is: the front card and the peek of each card behind. A tab of no panes has no box.
pub fn width(shape: Shape, panes: usize) -> f32 {
    if panes == 0 { 0.0 } else { shape.w + shape.peek * behind(shape, panes) as f32 }
}

/// One card of a stack: how many cards are in front of it (`depth`, 0 is the front), where its box stands in the stack's box, and the `Place` that
/// `widgets::tile_card` draws it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub depth: usize,
    pub x: f32,
    pub y: f32,
    pub place: Place,
}

impl Slot {
    /// The part of a card behind that is not covered by the card in front of it, as (left, top, width, height) in the stack's box: the strip of `peek`
    /// that a person can press to bring that pane to the front. The front card has no such part, it is seen whole.
    pub fn sliver(self, shape: Shape) -> Option<(f32, f32, f32, f32)> {
        (self.depth > 0).then_some((shape.w + shape.peek * (self.depth as f32 - 1.0), self.y, shape.peek, self.place.h))
    }
}

/// The corner of the front card of a stack of this shape: the mark's. The stack of the strip stands in the capsule of a tab (its chip, with the stack in the middle of it), so there the corner
/// runs concentric with the end of that capsule (`Form::within_capsule`) and the card is not a rounded square in a capsule; every other stack (the list's, the Board's) stands in a row or a card
/// and has the corner that a mark of its side has everywhere else (`Form::of_side`).
fn corner_of(shape: Shape) -> crate::design::Corner {
    if shape == STRIP {
        let chip = crate::design::top_row().strip.capsule;
        crate::design::Form::Mark.within_capsule(chip, (chip - shape.h) / 2.0)
    } else {
        crate::design::Form::of_side(shape.h).corner()
    }
}

/// The cards of a stack of `panes` panes in the order they are painted: the one farthest behind first, the front one last (so that it lies over the rest).
pub fn slots(shape: Shape, panes: usize) -> Vec<Slot> {
    // Every card of a stack has the corner of the mark that its front card is: the ones behind are smaller by `SHRINK`, not another shape; where that corner is more than half of a smaller card's
    // height the card is a capsule of its own height (`Corner::on`).
    let corner = corner_of(shape);
    (0..shown(shape, panes))
        .rev()
        .map(|depth| {
            let k = depth as f32;
            let (w, h) = (shape.w - SHRINK * k, shape.h - SHRINK * k);
            // The right edge of a card is `peek` past the one in front of it, so its left edge is that less its own width; its middle is the stack's.
            let x = shape.w + shape.peek * k - w;
            let y = (shape.h - h) / 2.0;
            Slot { depth, x, y, place: Place { w, h, corner: corner.on(h.min(w)), depth, lifted: depth == 0, in_stack: true } }
        })
        .collect()
}

/// The place of the card in front of a stack of any size: the one a lone pane's mark has where the strip has a stack (the head of the vertical list, the
/// picture of a tab that is going). It is the front card of a stack, so it has the rim of one (m1).
pub fn front(shape: Shape) -> Place {
    Place { w: shape.w, h: shape.h, corner: corner_of(shape).on(shape.h.min(shape.w)), depth: 0, lifted: true, in_stack: true }
}

/// A card behind where nothing is known of its pane but that it is there (the vertical list counts programs and keeps no faces): a card with no picture and the
/// quiet plate of the look, flat, with the rim and the shade for its depth that every card of a stack has (m1, `stack_card::flat_card`).
pub fn blank(place: Place, theme: crate::theme::Theme) -> Div {
    widgets::tile_card(place, blank_paint(place.depth, theme), widgets::Face::Initials(String::new()), None)
}

/// What `blank` is painted in, for the card with `depth` cards in front of it.
pub fn blank_paint(depth: usize, theme: crate::theme::Theme) -> widgets::Painted {
    widgets::stack_card::flat_card(widgets::Painted::muted(theme), depth, theme)
}

/// The box that holds a stack: `width` by the front card's height, its cards laid in it where `slots` says. A card is made by `card` from its slot.
pub fn stack(shape: Shape, panes: usize, mut card: impl FnMut(Slot) -> gpui_kit::AnyElement) -> Div {
    use gpui_kit::ParentElement;
    div()
        .relative()
        .flex_none()
        .w(px(width(shape, panes)))
        .h(px(shape.h))
        .children(slots(shape, panes).into_iter().map(|slot| div().absolute().left(px(slot.x)).top(px(slot.y)).child(card(slot))))
}
