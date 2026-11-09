//! The list of the Thread: the library's `MessageScroller` and its state (gpui-component 0.7.3, `src/message_scroller.rs`, Apache-2.0) as a
//! copy of Cursio's own, with ONE difference: the wheel mask that covers the list measures the range of the list with the list's padding in it.
//!
//! Why a copy. The Thread's list is padded (`S4` over the first row, `S5` under the last, `TODOS_ROOM` more over the first while the drawer of
//! to-dos is open), and GPUI's `ListState` clamps its own scroll with the padding in the range (`list.rs`, `scroll`: `height + padding.top +
//! padding.bottom - bounds`), while the library's `ScrollableMask` takes the range from `ScrollbarHandle::content_size`, which for a `ListState`
//! is the rows alone (`viewport + max_offset_for_scrollbar`). At the exact end the list stands at the end of its padded range, the mask thinks
//! the end is `padding` points above that, clamps the current offset to it, and so the first event upward leaves the padding in ONE frame:
//! every row goes down by what the hand moved PLUS the padding (40 points, 80 with the drawer open; the scan is
//! `chat_ui/window_tests/scroll_scan.rs`, the proof `scroll_proof.rs`). `ListState` keeps its padding private and the library keeps the state's
//! only field private, so no caller outside the library can give the mask a range of its own: this copy can. Everything but the handle of the
//! mask is the library's line for line, so that no row, no pill and no scrollbar is drawn otherwise; when the library measures the mask's range
//! with the padding in it (the test `the_kits_wheel_mask_does_not_know_the_padding_of_the_list_it_covers` turns red) this file is not needed.
//!
//! What is not here is what the Thread never asked of the library: its scrollbar switch, the bottom fade, the styles of the viewport and of the
//! pill. The terminal-sessions view (`tsp_view.rs`) still takes the library's own scroller.

use gpui_kit::base::motion::{Transition, transition};
use gpui_kit::base::{ScrollableMask, ScrollbarHandle};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Axis, Bounds, Context, ElementId, Entity, FollowMode, InteractiveElement as _, IntoElement, ListAlignment, ListOffset, ListState, ParentElement as _, Pixels, Point,
    RenderOnce, Role, ScrollWheelEvent, SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, list, point, px, rems,
};
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use super::scroll_log;

/// How far past the box the list builds rows (the library's number).
const LIST_OVERDRAW: Pixels = px(400.);

/// How long the way back to the latest takes to come and to go where nothing else is said (the library's number).
const JUMP_BUTTON_TRANSITION: Duration = Duration::from_millis(200);

/// The entity-owned scrolling state of a `MessageScroller`: GPUI's virtual-list bookkeeping and nothing else. The messages stay with the
/// caller and are read by the row renderer.
pub struct MessageScrollerState {
    list_state: ListState,
    /// What the last line of frames of the log of a hand said (`scroll_log`); none while there is no log.
    logged: Option<scroll_log::Place>,
}

impl MessageScrollerState {
    /// A state for `item_count` rows that follows the end. The list's scroll handler asks the entity to be drawn again once GPUI has let go of
    /// the list's own borrow.
    pub fn new(item_count: usize, cx: &mut Context<Self>) -> Self {
        let list_state = ListState::new(item_count, ListAlignment::Top, LIST_OVERDRAW);
        list_state.set_follow_mode(FollowMode::Tail);

        let weak_state = cx.weak_entity();
        list_state.set_scroll_handler(move |_, _, cx| {
            let weak_state = weak_state.clone();

            cx.defer(move |cx| {
                let _ = weak_state.update(cx, |_, cx| cx.notify());
            });
        });

        Self { list_state, logged: None }
    }

    pub fn item_count(&self) -> usize {
        self.list_state.item_count()
    }

    /// Whether the reader has scrolled away from the latest content.
    pub fn is_scrolled_up(&self) -> bool {
        self.list_state.max_offset_for_scrollbar().y > px(0.)
            && !self.list_state.is_following_tail()
            && !self.list_state.is_scrolled_to_end().unwrap_or(false)
    }

    /// Whether the list follows its end.
    pub fn is_following_tail(&self) -> bool {
        self.list_state.is_following_tail()
    }

    /// The list has `item_count` rows, and follows its end.
    pub fn reset(&mut self, item_count: usize, cx: &mut Context<Self>) {
        self.list_state.reset(item_count);
        self.list_state.set_follow_mode(FollowMode::Tail);
        cx.notify();
    }

    /// `old_range` is replaced by `count` new rows. False, with nothing changed, when the range is outside the list.
    pub fn splice(&mut self, old_range: Range<usize>, count: usize, cx: &mut Context<Self>) -> bool {
        if !self.valid_range(&old_range) {
            return false;
        }

        let neighbor = old_range.start.checked_sub(1);
        self.list_state.splice(old_range, count);

        // The row wrapper pads every row but the last, so a row whose "last" status may have flipped carries a height that was measured for the
        // other. The new last row and the survivor next to the splice are measured again.
        if let Some(last) = self.list_state.item_count().checked_sub(1) {
            self.list_state.remeasure_items(last..last + 1);
            if let Some(neighbor) = neighbor.filter(|neighbor| *neighbor != last) {
                self.list_state.remeasure_items(neighbor..neighbor + 1);
            }
        }

        cx.notify();
        true
    }

    /// `count` rows are added at the end.
    pub fn append(&mut self, count: usize, cx: &mut Context<Self>) -> bool {
        let item_count = self.list_state.item_count();
        self.splice(item_count..item_count, count, cx)
    }

    /// The rows in `range` are measured again, with the anchor kept at an item. False when the range is outside the list.
    pub fn remeasure_items(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> bool {
        if !self.valid_range(&range) {
            return false;
        }

        self.list_state.remeasure_items(range);
        cx.notify();
        true
    }

    /// The list goes to the row at `index`, if there is one.
    pub fn scroll_to_item(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        self.scroll_to_item_at(index, 0.0, cx)
    }

    /// `scroll_to_item`, with the window `inset` points into the item: its top stands that much higher than the list's padding puts it.
    pub fn scroll_to_item_at(&mut self, index: usize, inset: f32, cx: &mut Context<Self>) -> bool {
        if index >= self.list_state.item_count() {
            return false;
        }

        self.list_state.scroll_to(ListOffset { item_ix: index, offset_in_item: px(inset.max(0.0)) });
        cx.notify();
        true
    }

    /// The list stops following its end and stays where it stands, as it does when a hand turns the wheel up; it follows again when the reader
    /// is at the end (a click that selects words ends the follow of a message that was sent, `ChatView::page_selected`).
    pub fn pause_following(&mut self, cx: &mut Context<Self>) {
        self.list_state.pause_following_tail();
        cx.notify();
    }

    /// The list follows its end again, and is at the latest row.
    pub fn scroll_to_end(&mut self, cx: &mut Context<Self>) {
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        cx.notify();
    }

    fn valid_range(&self, range: &Range<usize>) -> bool {
        range.start <= range.end && range.end <= self.list_state.item_count()
    }
}

/// How near the end a hand that goes down is let to come before the list takes the end again and follows it: the library asks for one point, and a
/// hand that turns the wheel does not stop on one (`Padded::set_offset`).
pub(super) const RETAKE: f32 = 4.0;

/// The list as the wheel mask sees it: the range of the scroll is the range of the LIST, with its padding in it. Everything else is the list's.
#[derive(Clone)]
struct Padded {
    list: ListState,
    /// The padding over the first row and under the last, together.
    padding: Pixels,
}

impl ScrollbarHandle for Padded {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.list.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.list.scroll_px_offset_for_scrollbar()
    }

    /// The list is put where the hand says. A hand that goes DOWN and lands within `RETAKE` points of the end is at the end: the list takes it and
    /// follows it again, as it does for the one point that the library asks for. A hand that goes up, or lands further than that, is as it was.
    fn set_offset(&self, offset: Point<Pixels>) {
        let rows = self.list.max_offset_for_scrollbar().y;
        let end = if rows > px(0.) { rows + self.padding } else { px(0.) };
        let to = -offset.y;
        let from = -self.list.scroll_px_offset_for_scrollbar().y;
        let taken = end > px(0.) && to > from && to < end && end - to <= px(RETAKE);
        self.list.set_offset_from_scrollbar(if taken { point(px(0.), -end) } else { offset });
    }

    /// The mask recovers the range as `content_size - viewport`: here that is the rows' range and the padding, for a list whose rows are more
    /// than its box. Where the rows alone fit, the range stays nought and the mask lets the event through to the list's own handler, which
    /// clamps with the padding in it and so moves the rows by exactly what the hand moved.
    fn content_size(&self) -> Size<Pixels> {
        let rows = self.list.max_offset_for_scrollbar().y;
        let padding = if rows > px(0.) { self.padding } else { px(0.) };
        // A test that shows what the library's own range does (the scan before the mend, the proof of the cause) asks for it.
        #[cfg(test)]
        let padding = if library_range::asked() { px(0.) } else { padding };
        self.list.viewport_bounds().size + point(px(0.), rows + padding).into()
    }
}

/// The range that the library's mask would have measured, for the tests that must show the jump it makes (`scroll_proof`): asked for by the
/// environment (`CURSIO_LIBRARY_RANGE`, for a whole run of the scan) or, for a stretch of one test, by `ask`.
#[cfg(test)]
pub(super) mod library_range {
    use std::cell::Cell;

    thread_local! {
        static ASKED: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn asked() -> bool {
        ASKED.get() || std::env::var_os("CURSIO_LIBRARY_RANGE").is_some_and(|value| !value.is_empty())
    }

    /// The library's range, until the guard is dropped.
    pub(in crate::chat_ui) fn ask() -> Guard {
        Guard(ASKED.replace(true))
    }

    pub(in crate::chat_ui) struct Guard(bool);

    impl Drop for Guard {
        fn drop(&mut self) {
            ASKED.set(self.0);
        }
    }
}

/// What draws the row at an index.
type RowRenderer = Box<dyn FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static>;

/// A virtualized list of rows with a scrollbar and a way back to the latest.
#[derive(IntoElement)]
pub struct MessageScroller {
    id: ElementId,
    state: Entity<MessageScrollerState>,
    renderer: RowRenderer,
    /// The padding over the first row and under the last (none unless `with_list_padding` says).
    padding: (Pixels, Pixels),
    /// The room that the Thread keeps under its end, told to the log of a hand and to nothing else (`with_log_room`).
    logged_room: f32,
    row_style: StyleRefinement,
    jump_button_renderer: Option<Box<dyn FnOnce(Button) -> Button>>,
    jump_button_transition: Duration,
    jump_button: bool,
    jump_button_label: SharedString,
}

impl MessageScroller {
    /// A scroller with a renderer for each row.
    pub fn new<E>(id: impl Into<ElementId>, state: Entity<MessageScrollerState>, renderer: impl FnMut(usize, &mut Window, &mut App) -> E + 'static) -> Self
    where
        E: IntoElement,
    {
        let mut renderer = renderer;
        Self {
            id: id.into(),
            state,
            renderer: Box::new(move |index, window, cx| renderer(index, window, cx).into_any_element()),
            padding: (px(0.), px(0.)),
            logged_room: 0.0,
            row_style: StyleRefinement::default(),
            jump_button_renderer: None,
            jump_button_transition: JUMP_BUTTON_TRANSITION,
            jump_button: true,
            jump_button_label: "Jump to latest".into(),
        }
    }

    pub fn jump_button(mut self, jump_button: bool) -> Self {
        self.jump_button = jump_button;
        self
    }

    pub fn with_jump_button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.jump_button_label = label.into();
        self
    }

    /// The padding of the list over its first row and under its last (the library's list has 8 points of each unless its style says otherwise;
    /// this one has what it is given). The mask that covers the list is told it too (see `Padded`), which is the reason this takes the two
    /// lengths and not a style as the library's `with_list_style` does.
    pub fn with_list_padding(mut self, top: Pixels, bottom: Pixels) -> Self {
        self.padding = (top, bottom);
        self
    }

    /// The room under the end of the list that the frame meant, for the log of a hand (`scroll_log`): it is read only where the log is on.
    pub fn with_log_room(mut self, room: f32) -> Self {
        self.logged_room = room;
        self
    }

    /// The wrapper around every row, full width.
    pub fn with_row_style(mut self, style: StyleRefinement) -> Self {
        self.row_style = style;
        self
    }

    /// The way back to the latest is changed after its defaults.
    pub fn with_jump_button_renderer(mut self, renderer: impl FnOnce(Button) -> Button + 'static) -> Self {
        self.jump_button_renderer = Some(Box::new(renderer));
        self
    }

    /// How long the way back to the latest takes to come or to go.
    pub fn with_jump_button_transition(mut self, duration: Duration) -> Self {
        self.jump_button_transition = duration;
        self
    }
}

impl RenderOnce for MessageScroller {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let root_id = self.id.clone();
        let (list_state, scrolled_up) = {
            let state = self.state.read(cx);
            (state.list_state.clone(), state.is_scrolled_up())
        };
        let show_jump_button = self.jump_button && scrolled_up;
        let jump_button_visibility = if self.jump_button {
            transition((root_id.clone(), "jump-button-visibility"), if show_jump_button { 1. } else { 0. }, Transition::new(self.jump_button_transition), window, cx)
        } else {
            0.
        };
        // The log of a hand (`scroll_log`): where the list is, whether it is scrolled up, the room and the way back to the latest, told in the frames
        // in which one of them changed. One branch on a value that is read once where there is no log.
        let log = scroll_log::path();
        if let Some(path) = log {
            let top = list_state.logical_scroll_top();
            let place = scroll_log::Place { item: top.item_ix, offset: f32::from(top.offset_in_item), up: scrolled_up, room: self.logged_room, pill: self.jump_button && jump_button_visibility > 0. };
            self.state.update(cx, |state, _| scroll_log::frame(Some(path), &mut state.logged, place));
        }
        let tokens = cx.theme().semantic_tokens();
        let row_style = self.row_style;
        let jump_button_renderer = self.jump_button_renderer;
        let mut renderer = self.renderer;

        // Read the count outside the row closure: the list holds a mutable borrow of its state while rendering rows, so the closure must not
        // borrow it again. The count is stable within one render pass.
        let item_count = list_state.item_count();
        let list = list(list_state.clone(), move |index, window, cx| {
            div()
                .w_full()
                .min_w_0()
                .px_3()
                // Spacing between rows only, like a CSS gap: the list's own bottom padding owns the gap after the last row.
                .when(index + 1 < item_count, |this| this.pb_8())
                .refine_style(&row_style)
                .child(renderer(index, window, cx))
                .into_any_element()
        })
        .size_full()
        .min_h_0()
        .pt(self.padding.0)
        .pb(self.padding.1);

        let viewport = div()
            .id((root_id.clone(), "viewport"))
            // Appended rows are announced as a log region.
            .role(Role::Log)
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(list)
            .vertical_scrollbar(&list_state);

        let padded = Padded { list: list_state.clone(), padding: self.padding.0 + self.padding.1 };

        div()
            .id(root_id.clone())
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(viewport)
            // Where the log of a hand is on, the first of the listeners of the wheel: it paints before the mask, so it hears an event that the mask takes.
            .when_some(log, |this, path| this.child(wheel_log(path)))
            // The mask keeps the vertical wheel from leaking into an ancestor scroller: it takes vertical-dominant wheel events while the list
            // can move, and chains to the ancestor only at the edges. Its range is the list's own, padding and all (see `Padded`).
            .child(ScrollableMask::new(Axis::Vertical, &padded).id(root_id.clone()))
            .when(self.jump_button && jump_button_visibility > 0., |this| {
                let state = self.state.clone();

                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(rems(0.5 + jump_button_visibility * 0.5))
                        .flex()
                        .justify_center()
                        .opacity(jump_button_visibility)
                        .child(
                            // No explicit width or height: an icon-only Button is a square on its own, and a renderer that adds a label or
                            // another size must be able to change the layout.
                            Button::new((root_id, "jump-to-latest"))
                                .secondary()
                                .icon(IconName::ArrowDown)
                                .tooltip(self.jump_button_label)
                                .rounded(cx.theme().radius_full())
                                .border_1()
                                .border_color(tokens.colors.border)
                                .bg(tokens.colors.background)
                                .text_color(tokens.colors.foreground)
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |state, cx| state.scroll_to_end(cx));
                                })
                                .when_some(jump_button_renderer, |button, renderer| renderer(button))
                                .when(!show_jump_button, |button| button.disabled(true)),
                        ),
                )
            })
    }
}

/// What tells the log of a hand about each wheel event over the list, and draws and takes nothing. Its listener is registered in the capture phase
/// before the mask's, so it hears the events that the mask takes and stops: a listener on the list or above it would hear none of them. The box has
/// its insets said (`top_0`, `left_0`): an absolute child with none stands where it would stand in the flow, one list-height below the list (which
/// is why the mask shifts its own hitbox up by a height), and a box there never holds the pointer. The first run on a Mac mini heard no event for that reason.
fn wheel_log(path: &'static Path) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, _, _| {
                if phase.capture() && bounds.contains(&event.position) {
                    scroll_log::wheel(Some(path), event);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
