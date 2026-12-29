//! The card of a row of the list stands BESIDE the list, level with the row's top, and not at the pointer over the rows below it (Rex Beta: its card opens at the list's edge with the
//! other rows in view, and the pointer goes into it to press what it holds; `card_beside_sidebar`, b1706).
//!
//! GPUI's `hoverable_tooltip` puts a card at the pointer, which for a list at the edge of the window is inside the list. The kit's `TooltipRequest` has no alignment, no gap and no way to
//! keep the card while the pointer is on it, so the window keeps what the tooltip kept (which row is rested on, whether the pointer is on the card, the two waits) and lays the card with the
//! kit's own `Positioner`, the one its popups and tooltips are placed by: it puts the card at the side of the list, flips it to the other side where it does not fit and keeps it in the window.
//!
//! What it does for a row that has a card (`Workspace::facts_card`): the pointer on the row for `SHOW` opens the card; the pointer away from the row AND the card for `HIDE` shuts it; a
//! pointer that goes from the row to the card (across the gap between them) keeps it; another row rested on for `SHOW` brings its own. A menu of the tabs, a name being typed and a row that is
//! not drawn put it away at once. A row of the card of the eye (`sidebar_activity.rs`) has no list to stand beside and keeps the card at the pointer. In memory, never saved.

use super::*;
use gpui_kit::base::{Align, Placement, Positioner};
use std::cell::RefCell;
use std::collections::BTreeSet;

/// How long the pointer rests on a row before its card opens: as long as GPUI's own tooltip waits.
pub(super) const SHOW: Duration = Duration::from_millis(500);
/// How long the pointer may be away from the row and from the card before the card goes: as long as GPUI's hoverable tooltip keeps it.
pub(super) const HIDE: Duration = Duration::from_millis(500);
/// The gap between the list's edge and the card, in design points.
pub(super) const GAP: f32 = crate::design::XS;
/// The room kept between the card and the edge of the window, in design points.
const MARGIN: f32 = widgets::TIP_MARGIN;

/// What makes the card of a row when it is asked for, as `facts_card` gives it.
pub(super) type Build = Rc<dyn Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView>;

/// A row that has a card: a tab's own row, or one of the lines of its panes under it (`each_rows.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Key {
    Row(u64),
    Line(u64),
}

/// What the window is waiting for, and so what the timer says when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Due {
    Show(Key),
    Hide,
}

/// The card that is up: whose it is, what is drawn, where the row stood when it opened (real points, as the window gave them) and how far the list was scrolled then.
struct Shown {
    key: Key,
    view: gpui_kit::AnyView,
    at: gpui_kit::Bounds<gpui_kit::Pixels>,
    scrolled: f32,
}

/// A card that is to open, as far as it can be worked out while the model is being updated: whose it is, what makes it, where its row stood and how far the list was scrolled.
struct Ready {
    key: Key,
    build: Build,
    at: gpui_kit::Bounds<gpui_kit::Pixels>,
    scrolled: f32,
}

/// A row and the box it was painted in.
type Spot = Option<(Key, gpui_kit::Bounds<gpui_kit::Pixels>)>;

/// What the window keeps of the cards of the rows of its list.
#[derive(Default)]
pub(super) struct Beside {
    /// The row that the pointer has moved on last, until it leaves it.
    row: Option<Key>,
    /// What makes the card of that row.
    build: Option<Build>,
    /// The pointer is on the card that is up.
    on_card: bool,
    shown: Option<Shown>,
    /// What is waited for, and the timer that waits: one at a time.
    due: Option<(Due, Task<()>)>,
    /// The row whose box is written down when it is painted: the one the pointer is on.
    watching: Rc<Cell<Option<Key>>>,
    /// The box of that row as it was painted last.
    spot: Rc<Cell<Spot>>,
    /// The rows that had a card in the frame that is being drawn: a card whose row is not among them (it is being renamed, a menu is open, the tab went, the row is scrolled away) is not shown.
    drawn: RefCell<BTreeSet<Key>>,
}

/// Whether the card of a row gives way (the one that is up goes, the one that waits does not open) because a tip is in sight: the tip is about what the pointer is on now (the cross of the
/// row), the card about the row, and one hovered thing shows one layer. Not while the pointer is on the card itself, whose own controls have tips that must not take it away.
pub(super) fn gives_way(tip_in_sight: bool, on_card: bool) -> bool {
    tip_in_sight && !on_card
}

/// What the window waits for: the card of the row that the pointer is on, when that is not the card that is up (`up`), or the end of the card that is up when the pointer is neither on its
/// row nor on the card.
pub(super) fn wait_for(row: Option<Key>, up: Option<Key>, on_card: bool) -> Option<Due> {
    match (row, up) {
        (Some(row), up) if up != Some(row) => Some(Due::Show(row)),
        (None, Some(_)) if !on_card => Some(Due::Hide),
        _ => None,
    }
}

impl Beside {
    /// A frame of the window begins: no row has said yet that it has a card.
    pub(super) fn begin_frame(&self) {
        self.drawn.borrow_mut().clear();
    }

    /// The box that the list's row of the tab `tab` was painted in last, in real points, while the pointer is on that row: the one row whose box is written down.
    pub(super) fn row_box(&self, tab: u64) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
        self.spot.get().filter(|(key, _)| *key == Key::Row(tab)).map(|(_, bounds)| bounds)
    }

    /// The row `key` has a card in this frame.
    pub(super) fn register(&self, key: Key) {
        self.drawn.borrow_mut().insert(key);
    }

    pub(super) fn is_drawn(&self, key: Key) -> bool {
        self.drawn.borrow().contains(&key)
    }

    /// Whose card is up.
    pub(super) fn up_of(&self) -> Option<Key> {
        self.shown.as_ref().map(|shown| shown.key)
    }

    pub(super) fn plan(&self) -> Option<Due> {
        wait_for(self.row, self.up_of(), self.on_card)
    }

    /// The pointer moved on the row `key`, whose card `build` makes.
    pub(super) fn moved(&mut self, key: Key, build: &Build) {
        self.row = Some(key);
        self.watching.set(Some(key));
        self.build = Some(build.clone());
    }

    /// The pointer left the row `key` (a row that the pointer has gone on to is not forgotten by the one it left).
    pub(super) fn left(&mut self, key: Key) {
        if self.row == Some(key) {
            self.row = None;
            self.build = None;
            self.watching.set(None);
        }
    }

    pub(super) fn card_pointed(&mut self, now: bool) {
        self.on_card = now;
    }

    /// Everything goes: the card, the row, the wait. A pointer that is still on the row asks for the card again only by moving.
    pub(super) fn dismiss(&mut self) {
        self.row = None;
        self.build = None;
        self.watching.set(None);
        self.on_card = false;
        self.shown = None;
        self.due = None;
    }
}

impl Workspace {
    /// The box that holds a row of the list, made to tell the window where the pointer is on it: `pointed` is the row's own lit state, and `build`, for a row that has a card, makes it.
    pub(super) fn beside_box(&self, boxed: Stateful<gpui_kit::Div>, key: Key, pointed: Entity<bool>, build: Option<Build>, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        let boxed = boxed.on_hover(cx.listener(move |this, now: &bool, window, cx| {
            pointed.update(cx, |pointed, cx| {
                if *pointed != *now {
                    *pointed = *now;
                    cx.notify();
                }
            });
            if !*now {
                this.beside_left(key, window, cx);
            }
        }));
        let Some(build) = build else { return boxed };
        self.sidebar.beside.register(key);
        let (watching, spot) = (self.sidebar.beside.watching.clone(), self.sidebar.beside.spot.clone());
        boxed
            .relative()
            .capture_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, _, cx| this.beside_pressed(cx)))
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, window, cx| this.beside_moved(key, &build, window, cx)))
            .child(
                canvas(
                    move |bounds, _, _| {
                        if watching.get() == Some(key) {
                            spot.set(Some((key, bounds)));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
    }

    fn beside_moved(&mut self, key: Key, build: &Build, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.beside.moved(key, build);
        self.beside_arm(window, cx);
    }

    fn beside_left(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.beside.left(key);
        self.beside_arm(window, cx);
    }

    fn beside_card_pointed(&mut self, now: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.beside.card_pointed(now);
        self.beside_arm(window, cx);
    }

    /// The timer is set for what the window waits for now, unless it already is.
    fn beside_arm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let want = self.sidebar.beside.plan();
        if self.sidebar.beside.due.as_ref().map(|(due, _)| *due) == want {
            return;
        }
        self.sidebar.beside.due = want.map(|due| {
            let wait = match due {
                Due::Show(_) => SHOW,
                Due::Hide => HIDE,
            };
            let timer = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let Some(ready) = this.update_in(cx, |this, window, cx| this.beside_due(due, window, cx)).ok().flatten() else { return };
                let Ok(view) = cx.update(|window, cx| (ready.build)(window, cx)) else { return };
                let _ = this.update_in(cx, |this, window, cx| this.beside_show(ready, view, window, cx));
            });
            (due, timer)
        });
    }

    /// The wait is over: the card that was up goes, or the card of the row that was rested on is asked for (unless a menu of the tabs is open, or the pointer has gone on). What makes a card reads
    /// this model, which cannot be read while it is being updated, so a card to open is given back as `Ready` and made outside this update.
    fn beside_due(&mut self, due: Due, window: &mut Window, cx: &mut Context<Self>) -> Option<Ready> {
        if let Some((_, timer)) = self.sidebar.beside.due.take() {
            timer.detach();
        }
        match due {
            Due::Show(key) => {
                let blocked = self.sidebar.menu.is_some() || self.mark_menu.is_some() || gives_way(crate::widgets::tip_in_sight(), self.sidebar.beside.on_card);
                let beside = &self.sidebar.beside;
                if blocked || beside.row != Some(key) || !beside.is_drawn(key) {
                    self.sidebar.beside.dismiss();
                    cx.notify();
                    return None;
                }
                let build = beside.build.clone()?;
                let at = beside
                    .spot
                    .get()
                    .filter(|(spot, _)| *spot == key)
                    .map_or_else(|| gpui_kit::Bounds::new(window.mouse_position(), gpui_kit::size(gpui_kit::px(0.0), gpui_kit::px(0.0))), |(_, at)| at);
                let scrolled = f32::from(self.sidebar.scroll.offset().y);
                return Some(Ready { key, build, at, scrolled });
            }
            Due::Hide => {
                let beside = &mut self.sidebar.beside;
                if beside.row.is_none() && !beside.on_card {
                    beside.shown = None;
                }
            }
        }
        self.beside_arm(window, cx);
        cx.notify();
        None
    }

    /// The card that `beside_due` asked for is made: it opens if the pointer is still on its row.
    fn beside_show(&mut self, ready: Ready, view: gpui_kit::AnyView, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.beside.row == Some(ready.key) {
            self.sidebar.beside.shown = Some(Shown { key: ready.key, view, at: ready.at, scrolled: ready.scrolled });
        }
        self.beside_arm(window, cx);
        cx.notify();
    }

    /// The key Escape was pressed: the card that a hover opened goes, and the key goes on to whoever it was meant for (a card is never what Escape was pressed for, and a program that waits
    /// for the key must have it). A pointer that stays on the row asks for the card again only by moving.
    pub(super) fn beside_escape(&mut self, cx: &mut Context<Self>) {
        if self.sidebar.beside.up_of().is_some() || self.sidebar.beside.due.is_some() {
            self.sidebar.beside.dismiss();
            cx.notify();
        }
    }

    /// A press on a row that has a card: the row does what it does, and the card, which was about it, has said what it had to say. It is asked for again by the next move of the pointer on the row.
    fn beside_pressed(&mut self, cx: &mut Context<Self>) {
        if self.sidebar.beside.up_of().is_some() {
            self.sidebar.beside.dismiss();
            cx.notify();
        }
    }

    /// The card of the row that was rested on, at the side of the list, level with the row's top: at the list's right edge for a list at the left, at its left edge for a list at the right.
    /// Nothing while a menu of the tabs is open, the row is not drawn with a card in this frame or the list was scrolled since the card opened (and what was up is let go then), and nothing while
    /// a tip is in sight and the pointer is not on the card: the tip is about what the pointer is on now (the cross of the row), the card about the row, and one hover shows one layer.
    pub(super) fn render_beside_card(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let key = self.sidebar.beside.up_of()?;
        let list = self.list_width(f32::from(crate::scale::viewport(window).width));
        let scrolled = self.sidebar.beside.shown.as_ref().is_some_and(|shown| (f32::from(self.sidebar.scroll.offset().y) - shown.scrolled).abs() > 0.5);
        let yields = gives_way(crate::widgets::tip_in_sight(), self.sidebar.beside.on_card);
        if self.sidebar.menu.is_some() || self.mark_menu.is_some() || !self.sidebar.beside.is_drawn(key) || list <= 0.0 || scrolled || yields {
            self.sidebar.beside.dismiss();
            return None;
        }
        let shown = self.sidebar.beside.shown.as_ref()?;
        let (view, at) = (shown.view.clone(), shown.at);
        let (edge, whole) = (px(list), window.viewport_size().width);
        let (left, placement) = if self.list_at_right() { (whole - edge, Placement::Left) } else { (gpui_kit::px(0.0), Placement::Right) };
        // The positioner may shift a tall card up from the foot. Bound its height by the same
        // protected band as its origin, so the shift can never put it in the header.
        let top = gpui_kit::px(widgets::header_bottom(window)) + px(MARGIN);
        let height = window.viewport_size().height - top - px(MARGIN);
        let width = (whole - edge - px(GAP + MARGIN)).min(px(super::tab_facts::WIDTH));
        if height <= px(0.0) || width <= px(0.0) { return None }
        let trigger = gpui_kit::Bounds::new(point(left, at.origin.y.max(top)), gpui_kit::size(edge, at.size.height));
        let card = div().id("beside-card").max_h(height).max_w(width).overflow_scroll()
            .on_hover(cx.listener(|this, now: &bool, window, cx| this.beside_card_pointed(*now, window, cx))).child(view);
        let positioned = Positioner::side(trigger).placement(placement).align(Align::Start).offset(px(GAP)).margin(px(MARGIN)).occlude().child(card);
        Some(gpui_kit::deferred(positioned).with_priority(crate::layers::Layer::Card.level()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built() -> Build {
        Rc::new(|_: &mut Window, _: &mut gpui_kit::App| -> gpui_kit::AnyView { unreachable!("the model does not make a card") })
    }

    const A: Key = Key::Row(7);
    const B: Key = Key::Row(8);

    #[test]
    fn nothing_is_waited_for_before_a_row_is_rested_on() {
        assert_eq!(wait_for(None, None, false), None);
        assert_eq!(Beside::default().plan(), None);
    }

    #[test]
    fn a_row_rested_on_waits_to_show_its_card_and_a_card_that_is_up_for_that_row_waits_for_nothing() {
        assert_eq!(wait_for(Some(A), None, false), Some(Due::Show(A)));
        assert_eq!(wait_for(Some(A), Some(A), false), None, "the card of the row that the pointer is on is up");
    }

    #[test]
    fn a_card_that_is_up_goes_after_the_wait_once_the_pointer_is_on_neither_its_row_nor_it() {
        assert_eq!(wait_for(None, Some(A), false), Some(Due::Hide), "the pointer has left the row and is not on the card");
        assert_eq!(wait_for(None, Some(A), true), None, "the pointer on the card keeps it");
        assert_eq!(wait_for(Some(A), Some(A), false), None, "the pointer is back on the row that the card is of");
    }

    #[test]
    fn another_row_rested_on_waits_to_bring_its_own_card_and_the_old_one_is_not_put_away_by_the_move() {
        assert_eq!(wait_for(Some(B), Some(A), false), Some(Due::Show(B)));
    }

    #[test]
    fn the_news_that_the_pointer_left_a_row_that_comes_after_it_is_on_the_next_does_not_forget_the_next() {
        let mut beside = Beside::default();
        beside.moved(A, &built());
        beside.moved(B, &built());
        beside.left(A);
        assert_eq!(beside.plan(), Some(Due::Show(B)));
        beside.left(B);
        assert_eq!(beside.plan(), None);
    }

    #[test]
    fn a_dismissed_card_is_asked_for_again_only_by_a_move_of_the_pointer_on_its_row() {
        let mut beside = Beside::default();
        beside.moved(A, &built());
        beside.dismiss();
        assert_eq!(beside.plan(), None, "a menu opened and went, and the pointer is where it was");
        beside.moved(A, &built());
        assert_eq!(beside.plan(), Some(Due::Show(A)));
    }

    #[test]
    fn a_card_gives_way_to_a_tip_in_sight_unless_the_pointer_is_on_the_card() {
        assert!(gives_way(true, false), "the tip is about what the pointer is on now, and one hover shows one layer");
        assert!(!gives_way(true, true), "the pointer is on the card: the tip of something in it does not take the card away");
        assert!(!gives_way(false, false), "no tip, so nothing to give way to");
        assert!(!gives_way(false, true));
    }

    #[test]
    fn a_row_has_a_card_for_the_frame_that_said_so_and_a_line_is_not_the_row_of_its_number() {
        let beside = Beside::default();
        beside.register(Key::Line(3));
        assert!(beside.is_drawn(Key::Line(3)));
        assert!(!beside.is_drawn(Key::Row(3)));
        beside.begin_frame();
        assert!(!beside.is_drawn(Key::Line(3)));
    }
}
