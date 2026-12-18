//! The one way a popover or a menu of the window is made. It floats: an opaque tone of its own, the corners of a popup, six points
//! of room inside (and the rows in that room take the corner that is concentric with the surface's: `design::inner_radius`) and the edge of the design round it (`design::edge`), and it mounts (100 ms, fades in and slides two points into its
//! place, unless motion is not wanted).
//! A menu of rows of our own, a menu of the component library (`PopupMenu`) and a popover that a view draws in its own place all
//! take their surface from here, so that what floats looks like one thing and is changed in one place. Under `test` it also holds
//! what the tests of the popovers that hang from the bar share (`harness`).

use super::*;
use crate::design::{self, Lit, Surface as _, Tone};
use gpui_kit::{AnyElement, Div};
use crate::design::{Form, Shaped};

/// The room kept inside a popover or a menu, between its edge and its rows.
pub(in crate::workspace) const PAD: f32 = 6.0;

/// The surface of a popover or a menu: a floating tone, the corners of a popup (`Form::Popup`), the room inside it, and the edge of the design round
/// it (a point inside the outline that takes no room: the rows stand where they stood).
pub(in crate::workspace) fn surface(theme: Theme) -> Div {
    widgets::card(theme).shaped(Form::Popup).edge(&theme, Tone::Floating).p(px(PAD))
}

/// A surface that mounts in its place (`design::motion::MENU_IN`: 100 ms `outQuint` and 2 points of slide). Where motion is not wanted it
/// is the surface as it is. `id` tells it from what else mounts. The menus below mount the same way, so every popover has one timing.
pub(in crate::workspace) fn arrive(sheet: Div, id: &'static str) -> AnyElement {
    controls::mount(sheet, id)
}

/// A menu of the component library (`PopupMenu`) where it was asked for, over the whole window; `away` is told of a click beside it.
pub(in crate::workspace) use crate::controls::popup_layer as layer;

/// A menu of rows of our own over the whole window, kept inside it, that takes the keyboard and lets it go when it is dismissed.
pub(in crate::workspace) use crate::widgets::menu_overlay as overlay;

/// The same for a list with a row that the keys are on: its rows scroll to keep that row in view.
pub(in crate::workspace) use crate::widgets::menu_overlay_lit as overlay_lit;

/// The same with the place of the card given as it is, at the top or rising from the foot (`MenuPlace`).
pub(in crate::workspace) use crate::widgets::{MenuPlace, menu_overlay_at as overlay_at};

/// A row of a popover that can be chosen: the pitch of a menu tall (rows of our own have no gap between them), lit when pointed at as every row of a menu is (`Lit::Menu`), and
/// one step more when it is the one the keys are on. Its corner is the menu row's, which runs round in the surface's (`design::inner_radius`: the popup's 16 less the `PAD` between them is the 10 of a control).
pub(in crate::workspace) fn choice(id: impl Into<ElementId>, on: bool, theme: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w_full()
        .h(px(controls::MENU_PITCH))
        .px(px(design::SM))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .cursor_pointer()
        .lit(&theme, Lit::Menu)
        .when(on, |row| row.selected_tone(&theme, Tone::Floating))
}

/// The well a popover is asked a line in: sunken in the surface, with the edge of the design round it as every field has. The field goes
/// in it bare. Its corner is a row's (`choice`): concentric with the surface's.
pub(in crate::workspace) fn well(theme: Theme) -> Div {
    div().flex_none().px(px(design::SM)).py(px(design::XS)).shaped_in(Form::Control, Form::Popup.corner().points(), PAD).tone(&theme, Tone::Sunken).edge(&theme, Tone::Sunken)
}

/// A quiet heading inside a popover: a few words in the faintest ink.
pub(in crate::workspace) fn caption(text: impl Into<SharedString>, theme: Theme) -> Div {
    div().flex_none().px(px(design::SM)).pt(px(design::XS)).text_size(px(11.0)).text_color(theme.text_faint).child(text.into())
}

/// What the tests of the popovers that hang from the bar share: a window of GPUI's test platform with one view in it, the controls it
/// drew (by the names that the scripts know them by), and clicks that go through the real input path. The controls of a window are
/// known to one registry for the whole process, so these tests take turns (`WINDOW_LOCK`) and only read the names of their own.
#[cfg(all(test, feature = "offscreen"))]
mod harness {
    use crate::theme::{Appearance, Theme};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Entity, InputEvent as _, Render, TestAppContext, Window, WindowOptions};
    use std::collections::BTreeMap;

    pub(in crate::workspace) fn theme() -> Theme {
        Theme::new(Appearance::Dark)
    }

    /// A window with the view that `make` builds in it, and the lock that keeps the other tests out of the registry while it is open.
    pub(in crate::workspace) fn window<V: Render + 'static>(
        cx: &mut TestAppContext,
        make: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<V>) {
        let guard = crate::probe::lock_window();
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| make(window, cx))).expect("a window")
        });
        (guard, handle, view)
    }

    /// A frame is drawn twice (what is drawn now is what is left of the names that start with `prefix`), and the controls with such a name
    /// are read: where each is, as its left and top edge, its width and its height.
    pub(in crate::workspace) fn spots(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
        for _ in 0..6 {
            let map: BTreeMap<String, [f32; 4]> = cx
                .update_window(handle, |_, window, cx| {
                    window.render_frame(cx);
                    crate::probe::forget_named(prefix);
                    window.render_frame(cx);
                    crate::probe::all()
                        .lines()
                        .filter_map(|line| {
                            let (name, rest) = line.split_once(": ")?;
                            if !name.starts_with(prefix) {
                                return None;
                            }
                            let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                            Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
                        })
                        .collect()
                })
                .expect("the window is open");
            if !map.is_empty() {
                return map;
            }
        }
        BTreeMap::new()
    }

    /// The names of the controls that a frame drew, of those that start with `prefix`.
    pub(in crate::workspace) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
        spots(cx, handle, prefix).into_keys().collect()
    }

    /// What comes up in a window (the one search, a menu, a card) arrives rather than appears (`controls::arrive`): it fades in and rises a few points over 100 ms of the
    /// motion clock, and a probe writes where a box stands in whole points, so a read that catches it on its way can differ by a point or two from the one that comes after
    /// it, or from a box that was worked out for its place. The frame is drawn once, which starts the arrival, and the clock goes past the end of it: every read after
    /// this is of what has arrived. A test that reads where a control stands calls this first (b1458, b1473).
    pub(in crate::workspace) fn arrived(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) {
        spots(cx, handle, prefix);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    }

    /// A click on the middle of the control of this name, as the mouse would make it. Another test that clears the whole registry between
    /// two frames can take a name away: the frame is drawn again a few times before it is said that the control is not there.
    pub(in crate::workspace) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
        let mut at = None;
        for _ in 0..6 {
            spots(cx, handle, prefix);
            at = crate::probe::centre(name);
            if at.is_some() {
                break;
            }
        }
        let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", drawn(cx, handle, prefix)));
        click_at(cx, handle, x, y);
    }

    /// A click on the left end of the control of this name, where a row has its own words: the middle of a row that carries a button at its end (`Archive these N` at the end of
    /// `More (N)`) is that button's, as it is for a hand.
    pub(in crate::workspace) fn click_left_end(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
        let mut at = None;
        for _ in 0..6 {
            at = spots(cx, handle, prefix).get(name).copied();
            if at.is_some() {
                break;
            }
        }
        let [x, y, _, height] = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", drawn(cx, handle, prefix)));
        click_at(cx, handle, x + 16.0, y + height / 2.0);
    }

    /// A press on the chip of the row over a Thread's field that goes by this name (`chat-foot-chip-plan|agents|queue|files|...`), and the frame that has its
    /// card: what stood over the field as strips is the card of a chip (build125), so a test that looks into one opens it as a hand does.
    pub(in crate::workspace) fn press_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, chip: &str) {
        click(cx, handle, "chat-foot-chip-", chip);
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }

    /// The card of a chip of the row opened as a hand opens it, where it is shut: `body` is the name that its card draws. The card of `Agents` is open by itself
    /// while a helper asks (fix177, `foot_after_chips`, t1), and a press on its chip would shut it, so the frame is drawn first and the chip is pressed only
    /// where nothing of the card is there.
    pub(in crate::workspace) fn open_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, chip: &str, body: &str) {
        if drawn(cx, handle, body).is_empty() {
            press_chip(cx, handle, chip);
        }
    }

    /// A click on the middle of the control of this name with these keys held (Command on a Mac, Control on a PC picks a commit to compare), as the mouse would make it.
    pub(in crate::workspace) fn click_with(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str, modifiers: gpui_kit::Modifiers) {
        let mut at = None;
        for _ in 0..6 {
            spots(cx, handle, prefix);
            at = crate::probe::centre(name);
            if at.is_some() {
                break;
            }
        }
        let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", drawn(cx, handle, prefix)));
        click_at_with(cx, handle, x, y, modifiers);
    }

    /// A click on this point of the window, in points.
    pub(in crate::workspace) fn click_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
        click_at_with(cx, handle, x, y, Default::default());
    }

    /// A click on this point of the window with these keys held.
    pub(in crate::workspace) fn click_at_with(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32, modifiers: gpui_kit::Modifiers) {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::MouseDownEvent {
                    button: gpui_kit::MouseButton::Left,
                    position,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1 }.to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
        // What was asked of git (or of the stand-in for it) away from the window comes back.
        cx.run_until_parked();
    }
}

#[cfg(all(test, feature = "offscreen"))]
pub(in crate::workspace) use harness::*;
