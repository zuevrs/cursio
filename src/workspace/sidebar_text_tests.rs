//! What the key `sidebar_text_size` does to the rows of the list (`crate::sidebar_text`): the title of a tab is drawn as big as the file says and, where the file says none, as big as the
//! system's sidebar is; the rows keep their height whatever the size is. The numbers of the sizes are in `sidebar_text`; here the window is asked what it drew.

use super::fade_tests::{Scene, open};
use crate::sidebar_text::{SystemSize, pretend};
use crate::workspace::popover_kit::spots;
use crate::gpui::AppContext as _;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// How wide and how tall the title of the first tab was drawn, and how tall its row is.
fn first_tab(cx: &mut TestAppContext, scene: &Scene) -> (f32, f32, f32) {
    let boxes = spots(cx, scene.1, "side-");
    let title = boxes.get("side-title-name-0").unwrap_or_else(|| panic!("the first title is drawn; seen: {:?}", boxes.keys().collect::<Vec<_>>()));
    let row = boxes.get("side-tab-0").unwrap_or_else(|| panic!("the first row is drawn; seen: {:?}", boxes.keys().collect::<Vec<_>>()));
    (title[2], title[3], row[3])
}

/// What the file says of the size, and the window drawn with it.
fn say(cx: &mut TestAppContext, scene: &Scene, size: Option<u32>) {
    cx.update_window(scene.1, |_, window, cx| {
        scene.2.update(cx, |ws, cx| {
            ws.config.sidebar_text_size = size;
            cx.notify();
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_title_is_as_big_as_the_file_says_and_the_row_keeps_its_height(cx: &mut TestAppContext) {
    let scene = open(cx, 3);
    let (medium, _, row) = first_tab(cx, &scene);
    say(cx, &scene, Some(15));
    let (big, _, big_row) = first_tab(cx, &scene);
    assert!(big > medium + 1.0, "15 points is wider than the system's 13: {big} against {medium}");
    say(cx, &scene, Some(11));
    let (small, _, small_row) = first_tab(cx, &scene);
    assert!(small < medium - 1.0, "11 points is narrower: {small} against {medium}");
    assert_eq!(big_row, row, "the row is as tall at 15 points as at 13");
    assert_eq!(small_row, row, "and at 11");
}

#[gpui_kit::test]
fn a_file_that_says_none_has_the_size_of_the_systems_sidebar(cx: &mut TestAppContext) {
    let scene = open(cx, 3);
    let (medium, ..) = first_tab(cx, &scene);
    let (small, large) = {
        let _small = pretend::says(SystemSize::Small);
        say(cx, &scene, None);
        let small = first_tab(cx, &scene).0;
        drop(_small);
        let _large = pretend::says(SystemSize::Large);
        say(cx, &scene, None);
        (small, first_tab(cx, &scene).0)
    };
    assert!(small < medium && medium < large, "a small system draws 12 points, a medium one 13 and a large one 14: {small} {medium} {large}");
    // A number in the file is the same on a small system as on a large one.
    let _small = pretend::says(SystemSize::Small);
    say(cx, &scene, Some(14));
    let (on_small, ..) = first_tab(cx, &scene);
    assert_eq!(on_small, large, "14 points are the same width whatever the system says");
}
