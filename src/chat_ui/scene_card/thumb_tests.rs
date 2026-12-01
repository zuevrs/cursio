//! Where the layers of a scene with parts lie in their tile, as logic: the canvas covers the box, each part lies in its frame, and the layers that the tile does not draw are not in its list. Nothing here is a size,
//! a colour or a gap of the window.

use super::*;
use crate::plugin_proto::LayerFrame;
use crate::plugin_scenes::{PictureFormat, SceneLayer};

fn layer(file: &str, rest: f32, frame: Option<LayerFrame>, bleed: f32) -> SceneLayer {
    SceneLayer { file: PathBuf::from(file), depth: 0.0, bytes: 1, format: PictureFormat::Png, rest, motion: None, bleed, answer: Default::default(), frame, follows: None, pixels: 1, strokes: None }
}

fn part(x: f32, y: f32, width: f32, height: f32) -> Option<LayerFrame> {
    Some(LayerFrame { x, y, width, height })
}

fn scene_of(layers: Vec<SceneLayer>) -> SceneData {
    SceneData { layers, canvas: Some(2.0), ..SceneData::sample("plugin", "scene", "Scene") }
}

#[test]
fn the_canvas_covers_the_box_in_the_middle_with_what_does_not_fit_cut_at_two_edges() {
    assert_eq!(cover(160.0, 80.0, 2.0), [0.0, 0.0, 160.0, 80.0], "a box of the canvas's own shape is the canvas");
    assert_eq!(cover(100.0, 100.0, 2.0), [-50.0, 0.0, 200.0, 100.0], "a taller box is covered by a canvas as high as it and cut at the two sides");
    assert_eq!(cover(200.0, 50.0, 2.0), [0.0, -25.0, 200.0, 100.0], "a wider box is covered by a canvas as wide as it and cut above and below");
}

#[test]
fn a_canvas_that_has_no_shape_or_a_box_that_has_no_room_is_covered_as_a_picture_of_the_window_or_not_at_all() {
    let window = cover(160.0, 90.0, DEFAULT_ASPECT);
    for aspect in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(cover(160.0, 90.0, aspect), window, "the shape {aspect} is the picture's own");
    }
    for (width, height, aspect) in [(0.0, 90.0, 2.0), (160.0, 0.0, 2.0), (-1.0, 90.0, 2.0), (f32::NAN, 90.0, 2.0), (160.0, f32::INFINITY, 2.0), (f32::MAX, f32::MAX, 2.0)] {
        assert_eq!(cover(width, height, aspect), [0.0; 4], "a box {width} by {height} of the shape {aspect} leaves nothing to draw");
    }
    assert!(lies([0.0; 4], [0.2, 0.2, 0.5, 0.5]).iter().all(|number| *number == 0.0), "a part on nothing lies nowhere");
}

#[test]
fn a_part_lies_in_its_frame_of_the_canvas_where_the_canvas_lies_and_the_whole_frame_is_the_canvas() {
    let canvas = [10.0, 20.0, 200.0, 100.0];
    assert_eq!(lies(canvas, [0.0, 0.0, 1.0, 1.0]), canvas);
    assert_eq!(lies(canvas, [0.5, 0.5, 0.25, 0.25]), [110.0, 70.0, 50.0, 25.0]);
    // A part may reach beyond the canvas, and the box clips it.
    assert_eq!(lies(canvas, [-0.1, 1.0, 0.2, 0.1]), [-10.0, 120.0, 40.0, 10.0]);
}

#[test]
fn the_tile_draws_the_layers_that_show_something_at_rest_and_have_a_picture_from_the_back_to_the_front() {
    let scene = scene_of(vec![
        layer("/p/sky.webp", 1.0, None, 0.0),
        layer("", 1.0, None, 0.0),
        layer("/p/other_pose.webp", 0.0, part(0.1, 0.1, 0.2, 0.2), 0.0),
        layer("/p/flipper.webp", 0.5, part(0.4, 0.5, 0.1, 0.2), 0.0),
        layer("/p/broken.webp", f32::NAN, part(0.0, 0.0, 1.0, 1.0), 0.0),
        layer("/p/far.webp", 1.0, None, 0.05),
    ]);
    let parts = parts_of(&scene);
    let files: Vec<&str> = parts.iter().map(|part| part.file.to_str().unwrap_or_default()).collect();
    assert_eq!(files, ["/p/sky.webp", "/p/flipper.webp", "/p/far.webp"], "a node, a layer that shows nothing at rest and one whose opacity is not a number are left out, and the order stays");
    assert_eq!(parts[0].frame, [0.0, 0.0, 1.0, 1.0], "a layer that is the whole picture lies on the whole canvas");
    assert_eq!(parts[1].frame, [0.4, 0.5, 0.1, 0.2]);
    assert_eq!(parts[1].rest, 0.5);
    assert_eq!(parts[2].frame, [-0.05, -0.05, 1.1, 1.1], "the bleed of a whole picture is more of the canvas on every side");
    assert_eq!(layers(&scene).len(), parts.len(), "one element for each layer that is drawn");
}

#[test]
fn a_scene_of_no_layer_that_shows_has_no_elements() {
    assert!(parts_of(&scene_of(Vec::new())).is_empty());
    assert!(layers(&scene_of(vec![layer("", 1.0, None, 0.0), layer("/p/a.webp", 0.0, None, 0.0)])).is_empty());
}
