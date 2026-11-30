//! The window's side of the strip of tabs that hides itself (`tabs_hide = "auto"` with `tabs = "horizontal"`, the owner's A1039f: «и даже скрывать их и показывать только при наведении»).
//! It is the list's drawer (`sidebar_hide.rs`) read for the strip, with the same rule (`crate::sidebar::hide::Drawer`: the same things that hold it and the same things that cover it) and the strip's OWN reach
//! (`strip_reach`, the numbers of Rex Beta's build 2077): the pointer brings it from the window's top edge (`strip_bring_depth`), the row it has (`strip_own_row`, along the whole edge) and twelve points past it
//! (`design::STRIP_MARGIN`) keep it and bring nothing, and it goes with the very event that takes the pointer beyond the margin: it waits for nothing and no timer runs for it. The rule is written for an edge at the
//! left, so a point is given to it as a MIRROR shows it: `(how far from the strip's edge, how far along it)`.
//!
//! With the setting on and the strip along the top, the WHOLE row of the bar goes with it (his A1144d: «не скрывается все как в рексе»; Rex hides its whole toolbar, one group of views): the traffic lights, the
//! clock of the Sessions, the chip of the project, the name of the tab in front and the buttons are not drawn while the strip is away, and come back as one, in the same row, while the pointer is in the bar's row;
//! they go when the pointer is past the margin. The row gives its room to the panes while it is away and takes none back when it comes (his A1151a, `fullscreen_host.rs`): the heads of the first cards stand at the
//! window's top, the bar comes over them, and they take the window by their free part as the heads of a window in one row do (`heads_the_window`). A window of Windows keeps the bar and hides the strip only
//! (`bar_row_hides`: its three buttons of the caption stand in that row).
//! With the bar at the foot (`strip_at = "bottom"`, `strip_bottom.rs`) the WHOLE bar is that last row of the window (his A1163a): it is not in the layout and comes OVER the panes with everything it holds, and the
//! window's own buttons stay at the top, in the head of the first pane, where nothing of the bar is (`lights_go_with_the_row`). Either one comes and goes as a fade of 120 ms
//! with a slide of eight points toward its own edge (`Glide`: ease-out coming, ease-in going; it is the glide of the pill, `sidebar/reveal.rs`, and the numbers are the pill's: `design::STRIP_*`), and one that is turned round half way goes on from what was drawn. It comes with the pointer in its row, with the key of
//! the list's button (the View menu's `Show or Hide Tab List`, which is the key the list's drawer has; F6 walks the areas and brings the list's drawer only) and goes with the pointer leaving, Escape or a press in a pane, never while a menu of a
//! tab, a rename, a tab that is carried, the card of a tab or the card of the Sessions that hangs from the clock is open. The list's own state is not touched: a window has either the list or the strip, and the state of this one is its own (`Hiding::strip`).
//!
//! On the Glass the row lays no fill of its own, as the drawer does not (his A1037c): what lies under it is cut away (`layer_above_strip`), so the glass shows through it as it does through the bar. Where the ground
//! is solid (Classic) it has the drawer's fill and a shadow.

use super::sidebar_hide::drawer_edge;
use super::*;
use crate::config::TabsHide;
use crate::design;
use crate::sidebar::hide::{self, Drawer, Moment, Reach};
use crate::sidebar::reveal::Glide;
use gpui_kit::{AnyElement, MouseExitEvent, Pixels, Point};

/// What the last pointer event or frame knew of the window that the timer and the next frame need again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct StripView {
    /// How high the window is, in design points: the bottom edge's place.
    height: f32,
    /// The window is in front.
    active: bool,
    /// The window fills the screen (`fullscreen_host.rs`).
    fullscreen: bool,
    /// How much of the window's top the menu bar covers when it comes down over it: what the screen says while the window is in full screen, and nothing in a window (`fullscreen_host::menu_bar_over`).
    menu_bar: f32,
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
    /// Whether the last frame drew the strip as up.
    was_up: bool,
    /// The glide that is on its way, if one is: the pill's own (`sidebar::reveal::Glide`, 120 ms, an ease-out coming and an ease-in going, a turned-round one starting from what was drawn).
    fade: Option<Glide>,
    /// How much of the strip is there in this frame, 0 to 1 (its opacity): `strip_frame` says it before the bar is made and the bar reads it.
    out: f32,
    /// The timer of a peek (`Reveal the tabs`, b3171): the strip waits for nothing when the pointer leaves it, so no clock runs for that, but a peek goes by itself, and this is what asks the rule again when
    /// its time is over. None while no peek runs.
    timer: Option<Task<()>>,
}

impl StripHiding {
    pub(super) fn new() -> Self {
        StripHiding { drawer: Drawer::default(), view: StripView::default(), pressed: false, free: true, was_up: false, fade: None, out: 0.0, timer: None }
    }

    /// How much of the window's top the menu bar covers when it comes down over it, as the last frame or pointer event found it: the screen's own number in full screen, and nothing for a window that is not (its
    /// top edge is the bar's own).
    pub(super) fn menu_bar(&self) -> f32 {
        if self.view.fullscreen { self.view.menu_bar } else { 0.0 }
    }

    /// Everything the setting being off, or the strip going to the other edge, leaves behind.
    pub(super) fn forget(&mut self) {
        self.drawer = Drawer::default();
        self.was_up = false;
        self.fade = None;
        self.out = 0.0;
        self.timer = None;
    }
}

/// What the window says of itself to the ear: its height and whether it is in front (`notify::window_active`, which a script's `active yes` can turn on).
fn view_of(window: &Window) -> StripView {
    let fullscreen = window.is_fullscreen();
    StripView {
        height: f32::from(crate::scale::viewport(window).height),
        active: crate::notify::window_active(window),
        fullscreen,
        menu_bar: if fullscreen { super::fullscreen_host::menu_bar_over(window) } else { 0.0 },
    }
}

impl Workspace {
    /// Whether the strip is up now as the rule says: the pointer brought it, or a hand did.
    pub(super) fn strip_is_up(&self) -> bool {
        self.sidebar.hiding.strip.drawer.is_up()
    }

    /// Whether the strip's hiding takes the WHOLE row of the bar with it (his A1144d): the bar is one row, along the top or at the foot (his A1163a), and it fades and slides as one. A window of Windows keeps its bar,
    /// whose row holds the three buttons of the caption, and hides the strip only. It is one answer for what makes the bar (`render_bar`) and what holds it.
    pub(super) fn bar_row_hides(&self) -> bool {
        self.strip_hides() && !crate::caption::windows_window()
    }

    /// Whether the window's own buttons go with the row that hides: they stand in the bar's row along the top, and they are the head of the first pane's at the foot, where the bar that hides leaves them whole. One
    /// answer for the window's buttons (`strip_frame`, `chrome_frame`).
    pub(super) fn lights_go_with_the_row(&self) -> bool {
        self.bar_row_hides() && !self.bar_at_foot()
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
        if self.bar_at_foot() { (view.height - y, x) } else { (y, x) }
    }

    /// Whether something that belongs to the strip is open, so that it stays: the menu of a tab, the menu of its mark, a rename, a tab or a pane that is carried, the card of a tab, a menu that hangs
    /// from the strip's own doors (`sidebar.menu`: the chip of the project, the plus, the `...`), a glance that a key asked for (`glance.rs`), and, where the whole row hides with the strip, the card of the
    /// Sessions, which hangs from the clock of that row.
    fn strip_is_held(&self, cx: &gpui_kit::App) -> bool {
        self.sidebar.menu.is_some()
            || self.bar_glance_holds()
            || self.mark_menu.is_some()
            || self.renaming.is_some()
            || self.sidebar.carry.is_some()
            || self.sidebar.hiding.cards.get() > 0
            || (self.bar_row_hides() && self.sessions_card_open())
            || cx.has_active_drag()
    }

    /// How deep from the strip's edge the pointer BRINGS it. A strip that is in the layout or at the foot is brought from anywhere in its own row. The bar that comes over the panes (`bar_is_a_host`) has the
    /// heads of the first cards in its row now, a close button and a menu among them, so it is brought from the window's top edge down to the gutter above the cards (and from the menu bar's place in full
    /// screen), where no head and no program is, and what keeps it once it is up is its row and the margin past it (`strip_moment`): the pointer that reaches a head from below does not bring the bar over it.
    pub(super) fn strip_bring_depth(&self) -> f32 {
        if self.bar_is_a_host() { super::fullscreen_host::band(self.sidebar.hiding.strip.menu_bar(), design::GLASS_GUTTER) } else { self.strip_own_row() }
    }

    /// How the pointer reaches the strip, in one place: it brings the strip from the depth `strip_bring_depth` says, twelve points past its row keep it (`design::STRIP_MARGIN`) and it goes at once,
    /// with the move of the pointer that goes beyond: no wait, so no timer. The list's drawer has its own (`Reach::LIST`). With `hidden` the row brings nothing (an edge of no depth, `tabs_hidden.rs`): the pointer
    /// in a strip that a hand or a peek brought is still the rule's to read, for it keeps the strip while it is in its row or within the margin.
    fn strip_reach(&self) -> Reach {
        let edge = if self.config.tabs_hide == TabsHide::Hidden { 0.0 } else { self.strip_bring_depth() };
        Reach { edge, margin: design::STRIP_MARGIN, leave: Duration::ZERO }
    }

    /// The question of the rule, with what the window knows now. The strip is as high as its own row where it comes (`strip_own_row`), which is what keeps it, and its edge runs the whole width of the window.
    fn strip_moment(&self, cx: &gpui_kit::App) -> Moment {
        let hiding = &self.sidebar.hiding.strip;
        Moment {
            width: self.strip_own_row(),
            top: 0.0,
            reach: self.strip_reach(),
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
        // With `hidden` the row brings nothing (`strip_reach`): the pointer is known to the rule all the same, for a strip that a peek brought is the pointer's once it is in it.
        // The band that brings the strip: at the top the gutter above the cards, and at the foot the last row over the panes, where a program that has the mouse (a pane that asked for it) keeps the strip
        // from coming over it.
        let free = match at {
            Some(at) if self.config.tabs_hide != TabsHide::Hidden && hide::within(place, self.strip_bring_depth(), 0.0) => !self.program_has_the_mouse(at, cx),
            _ => true,
        };
        let hiding = &mut self.sidebar.hiding.strip;
        hiding.view = view;
        hiding.pressed = pressed;
        hiding.free = free;
        hiding.drawer.point(place);
        self.settle_the_strip(cx);
    }

    /// A button went down: a press anywhere but in the strip's row puts it away at once (the margin past the row is the panes' ground: a press there is theirs). The press goes on to what is under it.
    fn hear_strip_press(&mut self, at: Point<Pixels>, view: StripView, cx: &mut Context<Self>) {
        if !self.strip_hides() {
            return;
        }
        // A press ends a glance at the bar, so that what it brought goes as a strip goes that the pointer brought (`glance.rs`).
        self.end_the_bar_glance();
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
    }

    /// The rule asked again, after a pointer event or when the timer of a peek ends: the window is drawn again when what is on show changes. Nothing here waits for the pointer, so no clock is set for it: a strip
    /// that the pointer has left past the margin is gone with the very answer that finds it so, and one that a menu or a rename held goes with the first frame after it is let go (`strip_frame` asks the rule at every frame).
    fn settle_the_strip(&mut self, cx: &mut Context<Self>) {
        let moment = self.strip_moment(cx);
        let was = self.strip_is_up();
        let up = self.sidebar.hiding.strip.drawer.settle(&moment, widgets::now());
        if up != was {
            cx.notify();
        }
        self.arm_the_strip_timer(cx);
    }

    /// The timer of a peek (`Reveal the tabs`): set while one runs, put down when none does. A timer that is set is not set again at each move of the pointer: when it ends the rule is asked, and a time that is
    /// not yet over sets it again for what is left (`Drawer::leaves_in`).
    pub(super) fn arm_the_strip_timer(&mut self, cx: &mut Context<Self>) {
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
        self.end_the_bar_glance();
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

    /// Looked at in each frame before it is drawn: what the rule says for this frame, and the fade of the strip, which comes and goes the same way at either edge (`Glide`; where motion is not wanted it is
    /// there at once and gone at once). It gives how much of the strip is there (0 to 1: its opacity, and the slide of `design::STRIP_SLIDE` still missing) when it hides, and is read as `strip_out` by the bar that makes the
    /// strip's pieces.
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
        let moves = widgets::moves();
        let hiding = &mut self.sidebar.hiding.strip;
        if up != hiding.was_up {
            // A fade turned round half way goes on from what was drawn, and takes its own 120 ms from there.
            let from = hiding.fade.map_or(if hiding.was_up { 1.0 } else { 0.0 }, |fade| fade.at(now));
            hiding.was_up = up;
            hiding.fade = moves.then_some(Glide::new(from, if up { 1.0 } else { 0.0 }, now));
        }
        let out = match hiding.fade {
            Some(fade) if moves => {
                if fade.over(now) {
                    hiding.fade = None;
                } else if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                fade.at(now)
            }
            _ if up => 1.0,
            _ => 0.0,
        };
        hiding.out = out;
        // The window's own three buttons stand in the row that goes with the strip: they are as clear as the row is, on the same move (the pill does the same for the corner, `chrome_pill.rs`). In full screen the
        // system draws them in its own menu bar's place, which comes and goes by itself (the bar is the host, `fullscreen_host.rs`), so they are left whole there.
        if self.lights_go_with_the_row() {
            self.show_the_lights(if view.fullscreen { 1.0 } else { out }, window);
        }
        Some(out)
    }

    /// What this frame's bar at the foot is filled with, if anything: what the list's drawer is filled with (`drawer_fill`).
    pub(super) fn strip_fill(&self) -> Option<Hsla> {
        self.drawer_fill()
    }

    /// The panes and the rest of the layer, under a bar at the foot that lays no fill: cut away from the strip's top edge down to the window's foot, so that what the strip covers is the window's own ground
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
            Some(hide::Cause::Peek) => "strip up (peek)\n",
            None => "strip down\n",
        }
    }
}
