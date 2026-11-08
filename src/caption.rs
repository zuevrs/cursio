//! The caption of the window on Windows: a row along the top with the place that moves the window and the three buttons that a Mac draws as its traffic lights.
//!
//! GPUI's Windows window has no title bar of the system (it is made without `WS_CAPTION`, whatever the title bar options say), so these are the app's to draw.
//! The platform answers for them as soon as an element says what it is for (`window_control_area`): the hit test of the window gives `HTCAPTION`,
//! `HTMINBUTTON`, `HTMAXBUTTON` and `HTCLOSE` to the places, and the system moves the window, minimizes it, maximizes or restores it and closes it (a double press on
//! the place that moves it maximizes, as in any Windows window). That is the kit's own way and takes no dependency and no call into the system of ours.
//!
//! The drag area and the buttons are separate places that do not overlap: the platform takes the first area that the pointer is over, in the order they were drawn,
//! so a drag area under the buttons would take their presses.
//!
//! A Mac and a Linux get no row and nothing under the content: `wrap` gives back what it was given. A Windows window has no glass behind it, so `wrap` lays the look's solid ground under
//! everything (full screen too). What the row is made of, with no window, is in `rules`; what lies under the picture is read in `ground_tests`.

mod rules;
#[cfg(all(test, feature = "offscreen"))]
mod ground_tests;

use crate::theme::Theme;
use gpui_kit::{AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, WindowControlArea, div, px};
use rules::{BUTTON_WIDTH, Button};

/// The window's content, with the caption row over it where the window is a Windows one: the content is laid out below the row, and the row is drawn over everything the
/// window draws, so that a sheet that covers the window leaves the buttons in reach. Anywhere else the content is what it was.
pub(crate) fn wrap(content: impl IntoElement, theme: Theme, window: &Window) -> AnyElement {
    wrap_as(cfg!(windows), content, theme, window)
}

/// `wrap` for a window that is a Windows one (`windows`) or is not: the one choice that `cfg!(windows)` makes, as an argument, so that a window test draws either, whatever
/// it is built for.
pub(crate) fn wrap_as(windows: bool, content: impl IntoElement, theme: Theme, window: &Window) -> AnyElement {
    if !windows {
        return content.into_any_element();
    }
    // A Mac puts a glass behind everything the app draws, so the bar is clear and a card keeps three quarters of its colour; a Windows window has nothing behind it, and
    // what has an alpha lets the desktop through (the first Windows look of 2026-11-08: the bar not to be seen, the cards see-through). The ground is the solid tone of the window.
    let ground = div().size_full().relative().bg(theme.ground);
    let row = rules::height(windows, window.is_fullscreen());
    if row == 0.0 {
        return ground.child(content).into_any_element();
    }
    ground
        .child(div().absolute().top(px(row)).left_0().right_0().bottom_0().child(content))
        .child(caption(theme, row, window.is_maximized()))
        .into_any_element()
}

/// The row: the place that moves the window with the name of the app in it, and the three buttons at the right.
fn caption(theme: Theme, row: f32, maximized: bool) -> impl IntoElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(row))
        .flex()
        .items_center()
        .bg(theme.bar)
        .child(
            div()
                .flex_1()
                .h_full()
                .pl(px(12.0))
                .flex()
                .items_center()
                .window_control_area(WindowControlArea::Drag)
                .text_size(px(12.0))
                .text_color(theme.text_faint)
                .child("Cursio"),
        )
        .child(div().flex().h_full().children(Button::ALL.into_iter().map(|button| button_of(button, theme, maximized))))
}

/// One button: the system's picture in the system's width, with the wash that a button of the window has when it is pointed at (the close button's is the red of
/// what ends something).
fn button_of(button: Button, theme: Theme, maximized: bool) -> impl IntoElement {
    let (wash, ink) = if button == Button::Close { (theme.danger, theme.on_fill) } else { (theme.pill_hover, theme.text) };
    div()
        .id(button.id())
        .flex()
        .items_center()
        .justify_center()
        .w(px(BUTTON_WIDTH))
        .h_full()
        .window_control_area(match button {
            Button::Minimize => WindowControlArea::Min,
            Button::Maximize => WindowControlArea::Max,
            Button::Close => WindowControlArea::Close,
        })
        .font_family("Segoe MDL2 Assets")
        .text_size(px(10.0))
        .text_color(theme.text_dim)
        .hover(move |style| style.bg(wash).text_color(ink))
        .child(button.glyph(maximized))
}
