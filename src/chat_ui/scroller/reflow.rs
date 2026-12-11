//! A pane that gets narrower or wider wraps every paragraph of its Thread again, and each paragraph that gains or loses a line moves every row under it by a whole line, in the
//! one frame. Here the rows settle instead: over a tenth of a second (`Tempo::FOLLOW`, a little more where the way is more than a line) each row that was on the screen is held in a
//! box that is as tall as it was and goes to the height the row has now, while the row itself is laid out whole, at the new width, and drawn at once, cut by its box. The row at
//! the top of the list stays where it is (the list keeps its place as a row and a distance into it, and only the rows after it move), the rows under a paragraph that changed come
//! to their places over the move, and none of them lies over its neighbour, because a box cuts what it holds.
//!
//! The library's list forgets the height of every row when its width changes, so that they are measured again, and so what the rows measured before is kept here. In the frame in
//! which the width changed, before the list is laid out, the heights of the rows that were on the screen are read from the list as it last drew them (`probe`), and the closure
//! that draws a row asks for a box for each of them (`wrap`). No row is measured twice: the list lays out the rows that it shows at the new width, once in each frame, as it always
//! did, and a box learns how tall its row turned out to be from that one layout (`Eased`), a frame after the box was first laid out, which is why a change is drawn in a frame
//! with every box as it was.
//!
//! What settles: the rows that were on the screen, where motion is wanted, the window is in front and the list was drawn in the frame before (a Thread whose tab was out of sight
//! while the pane changed is not shown a move that it did not see). What does not, and is as tall as it is at once: a row whose height changes by more than `MOST` from what is
//! on the screen (that is a jump of the page and not a line that settles: it is drawn whole in the next frame), the rows above the screen (nobody sees them move) and every frame of a
//! window that is not in front or that asked for less motion.

use crate::chat_ui::glide::Height;
use crate::widgets::{self, Tempo};
use gpui_kit::{AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, ListState, Pixels, Style, Styled as _, Window, canvas, px, relative};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Two widths this near are one width: the layout does not measure to the last bit, and a pane that stands where it stood has not changed. The same goes for two heights.
const SAME_WIDTH: f32 = 0.01;
const SAME_HEIGHT: f32 = 0.01;

/// The most that a row may change in height, from what is on the screen, and still settle. A paragraph that gains a line or two is a line that settles; a code block or a table that
/// changes by a screenful is a jump of the page, and a move of that size would fly the rows across the pane.
pub(in crate::chat_ui) const MOST: f32 = 160.0;

/// How long after the last change of the pane's width a box goes on to what its row says: the time of the longest move there is. A row that says another height after that is not
/// wrapping again for the pane, which has stood still; what it does it does by itself (the row at the end that the agent writes in, the room that the list keeps under it, a glide of its own),
/// and the box that went on chasing it would lag a move behind it for as long as it changes, with the room that the row is given held inside the box.
const ANSWERS_FOR: Duration = Tempo::FOLLOW_LONG.time;

/// What a frame of the list is, as far as a move of the rows is concerned.
#[derive(Clone, Copy, Debug)]
pub(in crate::chat_ui) struct Frame {
    /// How wide the pane is.
    pub width: f32,
    pub now: Instant,
    /// Motion is wanted (`widgets::moves`).
    pub moves: bool,
    /// The window is in front of the others.
    pub front: bool,
    /// The list was drawn in the frame before this one: it was on the screen while the pane changed, and what it kept of its rows is what was shown.
    pub continues: bool,
}

impl Frame {
    /// Whether a change of the pane's width may be shown as a move.
    fn shows_moves(&self) -> bool {
        self.moves && self.front && self.continues
    }
}

/// One row on its way to its new height.
struct Move {
    /// The box of the row: as tall as the row was until the row says how tall it is, and on its way to that after.
    height: Height,
    /// How tall the box was in the frame that was laid out last: what a person sees of the row, and what a change is measured from.
    shown: f32,
    /// The row was drawn in the frame that is going on. A row that was not has left the screen on its way, and is as tall as it is.
    drawn: bool,
}

/// What the list of a Thread keeps of the heights that its rows had before the width of the pane changed, for the rows that settle to their new ones. The rows are known by their place in
/// the list. It is shared between the frames, and between the part of a frame that reads the list and the part that lays its rows out, which is why it is a plain value with no
/// window in it.
#[derive(Default)]
pub(in crate::chat_ui) struct Reflow {
    /// How wide the pane was in the frame before; none before the first.
    width: Option<f32>,
    /// The rows on their way.
    rows: BTreeMap<usize, Move>,
    /// A frame was asked for in the frame that is going on, by the row that moves first: it is asked for once.
    asked: bool,
    /// When the width of the pane last changed (`ANSWERS_FOR`).
    changed_at: Option<Instant>,
}

impl Reflow {
    /// The list is about to be laid out: how wide the pane is now, and whether it may show a move. A change of the width, where it may, gives a box to every row that was on the
    /// screen, as tall as that row was (`olds`, asked only then: the places of those rows and how tall each was, as the list last drew them). A row that is on its way keeps its box
    /// and goes on from where it is; a row that was not drawn in the last frame is as tall as it is. What may not be shown as a move is not kept.
    pub fn begin_frame(&mut self, frame: Frame, olds: impl FnOnce() -> Vec<(usize, f32)>) {
        let before = self.width.replace(frame.width);
        self.asked = false;
        let changed = before.is_some_and(|before| (before - frame.width).abs() > SAME_WIDTH);
        if changed {
            self.changed_at = Some(frame.now);
        }
        if !frame.shows_moves() {
            self.rows.clear();
            return;
        }
        self.rows.retain(|_, row| std::mem::take(&mut row.drawn));
        if !changed {
            return;
        }
        for (row, old) in olds() {
            self.rows.entry(row).or_insert_with(|| Move { height: Height::after_room(true, old, frame.now), shown: old, drawn: false });
        }
    }

    /// Whether the row at `row` is on its way, and so is held in a box.
    pub fn eases(&self, row: usize) -> bool {
        self.rows.contains_key(&row)
    }

    /// How tall the box of the row at `row` is in the frame of `now`, if it has one.
    pub fn lay(&mut self, row: usize, now: Instant) -> Option<f32> {
        let on = self.rows.get_mut(&row)?;
        let height = on.height.lay(now)?;
        on.shown = height;
        Some(height)
    }

    /// The row at `row` says how tall it is, laid out whole at the new width, in the frame of `now`. Whether the frame wants another: the box is on its way to that height, or the change
    /// is more than `MOST` and the row is yet to be drawn as tall as it is. It says yes once in a frame, whichever row says it first. A row that is as tall as it says is let go: the
    /// next frame draws it with no box.
    pub fn see(&mut self, row: usize, natural: f32, now: Instant) -> bool {
        let Some(on) = self.rows.get_mut(&row) else { return false };
        on.drawn = true;
        let gap = (natural - on.shown).abs();
        let stood_still = self.changed_at.is_none_or(|at| now.saturating_duration_since(at) > ANSWERS_FOR);
        let (keeps, wants) = if gap > MOST {
            (false, true)
        } else if gap <= SAME_HEIGHT {
            (false, false)
        } else if stood_still && on.height.is_told_another(natural) {
            // The pane has stood still for the time of a move and the row says another height than the box was going to: that is the row's own doing and no paragraph that wraps again. The box lets
            // it go, and the row is as tall as it says from the next frame, where the box would chase it a move behind, in each frame that it changes in.
            (false, false)
        } else {
            let moving = on.height.see(natural, now);
            (moving, moving)
        };
        if !keeps {
            self.rows.remove(&row);
        }
        wants && !std::mem::replace(&mut self.asked, true)
    }

    /// The rows from `row` on are other rows than they were: the list took some out or put some in at that place, so what they were is no more.
    pub fn forget_from(&mut self, row: usize) {
        drop(self.rows.split_off(&row));
    }

    /// Every row is as tall as it is: the list was started again.
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// How many rows are on their way.
    #[cfg(test)]
    pub fn on_their_way(&self) -> usize {
        self.rows.len()
    }
}

/// The rows that were on the screen when the list was last laid out, with how tall each was, by their place in the list: the list's own memory of them, which it is about to forget.
/// `padding` is the list's padding over its first row, which `bounds_for_item` leaves out of a row's place.
fn olds(list: &ListState, padding: f32) -> Vec<(usize, f32)> {
    let seen = list.viewport_bounds();
    let (top, bottom) = (f32::from(seen.top()), f32::from(seen.bottom()));
    let mut rows = Vec::new();
    for row in list.logical_scroll_top().item_ix..list.item_count() {
        let Some(at) = list.bounds_for_item(row) else { break };
        let (from, to) = (f32::from(at.top()) + padding, f32::from(at.bottom()) + padding);
        if from >= bottom {
            break;
        }
        if to > top {
            rows.push((row, f32::from(at.size.height)));
        }
    }
    rows
}

/// Whether the list was drawn in the frame before this one. GPUI keeps what an element asked it to keep only for a frame in which the element was drawn, so what this leaves in its place is
/// gone after a frame that went by without the list: a Thread whose tab was out of sight, and one that was never drawn.
fn drawn_before(id: &ElementId, window: &mut Window) -> bool {
    window.with_global_id(id.clone(), |global, window| window.with_element_state(global, |state: Option<()>, _| (state.is_some(), ())))
}

/// What tells `Reflow` how wide the pane is, in each frame, and gives a box to the rows that were on the screen when it changed. It is laid out and prepared before the list, so that it
/// knows the new width before the list does, and while the list still has the heights of the rows as it last drew them; it draws and takes nothing. The box has its insets said, for the
/// reason that the log of the wheel gives (`scroller::wheel_log`).
pub(super) fn probe(id: ElementId, list: ListState, reflow: Rc<RefCell<Reflow>>, padding: Pixels) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let frame = Frame {
                width: f32::from(bounds.size.width),
                now: widgets::now(),
                moves: widgets::moves(),
                front: crate::notify::window_active(window),
                continues: drawn_before(&id, window),
            };
            reflow.borrow_mut().begin_frame(frame, || olds(&list, f32::from(padding)));
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The row of the list at `row`, held in a box where it is on its way to its height, and as it is everywhere else.
pub(super) fn wrap(reflow: &Rc<RefCell<Reflow>>, row: usize, element: AnyElement) -> AnyElement {
    if reflow.borrow().eases(row) { Eased { reflow: reflow.clone(), row, child: Some(element) }.into_any_element() } else { element }
}

/// A row held in a box that is as tall as the move has got to, while the row inside is laid out whole, at its own height, and drawn at once. The box cuts what overflows it, so that
/// a row that is growing does not lie over the one under it, and a row that is shrinking leaves bare ground under it, which the rows under come up over. It puts no id on GPUI's element
/// stack, so what is inside keeps the ids it had (its popovers, its hover and its presses) when the box comes and goes.
struct Eased {
    reflow: Rc<RefCell<Reflow>>,
    row: usize,
    child: Option<AnyElement>,
}

impl IntoElement for Eased {
    type Element = Eased;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Eased {
    type RequestLayoutState = (AnyElement, LayoutId);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let height = self.reflow.borrow_mut().lay(self.row, widgets::now());
        let mut child = self.child.take().expect("a row is laid out once");
        let inside = child.request_layout(window, cx);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        if let Some(height) = height {
            style.size.height = px(height).into();
        }
        (window.request_layout(style, [inside], cx), (child, inside))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (child, inside): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The row was laid out whole inside a box of the height that the move has got to: this is how tall it is.
        let natural = f32::from(window.layout_bounds(*inside).size.height);
        if self.reflow.borrow_mut().see(self.row, natural, widgets::now()) && !widgets::step_mode() {
            window.request_animation_frame();
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (child, _): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| child.paint(window, cx));
    }
}
