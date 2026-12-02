//! A scene behind a Thread that has a conversation in it, in a window (`chat_ui::scene_paint`; A1212: a scene that moved on the start screen stood still as soon as the Thread had begun): that its own clock runs
//! behind forty rows as it does in the empty Thread, with the agent at work and with it at rest, so that a layer lies in three different places at nought, two and four seconds and the scene asks for its
//! next frame; that the veil is the conversation's and the words bear no more than the look allows; that a window that asked for less motion has it in one place all three times and asks for nothing;
//! and that a pane that has not the keyboard stands it as it was. The scene is the fixture's `PALE` given a layer that drifts (what a plugin's own file says), with its pictures drawn by the test. No agent
//! runs: the Thread is told by hand, and the picture lives by the executor's clock, which a test steps by hand.

use super::*;
use crate::chat::{Event, How};
use crate::plugin_proto::{LayerMotion, MotionEase, MotionKey};

/// A Thread of forty rows: twenty questions of the person, each with an answer, and the agent at work on one more (`at_work`) or at rest after the last.
fn forty_rows(at_work: bool) -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..20 {
        said.push(Event::User { text: format!("question {turn}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("The answer to question {turn}."), fresh: true });
    }
    if at_work {
        said.push(Event::Started);
        said.push(Event::Working { doing: None, secs: 0 });
    } else {
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The pale scene with a layer that drifts a twenty-fifth of its width in forty seconds, at the pace of its clock.
fn drifting(fixture: &Fixture) -> Arc<SceneData> {
    changed(fixture, PALE, |scene| {
        let keys = vec![MotionKey { at: 0.0, ..MotionKey::default() }, MotionKey { at: 1.0, x: 0.04, ..MotionKey::default() }];
        scene.layers[1].motion = Some(LayerMotion { period: 40.0, ease: MotionEase::Linear, steps: 0, alternate: false, phase: 0.0, keys, pivot: None });
    })
}

/// Where the layer that drifts lay in the last frame, in points from the room's corner.
fn drifter(painted: &Painted) -> f32 {
    rects(painted)[1].x
}

/// What the words bear is what the look allows of the scene and what the veil leaves under them is the conversation's share of that, give or take the session's own lift, never more than the words bear.
fn veiled_for_a_conversation(painted: &Painted) -> bool {
    painted.calm == 1.0 && painted.under >= painted.share * backdrops::CONVERSATION_SHARE - 1e-4 && painted.under <= painted.share + 1e-4
}

// A1212, «почему анимации работают только на пустом треде. а когда уже начал - статично все»: the clock of a scene ran in the empty Thread only (and behind a conversation while the agent worked), so a Thread
// that had begun and was being read had a scene that stood still.
#[gpui_kit::test]
fn behind_forty_rows_a_scene_moves_at_nought_two_and_four_seconds_the_agent_at_work_or_at_rest(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-talking-moves");
    for at_work in [false, true] {
        let _listed = Listed::new(vec![drifting(&fixture)]);
        let (_guard, handle, _terminal, view) = slash_window(cx, forty_rows(at_work));
        let _chosen = Chosen::new(scene_setting(PALE));
        key_to_the_field(cx, handle, &view);
        drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is drawn behind the conversation");
        pass(cx, Duration::from_secs(1));
        let at = |cx: &mut TestAppContext| drawn_now(cx, handle, &view).unwrap_or_else(|| panic!("the scene is drawn (agent at work: {at_work})"));
        let first = at(cx);
        assert!(veiled_for_a_conversation(&first), "agent at work {at_work}: the conversation's veil stands over it: calm {} under {} words bear {}", first.calm, first.under, first.share);
        assert!(first.wait.is_some() && !first.still, "agent at work {at_work}: the scene's clock runs behind the conversation and the scene asks for its next frame");
        pass(cx, Duration::from_secs(2));
        let two = at(cx);
        pass(cx, Duration::from_secs(2));
        let four = at(cx);
        let (a, b, c) = (drifter(&first), drifter(&two), drifter(&four));
        assert!(a < b && b < c, "agent at work {at_work}: the layer lies in three different places at 0, 2 and 4 seconds: {a} {b} {c}");
        assert!(((c - b) - (b - a)).abs() < 0.01 * (c - a), "agent at work {at_work}: and it goes at the clock's pace: {} then {} points in two seconds", b - a, c - b);
        assert!(veiled_for_a_conversation(&four), "agent at work {at_work}: the veil is the conversation's all the while");
        assert!(rects(&first)[0] == rects(&four)[0] && rects(&first)[2] == rects(&four)[2], "agent at work {at_work}: the layers that do not move stay where they were");
    }
}

#[gpui_kit::test]
fn behind_forty_rows_a_window_that_asked_for_less_motion_has_the_scene_in_one_place_and_asks_for_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-talking-still");
    let _listed = Listed::new(vec![drifting(&fixture)]);
    let (_guard, handle, _terminal, view) = slash_window(cx, forty_rows(false));
    let _chosen = Chosen::new(scene_setting(PALE));
    without_motion(cx, |cx| {
        key_to_the_field(cx, handle, &view);
        let first = drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the still scene is drawn behind the conversation");
        assert!(first.still && first.wait.is_none(), "the scene is the still picture and asks for nothing");
        let mut places = vec![drifter(&first)];
        for _ in 0..2 {
            pass(cx, Duration::from_secs(2));
            let later = drawn_now(cx, handle, &view).expect("and it is drawn at the next frame");
            assert!(later.still && later.wait.is_none(), "still still, and nothing is asked");
            places.push(drifter(&later));
        }
        assert!(places[0] == places[1] && places[1] == places[2], "one picture three times: {places:?}");
    });
}

#[gpui_kit::test]
fn behind_forty_rows_a_pane_that_has_not_the_keyboard_stands_the_scene_as_it_was(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let fixture = scene_plugin::install("scene-talking-away");
    let _listed = Listed::new(vec![drifting(&fixture)]);
    let (_guard, handle, _terminal, view) = slash_window(cx, forty_rows(false));
    let _chosen = Chosen::new(scene_setting(PALE));
    key_to_the_field(cx, handle, &view);
    drawn_at(cx, handle, &view, 1440.0, 900.0).expect("the scene is drawn");
    pass(cx, Duration::from_secs(1));
    let moving = drawn_now(cx, handle, &view).expect("it is drawn");
    assert!(moving.wait.is_some(), "with the keyboard here it moves");
    // The keyboard goes elsewhere: the scene is where it was and nothing is asked for it, however long the time.
    let elsewhere = cx.update(|cx| cx.focus_handle());
    cx.update_window(handle, |_, window, cx| window.focus(&elsewhere, cx)).unwrap();
    cx.run_until_parked();
    let kept = drawn_now(cx, handle, &view).expect("it is drawn still");
    assert!(kept.wait.is_none(), "a pane that has not the keyboard asks for nothing of the scene");
    pass(cx, Duration::from_secs(5));
    let later = drawn_now(cx, handle, &view).expect("and later");
    assert!(later.wait.is_none() && drifter(&later) == drifter(&kept), "it stood where it was for five seconds: {} then {}", drifter(&kept), drifter(&later));
}
