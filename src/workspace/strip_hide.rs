//! The window's side of the strip of tabs that hides itself (`tabs_hide = "auto"` with `tabs = "horizontal"`, the owner's A1039f: «и даже скрывать их и показывать только при наведении»).
//! It is the list's drawer (`sidebar_hide.rs`) read for the strip, with the same rule (`crate::sidebar::hide::Drawer`: the same reveal margin `EDGE`, the same 400 ms, the same things that hold
//! it and the same things that cover it), fed the pointer as a MIRROR shows it: the rule is written for an edge at the left, so a point is given to it as `(how far from the strip's edge, how far along it)`.
//!
//! With the setting on and the strip along the top, the strip is not drawn: the bar keeps the traffic lights, the clock of the Sessions, the chip of the project and its buttons, and names the tab in front
//! where the strip was. It comes back while the pointer is within `EDGE` of the window's top edge or in the bar's row, in that same row, and goes 400 ms after the pointer has left it: the panes never move for it.
//! With the strip at the foot (`strip_at = "bottom"`, `strip_bottom.rs`) it is not in the layout and comes OVER the panes, the last row of the window, gliding in from the bottom edge. It comes with the pointer at the
//! edge, with the key of the list's button (the View menu's `Show or Hide Tab List`, which is the key the list's drawer has; F6 walks the areas and brings the list's drawer only) and goes with the pointer leaving, Escape or a press in a pane, never while a menu of a
//! tab, a rename, a tab that is carried or the card of a tab is open. The list's own state is not touched: a window has either the list or the strip, and the state of this one is its own (`Hiding::strip`).
//!
//! On the Glass the row lays no fill of its own, as the drawer does not (his A1037c): what lies under it is cut away (`layer_above_strip`), so the glass shows through it as it does through the bar. Where the ground
//! is solid (Classic) it has the drawer's fill and a shadow.

use super::sidebar_hide::{Glide, drawer_edge};
use super::*;
use crate::config::StripAt;
use crate::sidebar::hide::{self, Drawer, Moment};
use gpui_kit::{AnyElement, MouseExitEvent, Pixels, Point};

/// What the last pointer event or frame knew of the window that the timer and the next frame need again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct StripView {
    /// How high the window is, in design points: the bottom edge's place.
    height: f32,
    /// The window is in front.
    active: bool,
}

/// What the window keeps of the hiding strip.
pub(super) struct StripHiding {
    /// The rule's state: whether it is up, what brought it, where the pointer is (as the mirror shows it).
    pub(super) drawer: Drawer,
    view: StripView,
    /// A button was down at the last event of the pointer.
    pressed: bool,
    /// The place of the last event was one where no program had the mouse.
    free: bool,
    /// The timer that ends the 400 ms; none while no clock runs.
    timer: Option<Task<()>>,
    /// Whether the last frame drew the strip as up.
    was_up: bool,
    glide: Option<Glide>,
    /// How far out the strip is in this frame, 0 to 1: `strip_frame` says it before the bar is made and the bar reads it.
    out: f32,
}

impl StripHiding {
    pub(super) fn new() -> Self {
        StripHiding { drawer: Drawer::default(), view: StripView::default(), pressed: false, free: true, timer: None, was_up: false, glide: None, out: 0.0 }
    }

    /// Everything the setting being off, or the strip going to the other edge, leaves behind.
    pub(super) fn forget(&mut self) {
        self.drawer = Drawer::default();
        self.timer = None;
        self.was_up = false;
        self.glide = None;
        self.out = 0.0;
    }
}

/// What the window says of itself to the ear: its height and whether it is in front (`notify::window_active`, which a script's `active yes` can turn on).
fn view_of(window: &Window) -> StripView {
    StripView { height: f32::from(crate::scale::viewport(window).height), active: crate::notify::window_active(window) }
}

impl Workspace {
    /// Whether the strip is up now as the rule says: the pointer brought it, or a hand did.
    pub(super) fn strip_is_up(&self) -> bool {
        self.sidebar.hiding.strip.drawer.is_up()
    }

    /// Whether this frame draws the strip at all: it does not hide, or it is up or on its way in or out. The bar reads it to make the strip's pieces, in the frame after `strip_frame` has said it.
    pub(super) fn strip_shown(&self) -> bool {
        !self.strip_hides() || self.sidebar.hiding.strip.out > 0.0
    }

    /// How far out the strip is in this frame: all of it unless it hides, then what `strip_frame` found.
    pub(super) fn strip_out(&self) -> f32 {
        if self.strip_hides() { self.sidebar.hiding.strip.out } else { 1.0 }
    }

    /// The place of a point of the window for the rule, which is written for an edge at the left: how far the point is from the strip's edge (the top, or the bottom), and how far along the edge.
    fn strip_place(&self, at: Point<Pixels>, view: StripView) -> (f32, f32) {
        let (x, y) = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)));
        match self.config.strip_at {
            StripAt::Top => (y, x),
            StripAt::Bottom => (view.height - y, x),
        }
    }

    /// Whether something that belongs to the strip is open, so that it stays: the menu of a tab, the menu of its mark, a rename, a tab or a pane that is carried, the card of a tab, a menu that hangs
    /// from the strip's own doors (`sidebar.menu`: the chip of the project, the plus).
    fn strip_is_held(&self, cx: &gpui_kit::App) -> bool {
        self.sidebar.menu.is_some()
            || self.mark_menu.is_some()
            || self.renaming.is_some()
            || self.sidebar.carry.is_some()
            || self.sidebar.hiding.cards.get() > 0
            || cx.has_active_drag()
    }

    /// The question of the rule, with what the window knows now. The strip is as high as its own row where it comes (`strip_own_row`), and its edge runs the whole width of the window.
    fn strip_moment(&self, cx: &gpui_kit::App) -> Moment {
        let hiding = &self.sidebar.hiding.strip;
        Moment {
            width: self.strip_own_row(),
            top: 0.0,
            free: hiding.free && hiding.view.active,
            pressed: hiding.pressed,
            held: self.strip_is_held(cx),
            covered: self.covers_the_window(),
        }
    }

    // ---- the ears ----------------------------------------------------------------------------------------------------------------------------

    /// The ear of the strip for the frame that is drawn: a layer that paints nothing and puts up three listeners in the capture phase (the pointer moves, a button goes down, the pointer leaves the
    /// window), and none at all where the strip does not hide.
    pub(super) fn strip_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.strip_hides() {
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
                            let _ = moved.update(cx, |workspace, cx| workspace.hear_strip_pointer(Some(at), pressed, view, cx));
                        }
                    });
                    let pressed = this.clone();
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase.capture() {
                            let (at, view) = (event.position, view_of(window));
                            let _ = pressed.update(cx, |workspace, cx| workspace.hear_strip_press(at, view, cx));
                        }
                    });
                    let left = this.clone();
                    window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                        if phase.capture() {
                            let view = view_of(window);
                            let _ = left.update(cx, |workspace, cx| workspace.hear_strip_pointer(None, false, view, cx));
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
    fn hear_strip_pointer(&mut self, at: Option<Point<Pixels>>, pressed: bool, view: StripView, cx: &mut Context<Self>) {
        if !self.strip_hides() {
            self.sidebar.hiding.strip.forget();
            return;
        }
        let place = at.map(|at| self.strip_place(at, view));
        // The edge is the window's own margin or the bar's row, which no pane covers; a program that has the mouse is asked all the same, for a layout in which a pane would reach it.
        let free = match at {
            Some(at) if hide::at_edge(place, 0.0) => !self.program_has_the_mouse(at, cx),
            _ => true,
        };
        let hiding = &mut self.sidebar.hiding.strip;
        hiding.view = view;
        hiding.pressed = pressed;
        hiding.free = free;
        hiding.drawer.point(place);
        self.settle_the_strip(cx);
    }

    /// A button went down: a press anywhere but in the strip puts it away at once. The press goes on to what is under it.
    fn hear_strip_press(&mut self, at: Point<Pixels>, view: StripView, cx: &mut Context<Self>) {
        if !self.strip_hides() {
            return;
        }
        let place = self.strip_place(at, view);
        let hiding = &mut self.sidebar.hiding.strip;
        hiding.view = view;
        hiding.drawer.point(Some(place));
        let moment = self.strip_moment(cx);
        let was = self.strip_is_up();
        self.sidebar.hiding.strip.drawer.press(&moment);
        if was != self.strip_is_up() {
            cx.notify();
        }
        self.arm_the_strip_timer(cx);
    }

    /// The rule asked again, after a pointer event or when the timer ends: the window is drawn again when what is on show changes.
    fn settle_the_strip(&mut self, cx: &mut Context<Self>) {
        let moment = self.strip_moment(cx);
        let was = self.strip_is_up();
        let up = self.sidebar.hiding.strip.drawer.settle(&moment, widgets::now());
        if up != was {
            cx.notify();
        }
        self.arm_the_strip_timer(cx);
    }

    /// The timer of the 400 ms, set while a clock runs and put down when none does, as the drawer's is.
    fn arm_the_strip_timer(&mut self, cx: &mut Context<Self>) {
        let hiding = &mut self.sidebar.hiding.strip;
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
                this.sidebar.hiding.strip.timer = None;
                this.settle_the_strip(cx);
            });
        }));
    }

    /// Escape, before it goes to whoever has the keyboard: it puts the strip away, unless a menu or a rename of the strip's is open, which Escape is for. It is the strip's then and goes no further, so a program
    /// in the pane (an agent that Escape interrupts, vim) is not sent a key that only meant "put the tabs away".
    pub(super) fn strip_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = &event.keystroke.modifiers;
        if event.keystroke.key != "escape" || m.control || m.alt || m.platform || m.shift || m.function {
            return;
        }
        if !self.strip_is_up() || self.sidebar.menu.is_some() || self.mark_menu.is_some() || self.renaming.is_some() {
            return;
        }
        let moment = self.strip_moment(cx);
        self.sidebar.hiding.strip.drawer.put_away(&moment);
        cx.stop_propagation();
        cx.notify();
    }

    /// The key of the list's button (the View menu's `Show or Hide Tab List`; F6 walks the areas and brings the list's drawer only): the strip comes, or goes when it is up. It then stays until Escape, a press in a pane or the same key.
    pub(super) fn toggle_the_strip(&mut self, cx: &mut Context<Self>) {
        let moment = self.strip_moment(cx);
        self.sidebar.hiding.strip.drawer.toggle(&moment);
        cx.notify();
    }

    // ---- the frame ---------------------------------------------------------------------------------------------------------------------------

    /// Looked at in each frame before it is drawn: what the rule says for this frame, and the glide of the strip at the foot (the strip along the top has none: it is in the bar's row, where a glide would
    /// be the row's own). It gives how far out the strip is (0 to 1) when it hides, and is read as `strip_out` by the bar that makes the strip's pieces.
    pub(super) fn strip_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<f32> {
        let view = view_of(window);
        self.sidebar.hiding.strip.view = view;
        if !self.strip_hides() {
            self.sidebar.hiding.strip.forget();
            return None;
        }
        if !view.active {
            // A window that is behind has no pointer in it. A strip that a hand asked for stays.
            self.sidebar.hiding.strip.drawer.point(None);
        }
        let moment = self.strip_moment(cx);
        let now = widgets::now();
        let up = self.sidebar.hiding.strip.drawer.settle(&moment, now);
        let moves = widgets::moves() && self.strip_below();
        let hiding = &mut self.sidebar.hiding.strip;
        if up != hiding.was_up {
            let from = hiding.glide.map_or(if hiding.was_up { 1.0 } else { 0.0 }, |glide| glide.at(now));
            hiding.was_up = up;
            hiding.glide = moves.then_some(Glide { from, to: if up { 1.0 } else { 0.0 }, since: now });
        }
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
        hiding.out = out;
        self.arm_the_strip_timer(cx);
        Some(out)
    }

    /// What this frame's strip at the foot is filled with, if anything: what the list's drawer is filled with (`drawer_fill`).
    pub(super) fn strip_fill(&self) -> Option<Hsla> {
        self.drawer_fill()
    }

    /// The bar, the panes and the rest of the layer, under a strip at the foot that lays no fill: cut away from the strip's top edge down to the window's foot, so that what the strip covers is the window's own ground
    /// and nothing that lies under it shows there. It is a clip and not a shift, as the drawer's (`layer_beside_drawer`): the layer is laid out where it always was, only what is drawn of it and what the pointer reaches
    /// is the part above the strip, and the clip follows the strip's edge frame by frame while it comes and goes.
    pub(super) fn layer_above_strip(&self, root: gpui_kit::Div, layer: Vec<AnyElement>, out: f32, viewport: (f32, f32), window_size: gpui_kit::Size<Pixels>) -> gpui_kit::Div {
        let edge = drawer_edge(self.strip_own_row(), out);
        let holder = div().absolute().top_0().left_0().w(window_size.width).h(window_size.height);
        let holder = self.slide_layer(holder, layer, viewport);
        root.child(div().absolute().top_0().left_0().right_0().bottom(crate::scale::raw(edge)).overflow_hidden().child(holder))
    }

    /// What a scripted run reads of the strip (`describe`): whether it is up and what brought it. Each word ends with a newline, as a line of the dump for the scripts does, and the caller takes
    /// the newline off to put it in the middle of its own line.
    pub(super) fn describe_strip_hiding(&self) -> &'static str {
        match self.sidebar.hiding.strip.drawer.cause() {
            Some(hide::Cause::Pointer) => "strip up (pointer)\n",
            Some(hide::Cause::Hand) => "strip up (hand)\n",
            None => "strip down\n",
        }
    }
}
