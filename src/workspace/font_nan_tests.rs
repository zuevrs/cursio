//! A config that says `size = nan` for the text (TOML has it): the window that is made from that config draws, at the usual size, at a small
//! one and at none, and the text of its panes is a size. The window is the stand-in of the other window tests with the text size that
//! `Workspace::new` takes from a config for a window that has no server of its own.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_window_whose_config_says_nan_for_the_text_size_draws_with_a_size_of_text(cx: &mut TestAppContext) {
    let config = Config::parse("[font]\nsize = nan").unwrap();
    let (_guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.default_font_size = config.font.size.clamp(FONT_MIN, FONT_MAX);
        ws.font_size = ws.default_font_size;
        tab_of(&mut ws, &[1, 2], "main", window, cx);
        ws
    });
    for (width, height) in [(1280.0, 800.0), (200.0, 120.0), (0.0, 0.0), (1280.0, 800.0)] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }
    assert!(!spots(cx, handle, "").is_empty(), "the window draws its controls");
    let size = cx.update(|cx| view.read(cx).font_size);
    assert!(size.is_finite() && (FONT_MIN..=FONT_MAX).contains(&size), "the text of the panes is a size: {size}");
}
