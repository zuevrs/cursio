//! The lines that a layer of a scene draws (`LayerStrokes`, the pack `scenes_originals_1to1`): what the manifest's check lets through, what the reader of a pack keeps, and the two numbers of a motion table that only
//! they and the tilted ribbons use (`along`, `scale_y`). The geometry of the lines is `chat_ui::scene_strokes` and has its own tests; this is the data and its limits.

use super::*;
use crate::plugin_host::parse_manifest;
use crate::plugin_proto::{BACKGROUNDS_SINCE, MAX_STROKE_LINES, MAX_STROKE_POINTS, MAX_STROKE_POINTS_TOTAL, MAX_STROKE_WIDTH, MotionKey, StrokeLine};
use crate::testkit::scratch::Scratch;
use std::fs;

fn line(points: &[f32]) -> StrokeLine {
    StrokeLine { points: points.to_vec(), phase: 0.0, opacity: 1.0 }
}

fn strokes(lines: Vec<StrokeLine>) -> LayerStrokes {
    LayerStrokes { width: 0.002, color: [200, 100, 50], window: 0.0, at_rest: 0.0, lines }
}

fn good() -> LayerStrokes {
    strokes(vec![line(&[0.1, 0.2, 0.9, 0.2])])
}

// ---- the limits of the lines --------------------------------------------------------------------------------

#[test]
fn lines_that_are_drawn_are_few_and_short_and_numbers() {
    assert_eq!(good().problem(), None);
    let mut cases: Vec<(LayerStrokes, &str)> = vec![
        (strokes(Vec::new()), "lines are allowed"),
        (strokes((0..=MAX_STROKE_LINES).map(|_| line(&[0.0, 0.0, 1.0, 1.0])).collect()), "lines are allowed"),
        (strokes(vec![line(&[0.5, 0.5])]), "points"),
        (strokes(vec![line(&[])]), "points"),
        (strokes(vec![line(&[0.0, 0.0, 1.0])]), "points"),
        (strokes(vec![line(&vec![0.5; 2 * MAX_STROKE_POINTS + 2])]), "points"),
        (strokes(vec![line(&[0.0, 0.0, f32::NAN, 1.0])]), "number"),
        (strokes(vec![line(&[0.0, 0.0, f32::INFINITY, 1.0])]), "number"),
        (strokes(vec![line(&[0.0, 0.0, 3.0, 1.0])]), "further than"),
        (strokes(vec![line(&[0.0, -2.5, 1.0, 1.0])]), "further than"),
        (LayerStrokes { width: 0.0, ..good() }, "width"),
        (LayerStrokes { width: -0.01, ..good() }, "width"),
        (LayerStrokes { width: MAX_STROKE_WIDTH * 1.01, ..good() }, "width"),
        (LayerStrokes { width: f32::NAN, ..good() }, "width"),
        (LayerStrokes { window: -0.1, ..good() }, "of a line at once"),
        (LayerStrokes { window: 2.5, ..good() }, "of a line at once"),
        (LayerStrokes { window: f32::NAN, ..good() }, "of a line at once"),
        (LayerStrokes { at_rest: 5.0, ..good() }, "at rest"),
        (LayerStrokes { at_rest: f32::NAN, ..good() }, "at rest"),
        (strokes(vec![StrokeLine { phase: 1.5, ..line(&[0.0, 0.0, 1.0, 1.0]) }]), "phase"),
        (strokes(vec![StrokeLine { phase: f32::NAN, ..line(&[0.0, 0.0, 1.0, 1.0]) }]), "phase"),
        (strokes(vec![StrokeLine { opacity: 1.5, ..line(&[0.0, 0.0, 1.0, 1.0]) }]), "opacity"),
        (strokes(vec![StrokeLine { opacity: -0.5, ..line(&[0.0, 0.0, 1.0, 1.0]) }]), "opacity"),
    ];
    // Many lines of the most points each come to more than the total that one layer may hold.
    let long = vec![0.5; 2 * MAX_STROKE_POINTS];
    cases.push((strokes((0..=(MAX_STROKE_POINTS_TOTAL / MAX_STROKE_POINTS)).map(|_| line(&long)).collect()), "points together"));
    for (case, word) in cases {
        let said = case.problem().unwrap_or_else(|| panic!("a layer that should be refused for its {word}: {case:?}"));
        assert!(said.contains(word), "{word}: {said}");
    }
    // The limits themselves are not over.
    assert_eq!(strokes((0..MAX_STROKE_LINES).map(|_| line(&[0.0, 0.0, 1.0, 1.0])).collect()).problem(), None);
    assert_eq!(strokes(vec![line(&vec![0.5; 2 * MAX_STROKE_POINTS])]).problem(), None);
    assert_eq!(LayerStrokes { width: MAX_STROKE_WIDTH, window: 2.0, at_rest: -4.0, ..good() }.problem(), None);
    assert_eq!(strokes(vec![line(&[-2.0, 2.0, 2.0, -2.0])]).problem(), None);
}

// ---- what the manifest says ---------------------------------------------------------------------------------

fn scene_text(layer: &str) -> String {
    format!(
        "id = \"pens\"\nname = \"pens\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n\
         [[backgrounds]]\nid = \"tide\"\nname = \"Tide\"\ncanvas = 1.7778\n[[backgrounds.layers]]\npicture = \"sky.png\"\ndepth = 0.0\n{layer}"
    )
}

const PEN: &str = "[[backgrounds.layers]]\npicture = \"\"\ndepth = 0.5\n[backgrounds.layers.strokes]\nwidth = 0.002\ncolor = [200, 100, 50]\n[[backgrounds.layers.strokes.lines]]\npoints = [0.1, 0.2, 0.9, 0.2]\nphase = 0.25\n";

#[test]
fn a_layer_of_lines_is_a_layer_with_no_picture_and_no_table_and_is_read_as_it_was_written() {
    let manifest = parse_manifest(&scene_text(PEN), "pens").unwrap_or_else(|why| panic!("{why}"));
    let layer = &manifest.backgrounds[0].layers[1];
    let lines = layer.strokes.as_ref().expect("the lines");
    assert_eq!((lines.width, lines.color, lines.window), (0.002, [200, 100, 50], 0.0));
    assert_eq!((lines.lines.len(), lines.lines[0].points.clone(), lines.lines[0].phase, lines.lines[0].opacity), (1, vec![0.1, 0.2, 0.9, 0.2], 0.25, 1.0));
    assert!(manifest.backgrounds[0].layers[0].strokes.is_none());
}

#[test]
fn a_layer_of_lines_is_refused_with_the_reason_where_it_is_not_one_the_window_can_draw() {
    let why = |layer: &str| parse_manifest(&scene_text(layer), "pens").expect_err(layer);
    let said = why("[[backgrounds.layers]]\npicture = \"\"\ndepth = 0.5\n[backgrounds.layers.strokes]\nwidth = 0.2\ncolor = [1, 2, 3]\n[[backgrounds.layers.strokes.lines]]\npoints = [0.1, 0.2, 0.9, 0.2]\n");
    assert!(said.contains("layer 2") && said.contains("width"), "{said}");
    let said = why("[[backgrounds.layers]]\npicture = \"\"\ndepth = 0.5\n[backgrounds.layers.strokes]\nwidth = 0.002\ncolor = [1, 2, 3]\n[[backgrounds.layers.strokes.lines]]\npoints = [0.1, 0.2]\n");
    assert!(said.contains("points"), "{said}");
    let said = why("[[backgrounds.layers]]\npicture = \"b.png\"\n[backgrounds.layers.strokes]\nwidth = 0.002\ncolor = [1, 2, 3]\n[[backgrounds.layers.strokes.lines]]\npoints = [0.1, 0.2, 0.9, 0.2]\n");
    assert!(said.contains("a picture and lines"), "{said}");
    let said = why("[[backgrounds.layers]]\npicture = \"\"\ndepth = 0.5\n");
    assert!(said.contains("no picture"), "a layer with nothing to show is still refused: {said}");
}

// ---- what the reader of a pack keeps ------------------------------------------------------------------------

/// The start of a PNG whose header says 1 by 1.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1]);
    bytes
}

#[test]
fn the_lines_of_a_layer_stay_with_it_when_a_pack_is_read_and_a_picture_has_none() {
    let root = Scratch::new("scenes-strokes");
    root.create();
    let dir = root.join("pens");
    fs::create_dir_all(&dir).expect("the folder");
    fs::write(dir.join("sky.png"), png()).expect("the picture");
    let manifest = parse_manifest(&scene_text(PEN), "pens").unwrap_or_else(|why| panic!("{why}"));
    let found = read_pack(&manifest, &dir);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    let [scene] = found.scenes.as_slice() else { panic!("one scene: {:?}", found.scenes) };
    assert_eq!(scene.layers.len(), 2);
    assert!(scene.layers[0].strokes.is_none() && !scene.layers[0].draws_lines());
    let pens = &scene.layers[1];
    assert!(pens.draws_lines() && pens.is_node(), "a layer of lines has no picture: {pens:?}");
    assert_eq!(pens.strokes.as_ref().map(|lines| lines.lines.len()), Some(1));
    assert!(scene.blends(), "a scene with lines is drawn layer by layer");
    assert!(scene.moves() || scene.layers[1].strokes.is_some());
}

#[test]
fn lines_that_the_window_cannot_work_out_are_no_lines_when_one_built_by_hand_reaches_the_reader() {
    let root = Scratch::new("scenes-strokes-hand");
    root.create();
    let by_hand = |strokes: Option<LayerStrokes>| PluginBackgroundLayer { picture: String::new(), strokes, ..PluginBackgroundLayer::default() };
    let kept = read_layer(&root.join("nowhere"), &by_hand(Some(good()))).expect("lines that are fine");
    assert!(kept.draws_lines() && kept.file.as_os_str().is_empty());
    let said = read_layer(&root.join("nowhere"), &by_hand(Some(LayerStrokes { width: f32::NAN, ..good() }))).expect_err("lines that are not numbers");
    assert!(said.contains("no picture"), "the layer is left with nothing to draw: {said}");
    assert!(read_layer(&root.join("nowhere"), &by_hand(None)).is_err(), "no picture, no table and no lines");
}

// ---- the two numbers of a table that lines and ribbons use ---------------------------------------------------

fn table(first: MotionKey, last: MotionKey) -> LayerMotion {
    LayerMotion { period: 10.0, ease: crate::plugin_proto::MotionEase::Linear, steps: 0, alternate: true, phase: 0.0, keys: vec![MotionKey { at: 0.0, ..first }, MotionKey { at: 1.0, ..last }], pivot: None }
}

#[test]
fn along_and_a_growth_down_are_worked_out_between_the_keys_like_every_other_number_of_a_pose() {
    let motion = table(MotionKey { scale_y: Some(1.0), along: 0.0, ..MotionKey::default() }, MotionKey { scale_y: Some(2.0), along: 1.0, ..MotionKey::default() });
    // The table goes there and back in its period (`alternate`), so a quarter of the way is at an eighth of the period.
    let pose = motion.pose(1.25, 1.0);
    assert!((pose.scale_y - 1.25).abs() < 1e-5 && (pose.along - 0.25).abs() < 1e-5, "{pose:?}");
    let rest = motion::Pose::at_rest(1.0);
    assert_eq!((rest.scale_y, rest.along), (1.0, 0.0));
    let plain = table(MotionKey::default(), MotionKey::default()).pose(3.0, 1.0);
    assert_eq!((plain.scale_y, plain.along), (1.0, 0.0), "a key that says neither leaves both as they lie at rest");
}

#[test]
fn a_table_that_moves_only_along_a_line_is_alive_and_is_asked_for_frames_and_one_that_does_not_is_not() {
    let moving = table(MotionKey { along: 0.0, ..MotionKey::default() }, MotionKey { along: 1.0, ..MotionKey::default() });
    assert!(moving.is_alive(1.0), "a pen that goes along its line moves");
    assert!(moving.wait(0.0, 1.0, motion::Quantum::of_picture(1000.0, 500.0)).is_some());
    let still = table(MotionKey::default(), MotionKey::default());
    assert!(!still.is_alive(1.0) && still.wait(0.0, 1.0, motion::Quantum::of_picture(1000.0, 500.0)).is_none());
    let grows = table(MotionKey::default(), MotionKey { scale_y: Some(1.5), ..MotionKey::default() });
    assert!(grows.is_alive(1.0), "a ribbon that stretches moves");
}

#[test]
fn along_and_a_growth_down_are_held_to_numbers_and_to_their_limits() {
    let bad = |motion: LayerMotion| motion.problem(1.0).expect("a table that is refused");
    assert!(bad(table(MotionKey { along: f32::NAN, ..MotionKey::default() }, MotionKey::default())).contains("along"));
    assert!(bad(table(MotionKey::default(), MotionKey { along: 5.0, ..MotionKey::default() })).contains("along"));
    assert!(bad(table(MotionKey { scale_y: Some(-1.0), ..MotionKey::default() }, MotionKey::default())).contains("scale"));
    assert!(bad(table(MotionKey { scale_y: Some(f32::NAN), ..MotionKey::default() }, MotionKey::default())).contains("scale"));
    // A pen that runs along its line from the start to the end is a loop that ends where it began: the seam is the pen's jump back, as a dash that begins again.
    let runs = LayerMotion { alternate: false, ..table(MotionKey { along: 0.0, ..MotionKey::default() }, MotionKey { along: 1.0, ..MotionKey::default() }) };
    assert_eq!(runs.problem(1.0), None);
    let tilts = LayerMotion { alternate: false, ..table(MotionKey { scale_y: Some(1.0), ..MotionKey::default() }, MotionKey { scale_y: Some(2.0), ..MotionKey::default() }) };
    assert!(tilts.problem(1.0).expect("a ribbon that does not come back").contains("does not end where it began"));
}

/// A pen of the plotter is a dot that only runs: their stylesheet gives it `opacity: 0` and the animation raises it for the while it runs, so a window that stands still (reduced motion) draws the lines whole and no
/// dot. The dot is a layer of lines whose window is a dot's.
#[test]
fn the_pens_of_the_plotter_are_hidden_where_the_scene_stands_still_and_its_ink_is_drawn_whole() {
    use crate::config::Config;
    use crate::plugin_host::ApprovalStore;
    use crate::plugin_included::{self, Roots};
    use crate::plugin_scenes::scenes_in;

    let scratch = Scratch::new("pens-at-rest");
    let own = scratch.create().join("own");
    fs::create_dir_all(&own).expect("the person's folder");
    let plugins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
    let roots = Roots { own, included: Some(plugins.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(plugins.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    for key in ["open-scenes/plotter-tide", "open-scenes/plotter-tide-night"] {
        let scene = found.scenes.iter().find(|scene| scene.key() == key).unwrap_or_else(|| panic!("{key} ships: {:?}", found.skipped));
        let window = |layer: &SceneLayer| layer.strokes.as_ref().map(|strokes| strokes.window);
        let pens: Vec<&SceneLayer> = scene.layers.iter().filter(|layer| window(layer).is_some_and(|window| window < 0.01)).collect();
        let ink: Vec<&SceneLayer> = scene.layers.iter().filter(|layer| window(layer).is_some_and(|window| window >= 0.99)).collect();
        assert!(pens.len() >= 6 && !ink.is_empty(), "{key}: {} pens and {} lines of ink", pens.len(), ink.len());
        for pen in &pens {
            assert_eq!(pen.rest, 0.0, "{key}: a pen is not drawn where the scene stands still");
            let shown = pen.motion.as_ref().is_some_and(|motion| motion.keys.iter().any(|key| key.opacity == Some(1.0)));
            assert!(shown, "{key}: a pen is shown by its table while the scene moves");
        }
        for line in &ink {
            assert!(line.rest > 0.0, "{key}: the ink is drawn where the scene stands still");
        }
    }
}
