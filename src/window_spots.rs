//! The parts of the window that say what colour of the look they are drawn with, while the sheet that edits a look is open (`theme_editor_ui`).
//!
//! A part of the window puts `mark` among its children, as a control puts its name among them for a script (`probe`): the mark takes no room and paints nothing, and
//! says where the part stood as the frame was laid out. Nothing is recorded in a window that nobody edits: `mark` makes nothing until a sheet says it is open (`Watch`),
//! so that a frame costs what it always did. What was recorded is read by the sheet as it paints (`take`), after the window under it, and answered at a point
//! by `theme::custom::spots`.
//!
//! A part that holds many colours of its own (a pane of the terminal, whose every cell has one) leaves a `Finder` with its mark, which is asked at the point of a press
//! and says what is drawn there.

use crate::theme::custom::spots::{Owner, Spot};
use gpui_kit::{AnyElement, App, IntoElement as _, ParentElement, Styled as _, canvas, px};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What a finder found at a point: what is drawn there (none where it is the program's own colour), and the place of it, as a cell of the terminal is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub owner: Option<Owner>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Asked at a point of the window, in points from its top left: what is drawn there, where the part has more than one colour. None where the point is not on any of them.
pub type Finder = Rc<dyn Fn(f32, f32, &App) -> Option<Found>>;

/// A part as it was painted, and the way to ask it more where it has one.
#[derive(Clone)]
pub struct Seen {
    pub spot: Spot,
    pub finder: Option<Finder>,
}

std::thread_local! {
    /// How many sheets are open over a window that is drawn on this thread: marks are made while it is more than none.
    static WATCHED: Cell<usize> = const { Cell::new(0) };
    /// How many sheets are building their own parts at this moment: what a sheet is made of is no part of the window that it edits.
    static QUIET: Cell<usize> = const { Cell::new(0) };
    /// The parts painted since the sheet last took them. The windows are drawn on one thread, one after another.
    static SEEN: RefCell<Vec<Seen>> = const { RefCell::new(Vec::new()) };
}

/// Held by a sheet for as long as it is open: the parts of the window say what they are drawn with while somebody holds it.
pub struct Watch(());

impl Watch {
    pub fn begin() -> Watch {
        WATCHED.with(|watched| watched.set(watched.get() + 1));
        Watch(())
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        WATCHED.with(|watched| watched.set(watched.get().saturating_sub(1)));
        SEEN.with_borrow_mut(Vec::clear);
    }
}

/// Held by a sheet while it builds its own parts: its buttons are drawn with the accent and the like, and are not the window's.
pub struct Quiet(());

impl Quiet {
    pub fn begin() -> Quiet {
        QUIET.with(|quiet| quiet.set(quiet.get() + 1));
        Quiet(())
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        QUIET.with(|quiet| quiet.set(quiet.get().saturating_sub(1)));
    }
}

/// Whether a sheet is open that wants to know, and is not at this moment building what it is made of.
pub fn watched() -> bool {
    WATCHED.with(Cell::get) > 0 && QUIET.with(Cell::get) == 0
}

/// Something to put among the children of a part of the window, to have it known by what it is drawn with. It takes no room, and it is nothing while no sheet is open.
pub fn mark(owner: Owner) -> Option<AnyElement> {
    made(owner, None, (0.0, 0.0))
}

/// The same for a part that can say more at a point (`Finder`).
pub fn mark_with(owner: Owner, finder: Option<Finder>) -> Option<AnyElement> {
    made(owner, finder, (0.0, 0.0))
}

/// The same for a button of the kit: its children stand in a box inside the room that the button leaves round them, so the mark reaches out by that much (across and down,
/// at each side) to be the whole button.
pub fn mark_button(owner: Owner) -> Option<AnyElement> {
    made(owner, None, (BUTTON_ACROSS, BUTTON_DOWN))
}

/// The room that `widgets::button` leaves at the left and the right of its words, and the most that it leaves above and below them.
const BUTTON_ACROSS: f32 = 14.0;
const BUTTON_DOWN: f32 = 4.0;

fn made(owner: Owner, finder: Option<Finder>, reach: (f32, f32)) -> Option<AnyElement> {
    if !watched() {
        return None;
    }
    Some(
        canvas(
            move |bounds, window, _| {
                // What a scroller or a card cuts off is not on the screen: the part is what shows of it, and a part that shows nothing is no part.
                let shown = bounds.intersect(&window.content_mask().bounds);
                if f32::from(shown.size.width) <= 0.0 || f32::from(shown.size.height) <= 0.0 {
                    return;
                }
                let spot = Spot {
                    window: window.window_handle().window_id().as_u64(),
                    owner,
                    x: f32::from(shown.origin.x),
                    y: f32::from(shown.origin.y),
                    w: f32::from(shown.size.width),
                    h: f32::from(shown.size.height),
                };
                remember(Seen { spot, finder });
            },
            |_, (), _, _| {},
        )
        // At the corner of what it is in, whatever is in front of it, as the mark of a control's name is (`probe::mark`).
        .absolute()
        .top(px(-reach.1))
        .bottom(px(-reach.1))
        .left(px(-reach.0))
        .right(px(-reach.0))
        .into_any_element(),
    )
}

/// The most parts that wait to be taken. A sheet that is open but not painted (its window is hidden) takes nothing, and the windows that are drawn would pile their parts up for ever.
const MOST_WAITING: usize = 2048;

fn remember(part: Seen) {
    SEEN.with_borrow_mut(|seen| {
        if seen.len() >= MOST_WAITING {
            seen.clear();
        }
        seen.push(part);
    });
}

/// A part of the window, known by what it is drawn with: the way the tests of the sheet make the parts of a window of their own.
#[cfg(test)]
pub fn named<E: ParentElement>(element: E, owner: Owner) -> E {
    element.children(mark(owner))
}

/// What was painted since the last call, which is what the frame that is on the screen has: the sheet asks as it paints, after everything under it.
pub fn take() -> Vec<Seen> {
    SEEN.with_borrow_mut(std::mem::take)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_made_only_while_a_sheet_holds_the_watch() {
        assert!(mark(Owner::TEXT).is_none(), "nobody is editing: a frame makes nothing");
        let watch = Watch::begin();
        assert!(watched());
        assert!(mark(Owner::TEXT).is_some());
        drop(watch);
        assert!(!watched());
        assert!(mark(Owner::TEXT).is_none());
    }

    #[test]
    fn two_sheets_keep_the_watch_until_the_last_one_is_gone() {
        let first = Watch::begin();
        let second = Watch::begin();
        drop(first);
        assert!(watched());
        drop(second);
        assert!(!watched());
    }

    #[test]
    fn what_was_seen_goes_with_the_watch() {
        let watch = Watch::begin();
        SEEN.with_borrow_mut(|seen| seen.push(Seen { spot: Spot { window: 1, owner: Owner::Kept, x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, finder: None }));
        drop(watch);
        assert!(take().is_empty());
    }

    #[test]
    fn parts_that_nobody_takes_do_not_pile_up() {
        let watch = Watch::begin();
        for _ in 0..MOST_WAITING * 3 + 7 {
            remember(Seen { spot: Spot { window: 1, owner: Owner::Kept, x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, finder: None });
        }
        let waiting = take().len();
        assert!(waiting > 0 && waiting <= MOST_WAITING, "{waiting} parts waited");
        drop(watch);
    }

    #[test]
    fn what_a_sheet_is_made_of_is_not_marked_while_it_is_being_built() {
        let watch = Watch::begin();
        let quiet = Quiet::begin();
        assert!(!watched(), "the sheet's own buttons are no part of the window");
        assert!(mark(Owner::ACCENT).is_none());
        assert!(mark_button(Owner::ACCENT).is_none());
        drop(quiet);
        assert!(watched(), "and the window's are, once the sheet has built itself");
        assert!(mark_button(Owner::ACCENT).is_some());
        drop(watch);
    }
}
