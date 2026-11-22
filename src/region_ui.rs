//! The overlay for pointing at the screen: the screen goes dim, the user
//! draws a frame round what they want to show, and lets go.
//!
//! It tells what was done as a `RegionEvent`; the shell takes the picture.
//! Where macOS has not yet let Cursio see the screen, the overlay says so,
//! with a button for it, instead of a frame.

use crate::region::{self, Drag, Point, Rect, Step};
use crate::theme::Theme;
use crate::widgets::{self, Kind};
use crate::{assets, controls};
use gpui_kit::{
    ClickEvent, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render,
    SharedString, Styled, Window, black, div, px, svg, white,
};

/// What the user did in the overlay.
#[derive(Clone, Debug, PartialEq)]
pub enum RegionEvent {
    /// A frame was drawn: here, in points of the overlay.
    Framed(Rect),
    /// Esc, a click without a frame, or the button that says not now.
    Cancelled,
    /// The button that has macOS be asked.
    Allow,
}

/// What the overlay shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The screen, dim, to draw a frame on.
    Frame,
    /// macOS has not let Cursio see the screen: what to do about it.
    Access,
}

/// How big the size that is read beside the frame is.
const LABEL: (f64, f64) = (92.0, 24.0);

pub struct RegionView {
    theme: Theme,
    mode: Mode,
    /// Whether what is said about the picture is listened to once it is taken.
    talk: bool,
    /// The frame being drawn, and whether the button is down for it.
    drag: Drag,
    focus: FocusHandle,
}

impl EventEmitter<RegionEvent> for RegionView {}

impl Focusable for RegionView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl RegionView {
    pub fn new(theme: Theme, mode: Mode, talk: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let view = RegionView { theme, mode, talk, drag: Drag::default(), focus };
        cx.defer_in(window, |this, window, cx| {
            let focus = this.focus.clone();
            window.focus(&focus, cx);
        });
        view
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The button went down here.
    pub fn press(&mut self, at: Point, within: (f64, f64), cx: &mut Context<Self>) {
        if self.mode != Mode::Frame {
            return;
        }
        let step = self.drag.press(at, within);
        self.told(step, cx);
    }

    /// The pointer moved; `held` is whether the left button is down as the system says. A frame does not follow a
    /// pointer that is no longer dragging: that is the end of the drag, as a release is.
    pub fn moved(&mut self, at: Point, within: (f64, f64), held: bool, cx: &mut Context<Self>) {
        let step = self.drag.moved(at, within, held);
        self.told(step, cx);
    }

    /// The button came up: the frame is done, or it was only a click.
    pub fn release(&mut self, cx: &mut Context<Self>) {
        let step = self.drag.release();
        self.told(step, cx);
    }

    /// What the drag came to is drawn, or told to the shell.
    fn told(&mut self, step: Step, cx: &mut Context<Self>) {
        match step {
            Step::Idle => return,
            Step::Drawn => {}
            Step::Framed(frame) => cx.emit(RegionEvent::Framed(frame)),
            Step::Cancelled => cx.emit(RegionEvent::Cancelled),
        }
        cx.notify();
    }

    /// The frame as it is now, for a test.
    pub fn frame(&self) -> Option<Rect> {
        self.drag.frame()
    }

    fn within(window: &Window) -> (f64, f64) {
        let size = window.viewport_size();
        (f64::from(f32::from(size.width)), f64::from(f32::from(size.height)))
    }

    fn at(position: gpui_kit::Point<gpui_kit::Pixels>) -> Point {
        (f64::from(f32::from(position.x)), f64::from(f32::from(position.y)))
    }
}

/// A rectangle of dim, or of anything, at a place.
fn bar(x: f64, y: f64, w: f64, h: f64) -> gpui_kit::Div {
    div().absolute().left(px(x as f32)).top(px(y as f32)).w(px(w.max(0.0) as f32)).h(px(h.max(0.0) as f32))
}

impl Render for RegionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let within = Self::within(window);
        let dim = black().opacity(0.34);
        let key = |this: &mut Self, event: &KeyDownEvent, cx: &mut Context<Self>| {
            if event.keystroke.key == "escape" {
                this.drag.escape();
                cx.emit(RegionEvent::Cancelled);
                cx.stop_propagation();
            }
        };

        let root = div()
            .id("region")
            .key_context("Region")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| key(this, event, cx)));

        if self.mode == Mode::Access {
            // What is asked for is a picture of the screen: the same one as the button that points at it, on a tile of the accent's
            // tint, in front of the title.
            let badge = div()
                .size(px(32.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(crate::design::R_CONTROL))
                // accent: owed — the tile of the screen-permission card is tinted in the accent, which is decoration and not a press (B6)
                .bg(theme.accent.opacity(0.14))
                // accent: owed — the icon of the screen-permission card is drawn in the accent, which is decoration and not a press (B6)
                .child(svg().path(assets::SCAN).size(px(controls::ICON_LARGE)).flex_none().text_color(theme.accent));
            return root
                .bg(dim)
                .flex()
                .items_center()
                .justify_center()
                // A click on the dim is not on the card.
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(RegionEvent::Cancelled)))
                .child(
                    widgets::card(theme)
                        .w(px(420.0))
                        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .p(px(22.0))
                                .flex()
                                .flex_col()
                                .gap(px(12.0))
                                .child(
                                    div().flex().items_center().gap(px(12.0)).child(badge).child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(region::ACCESS_TITLE),
                                    ),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .line_height(px(19.0))
                                        .text_color(theme.text_dim)
                                        .child(region::ACCESS_TODO),
                                ),
                        )
                        // The buttons are the foot of the card: a hairline from edge to edge over them, as a dialog has.
                        .child(
                            div()
                                .px(px(22.0))
                                .py(px(14.0))
                                .flex()
                                .justify_end()
                                .gap(px(8.0))
                                .border_t_1()
                                .border_color(theme.overlay_border)
                                .child(widgets::button("region-not-now", tr!("Not now"), Kind::Secondary, theme).on_click(cx.listener(
                                    |_, _: &ClickEvent, _, cx| cx.emit(RegionEvent::Cancelled),
                                )))
                                .child(widgets::button("region-allow", tr!("Open Settings"), Kind::Primary, theme).on_click(cx.listener(
                                    |_, _: &ClickEvent, _, cx| cx.emit(RegionEvent::Allow),
                                ))),
                        ),
                );
        }

        // Dim all of it but the frame, in four bars round it.
        let frame = self.drag.frame().filter(|frame| frame.w > 0.0 || frame.h > 0.0);
        let hint = div()
            .absolute()
            .top(px(28.0))
            .left_0()
            .w_full()
            .flex()
            .justify_center()
            .child(
                div()
                    .h(px(34.0))
                    .px(px(16.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .rounded(px(crate::controls::RADIUS_CARD))
                    .bg(theme.card)
                    .border_1()
                    .border_color(crate::design::edge_on(&theme, theme.card))
                    .text_size(px(13.0))
                    .text_color(theme.text)
                    .child(tr!("Drag round what you want to show"))
                    .child(
                        div()
                            .text_color(theme.text_dim)
                            .child(if self.talk { tr!("then say what is wrong \u{b7} Esc cancels") } else { tr!("Esc cancels") }),
                    ),
            );

        let root = root
            .cursor(CursorStyle::Crosshair)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.press(Self::at(event.position), Self::within(window), cx)
                }),
            )
            .on_mouse_down(MouseButton::Right, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(RegionEvent::Cancelled)))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.moved(Self::at(event.position), Self::within(window), event.pressed_button == Some(MouseButton::Left), cx)
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.release(cx)))
            // A drag that is let go of on another screen is done with, as it was on this one.
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| this.release(cx)));

        match frame {
            None => root.child(bar(0.0, 0.0, within.0, within.1).bg(dim)).child(hint),
            Some(frame) => {
                let label = region::size_text(frame);
                let (lx, ly) = region::label_at(frame, within, LABEL);
                root.child(bar(0.0, 0.0, within.0, frame.y).bg(dim))
                    .child(bar(0.0, frame.y + frame.h, within.0, within.1 - (frame.y + frame.h)).bg(dim))
                    .child(bar(0.0, frame.y, frame.x, frame.h).bg(dim))
                    .child(bar(frame.x + frame.w, frame.y, within.0 - (frame.x + frame.w), frame.h).bg(dim))
                    .child(
                        bar(frame.x - 1.0, frame.y - 1.0, frame.w + 2.0, frame.h + 2.0)
                            .border_2()
                            .border_color(white().opacity(0.92))
                            .rounded(px(crate::design::R_SMALL)),
                    )
                    .child(
                        bar(lx, ly, LABEL.0, LABEL.1)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.card)
                            .border_1()
                            .border_color(crate::design::edge_on(&theme, theme.card))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(label)),
                    )
            }
        }
    }
}
