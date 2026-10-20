//! The Sessions section under the tabs (vertical tabs, build4_left_sidebar, group 4): the same field with the funnel and the same flat list
//! as the panel at the left, under a head of the section's own, and no search glyph in that head: the field is the one place to look.

use super::session_archive_tests::{past, settle, ROOT};
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A window of vertical tabs whose section of the sessions lists `list`, with `width` points for the column.
fn section(cx: &mut TestAppContext, width: f32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for pane in 1..=3u32 {
            tab_of(&mut ws, &[pane], &format!("shell {pane}"), window, cx);
        }
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.sidebar.width = Some(width);
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.sessions.open = true;
        ws.files.card.set_test_earlier(root, list);
        ws
    });
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(800.0)))).expect("the window is open");
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_section_has_a_head_with_no_search_glyph_and_under_it_the_one_field_with_the_funnel_and_a_flat_list(cx: &mut TestAppContext) {
    for width in [200.0, 240.0, 380.0] {
        let list = vec![past("side-1", "Fix the loader", 30), past("side-2", "Write the changelog", 60 * 30), past("side-3", "Tune the build", 60 * 24 * 9)];
        let (_guard, handle, _view) = section(cx, width, list);
        settle(cx, handle);
        let boxes = spots(cx, handle, "s");
        let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn (column {width}); drawn: {:?}", boxes.keys()));
        // The head of the section: the arrow, the project, the plus; the glyph that opened a row under it is not there.
        assert!(!boxes.contains_key("side-sessions-search"), "the head has no search glyph (column {width}): the field is the one place to look");
        let [head, fold, plus] = ["side-sessions-head", "side-sessions-fold", "session-new"].map(at);
        assert!(fold[0] < plus[0], "the arrow is at the start of the head and the plus at its end: {fold:?} {plus:?}");
        // Under it, always drawn, the field with the funnel at its end, as in the panel at the left.
        let [field, funnel] = ["session-filter", "sessions-filter"].map(at);
        assert!(field[1] >= head[1] + head[3] - 0.5, "the field is under the head of the section (column {width}): {field:?} {head:?}");
        let middle = |one: [f32; 4]| one[1] + one[3] / 2.0;
        assert!((middle(field) - middle(funnel)).abs() < 0.5, "the field and the funnel are one row (column {width}): {field:?} {funnel:?}");
        assert!(funnel[0] >= field[0] + field[2] - 0.5, "the funnel is at the end of the field (column {width}): {field:?} {funnel:?}");
        // A flat list: no word over any part of it, and no row at work (the tabs over it are those), the sessions one under the other.
        let words: Vec<&String> = boxes.keys().filter(|name| name.starts_with("sessions-heading-") || name.starts_with("session-running-")).collect();
        assert!(words.is_empty(), "no word over the rows and no row at work in the section (column {width}): {words:?}");
        let rows: Vec<[f32; 4]> = (0..3).map(|n| at(&format!("session-earlier-{n}"))).collect();
        assert!(rows[0][1] >= field[1] + field[3], "the first session is under the field (column {width}): {:?} {field:?}", rows[0]);
        for pair in rows.windows(2) {
            assert!((pair[1][1] - pair[0][1] - calm::session_row_height()).abs() < 0.5, "the sessions stand one row apart (column {width}): {pair:?}");
        }
    }
}

#[gpui_kit::test]
fn esc_in_the_field_under_the_tabs_gives_the_keyboard_to_the_pane_and_keeps_the_words(cx: &mut TestAppContext) {
    let list = vec![past("esc-1", "Fix the loader", 30), past("esc-2", "Write the changelog", 90)];
    let (_guard, handle, view) = section(cx, 240.0, list);
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the section has its filter");
        field.update(cx, |field, cx| field.preset("loader", window, cx));
        view.update(cx, |ws, cx| ws.session_filter_focus(window, cx));
    })
    .expect("the window is open");
    let in_the_field = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.read(cx).files.card.filter_field().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
    };
    assert!(in_the_field(cx), "the keyboard is in the field");
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    assert!(!in_the_field(cx), "Esc took the keyboard out of the field");
    assert_eq!(cx.update(|cx| view.read(cx).session_query(cx)), "loader", "and left the words, which narrow the list still");
    assert_eq!(spots(cx, handle, "session-earlier-").len(), 1, "one session has the word");
}
