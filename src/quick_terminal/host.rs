//! The Quick Terminal's window: the view that holds the ONE terminal and draws the panel round it. It decides nothing (`quick_terminal` says where the panel goes and
//! what a press does, `shell/quick_terminal.rs` opens and closes it): it tells the shell what the person did as a `QuickEvent`.
//!
//! The terminal itself is the same `TerminalView` that a pane of the window holds, so typing, the mouse, the input method, selecting, copying, links and the find bar are what they
//! are in a pane. The panel is the rail's panels' family: no title bar, the corner of a panel (`design::Form::Panel`) where it is free of the screen's edge, and square where it sits
//! on the edge it is pinned to, with the one rim of what floats on the sides that show.

use crate::config::QuickEdge;
use crate::design::{self, Shaped, Tone};
use crate::quick_terminal::{self, Grip};
use crate::scale::px;
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::view::TerminalView;
use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, Keystroke, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Render, Styled, Subscription, Window, canvas, div,
};

/// How thick the strip along a side is where it can be dragged, in points: inside the pane's own room round its text, so that no letter is under it.
const GRIP: f32 = 6.0;

/// Whether a key is the one that puts a pane away: Command and W, with nothing else held.
pub(super) fn closes_the_panel(keystroke: &Keystroke) -> bool {
    let held = &keystroke.modifiers;
    keystroke.key == "w" && held.platform && !held.control && !held.alt && !held.shift
}

/// What the person did in the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickEvent {
    /// The keyboard went elsewhere (another app, a click on another window): the shell decides whether that puts the panel away (`quick_terminal::leaves_with_the_keyboard`).
    KeyboardLeft,
    /// Command and W, the key that puts a pane away anywhere else: the panel goes at once, and the shell in it lives on.
    Hide,
    /// A side is being dragged (`done` is false), or was let go (`done` is true): the shell reads where the pointer is, and lays the panel out again.
    Drag { grip: Grip, done: bool },
}

impl EventEmitter<QuickEvent> for QuickTerminalView {}

pub struct QuickTerminalView {
    view: Entity<TerminalView>,
    theme: Theme,
    edge: QuickEdge,
    /// The panel has had the keyboard at least once: only then does losing it count (the system gives it a moment after the window is up).
    seen_active: bool,
    /// A scripted window has no keyboard to lose.
    scripted: bool,
    /// The side that the pointer took hold of, until it is let go.
    dragging: Option<Grip>,
    _subscriptions: Vec<Subscription>,
}

impl Focusable for QuickTerminalView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.view.read(cx).focus.clone()
    }
}

impl QuickTerminalView {
    pub fn new(terminal: Entity<Terminal>, theme: Theme, font_size: Pixels, edge: QuickEdge, scripted: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = cx.new(|cx| TerminalView::new(terminal, theme, font_size, window, cx));
        let subscriptions = vec![cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.seen_active = true;
            } else if this.seen_active && !this.scripted {
                cx.emit(QuickEvent::KeyboardLeft);
            }
        })];
        // The keyboard is the terminal's once the window has been made: the panel is key, and nothing has yet been given focus in it.
        cx.defer_in(window, |this, window, cx| {
            let focus = this.view.read(cx).focus.clone();
            window.focus(&focus, cx);
        });
        QuickTerminalView { view, theme, edge, seen_active: false, scripted, dragging: None, _subscriptions: subscriptions }
    }

    /// The terminal's view, for the shell to hand it what the settings say of a terminal (the font, the cursor, what a selection does).
    pub fn terminal_view(&self) -> &Entity<TerminalView> {
        &self.view
    }

    /// The look of the window changed: nothing is drawn again when it is the look the panel has. Whether it was another.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) -> bool {
        if self.theme == theme {
            return false;
        }
        self.theme = theme;
        self.view.update(cx, |view, cx| view.set_theme(theme, cx));
        cx.notify();
        true
    }

    /// The edge the panel is pinned to changed.
    pub fn set_edge(&mut self, edge: QuickEdge, cx: &mut Context<Self>) {
        if self.edge != edge {
            self.edge = edge;
            cx.notify();
        }
    }

    /// The strip along one side that takes hold of the panel: pressed, it is dragged until the button comes up.
    fn grip(&self, grip: Grip, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = div().absolute();
        let bar = match grip {
            Grip::Top => bar.top_0().left_0().right_0().h(px(GRIP)).cursor_row_resize(),
            Grip::Bottom => bar.bottom_0().left_0().right_0().h(px(GRIP)).cursor_row_resize(),
            Grip::Left => bar.left_0().top_0().bottom_0().w(px(GRIP)).cursor_col_resize(),
            Grip::Right => bar.right_0().top_0().bottom_0().w(px(GRIP)).cursor_col_resize(),
        };
        bar.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.dragging = Some(grip);
                cx.emit(QuickEvent::Drag { grip, done: false });
                cx.stop_propagation();
            }),
        )
    }

    /// The ear of the panel for the frame that is drawn: a layer that paints nothing and puts up two listeners on the whole window in the capture phase (the pointer moves, a button
    /// comes up). A side that was taken hold of has to hear the pointer wherever it goes. The system lays the panel out a little behind the pointer, and the strip under the
    /// pointer is only a few points thick, so a pull that goes on has the pointer outside the panel's window within a move or two, and the listeners of an element are told
    /// of what is over the element only: the pull would stop there, and a button let go outside would never be heard.
    fn ears(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        let pressed = event.pressed_button == Some(MouseButton::Left);
                        let _ = moved.update(cx, |view, cx| view.hear_pointer(pressed, cx));
                    }
                });
                let released = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.capture() && event.button == MouseButton::Left {
                        let _ = released.update(cx, |view, cx| view.hear_release(cx));
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    /// The pointer moved: a side that was taken hold of follows it for as long as the button is down. A move with no button down is a release that nobody heard (the app was not in
    /// front when the button came up), and ends the pull where the pointer is.
    fn hear_pointer(&mut self, pressed: bool, cx: &mut Context<Self>) {
        let Some(grip) = self.dragging else { return };
        if !pressed {
            self.dragging = None;
        }
        cx.emit(QuickEvent::Drag { grip, done: !pressed });
    }

    /// The button came up: the side is let go where the pointer is.
    fn hear_release(&mut self, cx: &mut Context<Self>) {
        if let Some(grip) = self.dragging.take() {
            cx.emit(QuickEvent::Drag { grip, done: true });
        }
    }
}

impl Render for QuickTerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let rim = design::edge(&theme, Tone::Floating);
        // The corners that are free of the screen's edge are round; the side that sits on the edge is square and has no rim, since the screen's edge is its own.
        let (top, left, right, bottom) = (self.edge != QuickEdge::Top, self.edge != QuickEdge::Left, self.edge != QuickEdge::Right, self.edge != QuickEdge::Bottom);
        // On the Glass the panel is the see-through tone, with the glass of the system behind it (`panel::open_quick` shapes); in a solid look it is the pane's own.
        let tone = if theme.glass { Tone::Panel } else { Tone::Raised };
        let mut body = div().size_full().relative().overflow_hidden().bg(design::fill(&theme, tone));
        // The panel sits on one edge or on none, so the round corners are all four or the two on the side that is away from the edge: the form of a panel says the corner for each.
        body = match self.edge {
            QuickEdge::Off => body.shaped(design::Form::Panel),
            QuickEdge::Top => body.shaped_bottom(design::Form::Panel),
            QuickEdge::Left => body.shaped_right(design::Form::Panel),
            QuickEdge::Right => body.shaped_left(design::Form::Panel),
            QuickEdge::Bottom => body.shaped_top(design::Form::Panel),
        };
        body = body.border_color(rim);
        if top {
            body = body.border_t_1();
        }
        if left {
            body = body.border_l_1();
        }
        if right {
            body = body.border_r_1();
        }
        if bottom {
            body = body.border_b_1();
        }
        // The room round the text that the body of a pane has (`terminal.padding_x` at the sides, `padding_y` under the last row, which the view was given), and as much above as at the
        // sides: a pane has its head to hold the first row off the edge, and here there is none. Without it the first letter of a line stands on the panel's rim.
        let (side, foot) = {
            let view = self.view.read(cx);
            (view.padding, view.padding_y)
        };
        body = body.child(div().size_full().pl(px(side)).pr(px(side)).pt(px(side)).pb(px(foot)).child(self.view.clone()));
        for grip in quick_terminal::grips(self.edge) {
            body = body.child(self.grip(*grip, cx));
        }
        div()
            .size_full()
            // Command and W puts a pane away in the window (`close-pane`, in the table of keys); here it puts the panel away. The menu's Close Pane reaches the action, and the key
            // itself comes here when the terminal has not used it (a program is never sent a Command chord), so the panel hides on it whatever the table of keys says.
            .key_context("QuickTerminal")
            .on_action(cx.listener(|_, _: &crate::actions::ClosePane, _, cx| cx.emit(QuickEvent::Hide)))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if closes_the_panel(&event.keystroke) {
                    cx.emit(QuickEvent::Hide);
                    cx.stop_propagation();
                }
            }))
            .child(body)
            // A side that was taken hold of follows the pointer for as long as the button is down, wherever the pointer goes, and ends when it comes up.
            .child(self.ears(cx))
    }
}
