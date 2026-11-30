//! The window's side of the tab list that hides itself (`tabs_hide = "auto"`, `build124` t3). `crate::sidebar::hide` is the one rule that says
//! whether the drawer is up; this feeds it the pointer, the clock and what the window knows, draws the drawer over the panes, and does what
//! its answer asks.
//!
//! With the setting on and the tabs in the list, the list is not in the layout at all: `side_width` is 0, so the panes have its room and
//! glide into it as they do when a swipe puts the list away (`follow_sidebar`), and the top of the window is ONE ROW as it is for a list that a hand put away (`one_row`, `list_put_away`, his
//! A1156a): no bar over the cards, the head of the first pane is the row, and nothing in it names the tab in front or counts the tabs. (A window of
//! Windows keeps the bar that names the tab in front, with the list's own button, `list_toggle`.) The drawer is the same column that the list is (`side_column`), laid over the panes at the width the person
//! dragged: the panes do not move for it. It comes with the pointer at the left edge of the window, with the door in the corner of the first head (`list_door`), with F6
//! and with the swipe; it goes 400 ms after the pointer has left it, at once on Escape or a press in a pane, and never while a menu of a tab,
//! a rename, a tab that is carried or the card of a tab is open.
//!
//! It is the SAME column, not a second sidebar (his A1018, 2026-11-19): while it is drawn, up or on its way, the plan of the chrome's doors reads the column as shown
//! (`drawn_column`), so its head has the search and the chip of the projects and its foot the funnel, the mark of updates, the `...` menu and the plus, in the list's own places, and
//! the bar draws none of those at the same time and has them again when the drawer is gone. The past rows are in it too (his A1089a: the sessions have no panel beside the panes in
//! any layout, so ⌥⌘S, the palette and the lines of the menus bring this drawer by hand with the rows on and the keyboard in its filter: `sessions_door.rs`; a drawer that the pointer
//! brought is held while the filter has the keyboard, `drawer_is_held`). Its head has no panel sign (his A1085h) and holds the search and, where the list hides itself, the PIN at the place of the list's own
//! hide button (`keep_toggle`, his A1179a: a list that came over the panes by its corner door went again at the next press, and nothing in it could keep it): a press on the pin writes `never`, the word that the
//! row `Tab list` of Settings and the palette's `Always show the tab list` write, so the list is in the layout and the drawer is gone. The `tabs-list` door (the corner's, `list_door`; the bar's where the bar stays)
//! is what brings the drawer, and lies under it. A list that a hand put away has no pin: its setting is `never` already, and its way back into the layout is the `side-show` door.
//!
//! A list that a hand put away (`sidebar.away`: its own button, the palette, the View menu or the swipe) has this drawer at the left edge too (his A964b: the list
//! comes out by itself when the pointer goes to the edge, for as long as it stays there). That is a SECOND REASON FOR THE DRAWER (`drawer_on`) and not a second
//! state: what put the list away is still `away`, so the panes stay where they are, the list's own button, its key and the swipe still bring it back into the layout, and
//! `tabs_hide` is not touched. The window has the one `Hiding` and the one branch of the frame, so a window never has two drawers; the mark of a tab that waits
//! (`render_hide_mark`) and the keys that count the list as it is drawn (`list_hides`) are still the hiding list's only.
//!
//! On the Glass the drawer lays no fill of its own (his A1037c, 2026-11-20): the list in the layout paints nothing and shows the window's ground over what the system's glass shows behind the window, and
//! a flat colour worked out over an assumed desktop reads like it over that one desktop only. So the glass shows through the drawer too, and what lies under its strip is cut away instead
//! (`layer_beside_drawer`: a clip from the drawer's edge to the window's other edge, not a shift, so the panes stay where they are laid out); its shadow is cast beside the strip
//! (`render_drawer_cast`). Where the ground is solid (Classic), and where a native page of the Browser is the system's own view that the clip does not reach, the drawer keeps its fill (`drawer_fill_of`).
//!
//! The ears are one layer of the frame that paints nothing and hears the pointer in the capture phase, as the swipe's ear hears the wheel, so
//! no pane and no card that occludes can hide the pointer from it; it stops nothing. With no drawer in the window there is no layer at all.

use super::*;
use crate::config::TabsHide;
use crate::design::{self, Tone};
use crate::sidebar::hide::{self, Drawer, Moment};
use crate::sidebar::{self as model};
use gpui_kit::{AnyElement, AnyView, MouseExitEvent, Pixels, Point};
use crate::design::{Form, Shaped};

/// How the drawer last came or went: where it was then (0 is away, 1 is all out), where it goes, and when it began. It is kept after the
/// moment is over, and goes with the next one.
#[derive(Clone, Copy, Debug)]
pub(super) struct Glide {
    pub(super) from: f32,
    pub(super) to: f32,
    pub(super) since: Instant,
}

impl Glide {
    /// How far out the drawer is at `now`, on the list's own curve for the list's own time (`widgets::list_way`, `widgets::MOTION`): the drawer moves as the list in the layout does.
    pub(super) fn at(self, now: Instant) -> f32 {
        let done = now.saturating_duration_since(self.since).as_secs_f32() / widgets::MOTION.as_secs_f32();
        self.from + (self.to - self.from) * widgets::list_way(done)
    }

    /// Whether its time is over.
    pub(super) fn over(self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= widgets::MOTION
    }
}

/// What the last pointer event or frame knew of the window that the timer and the next frame need again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct View {
    /// How wide the window is, in points.
    width: f32,
    /// The window is in front.
    active: bool,
}

/// What the window keeps of the drawer.
pub(super) struct Hiding {
    /// The rule's state: whether it is up, what brought it, where the pointer is.
    pub(super) drawer: Drawer,
    view: View,
    /// A button was down at the last event of the pointer.
    pressed: bool,
    /// The place of the last event was one where no program had the mouse.
    free: bool,
    /// How many cards of tabs are open: each holds the drawer while the pointer is on it, over the panes.
    pub(super) cards: Rc<Cell<usize>>,
    /// The keyboard is in the field or the rows of the sessions, the past rows of the drawer (his A1089a): looked at in each frame (`hide_frame`, which has the window to ask), and it holds a
    /// drawer that the pointer brought as an open menu does, so that it does not go while a person types. A drawer that a hand brought is not held by it: it stays by itself until Escape or a press in a pane.
    keys: bool,
    /// The timer that ends the 400 ms; none while no clock runs.
    timer: Option<Task<()>>,
    /// Whether the last frame drew the drawer as up.
    was_up: bool,
    glide: Option<Glide>,
    /// Whether this frame draws the drawer at all, up or on its way in or out (`hide_frame` says it before the bar and the column are made, and they read it, `drawer_is_drawn`).
    drawn: bool,
    /// The strip of the horizontal tabs, when it hides: its own rule and its own state (`strip_hide.rs`), so the list's drawer is not touched by it.
    pub(super) strip: super::strip_hide::StripHiding,
}

impl Hiding {
    pub(super) fn new() -> Self {
        Hiding {
            drawer: Drawer::default(),
            view: View::default(),
            pressed: false,
            free: true,
            cards: Rc::default(),
            keys: false,
            timer: None,
            was_up: false,
            glide: None,
            drawn: false,
            strip: super::strip_hide::StripHiding::new(),
        }
    }

    /// Everything the setting being off, or a window too narrow for the list, leaves behind.
    pub(super) fn forget(&mut self) {
        self.drawer = Drawer::default();
        self.timer = None;
        self.was_up = false;
        self.glide = None;
        self.drawn = false;
        self.keys = false;
    }
}

/// One card of a tab that is open: it holds the drawer for as long as it lives.
struct OpenCard(Rc<Cell<usize>>);

impl OpenCard {
    fn new(cards: &Rc<Cell<usize>>) -> Self {
        cards.set(cards.get() + 1);
        OpenCard(cards.clone())
    }
}

impl Drop for OpenCard {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}

/// The view that a tab's card is shown in while it counts as open: the card itself, and the count.
struct CountedCard {
    card: AnyView,
    _open: OpenCard,
}

impl Render for CountedCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.card.clone()
    }
}

/// What the window says of itself to the ear. Whether it is in front is what `notify::window_active` says, which a script's `active yes`
/// can turn on: a window of an offscreen run is never in front by itself.
fn view_of(window: &Window) -> View {
    View { width: f32::from(crate::scale::viewport(window).width), active: crate::notify::window_active(window) }
}

/// The grey of the desktop that the glass's numbers are measured over (`glass_style`: the tint over a middle grey reads 85 to 88 of 255 where a Mac's glass reads 88).
const DESKTOP_GREY: f32 = 0.5;

/// The same for a DARK look on the glass of macOS 26, which the system tints itself (`Theme::tint_counted`; a light look is not asked to move: there is no picture of it). Laid over a middle grey the
/// drawer read 57 of 255 in his picture of 2026-11-19, where the list, the Thread's pane and the gaps between the panes read 40 (the pane paints nothing and is the list's own tone,
/// `Theme::card_on_ground`): the desktop under his window is darker than a middle grey. 0.31 is the grey that the list's 40 comes from, the sidebar's fill (47 per cent of its tone) over the
/// system's tint (34 per cent) over that grey: 39.7 of 255.
const DESKTOP_GREY_TINTED: f32 = 0.31;

/// One flat colour for the list's ground, for a drawer that cannot show the real one: the ground itself where it is solid (Classic: exactly the list's colour), and on the Glass the sidebar's fill laid over the
/// glass that a grey desktop gives under the window's tint. The list paints nothing of its own, the window's ground is under it (`Theme::window_ground`): the sidebar's tone, solid, in Classic, and on the Glass the
/// sidebar's fill at the glass's alpha, with the system's glass and the desktop showing through. So on the Glass a flat colour is the list's over the one desktop it was worked out for and not over any other: it
/// was the look's `Ground` tone at alpha 1 (12 of 255 against 40 in his two pictures of 2026-11-19), then the fill over a middle grey (57 against 40 the same day), then over the grey that his list of that day came from
/// (40, and over his desktop of 2026-11-20 the list read 22: his A1037c). That is why the Glass does not use it any more: its drawer lays no fill, shows the real glass as the list does, and the layer under it is cut
/// away (`drawer_fill_of`, `Workspace::layer_beside_drawer`). It stays the fill of a window in which a native page of the Browser is DRAWN now, which the cut does not reach (`native_page_drawn`: a window that merely has pages, with a Thread in front, shows the real glass), and of every solid ground.
pub(super) fn drawer_ground(theme: &Theme) -> Hsla {
    let ground = theme.window_ground();
    if ground.a >= 1.0 {
        return ground;
    }
    let [r, g, b, a] = theme.tint;
    let grey = if theme.tint_counted && theme.appearance == crate::theme::Appearance::Dark { DESKTOP_GREY_TINTED } else { DESKTOP_GREY };
    let glass = crate::theme::over(gpui_kit::Rgba { r, g, b, a }.into(), gpui_kit::Rgba { r: grey, g: grey, b: grey, a: 1.0 }.into());
    Hsla { a: 1.0, ..crate::theme::over(ground, glass) }
}

/// What the drawer is filled with, if anything. A solid ground (Classic) is laid as it is: the drawer is the list's own colour. On the Glass the drawer lays NOTHING, whatever the look, the platform and the tint: the
/// real glass shows through it as it does through the list, over any desktop, and the panes under its strip are cut away so that none of them shows (`Workspace::layer_beside_drawer`). A native page of the Browser is
/// the system's own view, laid over the window by the system and not by GPUI, so the cut does not reach it: a window in which one is drawn now (`native_page`, `Workspace::native_page_drawn`) keeps the flat
/// fill that it had (`drawer_ground`), with the page covered by it. That is the one state in which the drawer is not the colour of the list that a hand opens over every desktop.
pub(super) fn drawer_fill_of(theme: &Theme, native_page: bool) -> Option<Hsla> {
    (theme.window_ground().a >= 1.0 || native_page).then(|| drawer_ground(theme))
}

/// Where the drawer's right edge is (its left one for a list at the right), in real points from the window's edge that it comes out of: where the box that `render_drawer` lays ends, which is where the
/// layer is cut and where the shadow's box begins. The width and the part of it that is still outside the window are each a length of the interface scale, which rounds to the half point, so the edge is worked out
/// the way the box is laid (a sum of the two) and not as one length of the part that has come in: at 125 per cent a width of 301 with the drawer half way out ends at 188.5, and the part alone would say 188.
pub(super) fn drawer_edge(width: f32, out: f32) -> f32 {
    crate::scale::lens(width) + crate::scale::lens(-width * (1.0 - out))
}

/// How far past the drawer's edge the box that casts its shadow reaches into the cut that begins at that edge: one point. The scene drops a shadow whose own rectangle does not reach into the clip it is drawn in
/// (`Scene::insert_primitive`), and the rectangle of a shadow with no spread ends where its box does, so a box that ended exactly at the edge would be dropped. The cut used to begin one hair INSIDE the edge,
/// so that the body of the shadow lay under the drawer's own hairline; the card's line has moved out of the drawer (`tabs-drawer-line`), and in a Light look of the Glass there is no line at all, so that column
/// showed the body of the shadow as a dark line of its own that a list put away by hand does not have (his A1085g). Past the edge, the strip is the window's ground and the shadow falls on the panes only.
const CAST_PAST_EDGE: f32 = 1.0;

impl Workspace {
    /// Whether the setting asks for a list that hides: it is `auto` or `hidden` and the tabs are in the list.
    pub(super) fn tabs_hide_on(&self) -> bool {
        self.config.tabs_hide.hides() && self.vertical()
    }

    /// Whether the list is hidden in a window this wide: the setting is on and the list would have room (a window under 480 points has the
    /// strip, whatever the setting says).
    pub(super) fn list_hides(&self, window_width: f32) -> bool {
        self.tabs_hide_on() && self.list_room(window_width) > 0.0
    }

    /// Whether this window's list has a drawer at the left edge at all: it hides itself (`tabs_hide_on`), or a hand put it away (`sidebar.away`) and the tabs are still in the
    /// list. The two do not meet in a real window (`put_the_list_away` refuses while the list hides, and `tabs_hide_changed` lets go of what a hand put away); a window that had both
    /// would still have the one drawer, since the state and the frame's branch are one.
    pub(super) fn drawer_on(&self) -> bool {
        // Zen mode puts the list away for good: it has no drawer either (`zen.rs`).
        !self.zen_on() && (self.tabs_hide_on() || (self.vertical() && self.sidebar.away))
    }

    /// Whether the list has its drawer in a window this wide: it has one, and the list would have room (a window under 480 points has the strip and no list, so no edge to bring it from).
    pub(super) fn list_has_drawer(&self, window_width: f32) -> bool {
        self.drawer_on() && self.list_room(window_width) > 0.0
    }

    /// How wide the list is on the screen, in the layout or as the drawer: nothing while it has a drawer (it hides, or a hand put it away) and the drawer is not up.
    pub(super) fn list_width(&self, window_width: f32) -> f32 {
        if self.list_has_drawer(window_width) {
            if self.sidebar.hiding.drawer.is_up() { self.list_room(window_width) } else { 0.0 }
        } else {
            self.side_width(window_width)
        }
    }

    /// How far down the edge begins, in design points: under the window's top row, where the traffic lights and the buttons of the corner stand. In a window that shows those buttons
    /// only under the pointer (`chrome_pill.rs`) it is under the strip that brings them, which in the compact look and over the Sessions panel reaches lower than the row does: the
    /// corner is the pill's, and a pointer on its way down the edge is the list's only once it has left the strip. A list at the right has no such corner: its edge begins at the row.
    fn edge_top(&self) -> f32 {
        if self.sidebar.chrome.applies() && !self.list_at_right() { self.chrome_zone().height.max(bar_row()) } else { bar_row() }
    }

    /// Whether something covers the window so that the drawer neither comes nor stays: the palette, the overview, a sheet, a viewer. The menu of a tab and the menu of the
    /// mark are the drawer's own and are not here.
    pub(super) fn covers_the_window(&self) -> bool {
        self.palette.is_some()
            || self.overview.is_some()
            || self.gallery
            || self.viewer.is_some()
            || self.task.is_some()
            || self.pick.is_some()
            || self.schedules_open.is_some()
            || self.pane_menu.is_some()
            || self.files_menu.is_some()
            || self.update_covered()
    }

    /// Whether something that belongs to the drawer is open, so that it stays: the menu of a tab, the menu of its mark, a rename, a tab or
    /// a pane that is carried, the drawer's own edge or divider being dragged, the card of a tab, a glance that a key asked for (`glance.rs`). The menus that hang from the drawer's own doors are `sidebar.menu` as the tab's is:
    /// the chip's menu of the projects (`strip_scope`), the `...` menu of the foot (`bar_menu`) and the funnel's and the plus's.
    fn drawer_is_held(&self, cx: &gpui_kit::App) -> bool {
        self.sidebar.menu.is_some()
            || self.bar_glance_holds()
            || self.mark_menu.is_some()
            || self.renaming.is_some()
            || self.sidebar.carry.is_some()
            || self.edge_is_dragged()
            || self.sidebar.hiding.cards.get() > 0
            || (self.sidebar.hiding.keys && self.sidebar.hiding.drawer.cause() != Some(hide::Cause::Hand))
            || cx.has_active_drag()
    }

    /// Whether the keyboard is in the field or the rows of the sessions: the field of the filter, or the stop of the list of rows that a key walks.
    pub(super) fn sessions_have_keys(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.files.sessions.open && (self.files.card.filter.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) || self.sessions_list_has_keys(window, cx))
    }

    /// Whether the keyboard is in the rows of the sessions, at the stop of the list that a key walks, and not in the field of the filter.
    pub(super) fn sessions_list_has_keys(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.files.card.stops.borrow().get("sessions-list").is_some_and(|stop| stop.contains_focused(window, cx))
    }

    /// How the pointer reaches the list's drawer: `Reach::LIST`, and with `hidden` an edge of no depth, so that the pointer at the edge brings nothing (`tabs_hidden.rs`) while the pointer in a drawer that
    /// a hand or a peek brought is still the rule's to read (it keeps the drawer, and a press outside it puts it away).
    fn list_reach(&self) -> hide::Reach {
        if self.config.tabs_hide == TabsHide::Hidden { hide::Reach { edge: 0.0, ..hide::Reach::LIST } } else { hide::Reach::LIST }
    }

    /// The question of the rule, with what the window knows now.
    fn hide_moment(&self, cx: &gpui_kit::App) -> Moment {
        let hiding = &self.sidebar.hiding;
        Moment {
            width: self.list_room(hiding.view.width),
            top: self.edge_top(),
            reach: self.list_reach(),
            free: hiding.free && hiding.view.active,
            pressed: hiding.pressed,
            held: self.drawer_is_held(cx),
            covered: self.covers_the_window(),
        }
    }

    // ---- the ears ----------------------------------------------------------------------------------------------------------------------------

    /// The ear of the drawer for the frame that is drawn: a layer that paints nothing and puts up three listeners in the capture phase (the
    /// pointer moves, a button goes down, the pointer leaves the window), and none at all where there is nothing to hear.
    pub(super) fn hide_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.drawer_on() {
            return None;
        }
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    let moved = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase.capture() {
                            let (at, pressed, view) = (event.position, event.pressed_button.is_some(), view_of(window));
                            let _ = moved.update(cx, |workspace, cx| workspace.hear_pointer(Some(at), pressed, view, cx));
                        }
                    });
                    let pressed = this.clone();
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase.capture() {
                            let (at, view) = (event.position, view_of(window));
                            let _ = pressed.update(cx, |workspace, cx| workspace.hear_press(at, view, cx));
                        }
                    });
                    let left = this.clone();
                    window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                        if phase.capture() {
                            let view = view_of(window);
                            let _ = left.update(cx, |workspace, cx| workspace.hear_pointer(None, false, view, cx));
                        }
                    });
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    /// The pointer moved, or left the window (`None`).
    fn hear_pointer(&mut self, at: Option<Point<Pixels>>, pressed: bool, view: View, cx: &mut Context<Self>) {
        if !self.drawer_on() {
            self.sidebar.hiding.forget();
            return;
        }
        // The rule is written for a list at the left: a list at the right is fed the pointer as a mirror shows it (`sidebar::from_edge`).
        let side = self.tabs_side();
        let place = at.map(|at| (model::from_edge(side, view.width, crate::scale::design(f32::from(at.x))), crate::scale::design(f32::from(at.y))));
        // With `hidden` the edge has no depth (`list_reach`): the pointer is known to the rule all the same, for a drawer that a peek brought is the pointer's once it is in it, but nothing it does at the edge brings one.
        // The edge is the window's own margin (the gutter of 8 on a Mac, the rim of `INSET` on Windows; both are wider than `hide::EDGE`), which no pane covers; a program that has the mouse is asked all the same, for a
        // layout in which a pane would reach it.
        let free = match at {
            Some(at) if self.config.tabs_hide != TabsHide::Hidden && hide::at_edge(place, self.edge_top()) => !self.program_has_the_mouse(at, cx),
            _ => true,
        };
        let hiding = &mut self.sidebar.hiding;
        hiding.view = view;
        hiding.pressed = pressed;
        hiding.free = free;
        hiding.drawer.point(place);
        self.settle_the_drawer(cx);
    }

    /// A button went down: a press anywhere but in the drawer puts it away at once. The press goes on to what is under it.
    fn hear_press(&mut self, at: Point<Pixels>, view: View, cx: &mut Context<Self>) {
        if !self.drawer_on() {
            return;
        }
        // A press ends a glance at the bar, so that what it brought goes as a drawer goes that the pointer brought (`glance.rs`).
        self.end_the_bar_glance();
        let side = self.tabs_side();
        let hiding = &mut self.sidebar.hiding;
        hiding.view = view;
        hiding.drawer.point(Some((model::from_edge(side, view.width, crate::scale::design(f32::from(at.x))), crate::scale::design(f32::from(at.y)))));
        let moment = self.hide_moment(cx);
        let was = self.sidebar.hiding.drawer.is_up();
        self.sidebar.hiding.drawer.press(&moment);
        if was != self.sidebar.hiding.drawer.is_up() {
            cx.notify();
        }
        self.arm_the_drawer_timer(cx);
    }

    /// The rule asked again, after a pointer event or when the timer ends: the window is drawn again when what is on show changes.
    fn settle_the_drawer(&mut self, cx: &mut Context<Self>) {
        let moment = self.hide_moment(cx);
        let was = self.sidebar.hiding.drawer.is_up();
        let up = self.sidebar.hiding.drawer.settle(&moment, widgets::now());
        if up != was {
            cx.notify();
        }
        self.arm_the_drawer_timer(cx);
    }

    /// The timer of the 400 ms: set while a clock runs (the pointer is away from a drawer it brought and nothing holds it), put down when
    /// none does. A timer that is set is not set again at each move of the pointer: when it ends the rule is asked, and a time that is not
    /// yet over sets it again for what is left.
    pub(super) fn arm_the_drawer_timer(&mut self, cx: &mut Context<Self>) {
        let hiding = &mut self.sidebar.hiding;
        let Some(left) = hiding.drawer.leaves_in(widgets::now()) else {
            hiding.timer = None;
            return;
        };
        if hiding.timer.is_some() {
            return;
        }
        hiding.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left + Duration::from_millis(20)).await;
            let _ = this.update(cx, |this, cx| {
                this.sidebar.hiding.timer = None;
                this.settle_the_drawer(cx);
            });
        }));
    }

    /// Escape, before it goes to whoever has the keyboard (the root hears it in the capture phase): it puts the drawer away, unless a menu
    /// or a rename of the drawer's is open, which Escape is for. It is the drawer's then and goes no further, so a program in the pane (an
    /// agent that Escape interrupts, vim) is not sent a key that only meant "put the list away". The keyboard goes back to the pane if it was
    /// on the list: a stop that is not drawn hears nothing.
    pub(super) fn hide_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &event.keystroke.modifiers;
        if event.keystroke.key != "escape" || m.control || m.alt || m.platform || m.shift || m.function {
            return;
        }
        if !self.sidebar.hiding.drawer.is_up() || self.sidebar.menu.is_some() || self.mark_menu.is_some() || self.renaming.is_some() {
            return;
        }
        let moment = self.hide_moment(cx);
        self.sidebar.hiding.drawer.put_away(&moment);
        self.end_the_bar_glance();
        if self.rail_has_keys(window, cx) || self.sessions_have_keys(window, cx) {
            self.focus_current(window, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    // ---- the doors of a hand -----------------------------------------------------------------------------------------------------------------

    /// The list button of the bar: the drawer comes, or goes when it is up.
    pub(super) fn toggle_the_drawer(&mut self, cx: &mut Context<Self>) {
        let moment = self.hide_moment(cx);
        self.sidebar.hiding.drawer.toggle(&moment);
        cx.notify();
    }

    /// A key or the swipe asks for the drawer.
    pub(super) fn bring_the_drawer(&mut self, cx: &mut Context<Self>) {
        self.sidebar.hiding.drawer.bring();
        cx.notify();
    }

    /// The drawer is put away at once (the keyboard left the list, a tab was chosen with a key): nothing when it is not up.
    pub(super) fn put_the_drawer_away(&mut self, cx: &mut Context<Self>) {
        if !self.sidebar.hiding.drawer.is_up() {
            return;
        }
        let moment = self.hide_moment(cx);
        self.sidebar.hiding.drawer.put_away(&moment);
        self.sidebar.menu = None;
        cx.notify();
    }

    /// The key `tabs_hide` was changed: what the old way had is let go (the list that a swipe put away, the drawer, the menu of a tab) and the
    /// panes glide to the room they have now.
    pub(super) fn tabs_hide_changed(&mut self, _now: TabsHide, cx: &mut Context<Self>) {
        self.sidebar.hiding.forget();
        // The strip that hides has its own state, and the setting is its too.
        self.sidebar.hiding.strip.forget();
        self.sidebar.away = false;
        self.sidebar.swipe.forget();
        self.sidebar.menu = None;
        cx.notify();
    }

    // ---- the frame ---------------------------------------------------------------------------------------------------------------------------

    /// Looked at in each frame before it is drawn: what the rule says for this frame, and the glide of the drawer. It gives how far out the
    /// drawer is (0 to 1) and how wide, when there is something to draw.
    pub(super) fn hide_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<(f32, f32)> {
        let width = f32::from(crate::scale::viewport(window).width);
        let active = crate::notify::window_active(window);
        self.sidebar.hiding.view = View { width, active };
        if !self.list_has_drawer(width) {
            self.sidebar.hiding.forget();
            return None;
        }
        if !active {
            // A window that is behind has no pointer in it. A drawer that a hand asked for stays.
            self.sidebar.hiding.drawer.point(None);
        }
        self.sidebar.hiding.keys = self.sessions_have_keys(window, cx);
        let moment = self.hide_moment(cx);
        let now = widgets::now();
        let up = self.sidebar.hiding.drawer.settle(&moment, now);
        let moves = crate::design::springs::chrome_moves();
        if up != self.sidebar.hiding.was_up {
            let hiding = &mut self.sidebar.hiding;
            let from = hiding.glide.map_or(if hiding.was_up { 1.0 } else { 0.0 }, |glide| glide.at(now));
            hiding.was_up = up;
            hiding.glide = moves.then_some(Glide { from, to: if up { 1.0 } else { 0.0 }, since: now });
            if !up && (self.rail_has_keys(window, cx) || self.sidebar.hiding.keys) {
                // The keyboard was on the list, which is not drawn any more: it goes back to the pane.
                self.focus_current(window, cx);
            }
        }
        let hiding = &mut self.sidebar.hiding;
        let out = match hiding.glide {
            Some(glide) if moves => {
                if glide.over(now) {
                    hiding.glide = None;
                } else if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                glide.at(now)
            }
            _ if up => 1.0,
            _ => 0.0,
        };
        self.arm_the_drawer_timer(cx);
        self.sidebar.hiding.drawn = out > 0.0;
        (out > 0.0).then_some((out, moment.width))
    }

    /// Whether this frame draws the drawer, up or gliding in or out. The bar and the column read it in the frame, after `hide_frame` has said it.
    pub(super) fn drawer_is_drawn(&self) -> bool {
        self.sidebar.hiding.drawn
    }

    /// What this frame's drawer is filled with, if anything (`drawer_fill_of`): none on the Glass, the flat fill where the ground is solid or a native page of the Browser is drawn over the window
    /// now. It asks whether a page is DRAWN (`native_page_drawn`) and not whether the window has native pages (`native_active`): the pages stay made for as long as the window lives, so a window in which a
    /// Browser tab was once opened kept the flat fill for every Thread after it, and the drawer read 40 of 255 where the list that a hand opened read 33 to 35 (his A1085g, 2026-11-24, A1037c reopened).
    pub(super) fn drawer_fill(&self) -> Option<Hsla> {
        drawer_fill_of(&self.theme, self.native_page_drawn())
    }

    /// The drawer over the panes: the column of the list at its width, `out` of the way out from the edge that the list stands at, with a hairline at the edge of it and a shadow. With a `fill` (a solid ground, or a native
    /// page under it) it is a box of that colour that casts the shadow itself. Without one, on the Glass, it is the window's ground that shows in the strip, as it does for the list, and the layer under the strip
    /// is cut away (`layer_beside_drawer`) so that no pane shows through; the shadow is cast beside the strip (`render_drawer_cast`). It occludes either way, so that what is under it does not hover or take a click.
    pub(super) fn render_drawer(&self, width: f32, out: f32, fill: Option<Hsla>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let at_right = self.list_at_right();
        let column = self.side_column(width, true, window, cx);
        // The drawer has an id of its own: the buttons of its first row (the search) and its foot (the plus) are the buttons of the bar, or of the corner of a window in one row,
        // again, under the same names, and GPUI keeps what a press has begun under the path of ids a button stands at. Without a stateful parent the two paths
        // are one, the bar's button (which is not under the pointer) clears the press of the drawer's, and the click never comes.
        probe::named(
            div()
                .id("tabs-drawer")
                .absolute()
                .top_0()
                // It comes out of the edge the list stands at (`tabs_side`): the left edge, or the right one.
                .when(!at_right, |this| this.left(px(-width * (1.0 - out))))
                .when(at_right, |this| this.right(px(-width * (1.0 - out))))
                .w(px(width))
                .h_full()
                .when_some(fill, |this, fill| this.bg(fill).shadow(design::shadow(&theme, Tone::Floating)))
                .occlude()
                // A session carried out of the past rows that the drawer holds is over no pane while the pointer is still in the drawer (`session_over_float`).
                .on_drag_move::<card::DraggedSession>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<card::DraggedSession>, _, cx| this.session_over_float(event, cx)))
                .child(column)
                // The line is the card's own (`design::card_line`) and stands where the card's line stands when the list is docked: in the first column of what is beside the drawer, a point outside
                // its box, so that a list put away by hand and one that the pointer brings end at one line (his A1085g). None where a card has none (`card_has_outline`, a Light look of the Glass),
                // and then no column at the drawer's edge is darker than the ground either (`CAST_PAST_EDGE`).
                .when(self.card_has_outline(), |this| {
                    this.child(probe::named(
                        div()
                            .absolute()
                            .top_0()
                            .when(!at_right, |this| this.right(px(-1.0)))
                            .when(at_right, |this| this.left(px(-1.0)))
                            .w(px(1.0))
                            .h_full()
                            .bg(design::card_line(&theme)),
                        || "tabs-drawer-line".to_string(),
                    ))
                }),
            || "tabs-drawer".to_string(),
        )
        .into_any_element()
    }

    /// The bar, the panes and the rest of the layer, under a drawer that lays no fill: cut away from the drawer's edge to the window's other edge, so that the strip the drawer covers is the window's own ground and
    /// nothing that lies under it shows there. It is a clip and not a shift: the layer is laid out where it always was (the panes do not move for the drawer), only what is drawn of it and what the pointer reaches
    /// is the part beside the drawer, and the clip follows the drawer's edge frame by frame while it comes and goes. The holder is as big as the window and stands where the window does, so that everything in it is laid
    /// out exactly as it is without the clip; the list that slides the panes (`slide_layer`) is laid inside it as it is anywhere else.
    pub(super) fn layer_beside_drawer(
        &self,
        root: gpui_kit::Div,
        layer: Vec<AnyElement>,
        width: f32,
        out: f32,
        viewport: (f32, f32),
        window_size: gpui_kit::Size<Pixels>,
    ) -> gpui_kit::Div {
        let edge = drawer_edge(width, out);
        let at_right = self.list_at_right();
        let holder = div()
            .absolute()
            .top_0()
            .w(window_size.width)
            .h(window_size.height)
            .when(!at_right, |this| this.left(crate::scale::raw(-edge)))
            .when(at_right, |this| this.left_0());
        let holder = self.slide_layer(holder, layer, viewport);
        root.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .overflow_hidden()
                .when(!at_right, |this| this.left(crate::scale::raw(edge)).right_0())
                .when(at_right, |this| this.left_0().right(crate::scale::raw(edge)))
                .child(holder),
        )
    }

    /// The shadow of a drawer that lays no fill, cast beside the strip and not under it. A shadow is not cut out under the box that casts it (only an inset one is clipped to its box), so on a box that lets the glass
    /// through it would darken the strip itself, and a test cannot see a shadow to tell. It is cast from a second box of the drawer's own size, one hair further out than the drawer (`CAST_PAST_EDGE` says why),
    /// inside a cut that begins at the drawer's edge, so that what shows of it is what falls on the panes and no column of the strip is darkened. It takes no press and no hover: it is a box with no handler, and the
    /// drawer's own box occludes.
    pub(super) fn render_drawer_cast(&self, width: f32, out: f32) -> AnyElement {
        let theme = self.theme;
        let at_right = self.list_at_right();
        let begins = drawer_edge(width, out);
        // The box's place inside that cut: `width` back from the edge it comes out of, and the hair that it reaches past it.
        let behind = CAST_PAST_EDGE - crate::scale::lens(width);
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .overflow_hidden()
            .when(!at_right, |this| this.left(crate::scale::raw(begins)).right_0())
            .when(at_right, |this| this.left_0().right(crate::scale::raw(begins)))
            .child(probe::named(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(px(width))
                    .when(!at_right, |this| this.left(crate::scale::raw(behind)))
                    .when(at_right, |this| this.right(crate::scale::raw(behind)))
                    .shadow(design::shadow(&theme, Tone::Floating)),
                || "tabs-drawer-shadow".to_string(),
            ))
            .into_any_element()
    }

    /// What a scripted run reads of the drawer (`describe`): whether it is up and what brought it, or that the window has no room for a list.
    pub(super) fn describe_hiding(&self) -> String {
        let hiding = &self.sidebar.hiding;
        if self.list_room(hiding.view.width) <= 0.0 {
            return "hides: no room for a list".to_string();
        }
        match hiding.drawer.cause() {
            Some(hide::Cause::Pointer) => "hides: drawer up (pointer)".to_string(),
            Some(hide::Cause::Hand) => "hides: drawer up (hand)".to_string(),
            // A line of the dump for the scripts ends with a newline, as the strip's do (`describe_strip_hiding`); here it is put in the middle of the list's own line.
            Some(hide::Cause::Peek) => "hides: drawer up (peek)\n".trim_end().to_string(),
            None => "hides: drawer down".to_string(),
        }
    }

    /// How many tabs other than the one in front hold a pane that asks for the person, as the queue of asks says it: the Dock icon's number
    /// follows the same queue (`Standing::needs_you`), so the mark and the badge never disagree.
    fn tabs_that_ask(&self, cx: &gpui_kit::App) -> usize {
        self.tabs
            .iter()
            .enumerate()
            .filter(|(ix, tab)| *ix != self.active && self.float.panes(tab).iter().any(|id| self.pane_asks_the_person(*id, cx)))
            .count()
    }

    /// The mark at the left edge while the list is hidden: a tab needs the person (or, where the grid's Badge cells say so, an agent finished or
    /// failed out of sight). It counts as the number on the Dock icon does (`config::grid::dock_number`, `workspace/dock_count.rs`), so the two
    /// never disagree. It is a thin bar in the colour of a waiting dot, in the window's margin where the edge is.
    pub(super) fn render_hide_mark(&self, window: &Window, cx: &gpui_kit::App) -> Option<AnyElement> {
        if !self.list_hides(f32::from(crate::scale::viewport(window).width)) {
            return None;
        }
        let (notifications, dock) = (&self.config.notifications, self.config.dock());
        let mut standing = crate::config::grid::Standing::asking(self.tabs_that_ask(cx));
        if crate::config::grid::counts_the_tabs(notifications, dock) {
            standing = standing.plus(self.dock_standing(crate::notify::window_active(window), cx));
        }
        if crate::config::grid::dock_number(&standing, notifications, dock) == 0 {
            return None;
        }
        Some(
            probe::named(
                div()
                    .absolute()
                    .when(!self.list_at_right(), |this| this.left(px(2.0)))
                    .when(self.list_at_right(), |this| this.right(px(2.0)))
                    .top(px(bar_row() + 12.0))
                    .w(px(4.0))
                    .h(px(28.0))
                    .shaped(Form::Round)
                    // dot token: it says a tab waits, as the dots of the list do
                    .bg(self.theme.waiting),
                || "tabs-hide-mark".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The list button of the bar while the list is hidden, after the Sessions button (where the layout button is when the list is in the
    /// strip's place): it brings the drawer. It is the bar's alone: the drawer is the list's own column and has no copy of it (his A1018), so while the drawer is up it lies over this
    /// button, and what puts the drawer away is Escape, a press in a pane, a swipe over it or the pointer leaving.
    pub(super) fn list_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let up = self.sidebar.hiding.drawer.is_up();
        probe::named(
            controls::bar_button("tabs-list", assets::LIST, self.theme)
                .selected(up)
                .tooltip(widgets::tip(if up { tr!("Put the tab list away") } else { tr!("Show the tab list") }, None, None, self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_the_drawer(cx))),
            || "tabs-list".to_string(),
        )
    }

    /// The sign of the buttons that put the list away and bring it back: the panel at the edge the list stands at, the one a window draws for its sidebar
    /// (`tabs_side`: the left edge's, or the right edge's).
    pub(super) fn panel_sign(&self) -> &'static str {
        if self.list_at_right() { assets::PANEL_RIGHT } else { assets::PANEL_LEFT }
    }

    /// The first button of the list's head: it puts the whole list away (`put_the_list_away`, `sidebar_swipe.rs`). Its sign is the panel at the left edge,
    /// the one a window draws for its sidebar; the Sessions button after it wears the clock and the layout button the list or the window's top band, so no
    /// two buttons of the head are alike (`build130_tab_list_one_list`).
    pub(super) fn hide_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::bar_button("side-hide", self.panel_sign(), self.theme)
                .tooltip(widgets::tip(tr!("Hide the tab list"), None, None, self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.put_the_list_away(cx))),
            || "side-hide".to_string(),
        )
    }

    /// The pin in the head of the drawer of a list that hides itself (`tabs_hide_on`), at the place where the list's own hide button stands: it keeps the list open (`keep_the_list_open`). It is no
    /// panel sign, which the head of a drawer does not have (his A1085h), and a list in the layout has no pin at all: there is nothing there to keep.
    pub(super) fn keep_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::bar_button("side-keep", assets::PIN, self.theme)
                .tooltip(widgets::tip(tr!("Keep the tab list open"), None, None, self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keep_the_list_open(cx))),
            || "side-keep".to_string(),
        )
    }

    /// The list stays open: the shell is asked to write `never` for `tabs_hide`, the one word that the row `Tab list` of Settings and `Always show the tab list` write, with no key or setting of its own. When the
    /// shell has handed the window the config that file makes, `tabs_hide_changed` lets the drawer go and the panes glide to the room they have beside the list.
    pub(super) fn keep_the_list_open(&mut self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::TabsHide(TabsHide::Never)));
    }

    /// The same button in the bar while the list is away, first, in the place where the head's was: it brings the list back, as wide as it was. It is a disc where it stands in
    /// the plate of the pill (`in_plate`) and the bar's own button where it does not.
    pub(super) fn show_toggle(&self, in_plate: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::bar_button("side-show", self.panel_sign(), self.theme)
                .in_plate(in_plate)
                // In Zen mode this is the corner's one button, and it is the way out (`zen.rs`).
                .tooltip(widgets::tip(if self.zen_on() { tr!(super::zen::LEAVE_ZEN) } else { tr!("Show the tab list") }, None, None, self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    if this.zen_on() {
                        this.leave_zen(window, cx);
                    } else {
                        this.bring_back_the_list(cx);
                    }
                })),
            || "side-show".to_string(),
        )
    }

    /// The door of the list in the corner of a window in one row (the pill, or the first head where the buttons stay drawn): the panel sign at the list's edge, the same for both ways the list
    /// can be out of the layout, so the top of the window is one picture. Where the list hides itself (`tabs_hide`) a press brings the DRAWER over the panes and the list stays out of the
    /// layout (the probe name is `tabs-list`, the bar's old door); where a hand put the list away it brings the list back into the layout (`side-show`, `bring_back_the_list`); in Zen it is the
    /// way out (`show_toggle`).
    pub(super) fn list_door(&self, in_plate: bool, cx: &mut Context<Self>) -> AnyElement {
        if !self.tabs_hide_on() || self.zen_on() {
            return self.show_toggle(in_plate, cx).into_any_element();
        }
        let up = self.sidebar.hiding.drawer.is_up();
        probe::named(
            controls::bar_button("tabs-list", self.panel_sign(), self.theme)
                .in_plate(in_plate)
                .selected(up)
                .tooltip(widgets::tip(if up { tr!("Put the tab list away") } else { tr!("Show the tab list") }, None, None, self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_the_drawer(cx))),
            || "tabs-list".to_string(),
        )
        .into_any_element()
    }

    /// The card of a tab, counted while it is open (the pointer goes onto it, over the panes, and the drawer stays): the builder of the card
    /// is wrapped, and a window whose list has no drawer builds the card as it was.
    pub(super) fn counted_card(
        &self,
        build: impl Fn(&mut Window, &mut gpui_kit::App) -> AnyView + 'static,
    ) -> impl Fn(&mut Window, &mut gpui_kit::App) -> AnyView + 'static {
        let counting = self.drawer_on().then(|| self.sidebar.hiding.cards.clone());
        move |window, cx| {
            let card = build(window, cx);
            match &counting {
                Some(cards) => {
                    let open = OpenCard::new(cards);
                    cx.new(|_| CountedCard { card, _open: open }).into()
                }
                None => card,
            }
        }
    }
}
