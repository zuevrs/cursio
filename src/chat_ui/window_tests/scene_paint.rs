//! A plugin's scene in a window (`chat_ui::scene_paint`, b2699): that its layers are painted from the pictures of the plugin's own folder, through the picture cache, under the room and taking no room;
//! that nothing is painted until every layer is read; that the pointer pulls the layers on a spring by their depth and the spring asks for frames at thirty a second at the most and for none once it is
//! at rest; that a window that asked for less motion has the still picture (and a scene that says `off` has none); that the first message does not dissolve it (the veil over it rises); and that a pane under 300 points has none. The
//! fixture is a plugin written into a folder of the test's own (`testkit::scene_plugin`), data only, with its pictures drawn by the test. No agent runs: the Thread is told by hand, and the picture lives
//! by the executor's clock, which a test steps by hand.

use super::glyph_field::{STEP, asked_for_frames, asleep, box_of, field_asks, first_message, key_to_the_field, on, painted as field_painted, pass, without_motion};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::backdrops::{self, MARK};
use crate::chat_ui::glyph_field::paint::{MARK as FIELD_MARK, MIN_WIDTH};
use crate::chat_ui::glyph_field::rhythm::FOLLOWED;
use crate::chat_ui::scene_paint::{LAST, Painted, pull};
use crate::config::ThreadBackground;
use crate::plugin_scenes::{Effect, Follow, Offer, ReducedMotion, SceneData, Step};
use crate::testkit::scene_plugin::{self, Fixture, NIGHT, PALE, PLUGIN};
use crate::widgets;
use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

/// The scene behind a Thread that has forty rows in it: its clock runs there as in the empty Thread (A1212). It uses the helpers of this file, so it is one of its modules.
#[path = "scene_conversation_motion.rs"]
mod conversation_motion;

/// The scenes given to the list for the length of a test, and none when the guard goes: a thread that a test leaves a registry on is the next test's.
struct Listed;

impl Listed {
    fn new(scenes: Vec<Arc<SceneData>>) -> Listed {
        backdrops::set_scenes(scenes);
        Listed
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
    }
}

/// A background set for this thread, and the field of glyphs put back when the guard goes, whether the test ended or failed. It is taken after the window is made.
struct Chosen;

impl Chosen {
    fn new(setting: impl std::borrow::Borrow<ThreadBackground>) -> Chosen {
        crate::chat_ui::set_thread_background(setting);
        Chosen
    }
}

impl Drop for Chosen {
    fn drop(&mut self) {
        crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
    }
}

/// The setting that picks a scene of the fixture.
fn scene_setting(id: &str) -> ThreadBackground {
    ThreadBackground::Scene(crate::plugin_scenes::key_of(PLUGIN, id))
}

/// What the layer of the scene painted in the last frame: none where it painted nothing.
fn shown() -> Option<Painted> {
    LAST.with(|last| last.borrow().clone())
}

/// One more frame of the window, asked for by hand, and what the layer painted.
fn frame(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> Option<Painted> {
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    shown()
}

/// The window at `width` by `height`, drawn, its pictures read (the executor is run between the frames: a layer is read in a task of its own) and drawn again, and what the layer painted in the last frame.
fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Option<Painted> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        frame(view, window, cx);
    })
    .unwrap();
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| frame(view, window, cx)).unwrap();
    }
    shown()
}

/// A frame drawn now, with the executor run first, and what the layer painted in it.
fn drawn_now(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Option<Painted> {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| frame(view, window, cx)).unwrap()
}

/// The pointer moved to `x`, `y` points from the corner of the room.
fn move_pointer(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let (left, top) = box_of(MARK).map_or((0.0, 0.0), |(left, top, ..)| (left, top));
    let k = crate::scale::factor();
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(left + x * k), px(top + y * k)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

/// How many frames the pointer has asked for, on this thread.
fn followed() -> u32 {
    FOLLOWED.with(Cell::get)
}

/// What the layer painted in each frame that the Thread asked for while `span` went by in steps of `STEP` (no other frame is drawn: a window that is not told to draw draws none), with the time of it.
fn live_for(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, span: Duration) -> Vec<(Duration, Painted)> {
    let (asked, _watching) = asked_for_frames(cx, view);
    let (mut at, mut frames) = (Duration::ZERO, Vec::new());
    while at < span {
        let before = asked.get();
        pass(cx, STEP);
        at += STEP;
        if asked.get() != before {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
            if let Some(painted) = shown() {
                frames.push((at, painted));
            }
        }
    }
    frames
}

/// A scene of the fixture changed, as the plugin's own file and the person's settings would have it.
fn changed(fixture: &Fixture, id: &str, change: impl FnOnce(&mut SceneData)) -> Arc<SceneData> {
    let mut scene = (*fixture.scene(id)).clone();
    change(&mut scene);
    Arc::new(scene)
}

/// Where each layer of a picture lay, in the order of the scene.
fn rects(painted: &Painted) -> Vec<crate::layout::Rect> {
    painted.placed.iter().map(|(_, at)| *at).collect()
}

/// Whether two pulls are the same but for the last bits of a number.
fn near_to(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4
}

fn covers(outer: crate::layout::Rect, inner: crate::layout::Rect) -> bool {
    outer.x <= inner.x + 0.01 && outer.y <= inner.y + 0.01 && outer.right() >= inner.right() - 0.01 && outer.bottom() >= inner.bottom() - 0.01
}

#[gpui_kit::test]
fn a_scene_of_a_plugin_is_painted_in_layers_from_its_own_folder_under_the_room_and_takes_no_room(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-layers");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    const NAMES: [&str; 4] = ["chat-field", "chat-state-room", "chat-new-folder", "chat-new-agent"];
    let boxes = || NAMES.iter().map(|name| (*name, box_of(name))).collect::<Vec<_>>();
    let k = crate::scale::factor();
    let plain = {
        let _chosen = Chosen::new(ThreadBackground::Off);
        let drawn = drawn_at(cx, handle, &view, 1440.0, 900.0);
        assert!(drawn.is_none() && box_of(MARK).is_none() && field_painted().is_none(), "plain: nothing is drawn");
        boxes()
    };
    assert!(plain.iter().any(|(_, found)| found.is_some()), "the room was drawn: {plain:?}");
    let _chosen = Chosen::new(scene_setting(PALE));
    let painted = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("a wide pane has the scene once its pictures are read");
    assert_eq!(painted.key, "scene-fixture/pale-morning");
    let files: Vec<_> = painted.placed.iter().map(|(file, _)| file.clone()).collect();
    assert_eq!(files, ["pictures/pale-sky.png", "pictures/pale-hills.png", "pictures/pale-field.png"].map(|file| fixture.file(file)), "the layers of the plugin's folder, from the back to the front");
    assert_eq!(files, fixture.scene(PALE).layers.iter().map(|layer| layer.file.clone()).collect::<Vec<_>>(), "the very files that the plugin's scene names");
    for (file, at) in &painted.placed {
        assert!(covers(*at, painted.card), "{}: its picture {at:?} covers the card {:?}", file.display(), painted.card);
    }
    let rest = rects(&painted);
    assert!(rest[2].w > rest[1].w && rest[1].w > rest[0].w, "a layer that lies deeper reaches further past the card, to be able to travel: {rest:?}");
    assert_eq!(painted.card.w, 1440.0, "the card is the pane's");
    assert!(painted.share > 0.0 && painted.share <= 1.0, "some of it shows: {}", painted.share);
    let (_, _, w, h) = box_of(MARK).expect("it is known by its name while it is drawn");
    assert!((w - 1440.0 * k).abs() < 0.01 && (h - 900.0 * k).abs() < 0.01, "its box is the pane's: {w} by {h}");
    assert!(field_painted().is_none() && box_of(FIELD_MARK).is_none(), "the field of letters is not drawn under it");
    assert_eq!(boxes(), plain, "the room stands where it stood, scene or none");
    assert!(cx.update(|cx| cx.has_global::<crate::picture_cache::Pictures>()), "the layers were read through the bounded cache of pictures");
    let files = painted.placed.iter().map(|(file, _)| file.clone()).collect::<Vec<_>>();
    let kept = cx.update(|cx| files.iter().filter(|file| cx.has_asset::<gpui_kit::ImgResourceLoader>(&gpui_kit::Resource::from((*file).clone()))).count());
    assert_eq!(kept, 0, "and none is in the table that GPUI keeps for good");
}

#[gpui_kit::test]
fn nothing_is_painted_until_every_layer_is_read_and_a_layer_that_cannot_be_read_is_left_out(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-reading");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let _chosen = Chosen::new(scene_setting(PALE));
    // The first frame asks for the pictures: none is read yet, and the scene is not drawn with some of its layers.
    let first = cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1440.0), px(900.0)));
        window.bounds_changed(cx);
        frame(&view, window, cx)
    });
    assert!(first.unwrap().is_none() && box_of(MARK).is_none(), "no layer is painted while the pictures are being read");
    cx.run_until_parked();
    let read = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("when they are read, the scene is painted whole");
    assert_eq!(read.placed.len(), 3, "all three layers");
    // A picture that cannot be decoded is left out and the others are drawn.
    let broken = scene_plugin::install("scene-paint-broken");
    std::fs::write(broken.file("pictures/pale-hills.png"), b"\x89PNG\r\n\x1a\nthis is not a picture").unwrap();
    backdrops::set_scenes(broken.scenes.clone());
    let drawn = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the others are drawn");
    let names: Vec<_> = drawn.placed.iter().map(|(file, _)| file.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["pale-sky.png", "pale-field.png"], "the layer that cannot be read is out, the others stay in their order");
}

#[gpui_kit::test]
fn the_pointer_pulls_the_layers_on_a_spring_by_their_depth_and_they_settle_where_it_pulls(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-spring");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    let first = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is painted");
    assert_eq!(first.fade, 0.0, "it comes in over 0.4 s from nothing, once its pictures are all read");
    // Two seconds on: it has arrived whole, the person is at the window, and the pointer has not been over the pane.
    pass(cx, Duration::from_secs(2));
    let rest = drawn_now(cx, handle, &view).expect("it is painted");
    assert_eq!((rest.fade, rest.pointer, rest.spring, rest.still), (1.0, None, [0.0; 2], false), "arrived, no pointer, the layers at rest");
    assert!(rest.awake > 0.9, "the person is at the window: {}", rest.awake);
    assert_eq!(rest.wait, None, "a scene whose layers have no table of motion asks the window for no frame of its own");
    let at_rest = rects(&rest);
    // The pointer comes over the lower right of the room.
    let target = pull(Some((1340.0, 800.0)), (1440.0, 900.0), 1.0);
    let before = followed();
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 1340.0, 800.0)).unwrap();
    assert_eq!(followed() - before, 1, "the first move over the pane asks for a frame");
    let near = drawn_now(cx, handle, &view).expect("it is painted");
    let (x, y) = near.pointer.expect("the frame knows where the pointer is");
    assert!((x - 1340.0).abs() < 0.01 && (y - 800.0).abs() < 0.01, "at the place that it moved to: {x} {y}");
    assert!(near_to(near.pull, target), "and where it pulls: {:?} against {target:?}", near.pull);
    // The spring takes some time: after a tenth of a second the layers are on their way, each by its depth.
    pass(cx, Duration::from_millis(100));
    let on_the_way = drawn_now(cx, handle, &view).expect("it is painted");
    assert!(on_the_way.spring[0] > 0.1 && on_the_way.spring[0] < target[0], "the spring is on its way: {:?} towards {target:?}", on_the_way.spring);
    let moved = rects(&on_the_way);
    assert_eq!(moved[0], at_rest[0], "the layer of depth 0 has not moved");
    for (depth, layer) in [(1.0f32, 1usize), (3.0, 2)] {
        let (dx, dy) = (moved[layer].x - at_rest[layer].x, moved[layer].y - at_rest[layer].y);
        assert!((dx - 14.0 * depth * on_the_way.spring[0]).abs() < 0.01 && (dy - 9.0 * depth * on_the_way.spring[1]).abs() < 0.01, "layer {layer} ({depth} steps deep): {dx:.2} across and {dy:.2} down at {:?}", on_the_way.spring);
    }
    let (shallow, deep) = (moved[1].x - at_rest[1].x, moved[2].x - at_rest[2].x);
    assert!((deep / shallow - 3.0).abs() < 0.01, "three steps deep travels three times as far as one: {deep:.2} against {shallow:.2}");
    // It comes to rest at the pull and stays: the frames that were asked for show it getting there, with no more than a hair of an overshoot.
    let frames = live_for(cx, handle, &view, Duration::from_millis(1500));
    assert!(!frames.is_empty(), "the frames were asked for while the spring was on its way");
    let last = frames.last().map(|(_, painted)| painted.clone()).expect("a last frame");
    assert!(near_to(last.pull, target) && last.spring == last.pull, "after a second and a half the spring is exactly where the pointer pulls it: {:?} for {:?}", last.spring, last.pull);
    let beyond = frames.iter().map(|(_, painted)| painted.spring[0] - target[0]).fold(f32::MIN, f32::max);
    assert!(beyond < 0.03, "it settles with the hair of an overshoot and not a swing: {beyond:.4}");
    let arrived = rects(&last);
    for (depth, layer) in [(1.0f32, 1usize), (3.0, 2)] {
        assert!((arrived[layer].x - at_rest[layer].x - 14.0 * depth * target[0]).abs() < 0.01 && (arrived[layer].y - at_rest[layer].y - 9.0 * depth * target[1]).abs() < 0.01, "layer {layer} lies where the pull puts it");
    }
    assert!(covers(arrived[2], last.card), "and still covers the card");
    // The pointer leaves the pane: one frame at once, with nothing pulling, and the layers go home.
    let before = followed();
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, -40.0, -40.0)).unwrap();
    assert_eq!(followed() - before, 1, "going out of the pane asks for a frame");
    let gone = drawn_now(cx, handle, &view).expect("it is painted");
    assert_eq!((gone.pointer, gone.pull), (None, [0.0; 2]), "no pointer is over the pane, nothing pulls");
    let home = live_for(cx, handle, &view, Duration::from_millis(1500));
    assert_eq!(home.last().expect("frames while it went home").1.spring, [0.0; 2], "and the layers are home");
    assert_eq!(rects(&home.last().unwrap().1), at_rest, "where they lay at the beginning");
}

#[gpui_kit::test]
fn the_spring_asks_for_frames_thirty_times_a_second_at_the_most_and_once_in_an_instant(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // A Thread that has a message has no field (the setting is the letters), so the frames that are asked for here are the spring's alone.
    let (_guard, _handle, _terminal, view) = slash_window(cx, first_message());
    let heard = cx.update(|cx| view.read(cx).glyphs.heard());
    let weak = view.downgrade();
    let before = field_asks();
    cx.update(|cx| (0..20).for_each(|_| heard.settle(&weak, cx)));
    pass(cx, Duration::from_millis(20));
    assert_eq!(field_asks(), before, "twenty calls in one instant ask for nothing before a thirtieth of a second has gone by");
    pass(cx, Duration::from_millis(20));
    assert_eq!(field_asks() - before, 1, "and for one frame after it");
    // Asked again at every step of 2 ms for a second: a frame about every 34 ms, not one for each call.
    let before = field_asks();
    for _ in 0..500 {
        cx.update(|cx| heard.settle(&weak, cx));
        pass(cx, Duration::from_millis(2));
    }
    let asked = field_asks() - before;
    assert!((28..=31).contains(&asked), "{asked} frames in a second, thirty at the most");
}

#[gpui_kit::test]
fn after_twenty_seconds_without_input_the_layers_go_home_and_no_frame_is_asked_for_after_they_are(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-rest");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is painted");
    pass(cx, Duration::from_secs(2));
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 1340.0, 800.0)).unwrap();
    let settled = live_for(cx, handle, &view, Duration::from_secs(2));
    let target = pull(Some((1340.0, 800.0)), (1440.0, 900.0), 1.0);
    let at = settled.last().expect("frames").1.clone();
    assert!(near_to(at.pull, target) && at.spring == at.pull, "the layers are where the pointer pulls them: {:?} for {target:?}", at.spring);
    // The person goes away from the window: the light falls after twenty seconds, and the layers go home with it.
    let resting = live_for(cx, handle, &view, Duration::from_secs(30));
    let last = resting.last().expect("frames while the light fell").1.clone();
    assert_eq!((last.spring, last.pull), ([0.0; 2], [0.0; 2]), "the layers are home at the rest: {:?}", last.spring);
    // And once they are, nothing asks for a frame any more.
    let (asked, _watching) = asked_for_frames(cx, &view);
    let (mut at, before) = (Duration::ZERO, field_asks());
    while at < Duration::from_secs(20) {
        pass(cx, STEP);
        at += STEP;
    }
    assert_eq!((field_asks(), asked.get()), (before, 0), "a scene at rest asks for no frame");
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_a_scene_is_the_still_picture_with_no_depth_and_no_timer_and_one_that_says_off_is_not_drawn(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-still");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(PALE));
    let still_rects = std::cell::RefCell::new(Vec::new());
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let drawn = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("no motion draws the still picture");
        assert_eq!((drawn.still, drawn.fade, drawn.spring, drawn.pointer), (true, 1.0, [0.0; 2], None), "whole at once, with no pointer and every layer at rest");
        assert!(drawn.placed.len() == 3 && drawn.placed.iter().all(|(_, at)| covers(*at, drawn.card)), "all the layers, each covering the card");
        *still_rects.borrow_mut() = rects(&drawn);
        assert!(!on(cx, &view) && !asleep(cx, &view), "and no task is made");
        let (asked, _watching) = asked_for_frames(cx, &view);
        let before = field_asks();
        let mut at = Duration::ZERO;
        while at < Duration::from_secs(60) {
            pass(cx, STEP);
            at += STEP;
        }
        assert_eq!((field_asks(), asked.get()), (before, 0), "a minute goes by and nothing asks for a frame");
        // A pointer that goes over the room changes nothing in it.
        let moves = followed();
        cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 1340.0, 800.0)).unwrap();
        let again = drawn_now(cx, handle, &view).expect("still drawn");
        assert_eq!(followed(), moves, "the pointer asks for nothing");
        assert_eq!((rects(&again), again.pointer), (still_rects.borrow().clone(), None), "the still picture is the same in every frame, pointer or none");
    });
    // The scene that says `off` for a window that asked for less motion has none there: the plain ground.
    let without = changed(&fixture, PALE, |scene| scene.reduced_motion = ReducedMotion::Off);
    backdrops::set_scenes(vec![without]);
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        assert!(drawn_at(cx, handle, &view, 1440.0, 900.0).is_none() && box_of(MARK).is_none(), "a scene that says off is not drawn");
        assert!(field_painted().is_none() && !on(cx, &view) && !asleep(cx, &view), "and the field of letters is not drawn in its place");
    });
    // With motion back (and the scene as the plugin gave it) the same window has it, it moves, and at rest it lies where the still picture lies.
    backdrops::set_scenes(fixture.scenes.clone());
    let moving = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("with motion on it is drawn");
    assert!(!moving.still && asleep(cx, &view), "with motion on again it moves");
    assert_eq!(rects(&moving), *still_rects.borrow(), "and its layers at rest lie where the still picture's lie");
}

// A1145: the first message used to dissolve a scene in 400 ms and keep it gone, so a scene was seen on the start screen only. The test that said so is this one, mended to the new fact: the scene stays
// and the conversation stands over it under a stronger veil (`backdrops::Calm`, `CONVERSATION_SHARE`), reached over half a second from the frame that sees the message.
#[gpui_kit::test]
fn the_first_message_does_not_dissolve_a_scene_the_veil_rises_over_half_a_second_and_the_scene_stays(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-stays");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(NIGHT));
    key_to_the_field(cx, handle, &view);
    assert!(drawn_at(cx, handle, &view, 1440.0, 900.0).is_some(), "it is there before the message");
    pass(cx, Duration::from_secs(1));
    let arrived = drawn_now(cx, handle, &view).expect("it is painted");
    assert_eq!((arrived.fade, arrived.calm), (1.0, 0.0), "after a second it has arrived whole, at the empty room's strength");
    // The veil lies under the words only (b4633): the margins beside the reading column show the scene whole whatever the words bear, and the column shows what they bear of it.
    assert_eq!(arrived.margin, 1.0, "the margins show the scene as it was drawn");
    assert!((arrived.under - arrived.share).abs() < 1e-4, "{} under the words, where they bear {}", arrived.under, arrived.share);
    // The frame that the message comes in still has it, whole and at that strength: the ramp of the veil begins at this frame.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        let first = shown().expect("still there in the frame that the message comes in");
        assert_eq!((first.fade, first.calm), (1.0, 0.0), "whole, and not yet calmer");
        assert!(box_of(MARK).is_some(), "and known by its name");
    })
    .unwrap();
    // Half way the veil is about half of what it will be, and the scene is whole.
    pass(cx, Duration::from_millis((backdrops::CALM_SECONDS * 500.0) as u64));
    let half = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("still drawn at 250 ms");
    assert!(half.calm > 0.3 && half.calm < 0.7, "{} at 250 ms of a calm that began at 0", half.calm);
    assert_eq!(half.fade, 1.0, "and the scene is not dissolving");
    // Calmed when the half second is over, and it is the same scene in the same place: the words bear what they bore (`share` is what the look allows), and the veil is what changed.
    pass(cx, Duration::from_millis((backdrops::CALM_SECONDS * 500.0) as u64 + 60));
    let calm = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("still drawn after the half second");
    assert_eq!((calm.calm, calm.fade, calm.share), (1.0, 1.0, arrived.share), "calmed, whole, and measured as it was");
    // The conversation's calm is a veil under the words, and the margins, where no word stands, keep the scene whole.
    assert_eq!(calm.margin, 1.0, "the margins are not calmed");
    // (The session's own lift may add a little to what the calm leaves, never more than the words bear.)
    assert!(calm.under >= calm.share * backdrops::CONVERSATION_SHARE - 1e-4 && calm.under <= calm.share + 1e-4 && calm.under < calm.margin, "{} under the words of a conversation, where they bear {}", calm.under, calm.share);
    assert_eq!(calm.key, arrived.key, "the same scene");
    assert!(box_of(MARK).is_some() && field_painted().is_none(), "known by its name, and no letters in its place");
    // It rests as it does in the empty room: after twenty seconds without input nothing asks for a frame of it, and it is drawn still.
    pass(cx, Duration::from_secs(25));
    let (mut at, before) = (Duration::ZERO, field_asks());
    while at < Duration::from_secs(30) {
        pass(cx, STEP);
        at += STEP;
    }
    assert_eq!(field_asks(), before, "a scene behind a conversation asks for no frame once it is at rest");
    cx.update_window(handle, |_, window, cx| assert!(frame(&view, window, cx).is_some_and(|painted| painted.calm == 1.0), "and it is drawn still")).unwrap();
}

#[gpui_kit::test]
fn a_thread_that_has_messages_has_the_scene_at_the_conversations_strength_from_its_first_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-talking");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, first_message());
    let _chosen = Chosen::new(scene_setting(NIGHT));
    key_to_the_field(cx, handle, &view);
    let drawn = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("a Thread with a message has the scene");
    assert_eq!(drawn.calm, 1.0, "at the conversation's strength from its first frame, with no ramp from the empty room's");
    assert!(box_of(MARK).is_some() && field_painted().is_none(), "known by its name, and no letters under it");
}

#[gpui_kit::test]
fn a_pane_under_three_hundred_points_has_no_scene_and_a_pane_that_has_not_the_keyboard_does_not_follow(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-narrow");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    assert!(drawn_at(cx, handle, &view, MIN_WIDTH, 700.0).is_some() && box_of(MARK).is_some(), "300 points is the narrowest pane that has it");
    assert!(drawn_at(cx, handle, &view, MIN_WIDTH - 1.0, 700.0).is_none() && box_of(MARK).is_none(), "299 has none, and its name goes with it");
    assert!(drawn_at(cx, handle, &view, 1024.0, 700.0).is_some(), "it is back when the pane is wide again");
    // A pane that has not the keyboard stands still and is not asked to draw for a pointer.
    let elsewhere = cx.update(|cx| cx.focus_handle());
    cx.update_window(handle, |_, window, cx| window.focus(&elsewhere, cx)).unwrap();
    cx.run_until_parked();
    pass(cx, Duration::from_secs(2));
    let (moves, asked) = (followed(), field_asks());
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 900.0, 600.0)).unwrap();
    assert_eq!((followed(), field_asks()), (moves, asked), "a pane that stands still is not asked to draw for a pointer");
    let still = drawn_now(cx, handle, &view).expect("it is painted");
    assert_eq!((still.pointer, still.spring), (None, [0.0; 2]), "and its layers do not know where the pointer is");
}

#[gpui_kit::test]
fn a_scene_that_cannot_travel_asks_the_pointer_for_nothing_and_a_change_of_the_setting_or_the_look_is_met_at_the_next_frame(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-change");
    let turned_off = changed(&fixture, PALE, |scene| scene.follow = Follow::Off);
    let _listed = Listed::new(vec![turned_off, fixture.scene(NIGHT)]);
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    key_to_the_field(cx, handle, &view);
    let chosen = Chosen::new(scene_setting(PALE));
    drawn_at(cx, handle, &view, 1440.0, 900.0).expect("a scene whose layers are turned off still has its picture");
    pass(cx, Duration::from_secs(2));
    let moves = followed();
    cx.update_window(handle, |_, window, cx| move_pointer(window, cx, 1340.0, 800.0)).unwrap();
    assert_eq!(followed(), moves, "the pointer asks for no frame for a scene whose layers cannot move");
    let flat = drawn_now(cx, handle, &view).expect("it is painted");
    assert!(flat.placed.iter().all(|(_, at)| *at == flat.placed[0].1), "turned off, every layer lies as the first does: {:?}", rects(&flat));
    // The other scene, then none, then the first again: each is met at the next frame, and the pictures that were read are drawn at once.
    drop(chosen);
    let _chosen = Chosen::new(scene_setting(NIGHT));
    let night = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the other scene");
    assert_eq!((night.key.as_str(), night.placed.len()), ("scene-fixture/night-pines", 2));
    // The look changes: the same pictures are measured in the colours of the new look, and the words are held to those.
    let dark_share = night.share;
    view.update(cx, |view, cx| {
        view.theme = Theme::new(Appearance::Light);
        cx.notify();
    });
    let light = drawn_now(cx, handle, &view).expect("it is painted in the light look");
    assert!(light.share < dark_share, "a dark scene is borne less by the light look than by the dark one: {} against {dark_share}", light.share);
    view.update(cx, |view, cx| {
        view.theme = Theme::new(Appearance::Dark);
        cx.notify();
    });
    assert_eq!(drawn_now(cx, handle, &view).expect("painted again").share, dark_share, "and the dark look measures what it did");
    drop(_chosen);
    let _chosen = Chosen::new(ThreadBackground::Off);
    cx.update_window(handle, |_, window, cx| {
        assert!(frame(&view, window, cx).is_none() && box_of(MARK).is_none(), "none: the layer is gone with its name");
    })
    .unwrap();
}

// The effect a scene wears is ONE picture over its layers, made for the card's own area; the window that asked for less motion wears the same effect, still, and a scene that wears none makes none.
#[gpui_kit::test]
fn a_scene_that_wears_an_effect_has_one_picture_of_it_over_its_layers_moving_or_still_and_a_scene_that_wears_none_has_none(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-effect");
    let wearing = |effect: Effect, offered: bool| {
        changed(&fixture, PALE, |scene| {
            scene.answers.effects = offered.then(|| Offer { steps: Effect::ALL.to_vec(), begins_as: Effect::None });
            scene.answers.effect = effect;
        })
    };
    let _listed = Listed::new(vec![wearing(Effect::Dither, true)]);
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is drawn");
    // The scene comes in over 0.4 s from nothing, and an effect is worn only by what is shown.
    let arrived = |cx: &mut TestAppContext| {
        pass(cx, Duration::from_secs(2));
        drawn_now(cx, handle, &view).expect("the scene is drawn")
    };
    let moving = arrived(cx);
    let (width, height) = moving.effect.expect("a scene that wears dither has a picture of it in its frame");
    assert!(width > 0 && height > 0, "the picture has a size");
    let (card_across, card_down) = (moving.card.w / moving.card.h, width as f32 / height as f32);
    assert!((card_across - card_down).abs() < 0.03 * card_across, "and it is the card's own shape, so one picture covers all of it: {card_down} against {card_across}");
    // A window that asked for less motion wears the same effect, with the layers at rest under it.
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let still = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the still scene is drawn");
        assert!(still.still && still.effect.is_some(), "the effect is worn still, not left out with the motion");
    });
    // Another look of it is another picture of the same shape; a scene that says none, or whose plugin does not offer the choice, has no picture.
    backdrops::set_scenes(vec![wearing(Effect::Halftone, true)]);
    assert_eq!(arrived(cx).effect.map(|(w, h)| w * 100 / h), Some(width * 100 / height), "halftone covers the same card");
    backdrops::set_scenes(vec![wearing(Effect::None, true)]);
    assert!(arrived(cx).effect.is_none(), "none is no picture");
    backdrops::set_scenes(vec![wearing(Effect::Dither, false)]);
    assert!(arrived(cx).effect.is_none(), "a plugin that does not offer the choice has no effect, whatever a file says");
}

// A layer that draws lines (a pen's dots, a beam, a comet's trail) is a layer of the scene like another: the frame makes its lines, they run along with the scene's clock, and a window that asked for less
// motion shows them at rest, where `at_rest` says they begin.
#[gpui_kit::test]
fn a_layer_that_draws_lines_has_them_in_every_frame_and_they_run_along_with_the_clock_and_stand_still_where_no_motion_is_wanted(cx: &mut TestAppContext) {
    use crate::plugin_proto::{LayerAnswer, LayerMotion, LayerStrokes, MotionEase, MotionKey, StrokeLine};
    use crate::plugin_scenes::{PictureFormat, SceneLayer};
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-strokes");
    let drawing = changed(&fixture, PALE, |scene| {
        scene.canvas = Some(16.0 / 9.0);
        // One line across the canvas, a quarter of its length showing, and that quarter runs from its start to past its end in twenty seconds.
        let keys = vec![MotionKey { at: 0.0, along: 0.0, ..MotionKey::default() }, MotionKey { at: 1.0, along: 1.0, ..MotionKey::default() }];
        scene.layers.push(SceneLayer {
            file: std::path::PathBuf::new(),
            depth: 0.0,
            bytes: 0,
            format: PictureFormat::Png,
            rest: 1.0,
            motion: Some(LayerMotion { period: 20.0, ease: MotionEase::Linear, steps: 0, alternate: false, phase: 0.0, keys, pivot: None }),
            bleed: 0.0,
            answer: LayerAnswer::default(),
            frame: None,
            follows: None,
            pixels: 0,
            strokes: Some(Arc::new(LayerStrokes { width: 0.004, color: [20, 30, 40], window: 0.25, at_rest: 0.5, lines: vec![StrokeLine { points: vec![0.2, 0.3, 0.8, 0.3], phase: 0.0, opacity: 1.0 }] })),
        });
    });
    let _listed = Listed::new(vec![drawing]);
    let (_guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is drawn");
    let arrived = |cx: &mut TestAppContext, span: Duration| {
        pass(cx, span);
        drawn_now(cx, handle, &view).expect("the scene is drawn")
    };
    let early = arrived(cx, Duration::from_secs(2));
    let (index, shown, first) = early.stroked.first().cloned().expect("the layer that draws lines drew in the frame");
    assert_eq!((index, shown), (early.placed.len(), 1), "it is the layer after the picture's own, and its one line showed something");
    assert!(first.len() >= 2 && first.iter().all(|point| point.iter().all(|at| at.is_finite())), "the part that shows is a line with points of the room: {first:?}");
    assert!(early.wait.is_some(), "lines that run ask the clock for the next frame, as a layer that moves does");
    // Four seconds later the quarter that shows has gone a fifth of a length on: the line is the same line, its visible part further along.
    let later = arrived(cx, Duration::from_secs(4));
    let (_, _, moved) = later.stroked.first().cloned().expect("and in the later frame too");
    assert!(moved[0][0] > first[0][0] + 1.0, "the part that shows began at x {} and begins at x {} four seconds on", first[0][0], moved[0][0]);
    assert!((moved[0][1] - first[0][1]).abs() < 0.01, "along the same line, not off it");
    // A window that asked for less motion shows the line at rest, where the layer says it begins, and asks for no frame.
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let still = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the still scene is drawn");
        let (_, _, at_rest) = still.stroked.first().cloned().expect("a scene that stands still still shows its lines");
        assert!(still.still && still.wait.is_none(), "the scene stands still and asks for nothing");
        assert!(at_rest[0][0] > first[0][0] && at_rest[0][0] < moved[0][0] + 1.0e4, "the visible part begins half way along the line: {at_rest:?}");
    });
}

// The veil lies under the words and nowhere else (b4633): in the empty room those are the field and what hangs round it, in the middle of the pane, so the veil is a plate round that block and the scene
// shows whole over it and under it and beside it; behind a conversation the words are the whole column, and the plate is the band of the column from the top to the foot.
#[gpui_kit::test]
fn the_veil_of_an_empty_room_is_a_plate_round_the_block_of_words_and_a_band_the_whole_height_behind_a_conversation(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-paint-plate");
    let _listed = Listed::new(fixture.scenes.clone());
    let (_guard, handle, terminal, view) = slash_window(cx, Vec::new());
    // The pale scene: it is the one whose light the words of the dark look cannot bear whole, so there is a veil to find under them.
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is drawn");
    pass(cx, Duration::from_secs(1));
    let empty = drawn_now(cx, handle, &view).expect("the scene is drawn in the empty room");
    assert_eq!((empty.calm, empty.margin), (0.0, 1.0), "the empty room, with the margins whole");
    let (first, last) = empty.words.expect("the block of the empty room has been measured by now");
    // Mended to the new fact: the block of the empty room is the field and what hangs round it, and the line under the card is gone from it, so it is under the hundred points it used to be;
    // what is held is that it stands with room over it and has a height of its own.
    assert!(first > 100.0 && last > first, "the block stands in the middle with room over it: {first} to {last}");
    let (cols, rows, veil) = empty.plate.clone().expect("the veil is a plate");
    assert_eq!(veil.len(), cols * rows);
    let at = |column: usize, y: f32| veil[(((y - empty.card.y) / empty.card.h * rows as f32).floor().max(0.0) as usize).min(rows - 1) * cols + column];
    let wanted = ((1.0 - empty.under) * 255.0).round() as u8;
    assert!(wanted > 0, "the words bear something of the scene, so there is a veil to find");
    let middle = cols / 2;
    assert_eq!(at(middle, (first + last) / 2.0), wanted, "under the block the veil is what the words bear");
    assert_eq!(at(middle, empty.card.y + 1.0), 0, "over the block the scene shows whole");
    assert_eq!(at(middle, empty.card.y + empty.card.h - 1.0), 0, "and under it");
    for y in [empty.card.y + 1.0, first, (first + last) / 2.0, last, empty.card.y + empty.card.h - 1.0] {
        assert_eq!(at(0, y), 0, "beside the column the scene shows whole at {y}");
        assert_eq!(at(cols - 1, y), 0, "at the other side too");
    }
    // The first message: the room grows calm, and the plate grows with it until it is the band of the column from the top to the foot.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
    })
    .unwrap();
    pass(cx, Duration::from_millis((backdrops::CALM_SECONDS * 500.0) as u64));
    let half = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("drawn half way");
    let (_, _, growing) = half.plate.clone().expect("a plate half way");
    let covered = |plate: &[u8]| (0..rows).filter(|row| plate[row * cols + middle] > 0).count();
    assert!(covered(&growing) > covered(&veil), "half way through the calm the veil covers more of the column than it did in the empty room");
    pass(cx, Duration::from_millis((backdrops::CALM_SECONDS * 500.0) as u64 + 60));
    let talking = cx.update_window(handle, |_, window, cx| frame(&view, window, cx)).unwrap().expect("drawn behind the conversation");
    assert_eq!(talking.calm, 1.0);
    let (_, _, band) = talking.plate.clone().expect("a plate behind the conversation");
    let wanted = ((1.0 - talking.under) * 255.0).round() as u8;
    assert!(wanted > 0, "the words of a conversation bear something of the scene");
    assert!((0..rows).all(|row| band[row * cols + middle] == wanted), "behind a conversation the column is under the veil from the top to the foot");
    assert!((0..rows).all(|row| band[row * cols] == 0), "and the margin beside it is not");
}
