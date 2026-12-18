//! The card of what the agents do, for the tabs along the top (b3344). Rex Beta's eye, in the row of its strip, opens a panel with the list of the activity that can be taken by its
//! head and left where it is let go. The vertical list has the eye as a filter (`Only what the agents do`); the tabs along the top have no list to filter, so their eye had nothing to
//! show, and the strip had no list of the activity at all.
//!
//! The card holds the rows that the vertical list holds in the eye's mode (`sidebar_sections_with`, drawn by `side_row`, so a row is the same row there and here: its tile, its title,
//! how its agent stands and for how long, its menu and its close). It is made as the other cards that hang from the bar are (`notices_list.rs`): over the panes, under the bar, and a press
//! anywhere else shuts it, so does Escape, and so does a press on a row, which brings that tab to the front. A press on its head and a pull takes it off the bar: it is kept then, where
//! the hand lets go, over the panes (it blocks nothing else of the window), until its own close or the eye puts it away. The pull is GPUI's (`on_drag`, as the Ask card of a Thread
//! is carried, `chat_ui/side/grips.rs`), so the pointer is followed wherever it goes and not only while it is over the head.
//!
//! What it cannot be here: GPUI makes one window of ours, so a kept card is no window of the system's: it stays inside the window and goes with it. Only the tabs of the computer in front
//! are listed; another computer's tabs are in the eye of that computer's own window.

use super::sidebar::row_height;
use super::*;
use crate::design::{self, Tone, card as anatomy};
use crate::sidebar::morph::{Detail, Parts, Shape};
use std::cell::Cell;
use std::rc::Rc;
use crate::design::Shaped;

/// How wide the card is, at most.
pub(super) const WIDTH: f32 = 340.0;
/// How tall the rows may stand before they scroll: the card is a list, never a page.
const ROOM: f32 = 480.0;
/// The least the rows have, in a window that is not tall.
const ROOM_LEAST: f32 = 96.0;
/// What the head and the card's padding take of its height, so that the rows' room is what the window has under the card less this.
const HEAD_ROOM: f32 = 52.0;
/// How much of the card is kept inside the window when a hand carries it, so that its head is always there to be taken again.
pub(super) const KEPT_IN: f32 = 48.0;
/// How far the pointer goes from where the head was pressed before the card is taken off the bar: a press that wavers less than this is only a press.
pub(super) const PULL: f32 = 4.0;

/// How wide the card is in a window this wide: its width, or what the window has between its margins.
pub(super) fn wide_in(window: f32) -> f32 {
    WIDTH.min((window - 2.0 * INSET).max(0.0))
}

/// Where the card opens: hung from the button that opened it, its middle at the button's and the card between the margins of the window; from a line of the menu, which has no
/// button to hang from, at the right end. `top` is where the bar ends. All in design points.
pub(super) fn opens_at(button: Option<f32>, window: f32, top: f32) -> (f32, f32) {
    let wide = wide_in(window);
    let right_most = (window - INSET - wide).max(INSET);
    let left = match button {
        Some(middle) => (middle - wide / 2.0).clamp(INSET, right_most),
        None => right_most,
    };
    (left, top)
}

/// What a press on the head holds: where the pointer was, and where the card stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Held {
    pub(super) press: (f32, f32),
    pub(super) at: (f32, f32),
}

/// Whether the pointer has gone far enough from the press for it to be a pull and not a press that wavered.
pub(super) fn pulled(held: Held, pointer: (f32, f32)) -> bool {
    (pointer.0 - held.press.0).hypot(pointer.1 - held.press.1) >= PULL
}

/// Where a card that a hand carries stands: as far from where it was as the pointer is from where it was pressed, with `KEPT_IN` of it kept in the window.
pub(super) fn carried(held: Held, pointer: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let wide = wide_in(window.0);
    let (least, most) = (KEPT_IN - wide, (window.0 - KEPT_IN).max(KEPT_IN - wide));
    let left = held.at.0 + pointer.0 - held.press.0;
    let top = held.at.1 + pointer.1 - held.press.1;
    (left.clamp(least, most), top.clamp(0.0, (window.1 - KEPT_IN).max(0.0)))
}

/// Where the left edge of the card is drawn in a window `window` wide: a card keeps the place it opened at, and a window made narrower than that place would leave it off the window, with no
/// way to see it until the eye closes it. A card of the eye stays between the margins; one that a hand carried keeps `KEPT_IN` of itself in the window, as the hand may leave it.
pub(super) fn left_in(left: f32, kept: bool, window: f32) -> f32 {
    let wide = wide_in(window);
    if kept {
        let least = KEPT_IN - wide;
        left.clamp(least, (window - KEPT_IN).max(least))
    } else {
        left.min((window - INSET - wide).max(INSET))
    }
}

/// Where the card stands and how it came there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Card {
    /// Its left and top edge in the window, in design points.
    pub(super) at: (f32, f32),
    /// A hand took it off the bar: it stays over the panes, and presses elsewhere leave it alone, until its close or the eye puts it away.
    pub(super) kept: bool,
    /// The tab that was in front when it opened. A card that was not kept is the choice of that moment, so it goes when another tab is in front.
    pub(super) front: Option<u64>,
}

/// What the window keeps of the card.
#[derive(Default)]
pub(in crate::workspace) struct Popup {
    pub(super) card: Option<Card>,
    pub(super) held: Option<Held>,
    pub(super) focus: Option<FocusHandle>,
    /// Where the middle of the eye was when the bar was painted last, in design points, for the card to hang from (`eye_marker`); none until the bar has drawn the eye.
    pub(super) eye: Rc<Cell<Option<f32>>>,
    /// Where the top edge of the card was when it was painted last, in design points (`card_marker`): a card that rises from a bar at the foot has no top of its own to say, and a hand that takes it by its head
    /// takes it from where it stands. None until it has been drawn.
    pub(super) top: Rc<Cell<Option<f32>>>,
}

/// What a hand carries while it has the card. Nothing is drawn for it (the card itself moves); it is the payload that makes GPUI follow the pointer for the drag wherever it goes,
/// which a listener that waits for the pointer to be over the head would not.
#[derive(Clone, Copy)]
struct Carried;

/// What follows the pointer while the card is carried: nothing.
struct Unseen;

impl Render for Unseen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Workspace {
    /// Whether the card of the eye is up.
    pub(in crate::workspace) fn activity_card_open(&self) -> bool {
        self.sidebar.popup.card.is_some()
    }

    /// The eye of the tabs along the top, at the left of the search in the bar: a press opens the card of what the agents do under it, or puts it away, and the eye is lit while the card
    /// is up. A right press offers to hide it, as every button of the bar does (`hide_on_right_press`), and a hidden eye is a line of the one menu that opens the card at the right end.
    /// `in_plate` is whether it stands in a capsule of the bar's right end (`bar_capsules.rs`, `strip_capsules.rs`): there it is lit as the disc that the buttons beside it are, never as a
    /// rounded square (his A1151b).
    pub(in crate::workspace) fn activity_button(&self, in_plate: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (theme, open) = (self.theme, self.activity_card_open());
        probe::named(
            controls::bar_button("bar-activity", assets::EYE, theme)
                .in_plate(in_plate)
                .selected(open)
                // Its card opens under it, so its tip keeps out of the card's way (`IconButton::opens_list`).
                .opens_list(open)
                .tooltip(widgets::tip(tr!("Activity"), None, None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    let middle = this.sidebar.popup.eye.get();
                    this.toggle_activity_card(middle, window, cx);
                }))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("bar-activity", cx))
                .child(self.eye_marker()),
            || "bar-activity".to_string(),
        )
    }

    /// A mark in the eye that takes no room and says where the eye is when the bar is painted (as `group_marker` says where the buttons begin), so that the card opens under the eye and
    /// not where a press happened to land on it.
    fn eye_marker(&self) -> gpui_kit::AnyElement {
        let seen = self.sidebar.popup.eye.clone();
        gpui_kit::canvas(
            move |bounds, _, _| seen.set(Some(crate::scale::design(f32::from(bounds.origin.x + bounds.size.width / 2.0)))),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// A mark in the card that takes no room and says where its top edge is when it is painted (as `eye_marker` does for the eye), for a card that rises from the bar at the foot.
    fn card_marker(&self) -> gpui_kit::AnyElement {
        let seen = self.sidebar.popup.top.clone();
        gpui_kit::canvas(move |bounds, _, _| seen.set(Some(crate::scale::design(f32::from(bounds.origin.y)))), |_, _, _, _| {}).absolute().size_full().into_any_element()
    }

    /// The eye of the strip is pressed: the card opens under it, or goes. `button` is where the middle of the button is (design points), none from a line of the menu.
    pub(in crate::workspace) fn toggle_activity_card(&mut self, button: Option<f32>, window: &mut Window, cx: &mut Context<Self>) {
        if self.activity_card_open() {
            self.close_activity_card(window, cx);
            return;
        }
        let viewport = crate::scale::viewport(window);
        let at = opens_at(button, f32::from(viewport.width), self.bar_menu_top());
        self.sidebar.popup.card = Some(Card { at, kept: false, front: self.tabs.get(self.active).map(|tab| tab.id) });
        self.sidebar.popup.held = None;
        let focus = self.sidebar.popup.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The card goes, kept or not, and the keyboard goes back to the pane that had it.
    pub(in crate::workspace) fn close_activity_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.sidebar.popup.card.take();
        self.sidebar.popup.held = None;
        if was.is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A press on the head: what it holds is the card as it stands now. A press on the head is not a press on the words round it.
    fn grab_activity_card(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.prevent_default();
        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
        let Some(card) = self.sidebar.popup.card else { return };
        let press = (crate::scale::design(f32::from(event.position.x)), crate::scale::design(f32::from(event.position.y)));
        // A card that rises from the bar at the foot is taken from where it stands (`card_marker`).
        let at = if self.card_rises_from().is_some() && !card.kept { (card.at.0, self.sidebar.popup.top.get().unwrap_or(card.at.1)) } else { card.at };
        self.sidebar.popup.held = Some(Held { press, at });
    }

    /// The pointer moved while the head is held: from a pull of `PULL` the card is off the bar and is kept, and from then on it is where the pointer puts it. A move with the button no
    /// longer down lets go (the drag ended where no event of the button's was seen).
    fn carry_activity_card(&mut self, event: &gpui_kit::MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.sidebar.popup.held else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            self.sidebar.popup.held = None;
            return;
        }
        let Some(mut card) = self.sidebar.popup.card else { return };
        let pointer = (crate::scale::design(f32::from(event.position.x)), crate::scale::design(f32::from(event.position.y)));
        if !card.kept && !pulled(held, pointer) {
            return;
        }
        let viewport = crate::scale::viewport(window);
        card.at = carried(held, pointer, (f32::from(viewport.width), f32::from(viewport.height)));
        let was_kept = std::mem::replace(&mut card.kept, true);
        self.sidebar.popup.card = Some(card);
        // A card that is kept takes no keyboard: Escape and the keys are the pane's again.
        if !was_kept {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// A row of the card was pressed, and did what a row does (brought its tab to the front): a card that was not kept has done what it was opened for.
    fn after_a_row_of_the_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.popup.card.is_some_and(|card| !card.kept) {
            self.close_activity_card(window, cx);
        }
    }

    /// One row of the card: the row of the list with the lines of its busy panes under it, and the fill under the row in front that the plate gives it there (`side_plate`).
    fn activity_row(&self, tab: u64, front: bool, row: gpui_kit::AnyElement, under: Option<gpui_kit::AnyElement>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let first = div()
            .relative()
            .flex()
            .flex_col()
            .when(front, |this| {
                this.child(div().absolute().top_0().bottom_0().left(px(SIDE)).right(px(SIDE)).rounded_by(design::row_corner(row_height(true, false))).bg(design::selected(&theme, Tone::Floating)))
            })
            .child(row);
        div()
            .id(("activity-card-row", tab as usize))
            .flex()
            .flex_col()
            .flex_none()
            .child(first)
            .children(under)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.after_a_row_of_the_card(window, cx)))
            .into_any_element()
    }

    /// The card, over the panes under the bar, or nothing while it is not up. It is the notices' card in the way it stands, shuts and takes the keyboard while it is not kept, and a
    /// card of its own once a hand has taken it: the layer that shuts it on a press elsewhere is gone then, and the panes are the window's again.
    pub(in crate::workspace) fn render_activity_card(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        // The names of what the card draws are known to a script only while it is drawn: each frame says so first.
        probe::forget_named("activity-card");
        let card = self.sidebar.popup.card?;
        // The eye is the door of the tabs along the top: a list that comes into the layout holds the activity itself, and the card goes; so does a window that lost its last tab. A card that
        // was not kept is the choice of one moment, so it goes too when another tab is in front.
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        if self.door_column(size.0) != chrome_buttons::Column::Strip || self.tabs.is_empty() || (!card.kept && card.front != front) {
            self.sidebar.popup.card = None;
            self.sidebar.popup.held = None;
            if self.sidebar.popup.focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
                self.focus_current(window, cx);
            }
            // The eye of the bar was drawn as pressed in this very frame: the next one draws it as it is.
            cx.notify();
            return None;
        }
        let theme = self.theme;
        let (left, top) = (left_in(card.at.0, card.kept, size.0), card.at.1);
        // Where the bar stands at the foot the card rises from the eye until a hand takes it, with the room over the bar's row that it has under it along the top (`card_rises_from`).
        let rise = self.card_rises_from().filter(|_| !card.kept);
        let room = (size.1 - rise.unwrap_or(top) - HEAD_ROOM - INSET).clamp(ROOM_LEAST, ROOM);

        // The head: its name, and the way out of a card that is kept. It is what a hand takes the card by.
        let close = card.kept.then(|| {
            probe::named(
                controls::small_button("activity-card-close", assets::CLOSE, theme).tip(tr!("Close"), None).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_activity_card(window, cx);
                })),
                || "activity-card-close".to_string(),
            )
        });
        let head = probe::named(
            div()
                .id("activity-card-head")
                .flex()
                .items_center()
                .justify_between()
                .gap(px(design::SM))
                .px(px(anatomy::PAD))
                .cursor_grab()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, window, cx| this.grab_activity_card(event, window, cx)))
                .on_drag(Carried, |_, _, _, cx| cx.new(|_| Unseen))
                .child(anatomy::head(&theme, tr!("Activity"), std::iter::empty()))
                .children(close)
                .when(!card.kept, |this| this.tooltip(widgets::tip(tr!("Drag to keep it open"), None, None, theme))),
            || "activity-card-head".to_string(),
        );

        // The rows are the vertical list's in its eye's mode: what the agents do, by project, in the order that the list is put in.
        let rows = self.sidebar_rows(cx);
        self.sidebar.column.set(super::tab_fan::common_column(&rows));
        let afters = self.sidebar_afters(&rows);
        let (sections, _) = self.sidebar_sections_with(true, &rows, false, cx);
        // The rows keep `ROW_GAP` between them as the rows of every card do, so that the band of the row in front and the band of the row under the pointer never touch.
        let mut body = div().id("activity-card-body").flex().flex_col().gap(px(crate::design::card::ROW_GAP)).max_h(px(room)).overflow_y_scroll();
        let (mut any, mut heading) = (false, 0);
        for section in &sections {
            for group in &section.groups {
                if group.headed {
                    body = body.child(self.side_heading(group, heading, &section.machine, window, cx));
                    heading += 1;
                }
                for (n, at) in group.rows.iter().enumerate() {
                    let row = &rows[*at];
                    any = true;
                    // The card draws its rows at rest, in the eye's form (a tab that lists its busy panes is its name on one line with the lines under it): the glides of a row between its forms
                    // are the vertical list's own (`row_morph.rs`), and a card that is drawn when it is asked for has no frame before it to glide from.
                    let each = self.side_each_height(row);
                    let shape = if each > 0.0 {
                        Shape { row: row_height(false, false), detail: Detail::None, each }
                    } else {
                        Shape { row: row_height(true, false), detail: Detail::State, each }
                    };
                    let parts = Parts::resting(shape);
                    let line = self.side_row(row, parts, afters[*at].as_deref(), tab_hook::RowLook::default(), None, crate::sidebar_nest::nest_of(group, n), false, window, cx);
                    let under = (each > 0.0).then(|| self.side_each(row, &parts, false, window, cx));
                    body = body.child(self.activity_row(row.tab, row.front, line, under, cx));
                }
            }
        }
        let mut frame = anatomy::frame(&theme, Tone::Floating)
            .id("activity-card")
            .absolute()
            .map(|this| match rise {
                Some(rise) => this.bottom(px(rise)),
                None => this.top(px(top)),
            })
            .left(px(left))
            .w(px(wide_in(size.0)))
            .py(px(anatomy::PAD))
            .gap(px(anatomy::GAP))
            .occlude()
            // What is inside is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            // The hand that has the head is followed wherever it goes.
            .on_drag_move::<Carried>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<Carried>, window, cx| this.carry_activity_card(&event.event, window, cx)))
            .child(self.card_marker())
            .child(head);
        frame = if any {
            frame.child(body)
        } else {
            frame.child(
                div().mx(px(SIDE)).child(
                    controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No agent is running here"), &theme)
                        .icon(assets::BOT)
                        .hint(tr!(NO_AGENT_FILLS))
                        .named("activity-card-empty"),
                ),
            )
        };

        let focus = self.sidebar.popup.focus.clone();
        let shut = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_activity_card(window, cx));
        let shut_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_activity_card(window, cx));
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                // The layer that takes the press elsewhere and the keyboard is the card's only until a hand has taken it: a kept card leaves the panes alone.
                .when(!card.kept, |layer| {
                    layer
                        .occlude()
                        .when_some(focus, |layer, focus| layer.track_focus(&focus))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                cx.stop_propagation();
                                this.close_activity_card(window, cx);
                            }
                        }))
                        .on_mouse_down(MouseButton::Left, shut)
                        .on_mouse_down(MouseButton::Right, shut_again)
                })
                .child(controls::mount(probe::named(frame, || "activity-card".to_string()), "activity-card"))
                .into_any_element(),
        )
    }
}
