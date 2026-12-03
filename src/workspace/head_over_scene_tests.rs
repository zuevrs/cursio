//! The head of a pane is painted over the scene that lies behind its Thread (his b4679, «фоны закрывают кнопки внутри таба»). A scene is laid over the whole card the Thread stands in, the band of the head
//! included (`Plan::on_card`, `scene_paint`), and the head used to be the first thing the card painted, so the pictures of a scene lay over its buttons while the pointer still found them: the tip stood where no
//! button was drawn. The tests read the ORDER the window paints in (`probe::painted_over`), which is what the fault was, and not a colour: the scene notes itself as `chat-backdrop` when it has painted, and a
//! part of the head is painted after it. A float's head is the same case.

use super::float_window_tests::run;
use super::plus_door_tests::two_tabs;
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::chat_ui::backdrops::{self, MARK};
use crate::config::{NewTabOpens, TabsLayout, ThreadBackground};
use crate::testkit::scene_plugin::{self, Fixture, PALE, PLUGIN};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The scene that stands behind the Threads of a test (a plugin of the test's own, with its pictures drawn by the test), and the field of glyphs put back when the guard goes, whether the test ended or
/// failed (the setting is the thread's, and the next test's).
struct Scene {
    _plugin: Fixture,
}

impl Scene {
    fn new() -> Scene {
        let plugin = scene_plugin::install("head-over-scene");
        backdrops::set_scenes(vec![plugin.scene(PALE)]);
        crate::chat_ui::set_thread_background(ThreadBackground::Scene(crate::plugin_scenes::key_of(PLUGIN, PALE)));
        Scene { _plugin: plugin }
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
        crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    }
}

/// One frame of the window with the count of the paint order started before it, so that what `probe` knows is the order of this frame alone. The pictures of a scene are read in tasks of their own, so
/// the executor is run between the frames until every one is in.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    cx.update_window(handle, |_, window, cx| {
        crate::probe::start_counting_places();
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_parts_of_a_head_in_its_card_are_painted_after_the_scene_that_lies_behind_its_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Thread);
    let _scene = Scene::new();
    let pane = run(cx, handle, &workspace, |ws, window, cx| ws.open_thread_tab_in(None, false, window, cx)).expect("a Thread opened");
    frame(cx, handle);
    assert!(crate::probe::drawn_of(MARK).is_some(), "the scene is drawn behind the Thread of an empty tab; what is drawn:\n{}", crate::probe::all());
    for name in [format!("pane-move-{pane}"), format!("pane-close-{pane}"), format!("pane-head-tile-{pane}")] {
        assert_eq!(crate::probe::painted_over(&name, MARK), Some(true), "{name} is painted after the scene, so it lies over it and not under it");
    }
}

#[gpui_kit::test]
fn the_parts_of_a_floats_head_are_painted_after_the_scene_that_lies_behind_its_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Thread);
    let _scene = Scene::new();
    // A Thread, a second pane beside it (a float needs one that stays in the split), and the Thread popped out into a corner.
    let thread = run(cx, handle, &workspace, |ws, window, cx| ws.open_thread_tab_in(None, false, window, cx)).expect("a Thread opened");
    super::split_motion_window_tests::split(cx, handle, &workspace, Axis::Columns);
    run(cx, handle, &workspace, |ws, window, cx| assert!(ws.pop_out(thread, window, cx), "the Thread pops out"));
    frame(cx, handle);
    assert!(crate::probe::drawn_of(MARK).is_some(), "the scene is drawn behind the float's Thread; what is drawn:\n{}", crate::probe::all());
    for name in [format!("float-minimize-{thread}"), format!("float-return-{thread}"), format!("float-close-{thread}")] {
        assert_eq!(crate::probe::painted_over(&name, MARK), Some(true), "{name} is painted after the scene");
    }
}
