//! What an icon button draws its picture in (`IconButton::chrome`, `picture_inks`; build128, b674): a button of the window's frame at rest wears
//! `Theme::chrome_rest` and, once the pointer is on it, the quiet ink that every icon button at rest has always worn; every other state and every
//! other button keeps the one ink it had. GPUI keeps the ink that it paints to itself, so what a window test reads is what `render` told the
//! picture to wear (`pictures_drawn`): which of the two the pointer picks is GPUI's group hover, and the pictures of the pack (`hover`, then
//! `render`) are where the painted pixel is read.

use super::*;
use crate::theme::{Appearance, Theme, schemes};

/// Every look there is: each scheme as it is and in a window that is see-through.
fn looks() -> Vec<(String, Theme)> {
    schemes::all()
        .iter()
        .flat_map(|scheme| {
            let theme = Theme::from_scheme(scheme);
            [(scheme.name.to_string(), theme), (format!("{} (glass)", scheme.name), theme.glassy())]
        })
        .collect()
}

#[test]
fn a_button_of_the_frame_at_rest_wears_the_rest_ink_and_the_old_ink_once_pointed_at_in_every_look() {
    for (name, theme) in looks() {
        assert_eq!(picture_inks(State::Rest, true, &theme), (theme.chrome_rest, Some(theme.text_dim)), "{name}");
        // The ink that a hover brings back is the one that an icon button at rest has always worn.
        assert_eq!(ink(State::Rest, &theme), theme.text_dim, "{name}");
        assert_ne!(theme.chrome_rest, theme.text_dim, "{name}: the picture at rest is fainter than the one pointed at");
    }
}

#[test]
fn every_other_state_and_every_other_button_keeps_the_one_ink_it_had_in_every_look() {
    for (name, theme) in looks() {
        for state in [State::Rest, State::Hover, State::Pressed, State::Active, State::Disabled] {
            assert_eq!(picture_inks(state, false, &theme), (ink(state, &theme), None), "{name}: a button that is not of the frame, {state:?}");
            if state != State::Rest {
                assert_eq!(picture_inks(state, true, &theme), (ink(state, &theme), None), "{name}: a button of the frame, {state:?}");
            }
        }
    }
}

/// A picked or a disabled button of the frame is drawn as it was: only the picture at rest has become quieter.
#[test]
fn a_picked_and_a_disabled_button_of_the_frame_are_drawn_as_they_were_in_every_look() {
    for (name, theme) in looks() {
        let rest = picture_inks(State::Rest, true, &theme).0;
        let picked = picture_inks(State::Active, true, &theme).0;
        assert_eq!(picked, theme.text, "{name}");
        assert_ne!(rest, picked, "{name}: a picked button is told from one at rest");
        assert_eq!(picture_inks(State::Disabled, true, &theme).0, theme.text_faint, "{name}");
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod in_a_window {
    use super::*;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, Context, PlatformInput, Render, TestAppContext, WindowOptions};
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// A row of the buttons of every state: one of the frame at rest, its twin that is not of the frame, a picked one and a disabled one of
    /// the frame, and a small one of the frame (drawn 16 and found in 24). Each press is counted by name.
    struct Stage {
        theme: Theme,
        pressed: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let theme = self.theme;
            let press = |name: &'static str| {
                let log = self.pressed.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut App| log.borrow_mut().push(name)
            };
            let named = |name: &'static str, button: IconButton| crate::probe::named(button, move || name.to_string());
            div()
                .w(px(400.0))
                .h(px(120.0))
                .p(px(20.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(named("chrome-test-rest", icon_button("chrome-test-rest", assets::PLUS, theme).on(Tone::Ground).chrome().on_click(press("rest"))))
                .child(named("chrome-test-plain", icon_button("chrome-test-plain", assets::PLUS, theme).on(Tone::Ground).on_click(press("plain"))))
                .child(named("chrome-test-picked", icon_button("chrome-test-picked", assets::PLUS, theme).on(Tone::Ground).chrome().selected(true)))
                .child(named("chrome-test-off", icon_button("chrome-test-off", assets::PLUS, theme).on(Tone::Ground).chrome().disabled(true)))
                .child(named("chrome-test-small", small_button("chrome-test-small", assets::CLOSE, theme).chrome().on_click(press("small"))))
        }
    }

    /// The window of the stage, drawn until it has all its controls, and the pictures it told. Calls `then` with the window to press on.
    fn drawn(cx: &mut TestAppContext, theme: Theme, then: impl FnOnce(&mut TestAppContext, gpui_kit::AnyWindowHandle)) -> (BTreeMap<String, (Hsla, Option<Hsla>)>, Vec<&'static str>) {
        let _guard = crate::probe::lock_window();
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let stage = Stage { theme, pressed: pressed.clone() };
        let (handle, _view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| stage)).expect("a window")
        });
        for _ in 0..4 {
            crate::probe::forget_named("chrome-test-");
            forget_pictures();
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            if crate::probe::drawn_of("chrome-test-small").is_some() {
                break;
            }
        }
        let told = pictures_drawn();
        then(cx, handle);
        let log = pressed.borrow().clone();
        crate::probe::forget_named("chrome-test-");
        (told, log)
    }

    fn centre(name: &str) -> gpui_kit::Point<gpui_kit::Pixels> {
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        gpui_kit::point(px(x + w / 2.0), px(y + h / 2.0))
    }

    fn press_at(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, position: gpui_kit::Point<gpui_kit::Pixels>) {
        let (down, up) = (
            gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false },
            gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 },
        );
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    #[gpui_kit::test]
    fn at_rest_a_button_of_the_frame_wears_chrome_rest_and_the_others_the_ink_they_had(cx: &mut TestAppContext) {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            let (told, _) = drawn(cx, theme, |_, _| {});
            let of = |name: &str| *told.get(name).unwrap_or_else(|| panic!("{name} told no picture: {:?}", told.keys().collect::<Vec<_>>()));
            assert_eq!(of("chrome-test-rest"), (theme.chrome_rest, Some(theme.text_dim)), "{appearance:?}: of the frame, at rest");
            assert_eq!(of("chrome-test-plain"), (theme.text_dim, None), "{appearance:?}: not of the frame: the ink it always had");
            assert_eq!(of("chrome-test-picked"), (theme.text, None), "{appearance:?}: of the frame, picked: the text's colour as before");
            assert_eq!(of("chrome-test-off"), (theme.text_faint, None), "{appearance:?}: of the frame, disabled: the faintest words' ink as before");
            assert_eq!(of("chrome-test-small"), (theme.chrome_rest, Some(theme.text_dim)), "{appearance:?}: the small button too");
            assert!(of("chrome-test-rest").0.a < of("chrome-test-plain").0.a, "{appearance:?}: the picture at rest is the fainter one");
        }
    }

    /// The group that the picture hears the pointer by must not move or shrink the button, nor take a press from it: the chrome button is found
    /// where its twin is, as big, and a real press on each is a click.
    #[gpui_kit::test]
    fn a_button_of_the_frame_is_found_where_its_twin_is_and_a_real_press_on_it_is_a_click(cx: &mut TestAppContext) {
        let theme = Theme::new(Appearance::Dark);
        let mut sizes: Vec<(&str, f32, f32)> = Vec::new();
        let (_, log) = drawn(cx, theme, |cx, handle| {
            for name in ["chrome-test-rest", "chrome-test-plain", "chrome-test-small"] {
                let (_, _, w, h, ..) = crate::probe::drawn_of(name).expect("drawn");
                sizes.push((name, w, h));
                let at = centre(name);
                // The pointer comes first, as a hand's does, and then the press.
                cx.update_window(handle, |_, window, cx| {
                    window.dispatch_event(PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: at, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
                    window.render_frame(cx);
                })
                .expect("the window is open");
                press_at(cx, handle, at);
            }
        });
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(sizes[0].1, sizes[1].1) && near(sizes[0].2, sizes[1].2), "as big as its twin: {sizes:?}");
        assert!(near(sizes[0].1, ICON_BUTTON) && near(sizes[0].2, ICON_BUTTON), "{sizes:?}");
        assert!(near(sizes[2].1, HIT) && near(sizes[2].2, HIT), "the small one is found in 24 points as it was: {sizes:?}");
        assert_eq!(log, ["rest", "plain", "small"], "each press is one click");
    }
}
