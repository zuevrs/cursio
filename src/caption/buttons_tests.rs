//! Where the three buttons of a Windows window stand (`build199_win_one_row_native`, the owner's «один ряд» after his «выглядит как-то ужасно… шапки вообще не видно»): at the right end
//! of the top row, over what the window draws, each as wide as the system's own and as tall as the bar, with no row of their own that would push the content down (it was a row of 32
//! points with the word `Cursio` in it, over a bar of the window's own: two rows). A Mac's and a Linux's window have none, and neither has a Windows window in full screen. The windows
//! are GPUI's test platform, and a thing is found by the name it paints (`probe::named`).

use super::rules::{BUTTON_WIDTH, BUTTONS_WIDTH, Button, COVER_HEIGHT};
use super::wrap_as;
use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Bounds, Context, IntoElement, Render, Styled as _, TestAppContext, Window, WindowBounds, WindowOptions, div, point, px, size};

/// The window, in points.
const WINDOW: (f32, f32) = (640.0, 400.0);

/// The window's content as the Shell hands it over, which takes all the room it is given, in a window that is covered by a sheet or not.
struct Stage {
    windows: bool,
    covered: bool,
    theme: Theme,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let content = crate::probe::named(div().size_full(), || "stage".to_string());
        wrap_as(self.windows, content, self.theme, self.covered, window)
    }
}

/// Where each of `names` stood `(left, top, width, height)` in the last frame of a window of the stand-in content (a Windows window or another, covered or not, in full
/// screen or not), in points, or none where it was not drawn.
fn painted(cx: &mut TestAppContext, windows: bool, covered: bool, fullscreen: bool, names: &[&str]) -> Vec<Option<[f32; 4]>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.0), px(0.0)), size(px(WINDOW.0), px(WINDOW.1))))),
        ..Default::default()
    };
    let theme = Theme::new(Appearance::Dark);
    let (handle, _stage) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(options, cx, |_, cx| cx.new(|_| Stage { windows, covered, theme })).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        if fullscreen {
            window.toggle_fullscreen();
            assert!(window.is_fullscreen(), "the test window is in full screen");
        }
        // The window was drawn once as it opened, before it was put in full screen, and what that frame painted (a button, the strip) is not what the window is now: it is
        // forgotten, and only the frames drawn from here are read.
        for name in names {
            crate::probe::forget_exact(name);
        }
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
    let seen: Vec<Option<[f32; 4]>> = names.iter().map(|name| crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| [x, y, w, h])).collect();
    // A window that stays open is drawn again when the next one opens (the theme is a global that both read), and would paint its names into the next picture.
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    seen
}

const BUTTONS: [&str; 3] = ["caption-minimize", "caption-maximize", "caption-close"];

#[gpui_kit::test]
fn the_buttons_stand_at_the_right_end_of_the_top_row_as_tall_as_the_bar_and_the_content_has_the_whole_window(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    assert_eq!(BUTTONS, [Button::Minimize.id(), Button::Maximize.id(), Button::Close.id()], "the names the window paints are the buttons' own");
    let seen = painted(cx, true, false, false, &["stage", BUTTONS[0], BUTTONS[1], BUTTONS[2]]);
    // The buttons are as tall as the title row (42; the bar was 44 for every place before the places had a height each).
    let bar = crate::design::top_row().title;
    assert_eq!(seen[0], Some([0.0, 0.0, WINDOW.0, WINDOW.1]), "no row of the caption's own over the content: it begins at the window's top edge and has all of it");
    let [minimize, maximize, close] = [seen[1], seen[2], seen[3]].map(|at| at.expect("the three buttons are drawn in a Windows window"));
    for (name, at) in BUTTONS.iter().zip([minimize, maximize, close]) {
        assert_eq!((at[1], at[2], at[3]), (0.0, BUTTON_WIDTH, bar), "{name} is flush to the top, as wide as the system's own and as tall as the bar: {at:?}");
    }
    assert_eq!(close[0] + close[2], WINDOW.0, "the close button ends at the window's right edge: {close:?}");
    assert_eq!(maximize[0] + maximize[2], close[0], "the maximize button is before it: {maximize:?}");
    assert_eq!(minimize[0] + minimize[2], maximize[0], "and the minimize button before that: {minimize:?}");
    assert_eq!(WINDOW.0 - minimize[0], BUTTONS_WIDTH, "the three take the room that `rules::room` says the bar gives up to them");
}

#[gpui_kit::test]
fn a_mac_and_a_window_in_full_screen_have_no_buttons_and_the_content_is_what_it_was(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let names = ["stage", BUTTONS[0], BUTTONS[1], BUTTONS[2], "caption-cover"];
    for (windows, fullscreen, what) in [(false, false, "a window that is not Windows'"), (true, true, "a Windows window in full screen")] {
        let seen = painted(cx, windows, true, fullscreen, &names);
        assert_eq!(seen[0], Some([0.0, 0.0, WINDOW.0, WINDOW.1]), "{what}: the content has the whole window");
        assert!(seen[1..].iter().all(Option::is_none), "{what}: no button and no strip over a sheet: {seen:?}");
    }
}

#[gpui_kit::test]
fn a_sheet_over_a_windows_window_leaves_a_strip_to_take_the_window_by_that_ends_where_the_buttons_begin(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let seen = painted(cx, true, true, false, &["caption-cover", BUTTONS[0]]);
    let (strip, first) = (seen[0].expect("a strip is drawn over a sheet"), seen[1].expect("and the buttons"));
    assert_eq!(strip, [0.0, 0.0, WINDOW.0 - BUTTONS_WIDTH, COVER_HEIGHT], "from the left edge to the buttons, along the top");
    assert_eq!(strip[0] + strip[2], first[0], "it ends where the first button begins, so no place that moves the window is under a button");
    let free = painted(cx, true, false, false, &["caption-cover"]);
    assert_eq!(free, vec![None], "with no sheet over the window the bar and the heads are what moves it, and the strip is not drawn");
}
