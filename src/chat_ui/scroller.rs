//! The list of the Thread: the library's `MessageScroller` and its state (gpui-component 0.7.3, `src/message_scroller.rs`, Apache-2.0) as a
//! copy of Cursio's own, with TWO differences: the wheel handler that covers the list (`ScrollBounce`) measures the range of the list with the list's padding in it, and
//! the foot of the list lets go of its rows while the way back to the latest is up, so that the way back has clear ground to stand on (`with_foot`).
//!
//! Why a copy. The Thread's list is padded (`S4` over the first row, `END` under the last, `TODOS_ROOM` more over the first while the drawer of
//! to-dos is open), and GPUI's `ListState` clamps its own scroll with the padding in the range (`list.rs`, `scroll`: `height + padding.top +
//! padding.bottom - bounds`), while the library's `ScrollableMask` takes the range from `ScrollbarHandle::content_size`, which for a `ListState`
//! is the rows alone (`viewport + max_offset_for_scrollbar`). At the exact end the list stands at the end of its padded range, the handler thinks
//! the end is `padding` points above that, clamps the current offset to it, and so the first event upward leaves the padding in ONE frame:
//! every row goes down by what the hand moved PLUS the padding (`S4` and `END`, and `TODOS_ROOM` more with the drawer open; the scan is
//! `chat_ui/window_tests/scroll_scan.rs`, the proof `scroll_proof.rs`). `ListState` keeps its padding private and the library keeps the state's
//! only field private, so no caller outside the library can give the handler a range of its own: this copy can. Everything but the handle of the
//! handler is the library's line for line, so that no row, no pill and no scrollbar is drawn otherwise; when the library measures the handler's range
//! with the padding in it (the test `the_kits_wheel_mask_does_not_know_the_padding_of_the_list_it_covers` turns red) this file is not needed
//! for the handler, and the foot is then the one thing that keeps it.
//! Looked at again for gpui-kit 0.8.1 (build197, k3): the library has no mask any more, its list is wrapped in `ScrollBounce`, which takes the end of
//! the list from the rows alone in the same way (the first event from the padded end moves the rows by the larger of the hand and the padding), so the
//! test is still green in its new numbers and this copy is still needed. The Thread has that wrapper again (build308, F02: the handler of this file IS
//! `ScrollBounce`, over `Padded`, which is the range with the padding in it): a swipe of a trackpad that goes on past an end of the Thread draws the rows
//! out by at most `BAND` points and they come back in a quarter of a second (`window_tests/thread_rubber_band.rs`), and the first touch from the exact end
//! still moves the rows by the touch alone, which is what the 40 point jump that took the band out (`fix162_thread_scroll_jumps`) was about.
//!
//! What is not here is what the Thread never asked of the library: its scrollbar switch, the library's bottom fade (a gradient of the kit's own
//! colour; the Thread's is the foot below, in the colour of its own pane), the styles of the viewport and of the pill. The terminal-sessions
//! view (`tsp_view.rs`) still takes the library's own scroller.
//!
//! What is here that the library has not (`wheel`): a turn of a mouse wheel that counts in lines moves the rows over about a tenth of a second and
//! a half, in a move that each further notch turns and does not queue behind. It is one listener of the capture phase before the band's own, one move for
//! the list in its state, and a step of it given to the list in each frame (`ListState::scroll_by`, a distance and never a place). A trackpad is the band's,
//! as it was, and so is every wheel where motion is not wanted.
//!
//! The same move carries the page keys (`page_key`: a page of the list less a margin, more at the pace of a key that is held) and the jumps (`glide_to_item_at`,
//! `glide_to_end`, `glide_to_start`: the way to a message, a Find hit, a tick of the rail, the way back to the latest), which are counted in the heights that
//! the list has and put the list on the place exactly when the move is over (`jump`, `wheel::Landing`). A way that cannot be counted, and every way where
//! motion is not wanted, is a cut as it always was.
//!
//! And the rows settle when the pane's width changes (`reflow`, build310, F08): a split, a dock that opens or the drag of an edge wraps the paragraphs again, and each row that gains or
//! loses a line goes to its new height over about a tenth of a second, where it moved every row under it by a whole line in one frame. The row at the top of the list stays where it is.
//! The list forgets the height of every row when its width changes, so the heights of the rows that were on the screen are read from it just before, in the frame of the change, by a
//! mark that stands before the list among the children of its box (`reflow::probe`), and the closure that draws a row holds it in a box that goes from that height to the row's
//! (`reflow::wrap`).
//!
//! And the rows over the one at the top are kept as tall as they are when the reader is about to climb into them (`keep_fresh`). The list measures a row over the top once and goes by what
//! it kept, so a row that was measured in the first frame of a move (a run that opens, a card) or before it changed held that height until the reader reached it, and the page jumped by the
//! difference in the frame in which he did (`window_tests/scroll_walks.rs`).
//!
//! And a press on a row keeps that row where it is (`press`): the list lets go of the end that it follows for as long as the row moves, so that the card that the press opens grows below the row and
//! does not carry it up out of sight. The list follows the end again when the reader scrolls to it (`scroller/press_tests.rs`).
//!
//! And the scrollbar knows how tall the Thread is (`hints`, b2477). The list counts the rows that it has measured and no others, so the content that the thumb of a Thread of thousands of
//! rows stands for was a few screens tall and grew as the reader climbed; the heights that rows had when they were drawn are kept by the width of the pane and the scrollbar is told those, and
//! the mean of them for the rows that were never drawn. The list is not told: no row, no page and no jump of it moves by this (`window_tests/scroll_walks/thumb.rs`).

use gpui_kit::base::motion::{Transition, transition};
use gpui_kit::base::{ScrollBounce, ScrollBounceMotion, ScrollbarHandle};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarAxis};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FollowMode, Hsla, HitboxBehavior, InteractiveElement as _, IntoElement, ListAlignment, ListOffset, ListState, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, RenderOnce, Role, ScrollDelta, ScrollEvent, SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    canvas, div, linear_color_stop, linear_gradient, list, point, px, rems,
};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::scroll_jumps::{Hand, Jumps};
use super::scroll_log;
use crate::design::{Form, Shaped};

pub(in crate::chat_ui) mod hints;
pub(in crate::chat_ui) mod jump;
pub(in crate::chat_ui) mod page;
pub(in crate::chat_ui) mod reflow;
mod screen_wheel;
pub(in crate::chat_ui) mod wheel;

#[cfg(all(test, feature = "offscreen"))]
mod growth_tests;
#[cfg(test)]
mod hints_tests;
#[cfg(test)]
mod tripwire_tests;
#[cfg(all(test, feature = "offscreen"))]
mod press_tests;
#[cfg(all(test, feature = "offscreen"))]
mod relatch_tests;
#[cfg(all(test, feature = "offscreen"))]
mod selection_hold_tests;

use hints::{Hints, Spot};
use jump::{Pager, Way};
use page::PageEnd;
use reflow::Reflow;
use wheel::{Landing, Room, Wheel};

/// How far past the box the list builds rows (the library's number).
const LIST_OVERDRAW: Pixels = px(400.);

/// How long a row that the Thread said changed is measured again in each frame: the move that a disclosure makes (`Tempo::OPEN`) and a little over, so that what the list keeps of
/// the row is the height that it ends with.
const SETTLE: Duration = Duration::from_millis(500);

/// How many of those rows are remembered at a time (a Thread that changes more of its rows than this in half a second is streaming, and the rows that count are the last ones).
const MOST_SETTLING: usize = 32;

/// How many rows over the one at the top the rows that changed are looked for in: the list measures about as many of its own, and the rows over them are not laid out at all.
const NEAR_ROWS: usize = 12;

/// While a hand takes the list up, the rows over the one at the top that it is about to come to are measured again in each frame in which the top of the row at the top is less
/// than `WAY_NEAR` points away: this many of them.
const WAY_ROWS: usize = 3;
const WAY_NEAR: f32 = 120.0;

#[cfg(test)]
thread_local! {
    /// Whether `keep_fresh` does nothing in this thread: the walks that show what it is for turn it off, to see the page jump without it (`window_tests/scroll_walks.rs`).
    static STALE: Cell<bool> = const { Cell::new(false) };
    /// How many times `keep_fresh` has had the list measure rows again in this thread (`window_tests/scroll_walks/measures.rs` says when it may).
    static KEPT_FRESH: Cell<usize> = const { Cell::new(0) };
}

/// The rows over the top are left as the list measured them in this thread, which is what a list without `keep_fresh` does.
#[cfg(test)]
pub(in crate::chat_ui) fn leave_stale(stale: bool) {
    STALE.with(|set| set.set(stale));
}

/// How many times `keep_fresh` has had rows measured again in this thread so far.
#[cfg(test)]
pub(in crate::chat_ui) fn kept_fresh() -> usize {
    KEPT_FRESH.with(Cell::get)
}

/// Whether the rows over the top are left as they were measured (never, outside a test).
fn left_stale() -> bool {
    #[cfg(test)]
    {
        STALE.with(Cell::get)
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// The farthest that a trackpad that goes on past an end of the Thread draws the rows out, in points. The library's own band goes out to 36; the Thread's is
/// a hint that the end is reached, and the field and the foot under the rows are not to be shoved far by it (`ScrollBounceMotion::with_max_stretch`).
const BAND: f32 = 24.0;

/// How long the rows take to come back once the finger lets go: the time scale of the library's return, which is critically damped and so never crosses the
/// end. The rows are within a point of it a quarter of a second after the lift and exactly on it by half a second (the library's own is twice as slow).
const BAND_BACK: Duration = Duration::from_millis(250);

/// The look of the band: the library's own tracking of the finger, with the Thread's reach and return.
fn band() -> ScrollBounceMotion {
    ScrollBounceMotion::default().with_max_stretch(BAND).with_response(BAND_BACK)
}

/// How long the way back to the latest takes to come and to go where nothing else is said (the library's number).
const JUMP_BUTTON_TRANSITION: Duration = Duration::from_millis(200);

/// How much of the foot of the list the way back to the latest keeps clear while it is up: the lift that the scroller gives it (one rem), the room that its
/// renderer leaves under it (`S2`), its own height (`PILL` and the two points of its edge) and the same air over it again, so that it stands on bare ground
/// with no word of the Thread under it or touching it.
pub(super) const ZONE: f32 = 16.0 + super::S2 + super::PILL + 2.0 + super::S2;

/// How high the soft edge is over that clear ground, where the pane is solid enough to be painted in its own colour: the rows go from whole to gone over
/// this much, and not at a line.
pub(super) const FADE: f32 = 24.0;

/// How high the soft edge is at the TOP of the list, where nothing stands under it: Cursor's Thread lets its rows go from gone to whole over 32 points there, and the foot keeps `FADE`, the room that
/// the way back to the latest stands in.
const FADE_TOP: f32 = 32.0;

/// How far the list has to be taken from its first row before the top dissolves: more than 5 points, as in Cursor's Thread, which counts the list as at its top up to 5 pixels.
const AT_TOP: f32 = 5.0;

/// How wide the strip at the right edge is that the foot leaves to the scrollbar.
const SCROLLBAR: f32 = 12.0;

/// The ink of the Thread's scrollbar as a share of the text's own colour: the thumb at rest, with the pointer on it and while it is dragged. Cursor's Thread draws its bar in the text colour
/// at 24 per cent, and the rest of its bars take it to 34 and to 44. The library's default for a pane is the faintest ink of the words, which is held to read 4.5 : 1 as a word must, and so a
/// bar in it is a heavy line down the side of a pane that has none of that weight in Cursor.
const BAR_REST: f32 = 0.24;
const BAR_HOVER: f32 = 0.34;
const BAR_DRAG: f32 = 0.44;

/// How wide the thumb is in every state: 6 points. Cursor's own bar (`OverlayScrollbar`, `--scrollbar-size` 6px in its `ScrollArea`) keeps that width with the pointer on it and while it is
/// dragged and only changes its ink, where the library's grows to 8 under the pointer and moves the thumb's edge. (How soon the bar goes after the list stops is the library's one setting for every
/// list: the system's bar in Cursor's Thread has its own fade, which is in no code of theirs.)
const BAR_WIDTH: f32 = 6.0;

/// How the foot of the list lets go of its rows while the way back to the latest is up (`MessageScroller::with_foot`).
#[derive(Clone)]
pub struct Foot {
    /// The pane's own colour, solid, where the pane has one: the band is `ZONE` points of it at the foot and `FADE` points over them that go from clear
    /// to it, drawn over the rows (the soft edges at the top and at the foot of the list, `soft_edge`, are `FADE_TOP` and `FADE` points of it). None where the pane is see-through (the glass, and every plain look: nothing of the Thread's own can be painted in the
    /// colour of such a pane), where the list is cut `rise` points over the foot, as it is cut under what sticks at the top (`stand`).
    pub ground: Option<Hsla>,
    /// Glass uses the card's divider instead of painting a second translucent surface.
    pub glass: Option<crate::theme::Theme>,
    /// How far over the foot the list is cut where there is no ground to fade into: set in each frame, `ZONE` once the way back is wholly up and nothing
    /// before it comes.
    pub rise: Rc<Cell<f32>>,
    /// Where the foot of what sticks to the top of the list is in this frame, in the window's own measure (none while nothing sticks): where there is no ground, the list is
    /// cut from there down. It is told by whoever draws the stand, while the window is prepared.
    pub stand: super::cursor::Foot,
}

/// The entity-owned scrolling state of a `MessageScroller`: GPUI's virtual-list bookkeeping and nothing else. The messages stay with the
/// caller and are read by the row renderer.
pub struct MessageScrollerState {
    list_state: ListState,
    /// What the last line of frames of the log of a hand said (`scroll_log`); none while there is no log.
    logged: Option<scroll_log::Place>,
    /// How many times the rows were changed (`reset`, `splice`): what a reader that keeps row numbers asks, to know that they may have moved.
    generation: u64,
    /// The glide of a mouse wheel that is on its way, if one is (`wheel`). A page key and a jump are the same move.
    wheel: Wheel,
    /// The heights that the rows had before the pane's width changed, for the rows that settle to their new ones (`reflow`): shared with the closure that draws the rows.
    reflow: Rc<RefCell<Reflow>>,
    /// The padding over the first row and under the last that the last frame gave the list: the range of a move is the list's with it in.
    padding: f32,
    /// The part of it that is over the first row: the list keeps the places of its rows without it (`places`).
    padding_top: f32,
    /// The blank under the end of the last row, which the scrollbar does not count as Thread (`Thumb`): asked when the thumb is measured, so that it is what the rows laid in that frame.
    blank: Blank,
    /// What the page keys remember of each other (`jump::Pager`).
    pager: Pager,
    /// What the hand gave since the last frame, and where the rows in sight stood in it: the record of a page that jumped (`scroll_jumps`).
    jumps: Jumps,
    /// The rows that the Thread said changed, and until when each is measured again in every frame (`keep_fresh`).
    settling: Vec<(Range<usize>, Instant)>,
    /// What the scrollbar knows of the heights of the rows that were drawn (`hints`): shared with the mark that reads the list after each frame and with the handle that the scrollbar reads.
    hints: Rc<RefCell<Hints>>,
    /// How many times a hand has moved the list, and when it did last (`Touch`).
    touch: Touch,
    /// A press on a row has let go of the end and holds the list where it stands while the row moves (`press`): until when, and how many times a hand had moved the list at the press.
    held: Option<(Instant, u32)>,
    /// The row that a page is held on (`hold_page`): the list does not follow its end, and the rows from this one on stand at the top of its box.
    pinned: Option<usize>,
    /// Words of the Thread were selected and the list was held for them (`keep_selected`): what the list was doing then, which says whether it goes back to its end when they are let go.
    selected: Option<Selected>,
    /// Whether the left button of the mouse is down anywhere in the window (`watch_press`): the list does not go back to its end under a press.
    pressed: Rc<Cell<bool>>,
}

/// What the list was doing when words of the Thread were selected (`MessageScrollerState::keep_selected`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selected {
    /// Whether it followed its end.
    followed: bool,
    /// How many times a hand had moved it (`Touch`).
    hand: u32,
}

/// Whether a list whose hold for a selection is over goes back to its end at once: it followed the end when the words were selected, no hand has moved it since (a reader who
/// scrolled has the list), and nothing else holds it (a press on a row that opens, a page).
fn retakes_the_end(then: Selected, hand_now: u32, held_otherwise: bool) -> bool {
    then.followed && then.hand == hand_now && !held_otherwise
}

impl MessageScrollerState {
    /// A state for `item_count` rows that follows the end. The list's scroll handler asks the entity to be drawn again once GPUI has let go of
    /// the list's own borrow.
    pub fn new(item_count: usize, cx: &mut Context<Self>) -> Self {
        let list_state = ListState::new(item_count, ListAlignment::Top, LIST_OVERDRAW);
        list_state.set_follow_mode(FollowMode::Tail);

        let weak_state = cx.weak_entity();
        list_state.set_scroll_handler(move |_, _, cx| {
            // The list's own listener took a wheel or a pad: a hand moved the list (`scroll_by` and the scrollbar say it for the moves that do not come through the list's listener).
            super::slow_frames::moved();
            let weak_state = weak_state.clone();

            cx.defer(move |cx| {
                let _ = weak_state.update(cx, |_, cx| cx.notify());
            });
        });

        let hints = Rc::new(RefCell::new(Hints::new(item_count)));
        Self { list_state, logged: None, generation: 0, wheel: Wheel::default(), reflow: Rc::default(), padding: 0.0, padding_top: 0.0, blank: Rc::new(|| 0.0), pager: Pager::default(), jumps: Jumps::default(), settling: Vec::new(), hints, touch: Touch::default(), held: None, pinned: None, selected: None, pressed: Rc::default() }
    }

    /// How many times the rows were changed. A row number read at one generation is good at that generation only.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn item_count(&self) -> usize {
        self.list_state.item_count()
    }

    /// How far under the top of its box the list stands a row that is brought to the top, in points: the padding that it keeps over its first row, and where a message that was sent, or
    /// jumped to, comes to rest (`hold_page`).
    pub(in crate::chat_ui) fn top_padding(&self) -> f32 {
        self.padding_top
    }

    /// The row at the top of the list and how far into it the list is scrolled.
    pub fn logical_scroll_top(&self) -> ListOffset {
        self.list_state.logical_scroll_top()
    }

    /// Where the list puts the rows that it has measured, as it stands now: where its box is (the top and the bottom, in the window), and the row's number in the list and from what height to
    /// what height it reaches, for each row from the one at the top of the box down to the first that begins more than its overdraw under its foot (the rows that the list lays out
    /// beyond its box are in it). The list knows this in every frame, whether the engine laid a row out in that frame or kept it as it was painted; nothing is said of a row that is over
    /// the top (the list keeps no place for it) or of one that is not measured, where the rows end. No row while the box has no height (it was not laid out yet).
    pub(in crate::chat_ui) fn places(&self) -> (f32, f32, Vec<(usize, f32, f32)>) {
        let list = &self.list_state;
        let viewport = list.viewport_bounds();
        let (head, foot) = (f32::from(viewport.top()), f32::from(viewport.bottom()));
        let mut places = Vec::new();
        if viewport.size.height <= px(0.0) {
            return (head, foot, places);
        }
        let reach = foot + f32::from(LIST_OVERDRAW);
        for row in list.logical_scroll_top().item_ix..list.item_count() {
            let Some(at) = list.bounds_for_item(row) else { break };
            // The list keeps the place of a row without the padding over its first row.
            let (top, bottom) = (f32::from(at.top()) + self.padding_top, f32::from(at.bottom()) + self.padding_top);
            if top > reach {
                break;
            }
            places.push((row, top, bottom));
        }
        (head, foot, places)
    }

    /// The rows that a frame drew, by their numbers in the list and how tall each was: the list lays out none of the rows over its first, and an engine that keeps what it painted draws some of
    /// them (`Hints::drew`). Read by `over`, and by nothing that is about the thumb.
    pub(in crate::chat_ui) fn drew(&self, rows: Vec<(usize, f32)>) {
        let width = f32::from(self.list_state.viewport_bounds().size.width);
        if width > 0.0 && !rows.is_empty() {
            self.hints.borrow_mut().drew(width, rows);
        }
    }

    /// The rows that stand over the first row of the box, where the first row begins lower than the top of the box (the list's padding over its rows: it puts the row at the top that far
    /// under the box, and the rows over it are above that line): each with its number, and from what height to what height it reaches by what is kept of the heights of the rows that were
    /// drawn (`hints`) and the top of the first row, the nearest to it last. The list lays out no row over its first (`places`), and an engine that keeps what it painted shows these rows in the
    /// band that the padding leaves: it puts a row there that it kept, and nothing says that it did. A row whose height was not kept (never drawn at a width that this pane has had, or made
    /// again since) is not here, nor any row over it: nothing is said of what is not known. None where the first row is at the top or there is no box yet.
    pub(in crate::chat_ui) fn over(&self) -> Vec<(usize, f32, f32)> {
        let list = &self.list_state;
        let viewport = list.viewport_bounds();
        let mut over = Vec::new();
        if viewport.size.height <= px(0.0) {
            return over;
        }
        let first = list.logical_scroll_top().item_ix;
        let Some(at) = list.bounds_for_item(first) else { return over };
        let (head, width) = (f32::from(viewport.top()), f32::from(viewport.size.width));
        let mut under = f32::from(at.top()) + self.padding_top;
        let hints = self.hints.borrow();
        for row in (0..first).rev() {
            if under <= head {
                break;
            }
            let Some(height) = hints.height_of(width, row) else { break };
            if height > 0.0 {
                over.push((row, under - height, under));
                under -= height;
            }
        }
        over.reverse();
        over
    }

    /// How far the box of the list is from the top of its rows, in points: where the reader's eyes are by the list's own number, for a test that must not ask a row for its box (a row
    /// that is over the top of the box is not drawn, and what is not drawn has no box).
    #[cfg(test)]
    pub(in crate::chat_ui) fn offset(&self) -> f32 {
        -f32::from(self.list_state.scroll_px_offset_for_scrollbar().y)
    }

    /// Whether the reader has scrolled away from the latest content. A list that stands on the page that it holds is at its end: what is under the rows is the room that the answer
    /// is to grow into (`page`), and nothing of the Thread.
    pub fn is_scrolled_up(&self) -> bool {
        !self.page_in_place()
            && self.list_state.max_offset_for_scrollbar().y > px(0.)
            && !self.list_state.is_following_tail()
            && !self.list_state.is_scrolled_to_end().unwrap_or(false)
    }

    /// The row that a page is held on, if one is (`hold_page`).
    pub(in crate::chat_ui) fn page_row(&self) -> Option<usize> {
        self.pinned
    }

    /// Whether a page is held and the list stands on its row, at the top of its box.
    fn page_in_place(&self) -> bool {
        self.pinned.is_some_and(|row| {
            let top = self.list_state.logical_scroll_top();
            top.item_ix == row && top.offset_in_item < px(0.5)
        })
    }

    /// Whether a page is held and the reader has moved the list off it (the room stays as it was, and nothing takes him back to the page).
    pub(in crate::chat_ui) fn page_away(&self) -> bool {
        self.pinned.is_some() && !self.page_in_place()
    }

    /// Whether the list follows its end.
    pub fn is_following_tail(&self) -> bool {
        self.list_state.is_following_tail()
    }

    /// How tall the box of the list was laid out, and how tall its rows are (the box's own height where they fit in it), in points: what the record of the way back
    /// to the latest keeps of a frame (`pill_flips`).
    pub fn extent(&self) -> (f32, f32) {
        let height = f32::from(self.list_state.viewport_bounds().size.height);
        (height, height + f32::from(self.list_state.max_offset_for_scrollbar().y))
    }

    /// How far the end of the list is below its box, in points, with the padding and the blank under the last row counted: nothing where the rows fit in the box. It is
    /// the measure that gives the end back to a hand that comes down to it (`RETAKE`), and the one that the way back to the latest asks of a reader who is up in the
    /// Thread (`Page::pill`), so a frame in which the last row is not drawn (it is the last row of an answer that is being written, and is laid out for its overdraw
    /// only) says the same of the list as a frame in which it is.
    pub fn below(&self) -> f32 {
        self.room().down
    }

    /// How many times a hand has moved the list, and when it did last: none before the first (`Touch`).
    pub fn hand(&self) -> (u32, Option<Instant>) {
        self.touch.0.get()
    }

    /// How tall the box of the list was laid out, and how tall the content is that its scrollbar measures (`Thumb`: the rows without the blank under their end, and the
    /// heights that were drawn for the rows that the list has not measured, `hints`): the library draws a thumb where the second is the taller.
    #[cfg(any(test, feature = "offscreen"))]
    pub(in crate::chat_ui) fn thumb(&self) -> (f32, f32) {
        let (viewport, content, _) = hints::numbers(&self.list_state, &self.hints.borrow());
        (viewport, thumb_content(viewport, content, (self.blank)()))
    }

    /// How far the scrollbar says the list stands in the content that `thumb` gives, in points.
    #[cfg(any(test, feature = "offscreen"))]
    pub(in crate::chat_ui) fn thumb_offset(&self) -> f32 {
        hints::numbers(&self.list_state, &self.hints.borrow()).2
    }

    /// Where the box of the list begins in the window, in points from the top: what the detector of a flash (`flash_frames`) sets the rows' places against.
    #[cfg(feature = "offscreen")]
    pub(in crate::chat_ui) fn viewport_top(&self) -> f32 {
        f32::from(self.list_state.viewport_bounds().origin.y)
    }

    /// The handle that the wheel handler has for the list as of its last frame (`Padded`), which a test turns the way a pad does: a step of it is a hand's, and lets go of the end.
    #[cfg(test)]
    pub(in crate::chat_ui) fn wheel_handle(&self) -> impl ScrollbarHandle + use<> {
        Padded { list: self.list_state.clone(), padding: px(self.padding), hand: self.jumps.hand(), touch: self.touch.clone() }
    }

    /// The scrollbar's own handle for the list as of its last frame, which a test drags the way a hand does (the library's scrollbar calls these).
    #[cfg(test)]
    pub(in crate::chat_ui) fn thumb_handle(&self) -> impl ScrollbarHandle + use<> {
        Thumb { list: self.list_state.clone(), blank: self.blank.clone(), hand: self.jumps.hand(), hints: self.hints.clone(), touch: self.touch.clone() }
    }

    /// The list has `item_count` rows, and follows its end.
    pub fn reset(&mut self, item_count: usize, cx: &mut Context<Self>) {
        self.list_state.reset(item_count);
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.pinned = None;
        self.generation += 1;
        self.jumps.replaced_from(0);
        self.settling.clear();
        self.wheel.cancel();
        self.held = None;
        self.selected = None;
        self.reflow.borrow_mut().clear();
        self.hints.borrow_mut().reset(item_count);
        cx.notify();
    }

    /// `old_range` is replaced by `count` new rows. False, with nothing changed, when the range is outside the list.
    pub fn splice(&mut self, old_range: Range<usize>, count: usize, cx: &mut Context<Self>) -> bool {
        if !self.valid_range(&old_range) {
            return false;
        }

        let neighbor = old_range.start.checked_sub(1);
        // The rows from the place of the splice on are other rows than they were, and what was kept of their heights is of rows that are not there.
        self.reflow.borrow_mut().forget_from(old_range.start);
        self.jumps.replaced_from(old_range.start);
        self.settling.retain(|(rows, _)| rows.end <= old_range.start);
        if count != old_range.len() {
            self.wheel.rows_moved_from(old_range.start);
        }
        self.hints.borrow_mut().splice(old_range.clone(), count);
        self.list_state.splice(old_range, count);
        self.generation += 1;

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

        // A row that is measured again over the one at the top must leave what is in sight where it stands; the record says which it was if the page jumps.
        self.jumps.cause(if range.end <= self.list_state.logical_scroll_top().item_ix { "remeasure-above" } else { "remeasure" });
        let until = crate::widgets::now() + SETTLE;
        self.settling.retain(|(rows, _)| *rows != range);
        self.settling.push((range.clone(), until));
        if self.settling.len() > MOST_SETTLING {
            self.settling.remove(0);
        }
        self.list_state.remeasure_items(range);
        cx.notify();
        true
    }

    /// Before a frame is laid out: the rows over the one at the top of the list that the Thread said changed, while they settle, and the rows that a hand which climbs is about to take the
    /// list into, are measured again, so that what the list keeps of their heights is what they are now. The list measures a row over the top once and goes by that: a row that was measured in
    /// the first frame of a move, or before it changed, held its old height until the reader reached it, and the list took him into it by that height and laid the row out by its own, which
    /// moved every row that he was looking at by the difference in the one frame. A row that is measured again in each frame is as tall as the frame before made it, and so is the move into it.
    fn keep_fresh(&mut self, now: Instant) {
        self.settling.retain(|(_, until)| *until > now);
        let top = self.list_state.logical_scroll_top();
        if top.item_ix == 0 || self.list_state.is_following_tail() || left_stale() {
            return;
        }
        let near = top.item_ix.saturating_sub(NEAR_ROWS);
        for (rows, _) in &self.settling {
            let rows = rows.start.max(near)..rows.end.min(top.item_ix);
            if rows.start < rows.end {
                self.list_state.remeasure_items(rows);
                #[cfg(test)]
                KEPT_FRESH.with(|count| count.set(count.get() + 1));
            }
        }
        if self.jumps.climbing() && f32::from(top.offset_in_item) < WAY_NEAR {
            self.list_state.remeasure_items(top.item_ix.saturating_sub(WAY_ROWS)..top.item_ix);
            #[cfg(test)]
            KEPT_FRESH.with(|count| count.set(count.get() + 1));
        }
    }

    /// The rows that may be in sight in the frame that is about to be laid out: from the one at the top to the first one that starts at or past the foot of the box by the heights that the
    /// list keeps, or to the end of the list where a row that is not measured comes before that (its height is not known, so what follows it may be in sight). Every row of a list that
    /// follows its end, or that has not been laid out yet, may be. A row outside this is one that the list lays out for its overdraw only, to measure and keep and not to paint
    /// (`motion::out_of_sight`), and nobody sees what it does while it is laid out. The list's padding is left out of the reckoning, which can only put a row in sight that is not.
    fn rows_in_sight(&self) -> Range<usize> {
        let list = &self.list_state;
        let count = list.item_count();
        let viewport = list.viewport_bounds();
        if list.is_following_tail() || viewport.size.height <= px(0.0) {
            return 0..count;
        }
        let first = list.logical_scroll_top().item_ix;
        let mut past = count;
        for row in first..count {
            match list.bounds_for_item(row) {
                Some(at) if at.top() >= viewport.bottom() => {
                    past = row;
                    break;
                }
                Some(_) => {}
                None => break,
            }
        }
        first..past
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
        self.jumps.excuse();
        self.wheel.cancel();
        self.held = None;
        self.selected = None;
        cx.notify();
        true
    }

    /// A press on a row that opens or shuts something under it: the list lets go of the end that it follows, so that the pressed row stays where the pointer is and what it opens grows
    /// below it. A list that follows its end keeps the END where it stands and carries the row up by whatever grows under it, out of sight or under what sticks to the top, where a second press
    /// has nothing to land on. Cursor's list does what this does: before a row's disclosure changes it swaps the pin to the bottom for an anchor on that row, at its distance from the top of the box,
    /// and the pin comes back only when the reader scrolls to the bottom. A list that does not follow has nothing to let go of and stays as it is.
    ///
    /// The list takes the end back at the end of any layout that stands at the bottom of the rows, and the first frames of a card that opens do (it is no taller yet than the row was). So where motion is
    /// wanted the list is held off the end in each frame for as long as the row moves (`SETTLE`, as long as `keep_fresh` measures the rows again), and in the frame in which that time is up too: the
    /// frame before it may have taken the end at a card that had not grown, and a frame that comes late (a stall, a stepped clock) finds the card whole. A hand that moves the list, or a way to
    /// the end (`scroll_to_end`), lets the hold go; once it has, the list follows the end again wherever the end is in view (the card is shut, or fits), and nowhere else.
    pub fn press(&mut self, cx: &mut Context<Self>) {
        self.list_state.pause_following_tail();
        self.held = crate::widgets::moves().then(|| (crate::widgets::now() + SETTLE, self.touch.0.get().0));
        // The press has the list now: words that were selected do not give it the end back over the row that it opens (`keep_selected`).
        self.selected = None;
        cx.notify();
    }

    /// Before a frame is laid out: while a press holds the list (`press`) it does not follow its end in this frame either, whatever the layout before it did. True while the hold has more frames to
    /// ask for. The frame in which the time is up is held as well and is the last: the layout before it took the end if it stood at the bottom with the card not yet grown, and this one finds the
    /// card as it is by now, so that the row stays and the end is out of sight unless the card fits. The frame after it is laid out with the list free to take the end, so that a Thread that
    /// stands at its end once the row has settled follows it. A hand that moved the list has the list: nothing is held for it.
    fn keep_held(&mut self, now: Instant) -> bool {
        let Some((until, hand)) = self.held else { return false };
        if self.touch.0.get().0 != hand {
            self.held = None;
            return false;
        }
        self.list_state.pause_following_tail();
        if now >= until {
            self.held = None;
            return false;
        }
        true
    }

    /// Before a frame is laid out: while words of the Thread are selected and the Thread says so (`with_hold`), the list does not follow its end in this frame. The window keeps the two ends of
    /// a selection only while the rows that have them are drawn, so an answer that is written, which takes the end of the list and with it the rows of an older answer out of sight in a few
    /// frames, would take the selection too. The list stands where it is until the selection is let go (a copy, a quote, Escape, a press elsewhere), and the way back to the latest is the
    /// pill's, as it is for a reader who went up. True while it holds.
    ///
    /// A list that followed its end when the words were selected follows it again in the first frame in which they are let go, and is at the latest row. A reader who moved the list while
    /// they were held has it, and so does a jump that was made on purpose (`selected` is cleared by the movers); a list that did not follow stays where it is. Not under a press: the words
    /// are let go by a press (the kit clears them as it begins), which may be the click of a button of the bar over them, whose bar goes when the rows move (`ChatView::selection_menu`), or
    /// the beginning of the next selection, which is made on the rows as they stand. The end is taken in the first frame after the button is up (`watch_press` asks for it), unless
    /// words are selected again then, which hold the list as they did before.
    fn keep_selected(&mut self, hold: bool) -> bool {
        let hand = self.touch.0.get().0;
        if hold {
            // The same selection from one frame to the next, with no hand between them, keeps what the list was doing when it began; a hand that moved the list begins it anew.
            if self.selected.is_none_or(|then| then.hand != hand) {
                self.selected = Some(Selected { followed: self.list_state.is_following_tail(), hand });
            }
            self.list_state.pause_following_tail();
            return true;
        }
        if !self.pressed.get()
            && let Some(then) = self.selected.take()
            && retakes_the_end(then, hand, self.held.is_some() || self.pinned.is_some())
        {
            self.list_state.set_follow_mode(FollowMode::Tail);
            self.list_state.scroll_to_end();
            self.jumps.excuse();
        }
        false
    }

    /// Before a frame is laid out: a list that does not follow its end but stands within `RETAKE` points of it, and that no hand has touched for `IDLE`, follows it again (`takes_the_end_back`),
    /// so that what the frame that is being laid out has grown at the end is followed too. `busy` is a move of the wheel or a key that is on its way, which has the list; `allowed` is
    /// whether this list takes its end back by itself (`with_idle_relatch`), and a press that holds the list (`press`) keeps it too. True when the end was taken.
    fn relatch(&mut self, now: Instant, busy: bool, allowed: bool) -> bool {
        if !allowed || busy || self.held.is_some() || self.pinned.is_some() || self.list_state.is_following_tail() {
            return false;
        }
        let hand_idle = self.touch.0.get().1.map(|at| now.saturating_duration_since(at));
        if !takes_the_end_back(self.below(), hand_idle) {
            return false;
        }
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        self.jumps.excuse();
        true
    }

    /// The list is taken `distance` points on, later in the conversation when it is more than nothing, earlier when it is less (which also ends the follow of
    /// the end, as a hand's wheel does). It asks for no frame: the one that is being drawn, or the one that asked for it, takes the list from here.
    pub fn scroll_by(&self, distance: f32) {
        self.jumps.gave(distance);
        self.touch.moved(distance);
        super::slow_frames::moved();
        self.list_state.scroll_by(px(distance));
    }

    /// The list is taken `distance` points on (earlier in the conversation where it is less than nothing) with no hand in it: the correction that the Thread makes so that the row that was
    /// being read stands where it stood when rows were built over it (`Spans::take_hold`). The frame is no jump, and a frame is asked for.
    pub(in crate::chat_ui) fn nudge(&mut self, distance: f32, cx: &mut Context<Self>) {
        self.jumps.excuse();
        self.list_state.scroll_by(px(distance));
        cx.notify();
    }

    /// The list follows its end again, and is at the latest row.
    pub fn scroll_to_end(&mut self, cx: &mut Context<Self>) {
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        self.pinned = None;
        self.jumps.excuse();
        self.wheel.cancel();
        self.held = None;
        self.selected = None;
        cx.notify();
    }

    /// A page is held on the row `row`: the list is put on it with its top at the top of the box, and it does not follow its end from here on (the rows under the page are laid out
    /// forward from it, and the room that the box has left under them is the last row's, `page`). Whatever moves the list from here, the reader's hand or a jump, is no part of the page:
    /// it is not taken back to it. The put is not a jump of the page that the record of one is to say (`scroll_jumps`): the reader sent the message.
    pub(in crate::chat_ui) fn hold_page(&mut self, row: usize, cx: &mut Context<Self>) {
        if row >= self.list_state.item_count() {
            return;
        }
        self.list_state.set_follow_mode(FollowMode::Normal);
        self.list_state.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
        self.pinned = Some(row);
        self.jumps.excuse();
        self.wheel.cancel();
        self.held = None;
        self.selected = None;
        cx.notify();
    }

    /// The page is given up, and the list is what it was before it: the list follows its end from the latest row when `to_end`; where it is not, it stands where it stands and does not
    /// follow (a reader who moved the list off the page keeps his place); `quiet` is for a list that something else has taken from the page already (its end is followed, or its rows are
    /// others), which is left as it is.
    pub(in crate::chat_ui) fn end_page(&mut self, how: PageEnd, cx: &mut Context<Self>) {
        if self.pinned.take().is_none() {
            return;
        }
        match how {
            PageEnd::Follow => self.scroll_to_end(cx),
            PageEnd::Stay => {
                let top = self.list_state.logical_scroll_top();
                self.list_state.set_follow_mode(FollowMode::Tail);
                self.list_state.scroll_to(top);
                cx.notify();
            }
            PageEnd::Quiet => {}
        }
    }

    /// What is left of a move that is on its way (a wheel, a page key, a jump) is let go of, and the rows stay where they are: another mover has the list.
    pub(in crate::chat_ui) fn let_go(&mut self) {
        self.wheel.cancel();
    }

    /// `scroll_to_item_at`, as a move where the way is known and motion is wanted (`glide_to`): the list is taken to the row and put on it exactly when the move is
    /// over. Where it is not, the list is put on it at once, as `scroll_to_item_at` does. False, with nothing changed, when there is no such row.
    pub(in crate::chat_ui) fn glide_to_item_at(&mut self, index: usize, inset: f32, cx: &mut Context<Self>) -> bool {
        if index >= self.list_state.item_count() {
            return false;
        }
        self.glide_to(Landing::Row { item: index, inset: inset.max(0.0) }, cx) || self.scroll_to_item_at(index, inset, cx)
    }

    /// `scroll_to_end`, as a move where the way is known and motion is wanted: the list follows its end again when the move is over.
    pub(in crate::chat_ui) fn glide_to_end(&mut self, cx: &mut Context<Self>) {
        if !self.glide_to(Landing::End, cx) {
            self.scroll_to_end(cx);
        }
    }

    /// The list goes to its first row, as a move where the way is known and motion is wanted. False when the list has no row.
    pub(in crate::chat_ui) fn glide_to_start(&mut self, cx: &mut Context<Self>) -> bool {
        self.glide_to_item_at(0, 0.0, cx)
    }

    /// A press of a page key at `now`: the list is taken a page towards the end of the Thread when `down`, towards its start when not, as a move that a press
    /// on its way goes on from (the pages add up; a press the other way turns it). More of a page at the pace of a key that is held (`jump::Pager`). True when
    /// the list took it: false where it has no room to go that way, and the key is left to whoever is next in line.
    pub(in crate::chat_ui) fn page_key(&mut self, down: bool, now: Instant, cx: &mut Context<Self>) -> bool {
        let page = self.page();
        let by = self.pager.pages(down, now) * page * if down { 1.0 } else { -1.0 };
        if page <= 0.0 || !self.wheel.tick_with(wheel::page_spring(), by, self.room(), now) {
            return false;
        }
        // Where motion is not wanted the move is all given at once: the key is the page, and a script reads it in the frame after.
        if !crate::widgets::moves() {
            self.wheel_frame(now);
        }
        cx.notify();
        true
    }

    /// The list as it stands: how far it can go each way, with the padding of the last frame in it.
    fn room(&self) -> Room {
        room_of(&self.list_state, self.padding)
    }

    /// How far a page key takes the list: its height less the margin that keeps the last line that was read in sight. Nought before the first frame.
    pub(in crate::chat_ui) fn page(&self) -> f32 {
        jump::page_length(f32::from(self.list_state.viewport_bounds().size.height))
    }

    /// Where the row at `item` stands, `inset` points into it, counted from the start of the rows in the heights that the list has: where `scroll_to` would put the
    /// list. The list does not tell it for a row above the one that is in view, so it is put there and back; no frame is drawn between, and the follow of the end,
    /// which a put stops, is begun again.
    fn place_of(&self, item: usize, inset: f32) -> f32 {
        let list = &self.list_state;
        let (was, follows) = (list.logical_scroll_top(), list.is_following_tail());
        list.scroll_to(ListOffset { item_ix: item, offset_in_item: px(inset) });
        let place = -f32::from(list.scroll_px_offset_for_scrollbar().y);
        if follows {
            list.set_follow_mode(FollowMode::Tail);
        } else {
            list.scroll_to(was);
        }
        place
    }

    /// The list is taken to `land` as a move, if motion is wanted and the way is one to glide (`jump::way`): true, with the move begun. False, with nothing changed,
    /// where the caller is to put the list there at once.
    fn glide_to(&mut self, land: Landing, cx: &mut Context<Self>) -> bool {
        if !crate::widgets::moves() || self.page() <= 0.0 {
            return false;
        }
        let room = self.room();
        let (from, end) = (room.up, room.up + room.down);
        let top = self.list_state.logical_scroll_top();
        let (to, rows) = match land {
            Landing::End => (end, self.list_state.item_count().saturating_sub(top.item_ix)),
            Landing::Row { item, inset } => (self.place_of(item, inset).clamp(0.0, end), item.abs_diff(top.item_ix)),
        };
        let Way::Glide { first, by } = jump::way(from, to, self.page(), rows) else {
            return false;
        };
        if let Some(first) = first {
            // Too far to be seen: the list is put one page short of the end of the way, and that page is the move.
            self.wheel.cancel();
            self.jumps.excuse();
            self.list_state.set_offset_from_scrollbar(point(px(0.), px(-first)));
        }
        self.wheel.go(by, land, crate::widgets::now());
        cx.notify();
        true
    }

    /// What the glide of a mouse wheel gives the list in the frame that is drawn at `now`, if one is on its way (`wheel`). True while it has more to give,
    /// so that the frame that is being drawn asks for the next. It asks for none itself and notifies nothing: it is called from the draw of the list. A jump that
    /// is over puts the list on its place here, in the frame in which the last of the move is given.
    fn wheel_frame(&mut self, now: Instant) -> bool {
        // A jump to the end goes to where the end is in this frame (`Wheel::chase_end`): what the agent wrote or ran since the jump began has grown it, and the list is not left to be
        // put on the end by all of that in one frame when the move is over.
        if self.wheel.is_jumping_to_end() {
            let down = self.room().down;
            self.wheel.chase_end(down, now);
        }
        let step = self.wheel.step(now);
        if step.by != 0.0 {
            self.scroll_by(step.by);
        }
        if step.land.is_some() {
            self.jumps.excuse();
        }
        match step.land {
            Some(Landing::Row { item, inset }) => self.list_state.scroll_to(ListOffset { item_ix: item, offset_in_item: px(inset) }),
            Some(Landing::End) => {
                self.list_state.set_follow_mode(FollowMode::Tail);
                self.list_state.scroll_to_end();
            }
            None => {}
        }
        step.more
    }

    /// Whether the glide of a mouse wheel is on its way.
    #[cfg(test)]
    pub(in crate::chat_ui) fn wheel_goes(&self) -> bool {
        self.wheel.is_going()
    }

    /// Where the list stands, in points from the start of its rows (nought where they fit in the box): what a test reads of a jump or of a page key.
    #[cfg(test)]
    pub(in crate::chat_ui) fn place(&self) -> f32 {
        self.room().up
    }

    /// Every row is measured in the next frame, as in a list that the reader has been through from its start to its end: the places of the rows are then the true
    /// ones, and a way over them is known. A list measures the rows that it draws and no others, so a test that wants a known way asks for this.
    #[cfg(test)]
    pub(in crate::chat_ui) fn measure_every_row(&self) {
        let _ = self.list_state.clone().measure_all();
    }

    /// From what height to what height, in the window, the list keeps the row `row` as of its last frame: none for a row above the one at the top and for one that
    /// is not measured. It is where the row is painted, since the list lays out and paints from what it keeps; a test of a walk reads every row from the one at the top
    /// down in each frame, which no element of the row has to say.
    #[cfg(test)]
    pub(in crate::chat_ui) fn row_span(&self, row: usize) -> Option<(f32, f32)> {
        self.list_state.bounds_for_item(row).map(|bounds| (f32::from(bounds.top()), f32::from(bounds.bottom())))
    }

    /// How tall the list keeps each of the `count` rows over `row`, the nearest first: what it has of them, measured or not (nought for a row that was never in sight).
    #[cfg(test)]
    pub(in crate::chat_ui) fn kept_above(&self, row: usize, count: usize) -> Vec<f32> {
        (row.saturating_sub(count)..row).rev().map(|at| self.place_of(at + 1, 0.0) - self.place_of(at, 0.0)).collect()
    }

    /// The list is taken `by` points on behind the back of the hand's count and with `why` said as its cause: what a jump that no hand made looks like to the record, for a test
    /// of it. It asks for no frame; the one that is drawn next sees the rows where they are.
    #[cfg(test)]
    pub(in crate::chat_ui) fn stand_in_jump(&mut self, by: f32, why: &'static str) {
        self.jumps.cause(why);
        self.list_state.scroll_by(px(by));
    }

    /// The rows in sight are looked at `times` times over, as the frame does once: what a test measures the cost of the record by. How many rows the last look read.
    #[cfg(test)]
    pub(in crate::chat_ui) fn look_times(&mut self, times: usize) -> usize {
        let name = ElementId::from("chat-list");
        for _ in 0..times {
            self.jumps.look(&self.list_state, self.padding, &name, &|_| "other");
        }
        self.jumps.rows_read()
    }

    /// The reads that a look makes of the list and nothing else (its box, its place, whether it follows its end, and the rows in sight down to the foot of the box), `times` times
    /// over, and how many rows the last of them read: the yardstick that a test sets the cost of `look_times` beside, on the same thread right before it.
    #[cfg(test)]
    pub(in crate::chat_ui) fn read_times(&self, times: usize) -> usize {
        let mut read = 0;
        for _ in 0..times {
            let viewport = self.list_state.viewport_bounds();
            let at = self.list_state.logical_scroll_top();
            let (head, foot) = (f32::from(viewport.top()), f32::from(viewport.bottom()));
            std::hint::black_box((self.list_state.is_following_tail(), self.list_state.max_offset_for_scrollbar()));
            read = 0;
            for row in at.item_ix..(at.item_ix + super::scroll_jumps::LOOKED).min(self.list_state.item_count()) {
                let Some(bounds) = self.list_state.bounds_for_item(row) else { break };
                read += 1;
                std::hint::black_box(f32::from(bounds.top()) - head);
                if f32::from(bounds.bottom()) >= foot {
                    break;
                }
            }
        }
        read
    }

    fn valid_range(&self, range: &Range<usize>) -> bool {
        range.start <= range.end && range.end <= self.list_state.item_count()
    }
}

/// How near the end a hand that goes down is let to come before the list takes the end again and follows it: the library asks for one point, and a
/// hand that turns the wheel does not stop on one (`Padded::set_offset`). It is also how near the end the way back to the latest counts the reader as being at it
/// (`MessageScrollerState::below`, `Page::pill`): the list and the button read the one measure, so that the button is not there where the list would follow the end.
pub(super) const RETAKE: f32 = 4.0;

/// How long a reader's hand must have been off the list before a list that it left within `RETAKE` points of its end takes the end back by itself: Cursor's window for the reader's own
/// input (`userInputWindowMs`, 250 ms, `bottom-pin`). Inside it the list is the reader's and nothing is taken.
const IDLE: Duration = Duration::from_millis(250);

/// Whether a list that does not follow its end takes it back in this frame (`MessageScrollerState::relatch`): it stands short of the end by no more than `RETAKE` points (on the end it is
/// the library's, which takes it itself) and the reader's hand has been off it for `IDLE`, or has never been on it. Cursor's list does this and calls it being idle at the bottom
/// (`bottom-pin`: within `nearBottomThresholdPx`, 4, with no input for 250 ms the pin is taken again). The first step of a hand upward lets go of the end however small it is, and the
/// library takes the end back only within ONE point, so a pad that rests and drifts by two or three points left the Thread standing short of an end that it followed no more, with no way
/// back to the latest to say so (the way back stays down within `RETAKE`): what the agent wrote or ran after that grew below the box until it was a card away.
fn takes_the_end_back(below: f32, hand_idle: Option<Duration>) -> bool {
    below > 0.0 && below <= RETAKE && hand_idle.is_none_or(|idle| idle >= IDLE)
}

/// How many times the reader's hand has moved the list, and when it did last: a turn of the wheel, a drag of the scroll bar, a page key, a glide that a key or a
/// button began. What the window itself does to the list (a row that grows, a box that changes, a page that puts its message at its line) is none of these. The way
/// back to the latest asks whether a hand has moved the list since a page began (`Page::pill`), and its record keeps how long ago it did (`pill_flips`).
#[derive(Clone, Default)]
pub(super) struct Touch(Rc<Cell<(u32, Option<Instant>)>>);

impl Touch {
    /// A hand moved the list by `by` points: nothing is counted for a hand that moved it by nothing (a wheel turned at the end of the rows).
    fn moved(&self, by: f32) {
        if by != 0.0 {
            let (count, _) = self.0.get();
            self.0.set((count.wrapping_add(1), Some(crate::widgets::now())));
        }
    }
}

/// The list as the wheel handler (`ScrollBounce`) sees it: the range of the scroll is the range of the LIST, with its padding in it. Everything else is the list's.
#[derive(Clone)]
struct Padded {
    list: ListState,
    /// The padding over the first row and under the last, together.
    padding: Pixels,
    /// Where what the hand gives is counted (`scroll_jumps`).
    hand: Hand,
    /// Where it is counted that a hand moved the list (`Touch`).
    touch: Touch,
}

impl Padded {
    /// How far the list can still go from where it stands, each way, the padding counted (`room_of`).
    fn room(&self) -> Room {
        room_of(&self.list, f32::from(self.padding))
    }
}

/// How far a list can still go from where it stands, each way, with `padding` points of padding over its first row and under its last counted: nothing where the
/// rows fit in the box, as the handler measures it (it lets the wheel through there).
fn room_of(list: &ListState, padding: f32) -> Room {
    let rows = list.max_offset_for_scrollbar().y;
    if rows <= px(0.) {
        return Room::default();
    }
    let end = f32::from(rows) + padding;
    let from = (-f32::from(list.scroll_px_offset_for_scrollbar().y)).clamp(0.0, end);
    Room { up: from, down: end - from }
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
        let given = f32::from((if taken { end } else { to }) - from);
        self.hand.give(given);
        self.touch.moved(given);
        super::slow_frames::moved();
        self.list.set_offset_from_scrollbar(if taken { point(px(0.), -end) } else { offset });
    }

    /// The handler recovers the range as `content_size - viewport`: here that is the rows' range and the padding, for a list whose rows are more
    /// than its box. Where the rows alone fit, the range stays nought and the handler lets the event through to the list's own, which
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

/// How much of the end of the list is blank, in points, asked when it is wanted: the Thread says it from what its rows laid in the frame (`MessageScroller::with_blank`).
pub type Blank = Rc<dyn Fn() -> f32>;

/// How tall the content is that the scrollbar of the Thread measures, in points: the rows of the list (`content`, which is the box itself where they fit in it) less the
/// `blank` under their end, and never less than the box, so that where the rows fit in it there is nothing for a thumb to say.
fn thumb_content(viewport: f32, content: f32, blank: f32) -> f32 {
    (content - blank.max(0.0)).max(viewport)
}

/// The list as the library's scrollbar sees it: its box and its place as they are, and its rows without the blank that the Thread keeps under their end (`rest::under`: the
/// room that lets a message stand at the top of a short Thread, or an answer's end rest above the foot). The blank is no Thread. Counted, it made the content of a Thread
/// that fits in its box taller than the box, and the library's thumb came up at the side whenever the page moved the list to the message just sent, though everything was
/// in sight (the owner's A979k, `window_tests/short_thread_scrollbar.rs`). The page, the wheel and the pill read the list itself and keep the blank in their reckoning.
///
/// Where some row of the list was never drawn at this width, the list's content is short of it and the thumb is too long and moves as rows are drawn, so the numbers are the heights that
/// the rows were drawn at and the mean of them for the rest (`hints`). The list is not told them: it keeps its rows, its place and its moves as it did.
#[derive(Clone)]
struct Thumb {
    list: ListState,
    /// The blank under the end of the last row in this frame, in points, as the rows laid it: asked when the scrollbar measures, which is after the list has laid its rows out.
    blank: Blank,
    /// Where what the hand gives is counted (`scroll_jumps`).
    hand: Hand,
    /// The heights of the rows that were drawn.
    hints: Rc<RefCell<Hints>>,
    /// Where it is counted that a hand moved the list (`Touch`).
    touch: Touch,
}

impl Thumb {
    /// The box of the list, the content that the scrollbar measures before the blank is taken off, and how far the list stands in it (`hints::numbers`).
    fn numbers(&self) -> (f32, f32, f32) {
        hints::numbers(&self.list, &self.hints.borrow())
    }
}

impl ScrollbarHandle for Thumb {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.list.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        let (_, _, offset) = self.numbers();
        point(px(0.), px(-offset))
    }

    /// The list is put where the thumb says. Where the numbers are the hints', that is a row and a distance into it (or the end, which the list follows), since the list's own way from
    /// a place of the scrollbar to a row counts the rows that it has measured and so cannot reach one that was never drawn; elsewhere it is the list's own.
    fn set_offset(&self, offset: Point<Pixels>) {
        let to = -f32::from(offset.y);
        let spot = hints::spot(&self.list, &self.hints.borrow(), to);
        match spot {
            Some(spot) => {
                let (_, _, from) = self.numbers();
                self.hand.give(to - from);
                self.touch.moved(to - from);
                super::slow_frames::moved();
                match spot {
                    Spot::End => self.list.set_offset_from_scrollbar(point(px(0.), px(-hints::BEYOND))),
                    Spot::Row { item, inset } => self.list.scroll_to(ListOffset { item_ix: item, offset_in_item: px(inset) }),
                }
            }
            None => {
                let given = f32::from(self.list.scroll_px_offset_for_scrollbar().y - offset.y);
                self.hand.give(given);
                self.touch.moved(given);
                super::slow_frames::moved();
                self.list.set_offset_from_scrollbar(offset);
            }
        }
    }

    fn content_size(&self) -> Size<Pixels> {
        let (viewport, content, _) = self.numbers();
        Size { width: self.list.viewport_bounds().size.width, height: px(thumb_content(viewport, content, (self.blank)())) }
    }

    fn start_drag(&self) {
        hints::hold(&self.list, &mut self.hints.borrow_mut());
        ScrollbarHandle::start_drag(&self.list);
    }

    fn end_drag(&self) {
        self.hints.borrow_mut().release();
        ScrollbarHandle::end_drag(&self.list);
    }
}

/// The range that the library's handler would have measured, for the tests that must show the jump it makes (`scroll_proof`): asked for by the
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

/// How many rows the list asked for since the count was last taken: for the tests that say what a frame costs (`window_tests/wheel_glide`).
#[cfg(test)]
pub(super) mod rows_asked {
    use std::cell::Cell;

    thread_local! {
        static ASKED: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn one() {
        ASKED.set(ASKED.get() + 1);
    }

    /// The count, and a count from nought again.
    pub(in crate::chat_ui) fn take() -> usize {
        ASKED.replace(0)
    }
}

/// How many times the wheel's handler updated the state of the list to let go of a glide for a finger of a pad, since the count was last taken: a finger over a list at rest
/// leaves the state alone and a finger over a glide lets go of it (`window_tests/wheel_pad_at_rest`). An update that changes nothing is invisible to the list, so only a count sees it.
#[cfg(test)]
pub(super) mod pad_lets_go {
    use std::cell::Cell;

    thread_local! {
        static LET_GO: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn one() {
        LET_GO.set(LET_GO.get() + 1);
    }

    /// The count, and a count from nought again.
    pub(in crate::chat_ui) fn take() -> usize {
        LET_GO.replace(0)
    }
}

/// The band held still, for the runs that measure what a HAND moves the rows by (`scroll_way_back`): the band is a motion of its own, which goes out past the end for an
/// event that is more than the way and comes back (`thread_rubber_band` pins that, with the same event), and a frame in which it goes is not a frame in which the hand moved
/// the rows. Asked for by `ask`, until the guard is dropped.
#[cfg(test)]
pub(super) mod band_still {
    use std::cell::Cell;

    thread_local! {
        static ASKED: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn asked() -> bool {
        ASKED.get()
    }

    /// The band held still, until the guard is dropped.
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

/// What tells the kind of the row at an index, as one word of `scroll_jumps::KINDS`.
type RowKind = Box<dyn Fn(usize, &App) -> &'static str>;

/// A virtualized list of rows with a scrollbar and a way back to the latest.
#[derive(IntoElement)]
pub struct MessageScroller {
    id: ElementId,
    state: Entity<MessageScrollerState>,
    renderer: RowRenderer,
    /// The padding over the first row and under the last (none unless `with_list_padding` says).
    padding: (Pixels, Pixels),
    /// The room that the Thread keeps under its end, told to the log of a hand and left out of what the scrollbar measures (`with_log_room`, `Thumb`).
    logged_room: f32,
    /// What the rows laid under their end in this frame, where the Thread says it (`with_blank`); else the room that `with_log_room` said.
    blank_now: Option<Blank>,
    row_style: StyleRefinement,
    jump_button_renderer: Option<Box<dyn FnOnce(Button) -> AnyElement>>,
    jump_button_transition: Duration,
    jump_button: bool,
    jump_button_label: SharedString,
    /// How the foot lets go of the rows while the way back is up (`with_foot`); none: the rows reach the foot, as the library's list has them.
    foot: Option<Foot>,
    /// What kind of row the row at a number is, for the record of a page that jumped (`with_kind`); none: every row is `other`.
    kind: Option<RowKind>,
    /// The same for the record of the frames that were slow (`with_slow_kind`), which tells more kinds.
    slow_kind: Option<super::slow_frames::Kind>,
    /// What a screen reader calls the list (`with_reader_name`); none: the list has no name.
    reader_name: Option<SharedString>,
    /// Whether a list that stands within `RETAKE` points of its end, with no hand on it for `IDLE`, takes the end back in this frame (`with_idle_relatch`, `MessageScrollerState::relatch`).
    relatch: bool,
    /// Whether the list stands where it is, and does not follow its end, while it is said so (`with_hold`, `MessageScrollerState::keep_selected`).
    hold: bool,
    /// What the rows say to the page that is held (`with_page`); none: the rows are laid out as they are.
    page: Option<Rc<page::Shared>>,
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
            blank_now: None,
            row_style: StyleRefinement::default(),
            jump_button_renderer: None,
            jump_button_transition: JUMP_BUTTON_TRANSITION,
            jump_button: true,
            jump_button_label: tr!("Jump to latest").into(),
            foot: None,
            kind: None,
            slow_kind: None,
            reader_name: None,
            relatch: false,
            hold: false,
            page: None,
        }
    }

    /// The rows tell `page` how tall they are, and the last of them has the room that a page held on the list wants (`page`). Nothing is changed in a frame in which no page is held.
    pub fn with_page(mut self, page: Rc<page::Shared>) -> Self {
        self.page = Some(page);
        self
    }

    /// The list takes its end back by itself when a hand left it a few points short of it and has been off it for `IDLE` (`takes_the_end_back`).
    pub fn with_idle_relatch(mut self) -> Self {
        self.relatch = true;
        self
    }

    /// The list does not follow its end in a frame for which `hold` is true (words of it are selected: `MessageScrollerState::keep_selected`), and follows it again in the first frame
    /// after, if it did when the hold began.
    pub fn with_hold(mut self, hold: bool) -> Self {
        self.hold = hold;
        self
    }

    /// What a screen reader calls the list when it comes into it: the list is a log to the reader, and a log that has no name is only a group.
    pub fn with_reader_name(mut self, name: impl Into<SharedString>) -> Self {
        self.reader_name = Some(name.into());
        self
    }

    /// What kind of row the row at a number is, as one word of `scroll_jumps::KINDS`: the record of a page that jumped tells it beside the number of the row that was judged. The scroller
    /// holds the rows only as numbers, and the owner of the list is the one who knows what each of them is; the function is asked only for a frame that jumped.
    pub fn with_kind(mut self, kind: impl Fn(usize, &App) -> &'static str + 'static) -> Self {
        self.kind = Some(Box::new(kind));
        self
    }

    /// What kind of row the row at a number is, as one word of `slow_frames::KINDS`: the record of the frames that were slow tells how many rows of each kind the frame asked for
    /// (`slow_frames`). It is asked of a frame that was slow, after the frame, and never otherwise.
    pub fn with_slow_kind(mut self, kind: impl Fn(usize, &App) -> &'static str + 'static) -> Self {
        self.slow_kind = Some(std::rc::Rc::new(kind));
        self
    }

    /// The foot of the list lets go of its rows while the way back to the latest is up (see `Foot`): a soft band of the pane's colour over them where
    /// there is one, or the rows cut `ZONE` over the foot where there is none. It comes and goes with the way back, in the same time. The ground takes
    /// no press (the rows under it are not drawn there) and leaves the wheel to the list.
    pub fn with_foot(mut self, foot: Foot) -> Self {
        self.foot = Some(foot);
        self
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
    /// this one has what it is given). The handler that covers the list is told it too (see `Padded`), which is the reason this takes the two
    /// lengths and not a style as the library's `with_list_style` does.
    pub fn with_list_padding(mut self, top: Pixels, bottom: Pixels) -> Self {
        self.padding = (top, bottom);
        self
    }

    /// The room under the end of the list that the frame meant: for the log of a hand (`scroll_log`, read only where the log is on) and for the scrollbar, which does not
    /// count it as Thread (`Thumb`).
    pub fn with_log_room(mut self, room: f32) -> Self {
        self.logged_room = room;
        self
    }

    /// How much of the end of the list was laid as blank in this frame (the space under the last row and the room of a page), asked when the scrollbar is measured: a thumb that took the
    /// room that was planned before the rows were laid out would move for a frame when the two differ.
    pub fn with_blank(mut self, blank: impl Fn() -> f32 + 'static) -> Self {
        self.blank_now = Some(Rc::new(blank));
        self
    }

    /// The wrapper around every row, full width.
    pub fn with_row_style(mut self, style: StyleRefinement) -> Self {
        self.row_style = style;
        self
    }

    /// The renderer can place a badge beside the button, outside its clipped content.
    pub fn with_jump_button_renderer(mut self, renderer: impl FnOnce(Button) -> AnyElement + 'static) -> Self {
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
        // The glide of a mouse wheel gives the list what is due of it in this frame, before the list is read and laid out, and asks for the next frame while
        // it has more to give (a scripted run steps its clock by hand and asks for none).
        let padding = f32::from(self.padding.0 + self.padding.1);
        let blank: Blank = self.blank_now.clone().unwrap_or_else(|| {
            let planned = self.logged_room.max(0.0);
            Rc::new(move || planned)
        });
        let kind = self.kind;
        let slow_kind = self.slow_kind;
        let idle_relatch = self.relatch;
        let hold = self.hold;
        let (more, sight) = self.state.update(cx, |state, cx| {
            state.padding = padding;
            state.padding_top = f32::from(self.padding.0);
            state.blank = blank.clone();
            let more = state.wheel_frame(crate::widgets::now());
            // A press on a row holds the list off its end while the row moves (`press`), before the list is read: the layout that ended the frame before may have taken the end again.
            let held = state.keep_held(crate::widgets::now());
            // Words that are selected keep it off the end too (`keep_selected`): no frame is asked for them, and the list does not take the end back (`relatch`) while they are.
            let selected = state.keep_selected(hold);
            // A list that a hand left a few points short of its end and has not touched since takes the end back before it is laid out, so that what has grown at the end in this frame is followed.
            state.relatch(crate::widgets::now(), more || held || selected, idle_relatch);
            // The rows in sight as the last frame laid them out, moved by what the hand gave since: a page that jumped is told to the record (`scroll_jumps`), with the kind of its row.
            state.jumps.look(&state.list_state, padding, &root_id, &|row| kind.as_ref().map_or("other", |kind| kind(row, cx)));
            state.keep_fresh(crate::widgets::now());
            // Which rows this frame lays out for the overdraw only, as the list stands now that the hand and the glide have moved it.
            (more || held, state.rows_in_sight())
        });
        if more && !crate::widgets::step_mode() {
            window.request_animation_frame();
        }
        // The record of the frames that were slow (`slow_frames`): where a hand moved this list, the rows that the frame asks for are noted and the frame is looked at when it is over.
        super::slow_frames::watch(&root_id, &sight, window.is_visible(), slow_kind, cx);
        let glide_state = self.state.clone();
        let (list_state, scrolled_up, reflow, hand, hints, touch, pressed) = {
            let state = self.state.read(cx);
            (state.list_state.clone(), state.is_scrolled_up(), state.reflow.clone(), state.jumps.hand(), state.hints.clone(), state.touch.clone(), state.pressed.clone())
        };
        let show_jump_button = self.jump_button && scrolled_up;
        let jump_button_visibility = if self.jump_button {
            transition((root_id.clone(), "jump-button-visibility"), if show_jump_button { 1. } else { 0. }, Transition::new(self.jump_button_transition), window, cx)
        } else {
            0.
        };
        // The foot comes and goes with the way back, over the same time. Where it has no colour to fade into, the rows are cut by what draws them, as far
        // over the foot as this says (the cell is read when the rows are painted, which is after this).
        if let Some(foot) = &self.foot {
            foot.rise.set(if foot.ground.is_none() { ZONE * jump_button_visibility } else { 0.0 });
        }
        // The soft edges (F04): where the pane has a colour of its own to paint them in (`Foot::ground`; the glass and every plain look have none and draw nothing,
        // as the foot's band does not either), the rows go from whole to gone over `FADE_TOP` points at the top and `FADE` at the foot, at an edge that has more of the list behind it, and
        // are not cut at a line. The foot eases in and out over the table's `NORMAL`, and at once where motion is off (a still picture, a scripted run, reduced motion). The top does not
        // ease: Cursor's Thread turns its top on and off in the moment that the list passes `AT_TOP` points from its first row, and sets no transition on it.
        let glass = self.foot.as_ref().and_then(|foot| foot.glass);
        let soft = self.foot.as_ref().filter(|_| glass.is_none()).and_then(|foot| foot.ground);
        let hairline = glass.and_then(|theme| {
            let below_top = list_state.scroll_px_offset_for_scrollbar().y < px(0.);
            let duration = if below_top && crate::widgets::moves() && !crate::widgets::step_mode() {
                Duration::from_millis(120)
            } else {
                Duration::ZERO
            };
            let opacity = transition((root_id.clone(), "glass-divider"), if below_top { 1. } else { 0. }, Transition::new(duration), window, cx);
            below_top.then(|| crate::design::divider(&theme, crate::design::Tone::Raised).absolute().top_0().left_0().opacity(opacity))
        });
        let (soft_top, soft_foot) = if soft.is_some() {
            // The kit's transition runs on the wall clock, which a run that steps its motion by hand cannot step: there the band is whole or not at once.
            let time = if crate::widgets::moves() && !crate::widgets::step_mode() { crate::design::motion::NORMAL } else { Duration::ZERO };
            let from_the_top = list_state.scroll_px_offset_for_scrollbar().y < px(-AT_TOP);
            (
                if from_the_top { 1. } else { 0. },
                transition((root_id.clone(), "soft-foot"), if scrolled_up { 1. } else { 0. }, Transition::new(time), window, cx),
            )
        } else {
            (0., 0.)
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
        // A button that a renderer dresses says what it is by its own tip (the library's tooltip is not put over it: two cards would stand at once).
        let own_tip = self.jump_button_renderer.is_some();
        let jump_button_renderer = self.jump_button_renderer;
        let mut renderer = self.renderer;

        // Read the count outside the row closure: the list holds a mutable borrow of its state while rendering rows, so the closure must not
        // borrow it again. The count is stable within one render pass.
        let item_count = list_state.item_count();
        let row_reflow = reflow.clone();
        // The padding that the page works its room out from (`page::last_row_min`), and the page itself where one is held: a frame without a page lays the rows out as it always did.
        let page = self.page;
        if let Some(page) = &page {
            page.pad(f32::from(self.padding.0), f32::from(self.padding.1));
        }
        let list = list(list_state.clone(), move |index, window, cx| {
            #[cfg(test)]
            rows_asked::one();
            super::slow_frames::built(index);
            crate::frame_log::count("rows-built");
            // A row that is not among the rows in sight is laid out for the list's overdraw only, and its disclosures are drawn as they are (`motion::out_of_sight`).
            let built = super::motion::out_of_sight(!sight.contains(&index), || renderer(index, window, cx));
            let row = div()
                .w_full()
                .min_w_0()
                .px_3()
                // Spacing between rows only, like a CSS gap: the list's own bottom padding owns the gap after the last row.
                .when(index + 1 < item_count, |this| this.pb_8())
                .refine_style(&row_style)
                .child(built)
                .into_any_element();
            // A row that was on the screen when the pane's width changed is held in a box that goes to its new height (`reflow`); every other row is as it is.
            let row = reflow::wrap(&row_reflow, index, row);
            // A page is held: the row says how tall it is, and the last of them is as tall as the room of the page wants (`page`).
            match &page {
                Some(page) if page.row().is_some() => page::counted(row, index, index + 1 == item_count, page),
                _ => row,
            }
        })
        .size_full()
        .min_h_0()
        .pt(self.padding.0)
        .pb(self.padding.1);
        // Where the pane has no ground to paint, the rows are cut at the foot (`rise`) and under what sticks at the top (`stand`): once, round the whole list, and not in each row,
        // which a renderer that keeps the rows as they were painted and only moves them in the frames that scroll would not keep at the pane's edge (`cursor::trimmed`).
        let list = match self.foot.as_ref().filter(|foot| foot.ground.is_none()) {
            Some(foot) => super::cursor::trimmed(list.into_any_element(), &foot.stand, &foot.rise),
            None => list.into_any_element(),
        };

        let padded = Padded { list: list_state.clone(), padding: self.padding.0 + self.padding.1, hand: hand.clone(), touch: touch.clone() };
        // The band is on where motion is wanted; a run of the tests that measures the hand alone holds it still (`band_still`).
        let band_on = crate::widgets::moves();
        #[cfg(test)]
        let band_on = band_on && !band_still::asked();

        // The list and what listens to the wheel over it: the band's child, so that these listeners paint before the band's own, which takes the wheel after its
        // child has had it. The log of a hand is the first of them, so that it hears an event that a later one takes; the glide of a mouse wheel (`wheel`) paints
        // after the rows, whose boxes ask first (`nested_scroll`), and before the band, which gets what the glide does not take.
        let rows = div()
            .relative()
            .size_full()
            .min_h_0()
            .min_w_0()
            // The mark that reads the heights of the rows before the list forgets them stands before the list: it is prepared first, and knows the new width.
            .child(reflow::probe((root_id.clone(), "reflow").into(), list_state.clone(), reflow, self.padding.0))
            .child(list)
            // The mark that keeps the heights that the list measured for the scrollbar (`hints`) stands after the list: it is prepared once the rows are laid out.
            .child(hints::watch(list_state.clone(), hints.clone()))
            .when_some(log, |this, path| this.child(wheel_log(path)))
            .child(watch_press(self.state.clone(), pressed))
            .child(wheel_glide(glide_state, padded.clone()));

        let viewport = div()
            .id((root_id.clone(), "viewport"))
            // To a reader the list is a log: it moves through the rows in the order they stand. The role announces nothing of what is added to it (that is a live region's
            // to do, and a row that is written word by word would be said again at each word); the line of the work is the one status (`screen_reader`).
            .role(Role::Log)
            .when_some(self.reader_name, |this, name| this.aria_label(name))
            .size_full()
            .min_h_0()
            .min_w_0()
            // The band is the library's own wrapper of a list for the wheel: it scrolls the list for a pad and a wheel, keeps the vertical wheel from leaking into an
            // ancestor scroller, and draws the rows out past an end for a pad that goes on past it, over the range that `Padded` gives it, padding and all. Where
            // motion is not wanted it only stops at the ends.
            .child(ScrollBounce::new((root_id.clone(), "bounce"), &padded, rows).enabled(band_on).motion(band()))
            .child(thread_bar(&Thumb { list: list_state.clone(), blank, hand, hints, touch }, (root_id.clone(), "scrollbar"), tokens.colors.foreground));

        div()
            .id(root_id.clone())
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(viewport)
            .children(hairline)
            // The soft edges, over the rows and under the foot below (whose bare ground covers the soft foot whole while the way back is up). They are pictures: no
            // press, no drag and no wheel is taken by them (`soft_edge`).
            .when_some(soft.filter(|_| soft_top > 0.), |this, ground| this.child(soft_edge(ground, true, soft_top)))
            .when_some(soft.filter(|_| soft_foot > 0.), |this, ground| this.child(soft_edge(ground, false, soft_foot)))
            // The foot, over the rows and under the way back: bare ground for the way back to stand on, and the rows going out over it where the pane has a colour to
            // paint it in. The ground is nothing to press: the rows are not drawn there, so they take no press either (as the way back keeps the pointer from what
            // lies under it); the wheel still goes on to the list.
            .when_some(self.foot.as_ref().filter(|_| self.jump_button && jump_button_visibility > 0.), |this, foot| match foot.ground {
                Some(ground) => this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right(px(SCROLLBAR))
                        .bottom_0()
                        .h(px(ZONE + FADE))
                        .opacity(jump_button_visibility)
                        .flex()
                        .flex_col()
                        .child(crate::probe::named(
                            div().w_full().h(px(FADE)).bg(linear_gradient(180., linear_color_stop(crate::design::fade(ground, 0.0), 0.0), linear_color_stop(ground, 1.0))),
                            || "chat-fade".to_string(),
                        ))
                        .child(crate::probe::named(div().w_full().h(px(ZONE)).bg(ground).block_mouse_except_scroll(), || "chat-fade-ground".to_string())),
                ),
                None => this.child(div().absolute().left_0().right(px(SCROLLBAR)).bottom_0().h(px(ZONE)).block_mouse_except_scroll()),
            })
            .when(self.jump_button && jump_button_visibility > 0., |this| {
                let state = self.state.clone();

                // The way back comes and goes by its opacity alone: it stays where it is while it fades. The kit's own button also rose half a rem as it came, which is a
                // slide, and the button of Cursor's Thread only fades.
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(rems(1.0))
                        .flex()
                        .justify_center()
                        .opacity(jump_button_visibility)
                        .child(
                            // No explicit width or height: an icon-only Button is a square on its own, and a renderer that adds a label or
                            // another size must be able to change the layout.
                            Button::new((root_id, "jump-to-latest"))
                                .secondary()
                                .icon(IconName::ArrowDown)
                                .when(!own_tip, |button| button.tooltip(self.jump_button_label))
                                .shaped(Form::Round)
                                .border_1()
                                .border_color(tokens.colors.border)
                                .bg(tokens.colors.background)
                                .text_color(tokens.colors.foreground)
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |state, cx| state.glide_to_end(cx));
                                })
                                .when(!show_jump_button, |button| button.disabled(true))
                                .map(|button| match jump_button_renderer {
                                    Some(render) => render(button),
                                    None => button.into_any_element(),
                                }),
                        ),
                )
            })
    }
}

/// One soft edge of the list: `FADE_TOP` points at the top or `FADE` at the foot of the pane's own colour, from whole at the edge to clear toward the rows, drawn over them at
/// `visibility` of its strength. Nothing is made to take a press: the element has no listener and holds no hitbox, so a press, a drag, a selection and the wheel
/// go through it to the row under it, which stays whole to the hand where the eye sees it dissolve (the rows are not drawn less, only painted over).
fn soft_edge(ground: Hsla, top: bool, visibility: f32) -> AnyElement {
    let (at_the_edge, toward_the_rows) = (ground, crate::design::fade(ground, 0.0));
    let (from, to) = if top { (at_the_edge, toward_the_rows) } else { (toward_the_rows, at_the_edge) };
    let band = div().absolute().left_0().right(px(SCROLLBAR)).h(px(if top { FADE_TOP } else { FADE })).opacity(visibility).bg(linear_gradient(180., linear_color_stop(from, 0.0), linear_color_stop(to, 1.0)));
    let band = if top { band.top_0() } else { band.bottom_0() };
    crate::probe::named(band, move || (if top { "chat-soft-top" } else { "chat-soft-bottom" }).to_string()).into_any_element()
}

/// The scrollbar of the list: the library's bar over the list's handle (`Thumb`), laid over the whole box as the library's own layer lays it (`vertical_scrollbar` is the same box and bar, but for
/// a selector name that the library's debug tools find it by and an empty box in its place while they pick, so the bar is still the last child of the viewport, painted and hit after every row), in the ink of the Thread (`BAR_REST`, `BAR_HOVER` and `BAR_DRAG` of `ink`, the text's colour, each as the design's wash of it: `theme::wash_of`, which is also what the one recipe of what is pointed at is made of,
/// so the thumb's states are steps of that ink and no colour mixed by hand). Its place,
/// its width and how it comes and goes are the library's: the thumb stands in the lane that the rows keep clear (`window_tests/list_lane`).
fn thread_bar(thumb: &Thumb, id: impl Into<ElementId>, ink: Hsla) -> impl IntoElement {
    div().absolute().inset_0().child(
        Scrollbar::new(thumb).id(id).axis(ScrollbarAxis::Vertical).viewport_from_layout().styles(|styles| {
            styles
                .thumb(|style| style.bg(crate::theme::wash_of(ink, BAR_REST)).width(px(BAR_WIDTH)))
                .thumb_hover(|style| style.bg(crate::theme::wash_of(ink, BAR_HOVER)))
                .thumb_active(|style| style.bg(crate::theme::wash_of(ink, BAR_DRAG)))
        }),
    )
}

/// What takes the turns of a mouse wheel over the list and glides the rows for them (`wheel`); it draws nothing. Its listener is registered in the capture
/// phase after the rows are painted, so that a box that scrolls its own lines inside a row is asked first, and before the band's own, which has what it does
/// not take. It takes a wheel that counts in lines, where motion is wanted, whose turn goes more up or down than sideways, and where the list has room to go
/// that way (or a glide on its way, which takes the notch in and does not let the band move the rows at once on top of it). A pad's event is not its own: it
/// lets go of what was left of a glide, so that the finger takes the list from where it stands. A wheel that the system is set to turn one screen at a time is not counted in lines
/// at all: a notch of it is a page of the list, where motion is wanted or not (`screen_wheel`). It is inert where something in front of the list hides it, as
/// the band is. The box has its insets said, for the reason `wheel_log` gives.
fn wheel_glide(state: Entity<MessageScrollerState>, padded: Padded) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let (state, padded, view) = (state.clone(), padded.clone(), window.current_view());
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.should_handle_scroll(window) {
                    return;
                }
                // A wheel that the system is set to turn one screen at a time says four billion lines for a notch: a notch of it is a page of the list (`screen_wheel`).
                if screen_wheel::take(&state, event, view, cx) {
                    return;
                }
                let ScrollDelta::Lines(lines) = event.delta else {
                    // A finger takes the list from where it stands, so what was left of a glide is let go of. A pad sends an event in every frame of a swipe, almost always over a list with
                    // no glide on, and then there is nothing to let go of and the state is only READ: GPUI Fast counts the entities that the listeners of a wheel event updated, an update
                    // that changes nothing included (`Entity::update` stamps the entity before its closure runs), and a frame in which that count moved is not taken for a scroll
                    // (`layers/wheel.rs`, `end_dispatch`), so the swipe would be drawn the slow way, frame after frame.
                    if !state.read(cx).wheel.is_idle() {
                        #[cfg(test)]
                        pad_lets_go::one();
                        state.update(cx, |state, _| state.wheel.cancel());
                    }
                    return;
                };
                if !crate::widgets::moves() || lines.y == 0.0 || lines.x.abs() > lines.y.abs() {
                    return;
                }
                // A wheel that turns down the Thread has a negative delta, and the distance is later in the Thread when it is more than nothing.
                let by = -f32::from(event.delta.pixel_delta(window.line_height()).y);
                let room = padded.room();
                if state.update(cx, |state, _| state.wheel.tick(by, room, crate::widgets::now())) {
                    cx.stop_propagation();
                    cx.notify(view);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// What tells the list whether the left button of the mouse is down anywhere in the window (`MessageScrollerState::pressed`), and draws and takes nothing. Words that a press lets go of are let
/// go while it is on, and the list does not go back to its end under it (`keep_selected`): the press may be the click of a button over the words, or the beginning of the next selection. Its
/// listeners are in the capture phase and are not asked where the pointer is, so they hear every press and release of the window. A move of the pointer with no button down says that a
/// release was lost (it went to a menu of the system or to another window). The release, or that move, asks for the frame in which the list goes back to its end where one waits for it, which
/// no other event of a release outside the list asks for. The box has its insets said, for the reason `wheel_log` gives.
fn watch_press(state: Entity<MessageScrollerState>, pressed: Rc<Cell<bool>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let view = window.current_view();
            let down = pressed.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, _| {
                if phase.capture() && event.button == MouseButton::Left {
                    down.set(true);
                }
            });
            let (up, waiting) = (pressed.clone(), state.clone());
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase.capture() && event.button == MouseButton::Left && up.replace(false) && waiting.read(cx).selected.is_some() {
                    cx.notify(view);
                }
            });
            let (moved, waiting) = (pressed.clone(), state.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() && event.pressed_button != Some(MouseButton::Left) && moved.replace(false) && waiting.read(cx).selected.is_some() {
                    cx.notify(view);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// What tells the log of a hand about each wheel event over the list, and draws and takes nothing. Its listener is registered in the capture phase
/// before the band's, so it hears the events that the band takes and stops: a listener on the list or above it would hear none of them. The box has
/// its insets said (`top_0`, `left_0`): an absolute child with none stands where it would stand in the flow, one list-height below the list (which
/// is why the library's mask shifted its own hitbox up by a height), and a box there never holds the pointer. The first run on a Mac mini heard no event for that reason.
fn wheel_log(path: &'static Path) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            window.on_mouse_event(move |event: &ScrollEvent, phase, _, _| {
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
