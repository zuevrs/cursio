//! A chip and an icon button are drawn a little smaller while they are pressed (b3417: Cursor scales a pressed control by two per cent). GPUI lays every box on the device pixel, so a face that a style makes
//! a fraction of a point smaller is the box it was; the fill of the press is painted by hand, in by that fraction (`press_face`). It is not painted when the button is let go, and the press is the fill
//! alone where less motion was asked for.
use super::press_face::take_painted;
use super::*;
use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Bounds, Context, IntoElement, Modifiers, MouseButton, Pixels, Render, TestAppContext, VisualTestContext, Window, point};

#[test]
fn the_press_takes_a_share_of_the_height_of_what_is_drawn_half_from_each_side_and_never_a_half_point() {
    assert!(press_inset(ICON_BUTTON) > 0.0, "a pressed control is drawn smaller");
    assert!((press_inset(ICON_BUTTON) - 2.0 * press_inset(ICON_BUTTON / 2.0)).abs() < 1e-6, "the share is of the height: twice the height, twice the inset");
    assert_eq!(press_inset(0.0), 0.0);
    assert!(press_inset(ICON_BUTTON) < 0.5, "a pressed control is never a half point smaller on a side: the press is felt and not seen to jump");
}

/// The three kinds of control that press: a chip, an icon button and the small icon button (a face inside a box that is found in `HIT`), each in a place that the window can be asked for.
struct Pressable;

impl Render for Pressable {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(Appearance::Dark);
        div()
            .flex()
            .items_center()
            .gap(px(32.0))
            .p(px(32.0))
            .child(place("place-chip", chip("press-chip", "Press me", theme)))
            .child(place("place-icon", icon_button("press-icon", crate::assets::PENCIL, theme)))
            .child(place("place-small", small_button("press-small", crate::assets::PENCIL, theme)))
    }
}

/// The place of a control: as big as the control is, and found by its name.
fn place(name: &'static str, control: impl IntoElement) -> impl IntoElement {
    div().id(name).flex_none().flex().child(control).test_support()
}

/// Where the place `name` is in the window now (a frame is drawn first).
fn place_of(vcx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.find(ElementId::from(name)).bounds()
    })
}

/// One frame, drawn as the window draws one.
fn drawn(vcx: &mut VisualTestContext) {
    vcx.update(|window, cx| window.render_frame(cx));
}

/// The left, top, right and bottom of a box, in points.
fn edges(bounds: Bounds<Pixels>) -> [f32; 4] {
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    [left, top, left + f32::from(bounds.size.width), top + f32::from(bounds.size.height)]
}

fn centre_of(bounds: Bounds<Pixels>) -> gpui_kit::Point<Pixels> {
    point(bounds.origin.x + bounds.size.width / 2.0, bounds.origin.y + bounds.size.height / 2.0)
}

/// Less motion is asked for during `body` and motion is wanted again after it, also when it fails (the flag is the process's: a test holds the window lock first).
fn less_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn a_pressed_chip_and_icon_button_are_painted_a_little_smaller_and_are_painted_no_more_when_let_go(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    let _clock = widgets::step_clock_in_test();
    if !widgets::moves() || widgets::step_mode() {
        eprintln!("press_scale: this run does not show motion; nothing is read");
        return;
    }
    let theme = Theme::new(Appearance::Dark);
    let (_, vcx) = cx.add_window_view(|_, _| Pressable);
    // What each control does not draw of its box: nothing of a chip and an icon button, and of the small one what its margins take back (it is drawn smaller than it is found, so the place it
    // takes is the face and its box reaches out of the place all round).
    let small_pad = (HIT - ICON_BUTTON_SMALL) / 2.0;
    for (name, pad) in [("place-chip", 0.0), ("place-icon", 0.0), ("place-small", small_pad)] {
        let rest = place_of(vcx, name);
        take_painted();
        drawn(vcx);
        assert!(take_painted().is_empty(), "{name}: at rest nothing is painted over the control");
        let at = centre_of(rest);
        vcx.simulate_mouse_move(at, None::<MouseButton>, Modifiers::none());
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        drawn(vcx);
        // The test window draws a frame of its own after the press, so a face may have been painted more than once: it is the same face each time.
        let painted = take_painted();
        assert!(!painted.is_empty(), "{name}: a face is painted while the button is down");
        assert!(painted.iter().all(|face| *face == painted[0]), "{name}: each frame paints the same face: {painted:?}");
        let (control, face, colour, _) = painted[0];
        let (control, face, rest_edges) = (edges(control), edges(face), edges(rest));
        // The press lies over the whole box of the control, which is centred on the place it takes.
        for axis in 0..2 {
            let (box_middle, place_middle) = ((control[axis] + control[axis + 2]) / 2.0, (rest_edges[axis] + rest_edges[axis + 2]) / 2.0);
            assert!((box_middle - place_middle).abs() < 0.02, "{name}: the press is over the box of the control, which is centred on its place: {control:?} and {rest_edges:?}");
        }
        // The face is the box less what is not drawn, and the press takes its share of the height of that face.
        let inset = pad + press_inset(control[3] - control[1] - 2.0 * pad);
        for side in 0..4 {
            let in_by = if side < 2 { face[side] - control[side] } else { control[side] - face[side] };
            assert!((in_by - inset).abs() < 0.02, "{name}: side {side} of the face is {in_by} in from the box and {inset} is meant (the part that is not drawn and the press)");
        }
        assert!(inset > pad, "{name}: the press takes something of the face");
        assert_eq!(colour, fill_on(State::Pressed, &theme, Tone::Raised), "{name}: the fill that is painted is the pressed one");
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        drawn(vcx);
        assert!(take_painted().is_empty(), "{name}: let go of, nothing is painted over the control and it is the box it was");
        assert_eq!(edges(place_of(vcx, name)), rest_edges, "{name}: the control itself is the size it was");
        vcx.simulate_mouse_move(point(px(900.0), px(900.0)), None::<MouseButton>, Modifiers::none());
    }
}

#[gpui_kit::test]
fn where_less_motion_is_asked_for_a_press_is_the_fill_alone_and_nothing_is_painted_smaller(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    less_motion(cx, |cx| {
        let (_, vcx) = cx.add_window_view(|_, _| Pressable);
        for name in ["place-chip", "place-icon", "place-small"] {
            let rest = place_of(vcx, name);
            let at = centre_of(rest);
            take_painted();
            vcx.simulate_mouse_move(at, None::<MouseButton>, Modifiers::none());
            vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            drawn(vcx);
            assert!(take_painted().is_empty(), "{name}: pressed, it is not painted smaller where less motion was asked for");
            assert_eq!(edges(place_of(vcx, name)), edges(rest), "{name}: pressed, it keeps its size");
            vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            vcx.simulate_mouse_move(point(px(900.0), px(900.0)), None::<MouseButton>, Modifiers::none());
        }
    });
}
