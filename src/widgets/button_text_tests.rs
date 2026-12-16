//! What `widgets::button` asks for its words, and the size the library draws them at (`b905`, from the report of `fix200`). The button asked 12.5
//! points; the library's own button sets its label at the size of its `Size::Small`, which is 14, over whatever its root is asked, so the 12.5 was a
//! number that nothing drew. This measures it in the font of GPUI's test platform, in a window of 860 points as the resume sheet is drawn in: the
//! same label on the library's own button asked for 12.5, asked for 14 and not asked, and on `widgets::button`. The test font tells the sizes apart
//! (a label is wider at 14 by more than the width of a letter), so the measure means something.

use super::*;
use crate::probe::{drawn_of, named};
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

/// The label of the buttons: a few words, as the keys of the resume sheet have.
const LABEL: &str = "Resume session";
/// The window the resume sheet is drawn in, where its keys were seen wider than their room.
const WINDOW: f32 = 860.0;
/// What a button of `widgets::button` has at each side of its words.
const SIDE: f32 = 14.0;

/// The library's own button, set up as `widgets::button` sets it, and asked for the size of its words as `ask` says (`None`: not asked at all).
fn library_button(id: &'static str, ask: Option<f32>) -> Button {
    let button = Button::new(id).label(LABEL).with_size(Size::Small).h(px(28.0)).px(px(SIDE)).font_weight(crate::theme::medium()).secondary();
    match ask {
        Some(size) => button.text_size(px(size)),
        None => button,
    }
}

/// The four buttons, one under another, each with a name that the probe knows it by.
struct Stage {
    theme: Theme,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let row = |name: &'static str, button: Button| div().flex().child(named(button, move || name.to_string()));
        div()
            .w(px(WINDOW))
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(row("b905-widget", button("b905-widget", LABEL, Kind::Secondary, theme)))
            .child(row("b905-asked-12", library_button("b905-asked-12", Some(12.5))))
            .child(row("b905-asked-14", library_button("b905-asked-14", Some(14.0))))
            .child(row("b905-not-asked", library_button("b905-not-asked", None)))
    }
}

/// How wide `LABEL` is on one line at `size` in the window's own font, in points.
fn label_at(cx: &mut TestAppContext, handle: AnyWindowHandle, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(LABEL.len());
        f32::from(window.text_system().shape_line(SharedString::from(LABEL), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_button_asks_for_the_size_that_the_library_draws_its_words_at_and_nothing_moves_for_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let bounds = Bounds::new(point(gpui_kit::px(0.0), gpui_kit::px(0.0)), gpui_kit::size(gpui_kit::px(WINDOW), gpui_kit::px(400.0)));
    let options = WindowOptions { window_bounds: Some(gpui_kit::WindowBounds::Windowed(bounds)), ..Default::default() };
    let (handle, _view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Stage { theme })).expect("a window")
    });
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        if drawn_of("b905-not-asked").is_some() {
            break;
        }
    }
    let width = |name: &str| drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn")).2 / crate::scale::factor();
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;

    // Measure first: the label at 12.5 and at 14, in the test font.
    let (at_12, at_14) = (label_at(cx, handle, 12.5), label_at(cx, handle, 14.0));
    assert!(at_14 - at_12 > 6.0, "the test font tells the two sizes apart, or the rest means nothing: {LABEL:?} is {at_12} at 12.5 and {at_14} at 14");

    // The library draws the words at one size whatever its root is asked: asked 12.5, asked 14 and not asked are as wide as one another.
    let (asked_12, asked_14, not_asked, widget) = (width("b905-asked-12"), width("b905-asked-14"), width("b905-not-asked"), width("b905-widget"));
    assert!(
        near(asked_12, not_asked) && near(asked_14, not_asked),
        "the ask for the size does not change what is drawn: asked 12.5 is {asked_12} wide, asked 14 is {asked_14}, not asked {not_asked}"
    );

    // Which size it is: the probe's box is the inside of the button, which is the words (the side that the button has at each end is outside it, and
    // the layout rounds to whole points: 117.6 is 118).
    let words = not_asked;
    let drawn_at = if (words - at_14).abs() < (words - at_12).abs() { 14.0 } else { 12.5 };
    assert_eq!(drawn_at, 14.0, "the library draws the words at 14: they are {words} wide, and {LABEL:?} is {at_12} at 12.5 and {at_14} at 14");

    // `widgets::button` asks for that size, and the button is as wide as the library's own, so no picture moves for the ask.
    let mut ours = button("b905-ask", LABEL, Kind::Secondary, theme);
    let asked = ours.style().text.font_size.map(|size| f32::from(size.to_pixels(px(16.0))) / crate::scale::factor());
    assert_eq!(asked, Some(drawn_at), "`widgets::button` asks for the size that the library draws its words at, and not for another");
    assert!(near(widget, not_asked), "the button is as wide as the library's own: {widget} and {not_asked}");
}
