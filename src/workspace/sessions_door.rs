//! Where the sessions of the project are shown (his A1089a, the form `sessions_way`: «не нативно реализован. как третья нога», and the way he took, «b_cursor»). The past sessions are plain rows
//! of the list of tabs, in the group of their project and after its live rows, in every layout that has a list (`past_rows.rs`), and no panel stands beside the panes for them. The doors to
//! the sessions (the clock of the strip's bar, which the head of the vertical list has no more since his A1234d; ⌥⌘S, the palette, the View menu, a line of the `...` menu, the chip's menu) show them wherever the window keeps its list:
//!
//! - the list stands in the layout: the rows are there already; the door turns the switch `Past sessions` on if it was off, scrolls the list to them and takes the keyboard to the foot's
//!   filter (`Door::List`);
//! - the list is put away, or hides itself: the same list is the drawer over the panes, and a door brings it by hand (`Door::Drawer`: it stays until Escape or a press in a pane, as every
//!   drawer that a hand asked for does) on the rows, with the keyboard in its filter;
//! - the tabs are along the top, or the window is under 480 points: there is no list to hold rows, so the body of the old panel (the head with its filter and funnel, and the rows) hangs
//!   from the clock of the strip as a card, as the card of what the agents do hangs from the eye (`sidebar_activity.rs`: the card is made the same way, over the panes and under the bar,
//!   a press elsewhere shuts it and so does Escape). `Door::Card`.
//!
//! There is ONE flag for a door, `Sessions open` (`files.sessions.open`): it says that a hand asked for the sessions (the agents are asked for theirs while it is set, `card_follow`), it is
//! not a fold of anything in the list, and it is no longer saved (a window that was saved with the group `Earlier` open loads without a word, `docks_saved`). The card is for the moment it
//! was asked for, so a window that comes up with the flag set and no list draws no card.

use super::*;
use crate::chrome_buttons::Column;
use crate::design::{Tone, card as anatomy};
use gpui_kit::component::scroll::ScrollableElement as _;
use std::cell::Cell;
use std::rc::Rc;

/// How wide the card is, at most: as wide as the card of what the agents do, which hangs from the eye of the same strip (`sidebar_activity.rs`).
const WIDTH: f32 = 340.0;
/// The tallest the sessions stand in the card before they scroll: the card is a list, never a page.
const ROOM: f32 = 520.0;
/// The least the list has in a window that is not tall.
const ROOM_LEAST: f32 = 120.0;

/// How wide the card is in a window this wide: its width, or what the window has between its margins.
fn wide_in(window: f32) -> f32 {
    WIDTH.min((window - 2.0 * INSET).max(0.0))
}

/// Where the card opens: hung from the clock, its middle at the clock's and the card between the margins of the window; from a line of the one menu, which has no button to hang from, at
/// the right end. `top` is where the bar ends. All in design points.
fn opens_at(clock: Option<f32>, window: f32, top: f32) -> (f32, f32) {
    let wide = wide_in(window);
    let right_most = (window - INSET - wide).max(INSET);
    let left = match clock {
        Some(middle) => (middle - wide / 2.0).clamp(INSET, right_most),
        None => right_most,
    };
    (left, top)
}

/// Where the sessions of the project are shown in a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Door {
    /// The list of tabs stands in the layout: the sessions are rows of it.
    #[default]
    List,
    /// The list is put away or hides itself: the sessions are rows of its drawer.
    Drawer,
    /// The tabs are along the top, or the window is too narrow for a list: the sessions are a card that hangs from the clock of the strip.
    Card,
}

/// Whether the one menu of the window has a line for the Sessions (his A1263a: why does the menu offer them when the list at the side has them already). It has none while their rows are in
/// front of the person: the list in the layout is the plan's `Home::Rows` and never had a line, and the drawer of a list that is put away or hides itself, while it is drawn, is the same list over
/// the panes (`side_column`), with the past rows in it when the switch `Past sessions` is on. The funnel's line goes the same way (`funnel_has_a_line`). Where the drawer is not drawn the line
/// is a door, since the list is not on the screen, and so it is where the switch is off, for the line is what turns the rows on (`want_past_rows`); the tabs along the top have no list at all.
/// ⌥⌘S, the palette and the View menu are the doors from anywhere and are not touched.
pub(super) fn sessions_line_stays(drawer_drawn: bool, past_rows_on: bool) -> bool {
    !(drawer_drawn && past_rows_on)
}

/// What the window keeps of the card.
#[derive(Default)]
pub(in crate::workspace) struct Pop {
    /// A hand asked for the card (the clock, a key, the palette, a line of a menu). The flag `Sessions open` alone is no ask: it comes back from a saved window.
    asked: bool,
    /// The tab and the pane that were in front when the card was asked for: a card that was not carried anywhere has done what it was asked for when another is in front (a session was
    /// opened, a tab was chosen), as the card of the eye has.
    front: Option<(u64, PaneId)>,
    /// Where the middle of the clock was when the bar was painted last, in design points, for the card to hang from (`clock_marker`).
    clock: Rc<Cell<Option<f32>>>,
    /// Where the sessions were shown in the last frame: a scripted run reads it (`describe_panels`).
    pub(in crate::workspace) door: Cell<Door>,
}

impl Workspace {
    /// Where the sessions are shown in a window this wide: by where the chrome keeps the list (`door_column`, the one answer the doors of the bar and of the list read).
    pub(super) fn sessions_door(&self, window_width: f32) -> Door {
        match self.door_column(window_width) {
            Column::Shown => Door::List,
            Column::Away => Door::Drawer,
            Column::Strip => Door::Card,
        }
    }

    /// Whether the sessions stand in the list of tabs, as rows of it, in the layout or in its drawer: every window that has a list. Where it has none they are the card.
    pub(super) fn sessions_in_list(&self, window_width: f32) -> bool {
        self.sessions_door(window_width) != Door::Card
    }

    /// What the sessions were in the last frame, as text for a scripted run (`describe_panels`): not asked, or asked and in the list, in its drawer or in the card of the strip.
    pub(in crate::workspace) fn describe_sessions(&self) -> String {
        if !self.files.sessions.open {
            return "closed".to_string();
        }
        match self.files.pop.door.get() {
            Door::List => "in the list",
            Door::Drawer => "in the drawer",
            Door::Card if self.files.pop.asked => "in a card",
            Door::Card => "closed",
        }
        .to_string()
    }

    /// Whether the sessions were asked for and are drawn as of the last frame: in the list or in its drawer, or as the card. A flag that came with a saved window into a strip draws nothing.
    pub(in crate::workspace) fn sessions_shown(&self) -> bool {
        self.files.sessions.open && (self.files.pop.door.get() != Door::Card || self.files.pop.asked)
    }

    /// Whether the card of the sessions is up: the flag is set and a hand asked for it. (Whether this window draws a card at all is `sessions_door`; the frame puts the ask down where it does not.)
    pub(in crate::workspace) fn sessions_card_open(&self) -> bool {
        self.files.sessions.open && self.files.pop.asked
    }

    /// The tab and the pane that have the window's front now.
    fn sessions_front(&self) -> Option<(u64, PaneId)> {
        self.tabs.get(self.active).map(|tab| (tab.id, tab.focused))
    }

    /// For a test: the card is asked for as a hand asks for it (the clock, a key), with the flag set by the test; where the window has a list nobody reads the ask.
    #[cfg(test)]
    pub(in crate::workspace) fn ask_for_the_sessions(&mut self) {
        self.files.sessions.open = true;
        self.files.pop.asked = true;
        self.files.pop.front = None;
    }

    /// Shows the sessions where this window keeps them: the rows of the list (the switch is turned on, for a hand that asks for the sessions wants to see them), the drawer that comes by
    /// hand on the rows, or the card that hangs from the clock. The keyboard is not moved here (`focus_sessions_panel` does that).
    pub(in crate::workspace) fn show_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let width = f32::from(crate::scale::viewport(window).width);
        match self.sessions_door(width) {
            Door::List => self.want_past_rows(cx),
            Door::Drawer => {
                self.want_past_rows(cx);
                self.bring_the_drawer(cx);
            }
            Door::Card => {
                if !self.sessions_card_open() {
                    // The flag of a saved window is not an ask: the card is asked for from here.
                    self.files.sessions.open = false;
                    // The rows are read from the top, as the list is scrolled to its group when a key opens it.
                    self.sidebar.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
                }
                self.files.pop.asked = true;
                self.files.pop.front = self.sessions_front();
            }
        }
        self.card_open(card::View::Sessions, window, cx);
        // Where the sessions are rows of the list, the list is scrolled to them once (`ask_to_see_the_sessions`).
        self.ask_to_see_the_sessions(window);
    }

    /// A door to the sessions was used where they are rows of the list: the switch `Past sessions` is on, as a hand that asks to see them means (it stays on, and is kept with the window),
    /// and the heading of the project in front is open, for the arrow of a heading puts away the sessions with the tabs (`past_blocks`) and a hand that asks for them means to see them.
    fn want_past_rows(&mut self, cx: &mut Context<Self>) {
        if !self.sidebar.past {
            self.sidebar.past = true;
            self.touch(cx);
        }
        if let Some(root) = self.earlier_root().filter(|root| self.folded.contains(root)) {
            self.toggle_list_fold(&root, cx);
        }
    }

    /// The sessions are put away: the card goes, and a list that was asked for them is no longer. The keyboard goes back to the pane if it was in them.
    pub(in crate::workspace) fn hide_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys = self.files.card.filter.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) || self.files.card.stops.borrow().get("sessions-list").is_some_and(|stop| stop.contains_focused(window, cx));
        self.files.sessions.open = false;
        self.files.pop.asked = false;
        self.docks_closed();
        if keys {
            self.focus_current(window, cx);
        }
        self.touch(cx);
        cx.notify();
    }

    /// Shows the sessions of the project, or puts them away: the clock of the strip, the View menu and a line of the `...` menu come here.
    pub fn toggle_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.board_gives_way(window, cx);
        let width = f32::from(crate::scale::viewport(window).width);
        let door = self.sessions_door(width);
        let shown = self.files.sessions.open && (door != Door::Card || self.files.pop.asked);
        if shown {
            // A drawer that a hand brought for them goes with them.
            if door == Door::Drawer && self.sidebar.hiding.drawer.cause() == Some(crate::sidebar::hide::Cause::Hand) {
                self.put_the_drawer_away(cx);
            }
            self.hide_sessions(window, cx);
        } else {
            self.show_sessions(window, cx);
            self.ensure_session_filter(window, cx);
            self.session_filter_focus(window, cx);
        }
    }

    // ---- the card of the strip ------------------------------------------------------------------------------------------------------------

    /// A mark in the clock that takes no room and says where the clock is when the bar is painted, so that the card opens under it and not where a press happened to land on it.
    pub(super) fn clock_marker(&self) -> gpui_kit::AnyElement {
        let seen = self.files.pop.clock.clone();
        gpui_kit::canvas(
            move |bounds, _, _| seen.set(Some(crate::scale::design(f32::from(bounds.origin.x + bounds.size.width / 2.0)))),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// The card of the sessions over the panes under the bar, or nothing while it is not up. It is the card of the eye in the way it stands, shuts and takes the keyboard: a press
    /// anywhere else shuts it, so does Escape, so does another tab or pane coming to the front (a session was opened), and a window that gets a list, or a layout that has none for it, takes
    /// the ask away.
    pub(super) fn render_sessions_card(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.sessions_door(size.0) != Door::Card {
            self.files.pop.asked = false;
            return None;
        }
        if !self.files.sessions.open {
            self.files.pop.asked = false;
            return None;
        }
        if !self.files.pop.asked {
            // The flag came with a saved window, or with a list that gave way to the strip: the card is for the moment a hand asked for it. The flag stays, for it is the group's own and
            // the list that comes back has the group open as it was.
            return None;
        }
        if self.tabs.is_empty() {
            self.hide_sessions(window, cx);
            return None;
        }
        // A card asked for with no tab in front (a test's) takes the first one that comes to the front.
        let front = self.sessions_front();
        if self.files.pop.front.is_none() {
            self.files.pop.front = front;
        }
        if front != self.files.pop.front {
            self.hide_sessions(window, cx);
            return None;
        }
        let theme = self.theme;
        let wide = wide_in(size.0);
        // The clock is the card's place where the bar draws it; a clock that the person hid is a line of the one menu, which has no button to hang from.
        let clock = (self.sessions_clock_room(size.0) > 0.0).then(|| self.files.pop.clock.get()).flatten();
        let (left, top) = opens_at(clock, size.0, self.bar_menu_top());
        // Where the bar stands at the foot the card rises from the clock, with the room over the bar's row that it has under it along the top (`card_rises_from`).
        let rise = self.card_rises_from();
        let room = (size.1 - rise.unwrap_or(top) - INSET - 2.0 * anatomy::PAD).clamp(ROOM_LEAST, ROOM);
        // The body is the old panel's (`earlier_card_body`), in a scroll area that is the list's own handle: the rows that a key walks to are brought into view by it.
        let body = self.earlier_card_body(wide, room, window, cx);
        let scroll = div().id("sessions-card-body").flex().flex_col().max_h(px(room)).overflow_y_scroll().track_scroll(&self.sidebar.scroll).child(body);
        // What a script scrolls over is the box that stays (the one that scrolls moves with its rows), with the library's bar at its edge.
        let list = probe::named(div().relative().flex().flex_col().max_h(px(room)).child(scroll).vertical_scrollbar(&self.sidebar.scroll), || "sessions-card-body".to_string());
        let frame = anatomy::frame(&theme, Tone::Floating)
            .id("sessions-card")
            .absolute()
            .map(|this| match rise {
                Some(rise) => this.bottom(px(rise)),
                None => this.top(px(top)),
            })
            .left(px(left))
            .w(px(wide))
            .py(px(anatomy::PAD))
            .occlude()
            // What is inside is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            // A row carried out of the card is over no pane while the pointer is still in it, though the panes lie under the card (`session_over_float`).
            .on_drag_move::<card::DraggedSession>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<card::DraggedSession>, _, cx| this.session_over_float(event, cx)))
            .child(list);
        let shut = cx.listener(|this, _: &MouseDownEvent, window, cx| this.hide_sessions(window, cx));
        let shut_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.hide_sessions(window, cx));
        // A row carried over a pane (`session_carry`) must reach the pane under it: while one is carried the layer lets the pointer through.
        let carrying = self.files.card.carrying_session;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .when(!carrying, |this| this.occlude())
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.hide_sessions(window, cx);
                    }
                }))
                .on_mouse_down(MouseButton::Left, shut)
                .on_mouse_down(MouseButton::Right, shut_again)
                .child(controls::mount(probe::named(frame, || "sessions-card".to_string()), "sessions-card"))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_hangs_from_the_clock_and_stays_between_the_margins_of_the_window() {
        let top = 40.0;
        // Its middle is the clock's, in a window with room on both sides.
        let (left, at) = opens_at(Some(500.0), 1200.0, top);
        assert_eq!((left + WIDTH / 2.0, at), (500.0, top));
        // A clock at the window's left or right edge does not carry it out: the card keeps the margin.
        assert_eq!(opens_at(Some(20.0), 1200.0, top).0, INSET);
        assert_eq!(opens_at(Some(1190.0), 1200.0, top).0, 1200.0 - INSET - WIDTH);
        // A clock that is not drawn (the person hid it: its line is in the one menu) has no button to hang from: the card is at the right end.
        assert_eq!(opens_at(None, 1200.0, top).0, 1200.0 - INSET - WIDTH);
    }

    #[test]
    fn the_card_is_as_wide_as_the_window_lets_it_be() {
        assert_eq!(wide_in(1600.0), WIDTH);
        assert_eq!(wide_in(900.0), WIDTH);
        // A window narrower than the card and its margins: what is between the margins, and in no window less than nothing.
        assert_eq!(wide_in(300.0), 300.0 - 2.0 * INSET);
        assert_eq!(wide_in(0.0), 0.0);
        let (left, _) = opens_at(Some(100.0), 300.0, 0.0);
        assert_eq!(left, INSET, "a card as wide as the window between its margins has one place");
    }
}
