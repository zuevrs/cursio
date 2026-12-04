//! The scene's own motion, as logic: the clock that runs only where the scene runs, the pose of each layer as one function of that clock, the frames that a moving scene asks for and the ones it does not, and
//! where a layer lies when a pose is put on it. Nothing here is a size, a colour or a gap of the window (the pictures of the scenes are looked at, not pinned).

use super::*;
use crate::plugin_proto::{LayerMotion, MotionEase, MotionKey};
use crate::plugin_scenes::PictureFormat;

fn drift(period: f32, x: f32) -> LayerMotion {
    LayerMotion {
        period,
        ease: MotionEase::Linear,
        steps: 0,
        alternate: true,
        phase: 0.0,
        keys: vec![MotionKey { at: 0.0, x: 0.0, y: 0.0, opacity: None, ..MotionKey::default() }, MotionKey { at: 1.0, x, y: 0.0, opacity: None, ..MotionKey::default() }],
        pivot: None,
    }
}

fn layer(rest: f32, motion: Option<LayerMotion>) -> SceneLayer {
    SceneLayer { file: PathBuf::from("/nowhere/layer.png"), depth: 0.0, bytes: 1, format: PictureFormat::Png, rest, motion, bleed: 0.0, answer: Default::default(), frame: None, follows: None, pixels: 1, strokes: None }
}

fn scene_of(layers: Vec<SceneLayer>) -> SceneData {
    SceneData { layers, ..SceneData::sample("plugin", "scene", "Scene") }
}

/// A sky that stands and a cloud that drifts a twenty-fifth of its width in twenty seconds and back.
fn clouds() -> SceneData {
    scene_of(vec![layer(1.0, None), layer(1.0, Some(drift(40.0, 0.04)))])
}

fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// What `next_wait` is given for a scene whose layers say nothing of the work: every layer at the scene's own seconds, at the scene's own rate.
fn times(scene: &SceneData, at: f64) -> Vec<(f64, f32)> {
    vec![(at, 1.0); scene.layers.len()]
}

#[test]
fn the_clock_goes_only_while_the_scene_runs_at_the_pace_chosen_and_the_time_it_did_not_run_is_not_counted() {
    let t0 = Instant::now();
    let mut clock = SceneClock::default();
    assert_eq!(clock.advance(true, 1.0, t0), 0.0, "the first frame has no time since the one before");
    assert_eq!(clock.advance(true, 1.0, t0 + seconds(2)), 2.0);
    assert_eq!(clock.advance(true, 0.5, t0 + seconds(4)), 3.0, "a calm scene's clock goes at half the window's");
    assert_eq!(clock.advance(false, 1.0, t0 + seconds(10)), 3.0, "a scene that does not run stands");
    assert_eq!(clock.advance(false, 1.0, t0 + seconds(20)), 3.0);
    assert_eq!(clock.advance(true, 1.0, t0 + seconds(21)), 3.0, "and the time it stood is not counted when it runs again");
    assert_eq!(clock.advance(true, 1.0, t0 + seconds(22)), 4.0);
    assert_eq!(clock.advance(true, 0.0, t0 + seconds(30)), 4.0, "a pace of nothing is a clock that does not go");
    let late = clock.advance(true, 1.0, t0 + seconds(30 + 100_000));
    assert_eq!(late, 4.0 + f64::from(LONGEST_GAP), "a window that was not drawn for a day does not throw a day of loops");
}

#[test]
fn every_pose_is_one_function_of_the_clock_and_a_scene_that_does_not_run_stands_where_it_was() {
    let scene = clouds();
    let t0 = Instant::now();
    let mut state = State::default();
    let start = state.poses(&scene, true, true, t0);
    assert_eq!(start[0], Pose::at_rest(1.0), "a layer with no table stays");
    assert_eq!(start[1].x, 0.0);
    let ten = state.poses(&scene, true, true, t0 + seconds(10));
    assert!((ten[1].x - 0.02).abs() < 1e-6, "{ten:?}");
    // The window behind another, or a pane that has not the keyboard: the clock stands and so does the pose, however long it is.
    let frozen = state.poses(&scene, true, false, t0 + seconds(500));
    assert_eq!(frozen, ten);
    let still = state.poses(&scene, false, false, t0 + seconds(900));
    assert_eq!(still, vec![Pose::at_rest(1.0), Pose::at_rest(1.0)], "a window that asked for less motion has every layer at rest");
    // Another state that is told the same moments says the same poses: nothing of the machine is in them.
    let mut other = State::default();
    other.poses(&scene, true, true, t0);
    assert_eq!(other.poses(&scene, true, true, t0 + seconds(10)), ten);
    // And a scene that is another one starts again.
    let mut elsewhere = clouds();
    elsewhere.id = "other".to_string();
    assert_eq!(state.poses(&elsewhere, true, true, t0 + seconds(1000)), vec![Pose::at_rest(1.0), Pose::at_rest(1.0)], "a clock of its own, which has only just begun");
}

// Mended to the new fact (A1212, the second time he said a scene stood still once the Thread had begun): the row `Some(1.0)` said that a conversation stands the scene still, and every call carried a flag
// for the agent being at work. Behind a conversation the clock runs as it does in the empty room, so the row is `true` and the flag is gone.
#[test]
fn a_scene_asks_for_frames_only_where_its_clock_runs_and_a_calm_one_less_often() {
    let scene = clouds();
    let (everything, nothing) = (true, false);
    for (still, keyed, calm, runs) in [
        (nothing, everything, Some(0.0), true),
        (everything, everything, Some(0.0), false),
        (nothing, nothing, Some(0.0), false),
        (nothing, everything, Some(1.0), true),
        (nothing, everything, None, false),
    ] {
        assert_eq!(clock_runs(&scene, still, keyed, calm), runs, "still {still}, keyed {keyed}, calm {calm:?}");
    }
    let mut off = clouds();
    off.answers.pace = Pace::Off;
    assert!(!clock_runs(&off, false, true, Some(0.0)), "a scene whose motion is off asks for nothing");
    let bare = scene_of(vec![layer(1.0, None)]);
    assert!(!clock_runs(&bare, false, true, Some(0.0)), "a scene with no table asks for nothing");
    let held = scene_of(vec![layer(1.0, Some(LayerMotion { keys: vec![MotionKey::default(), MotionKey { at: 1.0, ..MotionKey::default() }], ..drift(40.0, 0.0) }))]);
    assert!(!held.moves() && !clock_runs(&held, false, true, Some(0.0)), "a table whose keys are all alike moves nothing");

    let sizes = [Some((1920.0, 1080.0)), Some((1920.0, 1080.0))];
    assert_eq!(next_wait(&scene, &times(&scene, 3.0), false, &sizes), None, "where the clock does not run, nothing is asked");
    let wait = next_wait(&scene, &times(&scene, 3.0), true, &sizes).expect("a drift is due a frame");
    assert!((1.0 / MOST_FRAMES..=LONGEST_WAIT).contains(&wait), "{wait}");
    let mut calm = clouds();
    calm.answers.pace = Pace::Calm;
    let slow = next_wait(&calm, &times(&calm, 3.0), true, &sizes).expect("a calm one too");
    assert!(slow > wait * 1.5, "half the speed is twice the wait: {slow} against {wait}");
    assert_eq!(next_wait(&off, &times(&off, 3.0), true, &sizes), None, "a pace of nothing asks for nothing");
    assert_eq!(next_wait(&scene, &times(&scene, 3.0), true, &[None, None]), Some(LONGEST_WAIT), "a layer that was not placed (its picture is being read) asks for nothing, and the scene looks again later");
    let long = scene_of(vec![layer(1.0, Some(drift(3600.0, 0.001)))]);
    assert_eq!(next_wait(&long, &times(&long, 3.0), true, &sizes[..1]), Some(LONGEST_WAIT), "a drift of a hundredth of a pixel a second looks again after the longest wait and not sooner");
}

#[test]
fn a_layer_that_goes_with_the_work_is_a_step_away_sooner_and_a_slow_one_later() {
    let scene = clouds();
    let sizes = [Some((1920.0, 1080.0)), Some((1920.0, 1080.0))];
    let plain = next_wait(&scene, &times(&scene, 3.0), true, &sizes).expect("a drift is due a frame");
    let quick = next_wait(&scene, &[(3.0, 3.0); 2], true, &sizes).expect("and a quicker one");
    let slow = next_wait(&scene, &[(3.0, 0.15); 2], true, &sizes).expect("and a slower one");
    assert!(quick <= plain && plain <= slow, "{quick} {plain} {slow}");
    assert!((1.0 / MOST_FRAMES..=LONGEST_WAIT).contains(&quick) && (1.0 / MOST_FRAMES..=LONGEST_WAIT).contains(&slow), "and neither is outside the frames a scene may ask for");
}

// Mended to the new fact (A1212): this test said that behind a conversation the clock ran only while the agent was at work and stood when it was not, which is a scene that stands still in every Thread that
// has begun and is being read. The clock now runs behind a conversation whether or not the agent is at work (the work only makes the layers go quicker, `answer::extra_of`); what stops it is the window,
// the pane, the person's own choice and a scene that has nothing that moves.
#[test]
fn behind_a_conversation_the_clock_runs_whether_or_not_the_agent_is_at_work() {
    let scene = clouds();
    assert!(clock_runs(&scene, false, true, Some(1.0)), "a conversation has the scene's clock, the agent at work or not");
    assert!(clock_runs(&scene, false, true, Some(0.4)), "and so has the half second in which the veil rises from the empty room's strength to a conversation's");
    assert!(!clock_runs(&scene, true, true, Some(1.0)), "a window that asked for less motion has none");
    assert!(!clock_runs(&scene, false, false, Some(1.0)), "nor one behind another window, or whose pane has not the keyboard");
    assert!(!clock_runs(&scene, false, true, None), "nor a scene that is behind no Thread");
    let bare = scene_of(vec![layer(1.0, None)]);
    assert!(!clock_runs(&bare, false, true, Some(1.0)), "nor a scene that has nothing that moves");
}

#[test]
fn behind_a_conversation_the_poses_at_nought_two_and_four_seconds_all_differ_and_with_less_motion_they_are_one() {
    let scene = clouds();
    let sizes = [Some((1920.0, 1080.0)), Some((1920.0, 1080.0))];
    let t0 = Instant::now();
    // A Thread that has a conversation in it (`calm` 1), the window in front and the keyboard here: the plan's clock goes with the window's, and each pose is a function of it.
    let runs = clock_runs(&scene, false, true, Some(1.0));
    let mut state = State::default();
    let at: Vec<Vec<Pose>> = [0u64, 2, 4].iter().map(|second| state.poses(&scene, true, runs, t0 + seconds(*second))).collect();
    assert_eq!(state.clock.seconds, 4.0, "the scene's clock went four seconds behind the conversation");
    assert!(at[0] != at[1] && at[1] != at[2] && at[0] != at[2], "the three moments are three different poses: {at:?}");
    assert!(next_wait(&scene, &times(&scene, state.clock.seconds), runs, &sizes).is_some(), "and the scene asks for its next frame");
    // A window that asked for less motion: the clock does not run, every layer is at rest, and the three moments are the one pose, with no frame asked for.
    let still = clock_runs(&scene, true, true, Some(1.0));
    assert!(!still);
    let mut quiet = State::default();
    let at: Vec<Vec<Pose>> = [0u64, 2, 4].iter().map(|second| quiet.poses(&scene, false, still, t0 + seconds(*second))).collect();
    assert!(at[0] == at[1] && at[1] == at[2], "with less motion the scene is the one picture: {at:?}");
    assert_eq!(quiet.clock.seconds, 0.0, "and its clock has not gone");
    assert_eq!(next_wait(&scene, &times(&scene, 0.0), still, &sizes), None, "nothing is asked of the window");
}

#[test]
fn a_layer_that_answers_the_work_runs_ahead_of_the_scene_while_it_goes_and_never_back_after_and_one_that_does_not_is_the_scenes_own() {
    use crate::plugin_proto::LayerAnswer;
    let mut scene = clouds();
    scene.layers[1].answer = LayerAnswer { busy: 2.0, ..LayerAnswer::default() };
    scene.layers.push(SceneLayer { answer: LayerAnswer { busy: -0.8, ..LayerAnswer::default() }, ..layer(1.0, Some(drift(40.0, 0.04))) });
    scene.layers.push(layer(1.0, Some(drift(40.0, 0.04))));
    let t0 = Instant::now();
    let mut state = State::default();
    state.poses(&scene, true, true, t0);
    let mut last = [0.0f64; 3];
    for tick in 1..=300u64 {
        // Thirty seconds, the agent at work for the first twenty, the levels easing home after, and the clock running through the ease and then standing (the window is put behind another).
        let session = if tick <= 200 { answer::Session { busy: true, pace: 4, ..Default::default() } } else { answer::Session::default() };
        state.step_levels(&scene, session, t0 + Duration::from_millis(tick * 100));
        let runs = tick <= 200 || state.levels.busy > 0.0;
        let poses = state.poses(&scene, true, runs, t0 + Duration::from_millis(tick * 100));
        for (index, layer) in [1usize, 2, 3].into_iter().enumerate() {
            // The drift goes up and down (it alternates), so the phase is what is compared: the pose's x is a triangle of the layer's seconds, which only grows or stays.
            let own = state.clock.seconds + state.extra[layer];
            assert!(own >= last[index], "layer {layer}'s clock went back: {own} after {}", last[index]);
            last[index] = own;
            assert!(poses[layer].x.is_finite());
        }
    }
    assert!(state.extra[1] > 0.0 && state.extra[2] < 0.0, "the layer that answers goes ahead, and the slow one behind: {:?}", state.extra);
    assert_eq!(state.extra[0], 0.0, "a layer with no table has no seconds of its own");
    assert_eq!(state.extra[3], 0.0, "a layer with no answer is the scene's own clock");
    assert!(state.clock.seconds + state.extra[2] > 0.0);
    let held = state.extra.clone();
    state.step_levels(&scene, answer::Session::default(), t0 + Duration::from_millis(40_000));
    state.poses(&scene, true, false, t0 + Duration::from_millis(40_000));
    assert_eq!(state.extra, held, "the work is long over: nothing of it changes the layers now, and the scene's clock stands");
}

/// Every scene the two plugins ship, read the way the window reads them (the plugin folders as the app's own), and the frames each asks for in a minute of the window's clock at each pace. A frame is the window's
/// drawing (a canvas for each layer and the veil), so what motion costs is the frames it asks for: thirty a second at the most (`MOST_FRAMES`), fewer at the calm pace and none where the motion is off. Run with
/// `--nocapture` to read the counts.
#[test]
fn the_scenes_that_ship_all_move_and_ask_for_thirty_frames_a_second_at_the_most_a_calm_one_for_fewer_and_one_that_is_off_for_none() {
    use crate::config::Config;
    use crate::plugin_host::ApprovalStore;
    use crate::plugin_included::{self, Roots};
    use crate::testkit::plugin_scenes::scenes_in;

    let scratch = crate::testkit::scratch::Scratch::new("scenes-budget");
    let own = scratch.create().join("own");
    std::fs::create_dir_all(&own).expect("the person's folder");
    let plugins = crate::testkit::tree::root().join("plugins");
    let roots = Roots { own, included: Some(plugins.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(plugins.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    let ours: Vec<&SceneData> = found.scenes.iter().filter(|scene| ["open-scenes", "project-grounds"].contains(&scene.plugin.as_str())).collect();
    for plugin in ["open-scenes", "project-grounds"] {
        assert!(ours.iter().any(|scene| scene.plugin == plugin), "{plugin} gives scenes: {:?}", found.skipped);
    }
    // `across` is how many pixels the canvas is across on the screen: 1920 for a window of 1920 points on an ordinary screen or of 960 on a screen of twice the pixels, and 3840 for the same picture twice as big.
    // Each layer is as many pixels as the painter measures it: a node, and a layer that carries others, by the whole canvas, any other by its frame's share of it (a part of a drawing is small, so a turn of it
    // is a step later than the turn of a whole picture).
    let minute = |scene: &SceneData, pace: Pace, across: f32| {
        let mut scene = scene.clone();
        scene.answers.pace = pace;
        let high = across / scene.canvas.unwrap_or(nest::DEFAULT_ASPECT);
        let sizes: Vec<_> = scene
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| {
                if layer.is_node() || scene.layers.iter().any(|other| other.follows == Some(index)) {
                    return Some((across, high));
                }
                let frame = nest::frame_of(layer);
                Some((frame[2] * across, frame[3] * high))
            })
            .collect();
        let (mut now, mut frames) = (0.0_f64, 0_u32);
        while now < 60.0 {
            let Some(wait) = next_wait(&scene, &times(&scene, now * f64::from(pace.factor())), true, &sizes) else { break };
            frames += 1;
            now += f64::from(wait);
        }
        frames
    };
    // More than fifteen frames a second is more than a quiet scene should ask for (the pulses were 1353 and 1072 a minute at a step of a hundredth of the opacity), and a scene made of parts has some
    // that go on moving a pixel in less than a fifteenth of a second all the time (a plant that sways, snow that falls, blocks that travel along a cloud): a frame for each pixel is what such a part
    // needs, so these ask for up to the thirty of the ceiling. They are listed, and the list only shrinks: what the window pays for them is measured by the cost script, not guessed from the frames.
    // The three that came on the list with the pack `scenes_originals_1to1` (the pen's dots of the two Plotter Tides and the beam of Vector Range) are the pens and the beam of the scenes they are copied from:
    // a point that runs along a line at tens of pixels a second is a step of a pixel in less than a thirtieth of a second, and a frame for each pixel is what makes it run as theirs does.
    const BUSY: [&str; 9] = [
        "open-scenes/paper-garden",
        "open-scenes/paper-garden-kraft",
        "open-scenes/block-clouds",
        "open-scenes/night-reef",
        "open-scenes/koi-mosaic",
        "open-scenes/snow-pines",
        "open-scenes/plotter-tide",
        "open-scenes/plotter-tide-night",
        "open-scenes/vector-range",
    ];
    let mut busy = Vec::new();
    // A scene that a program draws asks for the frames its table says (`fps`), which the program's own tests hold to the same ceiling; its layers do not move.
    for scene in ours.into_iter().filter(|scene| scene.shader.is_none()) {
        let (normal, calm, off, twice) = (minute(scene, Pace::Normal, 1920.0), minute(scene, Pace::Calm, 1920.0), minute(scene, Pace::Off, 1920.0), minute(scene, Pace::Normal, 3840.0));
        eprintln!("frames in a minute {:<34} normal {normal:>5} calm {calm:>5} off {off} twice the pixels {twice:>5}", scene.key());
        assert!(scene.moves(), "{} has a layer that moves", scene.key());
        assert!(normal >= 1 && f64::from(normal) <= 60.0 * f64::from(MOST_FRAMES), "{}: {normal} frames a minute is within thirty a second", scene.key());
        let over = f64::from(normal) > 60.0 * 15.0;
        let listed = BUSY.contains(&scene.key().as_str());
        if over && !listed {
            busy.push(format!("{}: {normal} frames a minute is more than fifteen a second, and the scene is not on the list of those that may", scene.key()));
        }
        if listed && !over {
            busy.push(format!("{}: asks for fifteen a second or fewer now ({normal} a minute): take it off the list", scene.key()));
        }
        assert!(calm <= normal, "{}: a calm scene asks for no more ({calm} against {normal})", scene.key());
        assert!(twice >= normal && f64::from(twice) <= 60.0 * f64::from(MOST_FRAMES), "{}: on a screen of twice the pixels a drift is a step away sooner, and still not more than thirty frames a second ({twice})", scene.key());
        assert_eq!(off, 0, "{}: a scene whose motion is off asks for nothing", scene.key());
    }
    assert!(busy.is_empty(), "{busy:#?}");
}

// A1212: the two scenes he named, as the plugins ship them (the window reads the same files): behind a conversation, with the window in front and the keyboard here, the clock of each runs and each is in three
// different poses at 0, 2 and 4 seconds; with less motion every layer is at rest and the three are one.
#[test]
fn koi_mosaic_and_aurora_as_they_ship_are_in_three_poses_at_nought_two_and_four_seconds_behind_a_conversation_and_in_one_with_less_motion() {
    use crate::config::Config;
    use crate::plugin_host::ApprovalStore;
    use crate::plugin_included::{self, Roots};
    use crate::testkit::plugin_scenes::scenes_in;

    let scratch = crate::testkit::scratch::Scratch::new("scenes-behind-a-conversation");
    let own = scratch.create().join("own");
    std::fs::create_dir_all(&own).expect("the person's folder");
    let plugins = crate::testkit::tree::root().join("plugins");
    let roots = Roots { own, included: Some(plugins.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(plugins.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    let t0 = Instant::now();
    for key in ["open-scenes/koi-mosaic", "open-scenes/aurora"] {
        let scene = found.scenes.iter().find(|scene| scene.key() == key).unwrap_or_else(|| panic!("{key} ships: {:?}", found.skipped));
        assert!(clock_runs(scene, false, true, Some(1.0)), "{key}: its clock runs behind a conversation");
        let mut state = State::default();
        let moving: Vec<Vec<Pose>> = [0u64, 2, 4].iter().map(|second| state.poses(scene, true, true, t0 + seconds(*second))).collect();
        assert!(moving[0] != moving[1] && moving[1] != moving[2] && moving[0] != moving[2], "{key}: the three moments are three different poses");
        assert_eq!(state.clock.seconds, 4.0, "{key}: four seconds of its own clock");
        // A window that asked for less motion: the clock does not run, every layer is at rest, and the three moments are the one pose.
        assert!(!clock_runs(scene, true, true, Some(1.0)), "{key}: no clock with less motion");
        let mut quiet = State::default();
        let still: Vec<Vec<Pose>> = [0u64, 2, 4].iter().map(|second| quiet.poses(scene, false, false, t0 + seconds(*second))).collect();
        assert!(still[0] == still[1] && still[1] == still[2], "{key}: with less motion the scene is the one picture");
    }
}

#[test]
fn a_pose_moves_the_picture_by_shares_of_its_own_size_and_grows_nothing() {
    let scene = clouds();
    let card = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let picture = (1920.0, 1080.0);
    let rest = place(card, &scene.layers[1], &scene, picture, [0.0; 2]).expect("a picture with a size");
    let moved = place_posed(card, &scene.layers[1], &scene, picture, [0.0; 2], Pose { x: 0.04, y: -0.01, opacity: 0.5, ..Pose::at_rest(0.5) }).expect("a picture with a size");
    assert_eq!((moved.w, moved.h), (rest.w, rest.h), "the picture is not grown: the still is the composed picture");
    assert!((moved.x - rest.x - 0.04 * rest.w).abs() < 1e-3 && (moved.y - rest.y + 0.01 * rest.h).abs() < 1e-3);
    assert_eq!(place(card, &scene.layers[1], &scene, picture, [0.0; 2]), place_posed(card, &scene.layers[1], &scene, picture, [0.0; 2], Pose::at_rest(1.0)));
}

#[test]
fn a_scene_is_painted_by_a_canvas_for_each_layer_only_where_a_layer_needs_an_element_of_its_own() {
    assert!(!SceneData::sample("p", "s", "S").blends(), "the scenes of the first plugins are one picture of their layers");
    assert!(!scene_of(vec![layer(1.0, None), layer(0.0, None)]).blends(), "a layer that is never shown is not a layer to blend");
    assert!(scene_of(vec![layer(1.0, None), layer(0.5, None)]).blends(), "a layer that shows part of itself needs its own element");
    assert!(clouds().blends() && clouds().moves());
    let mut off = clouds();
    off.answers.pace = Pace::Off;
    assert!(off.blends() && !off.moves(), "a scene whose motion is off is still laid out layer by layer, and does not move");
}
