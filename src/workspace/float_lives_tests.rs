//! What lives with a float (`build81`, f4): zoom, a program that ended, a second window on the same server, and what `describe` says of it.
//! GPUI's test window; the wire, the server and the command line are tested where they live (`server_float_tests.rs`, `control.rs`).

use super::door_tests::quiet_workspace;
use super::float::model::float_rect;
use super::float::Corner;
use super::float_window_tests::{run, settle, with_a_float};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{FloatState, TabState};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::TestAppContext;

/// Whether the box that a script knows (`seen`: the room inside the hairline of the frame, as a name is a child of the element that carries
/// it) is the frame `want` less a hairline all round. The probe rounds the box to whole points, a point at the most on a side.
fn is_the_frame(seen: [f32; 4], want: Rect) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
    near(seen[0], want.x + 1.0) && near(seen[1], want.y + 1.0) && near(seen[2], want.w - 2.0) && near(seen[3], want.h - 2.0)
}

#[gpui_kit::test]
fn zoom_leaves_the_float_over_the_zoomed_pane_and_zooming_the_float_zooms_the_pane_it_floats_over(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.toggle_zoom(1, window, cx));
    let area = run(cx, handle, &view, |ws, window, _| ws.panes_area(window));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs[0].zoomed, Some(1), "pane 1 fills the tab");
        assert_eq!(ws.float.of(ws.tabs[0].id).len(), 1, "and the float is still one of the tab's");
    });
    // Mended to the new fact (rule 8, b5224): the float has the size of the tile it came out of, so the frame is read against the box for the size that it keeps.
    let kept = cx.update(|cx| view.read(cx).float.get(view.read(cx).tabs[0].id, 2).expect("pane 2 floats").size);
    let want = float_rect(area, Corner::BottomRight, kept);
    let seen = spots(cx, handle, "float-");
    assert!(is_the_frame(seen["float-2"], want), "{:?}, wanted {want:?}", seen["float-2"]);
    // A float is in no tree and has no room to fill: its zoom is the zoom of the pane it floats over, and the float stays over it.
    run(cx, handle, &view, |ws, window, cx| ws.toggle_zoom(2, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].zoomed, None, "a zoom is put back from the float too"));
    run(cx, handle, &view, |ws, window, cx| ws.toggle_zoom(2, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].zoomed, Some(3), "the float over pane 3 zooms pane 3"));
    assert!(spots(cx, handle, "float-").contains_key("float-2"), "and it is still drawn over the zoomed pane");
}

#[gpui_kit::test]
fn a_float_whose_program_ended_leaves_nothing_behind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.pane_exited(2, 0, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty(), "no float is left");
        assert!(!ws.panes.contains_key(&2), "the pane is gone");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
        assert_eq!(ws.tabs[0].focused, 3, "the keyboard went to the pane it floated over");
    });
}

#[gpui_kit::test]
fn describe_names_each_float_with_its_corner_and_its_pane_over_which_it_floats(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, _, _| {
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("floating").corner = Corner::TopLeft;
    });
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(said.contains("pane 2:") && said.contains("[floating top-left]"), "{said}");
    // Mended to the new fact: a float comes out at the size of its tile (`float_size_of_tile`), so the line gives that size and not `default size`.
    assert!(said.contains("floats: tab 0: 1 of 3\n  float pane 2 at top-left over pane 3, size "), "{said}");
    // No float, no line: what a script reads of a window without one is what it was. (The same window, with the float back in the split: a
    // second `open` would wait for the window lock that this test holds.)
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.return_to_split(2, window, cx), "the float goes back");
    });
    let said = cx.update(|cx| view.read(cx).describe(cx));
    assert!(!said.contains("floating") && !said.contains("floats:"), "{said}");
}

#[gpui_kit::test]
fn a_second_window_on_the_same_server_draws_the_same_floats(cx: &mut TestAppContext) {
    // The layout that the first window saved says pane 2 floats in the top-left; the server still runs the three panes (`same_server`), so the
    // second window attaches to them and puts the float where it was.
    let live: Vec<PaneInfo> = [1, 2, 3].iter().map(|id| PaneInfo { pid: id + 100, cwd: Some("/tmp".to_string()), ..pane_info_for_test(*id) }).collect();
    let session = Session::from_panes_for_test(42, live);
    let tiled = Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(1)), second: Box::new(Node::Leaf(3)) };
    let state = State {
        server_id: 42,
        tabs: vec![TabState {
            root: tiled.to_state(&|_| None),
            focused: 2,
            name: None,
            kept_with: None,
            pinned: false,
            marks: Default::default(),
            zoomed: None,
            managers: Vec::new(),
            agents: Default::default(),
            floats: vec![FloatState { pane: 2, cwd: Some("/tmp".to_string()), corner: "top-left".to_string(), size: Some((0.4, 0.3)), owner: Some(3), home: None, minimized: false }],
            panel: None,
        }],
        active: 0,
        ..State::default()
    };
    let (_guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.session = session;
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.persist = false;
        ws.session.unregister(1);
        ws.session.unregister(2);
        ws.session.unregister(3);
        ws
    });
    settle(cx, handle);
    let area = run(cx, handle, &view, |ws, window, _| ws.panes_area(window));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 1, "no pane was given a tab of its own");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
        let floats = ws.float.of(ws.tabs[0].id);
        assert_eq!(floats.len(), 1);
        assert_eq!((floats[0].pane, floats[0].corner), (2, Corner::TopLeft));
        assert_eq!(ws.tabs[0].focused, 2, "the keyboard is where the first window left it");
    });
    let want = float_rect(area, Corner::TopLeft, Some(super::float::model::Size { w: 0.4, h: 0.3 }));
    let seen = spots(cx, handle, "float-")["float-2"];
    assert!(is_the_frame(seen, want), "drawn at {seen:?}, wanted {want:?}");
}

#[gpui_kit::test]
fn the_server_is_told_which_panes_float_and_what_changed_and_is_not_asked_about_a_pane_that_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    cx.update(|cx| assert_eq!(view.read(cx).float.told().iter().copied().collect::<Vec<_>>(), vec![2], "it was told that pane 2 floats"));
    run(cx, handle, &view, |ws, window, cx| assert!(ws.return_to_split(2, window, cx)));
    cx.update(|cx| assert!(view.read(cx).float.told().is_empty(), "and that it does not any more"));
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(1, window, cx)));
    cx.update(|cx| assert_eq!(view.read(cx).float.told().iter().copied().collect::<Vec<_>>(), vec![1, 2]));
    run(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(2, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).float.told().iter().copied().collect::<Vec<_>>(), vec![1], "a closed pane is no float, and the server is not asked"));
}
