//! The thumbnail of a scene that is cut into PARTS (`SceneData::canvas`). The layers of such a scene are not whole pictures that a tile can cover: each is a part of the canvas and lies in the frame that its table gives
//! it, so the tile lays the canvas as the Thread does (covering the box, in the middle) and each part in its frame, at rest and with no pull of the hand. A part with no picture (a node) carries others and draws
//! nothing. A part that is under a point square in the tile is not read at all: the tile could not show it, and a scene of sixty layers would read sixty files for each of twenty tiles. A part is kept at
//! the size its frame has in a tile and no larger (`small`), not at the size of its file.

use super::{TILE, small};
use crate::design::Form;
use crate::picture_cache::Picture;
use crate::plugin_scenes::SceneData;
use crate::plugin_scenes::nest::{DEFAULT_ASPECT, frame_of};
use crate::scale;
use gpui_kit::{AnyElement, Bounds, Corners, IntoElement, ParentElement, Styled, canvas, div, point, px, size};
use std::path::PathBuf;

/// The area, in real points, under which a part is left out of the tile.
const SMALLEST: f32 = 1.0;

/// One layer of the tile: the file of its picture, how much of it shows at rest, and the frame it lies in on the canvas (`[x, y, width, height]`, in shares of the canvas's width and height).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub file: PathBuf,
    pub rest: f32,
    pub frame: [f32; 4],
}

/// The layers that the tile draws, from the back to the front: those that show something at rest and have a picture.
pub fn parts_of(scene: &SceneData) -> Vec<Part> {
    scene
        .layers
        .iter()
        .filter(|layer| layer.rest > 0.0 && !layer.is_node())
        .map(|layer| Part { file: layer.file.clone(), rest: layer.rest.min(1.0), frame: frame_of(layer) })
        .collect()
}

/// Where the canvas lies in a box `width` across and `height` down, as `[x, y, width, height]` from the box's corner: as large as it must be to cover the box, in the middle of it. An `aspect` that is not a
/// shape (nought, below nought, not a number) is the shape of a picture of the window. None of it where a number would not be one.
pub fn cover(width: f32, height: f32, aspect: f32) -> [f32; 4] {
    let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { DEFAULT_ASPECT };
    if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
        return [0.0; 4];
    }
    let high = (width / aspect).max(height);
    let wide = high * aspect;
    let at = [(width - wide) / 2.0, (height - high) / 2.0, wide, high];
    // A box or a shape that is too large for a number leaves nothing to draw.
    if at.iter().all(|number| number.is_finite()) { at } else { [0.0; 4] }
}

/// Where a part lies in the box: its `frame` (shares of the canvas) on the `canvas` as `cover` laid it.
pub fn lies(canvas: [f32; 4], frame: [f32; 4]) -> [f32; 4] {
    [canvas[0] + frame[0] * canvas[2], canvas[1] + frame[1] * canvas[3], frame[2] * canvas[2], frame[3] * canvas[3]]
}

/// The first scene with a still picture, before the theme has files. Only the decoded, checked resources of the import plan are used.
/// Sample one layer at a time into a tile of fixed size. Even a very wide canvas cannot make us allocate the offscreen parts.
pub(crate) fn file_preview(plan: &crate::thread_theme::import::Plan, points: (f32, f32)) -> Option<std::sync::Arc<gpui_kit::Image>> {
    use image::{Pixel, RgbaImage, imageops};
    let scene = plan.checked.scenes.iter().find(|scene| scene.layers.iter().any(|layer| !layer.picture.is_empty() && layer.opacity.unwrap_or(1.0) > 0.0))?;
    let (w, h) = small::room_in_pixels(points, 2.0);
    let mut tile = RgbaImage::new(w, h);
    for layer in &scene.layers {
        let opacity = layer.opacity.unwrap_or(1.0);
        if layer.picture.is_empty() || opacity <= 0.0 {
            continue;
        }
        let picture = plan.checked.pictures.iter().find(|picture| picture.name == layer.picture)?;
        let rgba = image::load_from_memory(&picture.bytes).ok()?.into_rgba8();
        let [x, y, width, height] = match scene.canvas {
            Some(aspect) => lies(cover(w as f32, h as f32, aspect), crate::plugin_scenes::nest::picture_frame(layer.frame, layer.bleed.unwrap_or_default())),
            None => cover(w as f32, h as f32, rgba.width() as f32 / rgba.height() as f32),
        };
        for (col, row, pixel) in tile.enumerate_pixels_mut() {
            let (u, v) = ((col as f32 + 0.5 - x) / width, (row as f32 + 0.5 - y) / height);
            if let Some(mut over) = imageops::sample_bilinear(&rgba, u, v) {
                over[3] = (f32::from(over[3]) * opacity).round() as u8;
                pixel.blend(&over);
            }
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    tile.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(std::sync::Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, png.into_inner())))
}

/// The elements of the tile for a scene with parts, one for each layer that shows at rest: each its own opacity, and a canvas that lays the picture in its frame once the picture is read.
pub fn layers(scene: &SceneData) -> Vec<AnyElement> {
    let aspect = scene.canvas.unwrap_or(DEFAULT_ASPECT);
    parts_of(scene)
        .into_iter()
        .map(|part| {
            let Part { file, rest, frame } = part;
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .opacity(rest)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, cx| {
                            let [x, y, width, height] = lies(cover(f32::from(bounds.size.width), f32::from(bounds.size.height), aspect), frame);
                            let area = width * height;
                            if area.is_nan() || area < SMALLEST {
                                return;
                            }
                            // A picture that is being read comes in a later frame; one that cannot be read is a part left out. It is kept at the size its frame has in a tile (`small`), not at the
                            // size of this box, so that a narrower window does not read it again.
                            let [_, _, frame_width, frame_height] = lies(cover(TILE.0, TILE.1, aspect), frame);
                            let Picture::Ready(image) = small::filling(&file, (frame_width, frame_height), window, cx) else { return };
                            let at = Bounds::new(point(bounds.origin.x + px(x), bounds.origin.y + px(y)), size(px(width), px(height)));
                            let _ = window.paint_image(bounds, at, Corners::all(scale::px(Form::Mark.corner().points())), image, 0, false);
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .into_any_element()
        })
        .collect()
}

#[cfg(test)]
#[path = "thumb_tests.rs"]
mod tests;
