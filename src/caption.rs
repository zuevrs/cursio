//! The caption of the window on Windows: the three buttons that a Mac draws as its traffic lights, at the right end of the bar, and the free parts of the bar that move the window.
//!
//! One row (`build199_win_one_row_native`, the owner's «один ряд»): the bar IS the caption, as in every Windows window. Before, the caption was a row of 32 points of its own with the word
//! `Cursio` in it, over the window's own bar, and a window that was to look like the Mac's looked like two bars. Now the three buttons stand at the right end of the bar, as
//! tall as the bar, and over everything the window draws; the free parts of the bar, of the head of a list and of the heads of the panes are the place that moves the window; the bar keeps
//! clear of the buttons (`room`); and the room that a Mac keeps for its traffic lights at the left is not kept here (`workspace::left_room`).
//!
//! GPUI's Windows window has no title bar of the system (it is made without `WS_CAPTION`, whatever the title bar options say), so these are the app's to draw.
//! The platform answers for them as soon as an element says what it is for (`window_control_area`): the hit test of the window gives `HTCAPTION`,
//! `HTMINBUTTON`, `HTMAXBUTTON` and `HTCLOSE` to the places, and the system moves the window, minimizes it, maximizes or restores it and closes it (a double press on
//! the place that moves it maximizes, as in any Windows window). That is the kit's own way and takes no dependency and no call into the system of ours.
//!
//! The platform takes the first area, in the order they were drawn, whose element the pointer reaches. The buttons are drawn last, over everything, in a container that blocks what
//! is under it, so no place that moves the window, however it was drawn, takes a press that is theirs. The free parts of the bar say they move the window with `drags_the_window`,
//! which on a Mac and a Linux is the press that asks the system for the move (`workspace::drag_window`), as it was; `start_window_move` does nothing on Windows, where the
//! system does the move itself once the hit test has said `HTCAPTION`.
//!
//! A Mac and a Linux get no buttons and nothing under the content: `wrap` gives back what it was given. A Windows window has what the system draws behind it (`backdrop`) or
//! nothing, and `wrap` lays under everything (full screen too) what goes with it: the look's solid ground where the window does not see through, no fill at all where it does
//! (`under`, `glass::sees_through`). What the buttons are made of, with no window, is in `rules`; what lies under the picture is read in `ground_tests`, and where the buttons stand in `buttons_tests`.
//!
//! A window that is asked to hide its buttons at rest (`chrome = "hover"`, the person's own window) draws none of them in the bar: they come, the same strip, over the top right
//! corner while the pointer is there (`pill`, drawn by the workspace), and what keeps clear of them keeps clear of it only while it is shown (`room`).

mod late;
pub(crate) mod pill;
mod rules;
#[cfg(all(test, feature = "offscreen"))]
mod buttons_tests;
#[cfg(all(test, feature = "offscreen"))]
mod ground_tests;

use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{AnyElement, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement as _, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, WindowControlArea, div};
use late::Late;
use rules::{BUTTON_WIDTH, Button, COVER_HEIGHT, Look, Pointer};

/// Whether the window is drawn as a Windows one: in the program on Windows. The tests of the window itself are the Mac's on every system (the gate reads a Mac's numbers, and a
/// Windows or a Linux machine that runs them reads the same ones: `keymap::windows::windows_keys` is the same rule for the keys), so a window that a test draws is a Mac's one
/// there too. What is Windows' is read through the `_as` forms below, `rules::room`, `one_row_allowed` and `left_room_for`, which take the choice as an argument; and a test of the whole
/// window that is to read what Windows keeps of its own (the three buttons over the top right corner and what keeps clear of them, the window that is never in one row, no rim of ours on
/// the Glass and a dark pane painted as the ground: since build324 its cards are laid as a Mac's are, `Workspace::rex_geometry`) asks `pretend_windows` for as long as it holds the guard it gets.
pub(crate) fn windows_window() -> bool {
    #[cfg(test)]
    if pretending::on() {
        return true;
    }
    scripted_windows() || (cfg!(windows) && !cfg!(test))
}

/// Whether a scripted run of the offscreen build asks to be drawn as a Windows window is (`CURSIO_PRETEND_WINDOWS` is `1`, or `maximized` for a window that fills the screen): the
/// pictures of the Windows chrome (the three buttons, the pill, the rail on the acrylic) are taken on a Mac, where the window is otherwise the Mac's. The program that ships and a
/// test never ask it.
pub(crate) fn scripted_windows() -> bool {
    #[cfg(all(feature = "offscreen", not(test)))]
    {
        scripted::asked().is_some()
    }
    #[cfg(not(all(feature = "offscreen", not(test))))]
    {
        false
    }
}

/// Whether the window fills the screen: what the system says, or what a scripted run asked for (`scripted_windows`).
pub(crate) fn maximized(window: &Window) -> bool {
    #[cfg(all(feature = "offscreen", not(test)))]
    if scripted::asked() == Some(scripted::Kind::Maximized) {
        return true;
    }
    window.is_maximized()
}

/// What the Zoom command does to a window (the palette's `Zoom window`, the line of the menu, the key): the window's zoom, and on Windows its restore where it is maximized already
/// (`rules::zoom_restores`): the zoom that GPUI's Windows window has only maximizes, so the command did nothing to a window that filled the screen, while the middle button of the caption
/// and a double press on the bar take it back.
pub(crate) fn zoom(window: &Window) {
    if rules::zoom_restores(cfg!(windows), window.is_maximized()) {
        restore(window);
    } else {
        window.zoom_window();
    }
}

/// Takes a window that is maximized back to the size and place it had, by the request that the middle button of the caption makes (`ShowWindowAsync`, which is posted: the window is being
/// updated while the command runs, and a call that the system answers at once would reach the window's own handler in the middle of it).
#[cfg(windows)]
fn restore(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindowAsync(hwnd: isize, command: i32) -> i32;
    }
    /// `SW_NORMAL` of `ShowWindowAsync`: the window as it was before it was maximized.
    const SW_NORMAL: i32 = 1;
    if let Ok(RawWindowHandle::Win32(handle)) = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        // SAFETY: the handle is the one that the window says it has, of a window of this program, and the call only posts a request to it; a handle that is no window is refused.
        unsafe { ShowWindowAsync(handle.hwnd.get(), SW_NORMAL) };
    }
}

/// Only Windows has a zoom that does not take a window back (`rules::zoom_restores` is false anywhere else).
#[cfg(not(windows))]
fn restore(_: &Window) {}

#[cfg(all(feature = "offscreen", not(test)))]
mod scripted {
    use std::sync::OnceLock;

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) enum Kind {
        Normal,
        Maximized,
    }

    /// What the environment asks of a scripted run, read once: nothing, a Windows window, or one that fills the screen.
    pub(super) fn asked() -> Option<Kind> {
        static ASKED: OnceLock<Option<Kind>> = OnceLock::new();
        *ASKED.get_or_init(|| match std::env::var("CURSIO_PRETEND_WINDOWS").ok().as_deref().map(str::trim) {
            None | Some("") | Some("0") | Some("off") => None,
            Some("maximized") => Some(Kind::Maximized),
            Some(_) => Some(Kind::Normal),
        })
    }
}

/// The window's content, with the three buttons over it where the window is a Windows one: the content takes the whole window, and the buttons are drawn over everything
/// the window draws (`covered` says that a sheet is over the window, and then a strip along the top that moves the window stays over the sheet too). Anywhere else the
/// content is what it was.
pub(crate) fn wrap(content: impl IntoElement, theme: Theme, covered: bool, window: &Window) -> AnyElement {
    wrap_as(windows_window(), content, theme, covered, window)
}

/// `wrap` for a window that is a Windows one (`windows`) or is not: the one choice that `windows_window` makes, as an argument, so that a window test draws either, whatever
/// it is built for.
pub(crate) fn wrap_as(windows: bool, content: impl IntoElement, theme: Theme, covered: bool, window: &Window) -> AnyElement {
    if !windows {
        return content.into_any_element();
    }
    // One more frame of this window: what the workspace says about its buttons is for the frame it says it in (`pill`).
    pill::next_frame(window);
    // A Mac puts a glass behind everything the app draws, so the bar is clear and a card keeps three quarters of its colour; a Windows window has nothing behind it unless the
    // system draws a material there, and what has an alpha lets the desktop through (the first Windows look of 2026-11-08: the bar not to be seen, the cards see-through). So the
    // ground is the solid tone of the window, unless there is a material to show. Where the material is the acrylic of the Glass, the window lays its ground over it ONCE, as a Mac's
    // does (`Workspace::render`, at its root, since build324: the cards lie on it, `Theme::card_on_ground`), and this lays nothing.
    let ground = div().size_full().relative().bg(under(&theme)).child(content);
    let room = rules::room(windows, window.is_fullscreen());
    if room == 0.0 {
        return ground.into_any_element();
    }
    let ground = if covered { ground.child(cover_strip(room)) } else { ground };
    let (maximized, active) = (maximized(window), crate::notify::window_active(window));
    // The buttons are drawn unless the workspace has said, in this frame, that it hides them and has the pill for them (`late.rs`: it is asked when the layout reaches it, after the workspace).
    // Under a sheet of the shell the pill is not drawn, so they are.
    ground.child(Late::new(move |window: &Window| (covered || pill::taken(window).is_none()).then(|| buttons(theme, maximized, active).into_any_element()))).into_any_element()
}

/// How much of the right end of the top row the three buttons (or the pill, while it is shown) take in this window, in design points: nothing where the window is not a Windows one or
/// is in full screen, and nothing at rest where the window hides its buttons and the pill is away. The bar, the head of a list at the right and the bar of a window with no tab keep
/// this much clear, so the head's own buttons (the search, the panel, the menu) stand at the edge where nothing is drawn, and keep clear of the pill while it is shown.
pub(crate) fn room(window: &Window) -> f32 {
    let drawn = rules::room(windows_window(), window.is_fullscreen());
    if drawn == 0.0 { 0.0 } else { pill::taken(window).unwrap_or(drawn) }
}

/// What the window is filled with before anything is drawn on it: the look's solid ground; nothing where the window sees through (`glass::sees_through`: the blur that the Glass look
/// is worn on, with the look's tint, which the system lays over the blur itself: a fill that the window laid there would add its alpha to that of every card over it, and a card that is
/// a part of itself would be solid). The Classic look does not see through, Mica or none: its ground is laid over the Mica that the plan asks for, so the list, the strip and the gaps
/// are the scheme's own solid colour and not the grey of the wallpaper (his A979b: «полупрозрачные фоны»).
pub(crate) fn under(theme: &Theme) -> gpui_kit::Hsla {
    if crate::glass::sees_through(theme, theme.backdrop) { gpui_kit::transparent_black() } else { theme.ground }
}

/// A place that takes the window by a press: the free part of the bar, of a list's head, of a pane's head. On a Windows window it says what it is (the caption) and the system
/// moves the window and maximizes it on a double press; anywhere else a press asks the system for the move. It must not be under a button or another control that is pressed:
/// the platform gives the press to the first place that was drawn.
pub(crate) fn drags_the_window<E: InteractiveElement>(element: E) -> E {
    drags_the_window_as(windows_window(), element)
}

/// `drags_the_window` for a window that is a Windows one (`windows`) or is not.
fn drags_the_window_as<E: InteractiveElement>(windows: bool, element: E) -> E {
    if windows {
        element.window_control_area(WindowControlArea::Drag)
    } else {
        element.on_mouse_down(MouseButton::Left, crate::workspace::drag_window)
    }
}

/// The place that takes the window by a press under the controls of a row, on a Mac and a Linux: the whole row, drawn first, with the controls over it. A Windows window has
/// none: the platform gives the press to the first place that was drawn, and a place under a control would take the control's presses (`drag_between` is the Windows way).
pub(crate) fn drag_under_row() -> Option<gpui_kit::Div> {
    drag_under_row_as(windows_window())
}

fn drag_under_row_as(windows: bool) -> Option<gpui_kit::Div> {
    (!windows).then(|| drags_the_window_as(false, div().absolute().top_0().left_0().size_full()))
}

/// The place that takes the window by a press between the controls of a row, as a child of its own that takes the room the controls leave: on a Windows window only (a
/// Mac's and a Linux's is the one under the row, `drag_under_row`).
pub(crate) fn drag_between() -> Option<gpui_kit::Div> {
    drag_between_as(windows_window())
}

fn drag_between_as(windows: bool) -> Option<gpui_kit::Div> {
    windows.then(|| drags_the_window_as(true, div().flex_1().h_full()))
}

/// The strip that moves the window while a sheet covers it: along the top, 28 points high, clear of the buttons. The sheets of a Mac have one of their own, which
/// stops the press (a press that is stopped does not reach the system's move on Windows); this is over them, takes what is under it, and is the one that moves the window.
fn cover_strip(room: f32) -> impl IntoElement {
    crate::probe::named(
        drags_the_window_as(true, div().absolute().top_0().left_0().right(px(room)).h(px(COVER_HEIGHT)).occlude()),
        || "caption-cover".to_string(),
    )
}

/// The three buttons as one strip at the top right corner of the window, as tall as the bar and as wide as the system's three: flush with the top and the right edge, side by side,
/// each a full-bleed place with no capsule, rim or shadow round it (a window's own buttons are quiet ink on the bar and nothing else until the pointer is on one). Nothing is behind them
/// but what the bar draws. The bar draws this strip, and so does the pill (`pill::pill`) that shows it over the corner while the bar hides it: the same buttons in the same place, so
/// that what is hidden and what comes back are not two drawings. `active` is whether the window is the one in front.
fn strip(theme: Theme, maximized: bool, active: bool) -> gpui_kit::Div {
    div()
        .absolute()
        .top_0()
        .right_0()
        .h(px(crate::design::top_row().title))
        .flex()
        .children(Button::ALL.into_iter().map(|button| button_of(button, theme, maximized, active)))
}

/// The strip in the bar's row. The container takes the pointer from what is under it, so that the press of a button is not the press of a place that moves the window.
fn buttons(theme: Theme, maximized: bool, active: bool) -> impl IntoElement {
    strip(theme, maximized, active).occlude()
}

/// One button: the system's picture in the system's width and the height of the bar, with the wash that a button of the window has when it is pointed at (the close button's is the
/// red that the system gives it), the press that it has while the pointer is down on it, and a quieter picture while the window is not the one in front. What each of them is
/// lies in `Button::look`, so that one table says it and a test reads it.
fn button_of(button: Button, theme: Theme, maximized: bool, active: bool) -> impl IntoElement {
    let look = move |pointer| button.look(&theme, pointer, active);
    let (rest, over, down) = (look(Pointer::Away), look(Pointer::Over), look(Pointer::Down));
    let element = div()
        .id(button.id())
        .group(button.id())
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .w(px(BUTTON_WIDTH))
        .h_full()
        .flex_none()
        .window_control_area(button.area())
        .font_family("Segoe MDL2 Assets")
        .text_size(px(10.0))
        .hover(move |style| filled(style, over))
        .active(move |style| filled(style, down))
        .children(pictures(button, maximized, rest.ink, over.ink));
    crate::probe::named(element, move || button.id().to_string())
}

/// The picture of a button, in the ink it has at rest, and where the pointer turns the ink into another (the close button's cross goes white on its red) the picture again in that ink over
/// the first, of which the paint of the frame shows the one that fits: a child's text is given its colour when the frame is laid out, before anything has told the button that the pointer is
/// on it, and a strip that has just come up under a pointer that is not moving was laid out so, so with one picture its red came and its cross stayed the quiet ink until the pointer moved.
fn pictures(button: Button, maximized: bool, rest: Hsla, over: Hsla) -> Vec<AnyElement> {
    let glyph = button.glyph(maximized);
    let layer = move |ink: Hsla| div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().text_color(ink).child(glyph);
    if rest == over {
        return vec![layer(rest).into_any_element()];
    }
    let group = button.id();
    vec![
        layer(rest).group_hover(group, |style| style.invisible()).into_any_element(),
        layer(over).invisible().group_hover(group, |style| style.visible()).into_any_element(),
    ]
}

/// A look's fill put on a style, where it has one: its ink is the pictures' own (`pictures`).
fn filled(style: StyleRefinement, look: Look) -> StyleRefinement {
    match look.fill {
        Some(fill) => style.bg(fill),
        None => style,
    }
}

/// A test window drawn as Windows draws it, for as long as the guard lives (this thread only: a window is one thread's, and so is the answer).
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn pretend_windows() -> pretending::AsWindows {
    pretending::AsWindows::new()
}

#[cfg(test)]
mod pretending {
    use std::cell::Cell;

    thread_local! {
        static WINDOWS: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn on() -> bool {
        WINDOWS.get()
    }

    /// Puts the answer back where a thread starts it, whether the test ends or an assertion fails.
    #[cfg(feature = "offscreen")]
    pub(crate) struct AsWindows;

    #[cfg(feature = "offscreen")]
    impl AsWindows {
        pub(super) fn new() -> Self {
            WINDOWS.set(true);
            Self
        }
    }

    #[cfg(feature = "offscreen")]
    impl Drop for AsWindows {
        fn drop(&mut self) {
            WINDOWS.set(false);
        }
    }
}
