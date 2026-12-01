//! The painter of a plugin's scene (`chat_ui::scene_paint`, b2699) without a window: the spring that the layers hang on, where a layer lies and how far the pointer takes it, what is read of the colours of
//! a picture, and that the words of the Thread stay legible over the lightest and the darkest scene of the fixture in every look. The pictures of the fixture are drawn by the test
//! (`testkit::scene_plugin`), and a folder of pictures for the desk is written where `CURSIO_SCENE_PICS` names one.

use crate::chat_ui::scene_paint::{Spring, place, pull, share_for, tones_of};
use crate::layout::Rect;
use crate::plugin_scenes::{Follow, PictureFormat, SceneData, SceneLayer};
use crate::theme::{Appearance, Theme, contrast, luminance, over};
use gpui_kit::{Hsla, Rgba};
use std::path::PathBuf;

/// A frame at thirty a second, the pace the window asks for them at the most.
const FRAME: f32 = 1.0 / 30.0;

/// The card a Thread stands in with the reach it has past its room on every side, in points from the room's corner.
const CARD: Rect = Rect { x: -12.0, y: -36.0, w: 984.0, h: 712.0 };
/// A picture's size in pixels: only its proportions count.
const PICTURE: (f32, f32) = (160.0, 100.0);

fn layer(depth: f32) -> SceneLayer {
    SceneLayer { file: PathBuf::from("/nowhere/layer.png"), depth, bytes: 1, format: PictureFormat::Png, rest: 1.0, motion: None, bleed: 0.0, answer: Default::default(), frame: None, follows: None, pixels: 1, strokes: None }
}

/// A scene with the shift, the step the person lets it make and layers at the depths.
fn scene_of(parallax: (f32, f32), follow: Follow, depths: &[f32]) -> SceneData {
    SceneData { parallax, follow, layers: depths.iter().map(|depth| layer(*depth)).collect(), ..SceneData::sample("plugin", "scene", "Scene") }
}

fn covers(outer: Rect, inner: Rect) -> bool {
    outer.x <= inner.x + 0.01 && outer.y <= inner.y + 0.01 && outer.right() >= inner.right() - 0.01 && outer.bottom() >= inner.bottom() - 0.01
}

fn house() -> [(&'static str, Theme); 2] {
    [("Cursio Dark", Theme::new(Appearance::Dark)), ("Cursio Light", Theme::new(Appearance::Light))]
}

/// What a word reads on a solid colour: the word is laid on it first where it lets some through.
fn reads(word: Hsla, under: Hsla) -> f32 {
    contrast(over(word, under), under)
}

#[test]
fn the_spring_comes_to_its_target_with_the_hair_of_an_overshoot_and_is_then_exactly_there() {
    let target = [1.0, -0.5];
    let mut spring = Spring::default();
    let (mut beyond, mut seconds) = (0.0f32, 0.0f32);
    while !spring.is_at(target) {
        spring.advance(target, FRAME);
        seconds += FRAME;
        beyond = beyond.max(spring.at()[0] - target[0]);
        assert!(seconds < 2.0, "it is at rest within two seconds: at {:?} after {seconds:.2} s", spring.at());
    }
    assert_eq!(spring.at(), target, "at rest it is exactly where it was pulled to");
    assert!(seconds > 0.25, "it takes a moment, it does not jump: {seconds:.2} s");
    assert!(beyond > 0.0 && beyond < 0.03, "it settles with the hair of an overshoot and not a swing: {beyond:.4}");
    spring.advance(target, 1.0);
    assert_eq!(spring.at(), target, "at rest it stays");
    // Pulled to another target it goes there, and the one it left is not remembered.
    run(&mut spring, [0.0; 2], 2.0);
    assert_eq!(spring.at(), [0.0; 2], "and home again");
}

/// `seconds` of frames, each a thirtieth of a second, with the spring pulled towards `target`.
fn run(spring: &mut Spring, target: [f32; 2], seconds: f32) {
    for _ in 0..(seconds / FRAME).round() as usize {
        spring.advance(target, FRAME);
    }
}

#[test]
fn the_spring_goes_as_far_as_the_time_says_whatever_the_frames_were_and_no_frame_throws_it() {
    let target = [1.0, 1.0];
    let (mut fine, mut coarse, mut one) = (Spring::default(), Spring::default(), Spring::default());
    for _ in 0..24 {
        fine.advance(target, 1.0 / 120.0);
    }
    for _ in 0..6 {
        coarse.advance(target, FRAME);
    }
    one.advance(target, 0.2);
    assert!(fine.at()[0] > 0.2 && fine.at()[0] < 0.95, "a fifth of a second on its way: {}", fine.at()[0]);
    for axis in 0..2 {
        assert!((fine.at()[axis] - coarse.at()[axis]).abs() < 0.01, "frames of 8 ms or 33 ms: {:?} and {:?}", fine.at(), coarse.at());
        assert!((fine.at()[axis] - one.at()[axis]).abs() < 0.01, "or one of 200 ms: {:?} and {:?}", fine.at(), one.at());
    }
    // A window that was not drawn for a minute: the frame that comes after it moves the spring as far as a quarter of a second does, and no further.
    let (mut late, mut quarter) = (Spring::default(), Spring::default());
    late.advance(target, 60.0);
    quarter.advance(target, 0.25);
    assert_eq!(late, quarter, "a long frame is held to a quarter of a second");
    // No time, or time that goes backwards, moves nothing.
    let mut still = Spring::default();
    still.advance(target, 0.0);
    still.advance(target, -3.0);
    assert_eq!(still, Spring::default());
}

#[test]
fn the_pointer_pulls_across_the_room_from_its_middle_and_only_as_far_as_the_person_is_awake() {
    let room = (1000.0, 600.0);
    assert_eq!(pull(None, room, 1.0), [0.0; 2], "no pointer, no pull");
    assert_eq!(pull(Some((500.0, 300.0)), room, 1.0), [0.0; 2], "the middle of the room pulls nowhere");
    assert_eq!(pull(Some((0.0, 0.0)), room, 1.0), [-1.0, -1.0], "the corner pulls as far as it can");
    assert_eq!(pull(Some((1000.0, 600.0)), room, 1.0), [1.0, 1.0], "and the opposite one the other way");
    assert_eq!(pull(Some((750.0, 150.0)), room, 1.0), [0.5, -0.5], "half way is half the pull");
    assert_eq!(pull(Some((1000.0, 600.0)), room, 0.5), [0.5, 0.5], "half awake, half of it");
    assert_eq!(pull(Some((1000.0, 600.0)), room, 0.0), [0.0; 2], "a person who is not at the window pulls nothing");
    assert_eq!(pull(Some((-40.0, 900.0)), room, 1.0), [-1.0, 1.0], "outside the room it pulls as far as the edge does and no further");
    assert_eq!(pull(Some((10.0, 10.0)), (0.0, 600.0), 1.0), [0.0; 2], "a room that has no width pulls nowhere");
}

#[test]
fn a_layer_covers_the_card_wherever_the_spring_takes_it_and_keeps_the_proportions_of_its_picture() {
    for follow in Follow::ALL {
        for parallax in [(14.0, 9.0), (-14.0, 9.0), (14.0, -9.0), (0.0, 0.0), (40.0, 40.0), (-40.0, -40.0)] {
            let scene = scene_of(parallax, follow, &[0.0, 1.0, 3.0, 8.0]);
            for layer in &scene.layers {
                // The corners of the spring's range, and a hair past them: the spring swings a little past its target.
                for at in [[0.0, 0.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [0.37, -0.81], [1.01, 1.01], [-1.01, -1.01]] {
                    let rect = place(CARD, layer, &scene, PICTURE, at).expect("a picture that has a size");
                    assert!(covers(rect, CARD), "{follow:?} {parallax:?} depth {}: {rect:?} covers {CARD:?} at {at:?}", layer.depth);
                    assert!((rect.w / rect.h - PICTURE.0 / PICTURE.1).abs() < 1e-3, "{follow:?} {parallax:?}: the picture keeps its proportions: {rect:?}");
                }
            }
        }
    }
    let scene = scene_of((14.0, 9.0), Follow::Normal, &[0.0]);
    assert_eq!(place(CARD, &scene.layers[0], &scene, (0.0, 100.0), [0.0; 2]), None, "a picture of no width has no place");
    assert_eq!(place(CARD, &scene.layers[0], &scene, (160.0, 0.0), [0.0; 2]), None, "nor one of no height");
}

#[test]
fn deeper_layers_follow_the_pointer_further_and_the_first_step_stands_still() {
    let scene = scene_of((14.0, 9.0), Follow::Normal, &[0.0, 1.0, 3.0]);
    let at = |scene: &SceneData, spring: [f32; 2]| -> Vec<Rect> { scene.layers.iter().map(|layer| place(CARD, layer, scene, PICTURE, spring).expect("a place")).collect() };
    let rest = at(&scene, [0.0; 2]);
    // The pointer at the right: each layer is moved to the right by its depth times the shift of a step.
    let right = at(&scene, [1.0, 0.0]);
    assert_eq!(right[0], rest[0], "a layer of depth 0 never moves");
    assert!((right[1].x - rest[1].x - 14.0).abs() < 1e-3 && right[1].y == rest[1].y, "one step deep: 14 points across and none down: {:?} from {:?}", right[1], rest[1]);
    assert!((right[2].x - rest[2].x - 42.0).abs() < 1e-3 && right[2].y == rest[2].y, "three steps deep: three times that: {:?} from {:?}", right[2], rest[2]);
    // At the top left, the other way; at the foot, down.
    let top_left = at(&scene, [-1.0, -1.0]);
    assert!((top_left[2].x - rest[2].x + 42.0).abs() < 1e-3 && (top_left[2].y - rest[2].y + 27.0).abs() < 1e-3, "towards the pointer at the top left: {:?} from {:?}", top_left[2], rest[2]);
    let low = at(&scene, [0.0, 1.0]);
    assert!((low[1].y - rest[1].y - 9.0).abs() < 1e-3 && (low[2].y - rest[2].y - 27.0).abs() < 1e-3, "down for a pointer at the foot");
    // A half pull is half the way.
    let half = at(&scene, [0.5, 0.0]);
    assert!((half[2].x - rest[2].x - 21.0).abs() < 1e-3, "half the pull, half the way");
    // A shift of less than nothing goes against the pointer.
    let against = scene_of((-14.0, -9.0), Follow::Normal, &[0.0, 1.0, 3.0]);
    let (rest_against, right_against) = (at(&against, [0.0; 2]), at(&against, [1.0, 1.0]));
    assert!((right_against[2].x - rest_against[2].x + 42.0).abs() < 1e-3 && (right_against[2].y - rest_against[2].y + 27.0).abs() < 1e-3, "away from a pointer at the right and the foot");
    // What the person lets it make is a share of that, and none leaves every layer where it lies, covering the card with no more than it needs.
    for (follow, per_step) in [(Follow::Subtle, 7.0), (Follow::Normal, 14.0), (Follow::Deep, 25.2)] {
        let scene = scene_of((14.0, 9.0), follow, &[0.0, 1.0, 3.0]);
        let (rest, right) = (at(&scene, [0.0; 2]), at(&scene, [1.0, 0.0]));
        assert!((right[2].x - rest[2].x - 3.0 * per_step).abs() < 1e-3, "{follow:?}: {per_step} points a step");
    }
    let off = scene_of((14.0, 9.0), Follow::Off, &[0.0, 1.0, 3.0]);
    let (rest_off, right_off) = (at(&off, [0.0; 2]), at(&off, [1.0, 1.0]));
    assert_eq!(rest_off, right_off, "turned off, the layers do not move");
    assert!(rest_off.iter().all(|rect| *rect == rest_off[0]), "and none of them reaches past the card more than the others: all are laid alike");
    assert!(!off.travels() && scene.travels(), "a scene that is turned off has no use for the pointer");
    assert!(!scene_of((0.0, 0.0), Follow::Normal, &[0.0, 3.0]).travels(), "nor one with no shift");
    assert!(!scene_of((14.0, 9.0), Follow::Normal, &[0.0, 0.0]).travels(), "nor one whose layers all stand still");
}

/// A picture of `width` by `height` of one colour, as the window holds the pixels: blue, green, red and alpha.
fn flat(width: usize, height: usize, bgra: [u8; 4]) -> Vec<u8> {
    bgra.iter().copied().cycle().take(width * height * 4).collect()
}

#[test]
fn the_colours_of_a_picture_are_read_by_blocks_and_a_block_that_is_see_through_is_not_a_place() {
    let mut bytes = flat(64, 48, [10, 10, 10, 255]);
    let tones = tones_of(&bytes, 64, 48);
    assert_eq!(tones.len(), 16 * 12, "sixteen blocks across and twelve down");
    assert!(tones.iter().all(|tone| (tone.a - 1.0).abs() < 1e-4), "an opaque picture is opaque in every block");
    // One white pixel is not a place: the words are read against what is round them, and its block is dark.
    let at = (5 * 64 + 5) * 4;
    bytes[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
    assert!(tones_of(&bytes, 64, 48).iter().all(|tone| luminance(*tone) < 0.02), "a lone bright pixel makes no bright block");
    // The right half see-through: no block of it is a place.
    let mut half = flat(64, 48, [10, 10, 10, 255]);
    for y in 0..48 {
        for x in 32..64 {
            half[(y * 64 + x) * 4 + 3] = 0;
        }
    }
    assert_eq!(tones_of(&half, 64, 48).len(), 8 * 12, "the see-through half has none");
    // A picture that is half see-through everywhere has the colour it has and half the alpha.
    let faint = tones_of(&flat(64, 48, [10, 20, 30, 128]), 64, 48);
    assert!(faint.iter().all(|tone| (tone.a - 128.0 / 255.0).abs() < 0.01), "half the alpha");
    let rgb = faint[0].to_rgb();
    assert!((rgb.b - 10.0 / 255.0).abs() < 0.01 && (rgb.g - 20.0 / 255.0).abs() < 0.01 && (rgb.r - 30.0 / 255.0).abs() < 0.01, "the bytes are blue, green, red and alpha: {rgb:?}");
    // A picture with fewer pixels than blocks is read in the pixels it has, and what is not a picture has no colours.
    assert_eq!(tones_of(&flat(5, 3, [1, 2, 3, 255]), 5, 3).len(), 15);
    assert!(tones_of(&bytes, 0, 48).is_empty() && tones_of(&bytes, 64, 0).is_empty(), "no size, no colours");
    assert!(tones_of(&bytes[..100], 64, 48).is_empty(), "bytes that are too few for the size say nothing");
}

#[test]
fn a_veil_in_the_colour_of_the_pane_over_the_pictures_leaves_exactly_the_share_of_them_that_was_measured() {
    // The window paints the layers and then a veil of the pane's colour with `1 - share` of itself; the measure is made on the pictures with `share` of their alpha over the pane. They are the same colour.
    for (name, theme) in house() {
        let pane = crate::chat_ui::pane(theme);
        for (colour, alpha) in [(Rgba { r: 0.8, g: 0.7, b: 0.3, a: 1.0 }, 1.0f32), (Rgba { r: 0.1, g: 0.5, b: 0.9, a: 1.0 }, 0.6), (Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, 0.25)] {
            let picture = Hsla::from(colour);
            for share in [0.0f32, 0.25, 0.5, 0.95, 1.0] {
                let painted = over(Hsla { a: 1.0 - share, ..pane }, over(Hsla { a: alpha, ..picture }, pane)).to_rgb();
                let measured = over(Hsla { a: alpha * share, ..picture }, pane).to_rgb();
                assert!((painted.r - measured.r).abs() < 1e-3 && (painted.g - measured.g).abs() < 1e-3 && (painted.b - measured.b).abs() < 1e-3, "{name}: share {share}, alpha {alpha}: {painted:?} against {measured:?}");
            }
        }
    }
}

#[test]
fn a_scene_that_has_no_colours_to_read_is_shown_whole_and_one_the_words_cannot_bear_is_not_shown() {
    for (name, theme) in house() {
        assert_eq!(share_for(&theme, &[]), 1.0, "{name}: nothing to read, nothing to hold back");
    }
    // A picture that is the pane's own colour is borne whole; white on a dark look and black on a light one are borne not at all.
    let dark = Theme::new(Appearance::Dark);
    let light = Theme::new(Appearance::Light);
    let white = Hsla::from(Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 });
    let black = Hsla::from(Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
    let own = |theme: &Theme| Hsla { a: 1.0, ..crate::chat_ui::pane(*theme) };
    assert_eq!(share_for(&dark, &[own(&dark)]), 1.0, "the pane's own colour changes nothing");
    assert_eq!(share_for(&light, &[own(&light)]), 1.0);
    assert!(share_for(&dark, &[white]) < 0.25, "a white scene on the dark look: {}", share_for(&dark, &[white]));
    assert!(share_for(&light, &[black]) < 0.25, "a black scene on the light look: {}", share_for(&light, &[black]));
    assert_eq!(share_for(&dark, &[black]), 1.0, "black on the dark look is as dark as it gets and the words read on it");
    assert_eq!(share_for(&light, &[white]), 1.0, "and white on the light look");
}

#[cfg(feature = "offscreen")]
mod fixture {
    use super::*;
    use crate::testkit::scene_plugin::{self, Fixture, NIGHT, PALE, bgra_of};
    use crate::theme::schemes;

    /// The scene as the window stacks it over `card` with the spring at `at`, sampled on a lattice of `cols` by `rows` points of the card: the colour (straight) and the alpha of each, the layers laid from
    /// the back to the front, each in the box that `place` gives it.
    pub fn stacked(scene: &SceneData, card: Rect, at: [f32; 2], cols: usize, rows: usize) -> Vec<[f32; 4]> {
        let layers: Vec<(Vec<u8>, usize, usize, Rect)> = scene
            .layers
            .iter()
            .map(|layer| {
                let (bytes, width, height) = bgra_of(&layer.file);
                let rect = place(card, layer, scene, (width as f32, height as f32), at).expect("a picture that has a size");
                (bytes, width, height, rect)
            })
            .collect();
        let mut cells = Vec::with_capacity(cols * rows);
        for row in 0..rows {
            for col in 0..cols {
                let (x, y) = (card.x + (col as f32 + 0.5) / cols as f32 * card.w, card.y + (row as f32 + 0.5) / rows as f32 * card.h);
                // Premultiplied, so that a layer laid over another is a sum.
                let mut seen = [0.0f32; 4];
                for (bytes, width, height, rect) in &layers {
                    if x < rect.x || y < rect.y || x >= rect.right() || y >= rect.bottom() {
                        continue;
                    }
                    let (across, down) = (((x - rect.x) / rect.w * *width as f32) as usize, ((y - rect.y) / rect.h * *height as f32) as usize);
                    let first = (down.min(height - 1) * width + across.min(width - 1)) * 4;
                    let alpha = f32::from(bytes[first + 3]) / 255.0;
                    let top = [f32::from(bytes[first + 2]) / 255.0 * alpha, f32::from(bytes[first + 1]) / 255.0 * alpha, f32::from(bytes[first]) / 255.0 * alpha, alpha];
                    for part in 0..4 {
                        seen[part] = top[part] + seen[part] * (1.0 - alpha);
                    }
                }
                cells.push(if seen[3] > 0.0 { [seen[0] / seen[3], seen[1] / seen[3], seen[2] / seen[3], seen[3]] } else { [0.0; 4] });
            }
        }
        cells
    }

    /// What the pictures of a scene are from every layer, the colours of all their blocks (what the window measures).
    pub fn tones(scene: &SceneData) -> Vec<Hsla> {
        scene.layers.iter().flat_map(|layer| {
            let (bytes, width, height) = bgra_of(&layer.file);
            tones_of(&bytes, width, height)
        }).collect()
    }

    /// The scene over the pane in the look `theme` with `share` of the pictures left by the veil, as 16 by 12 blocks of the card: the mean colour of each block, which is what a word is read against.
    pub fn blocks(scene: &SceneData, theme: &Theme, share: f32) -> Vec<Hsla> {
        let (cols, rows) = (96usize, 72usize);
        let cells = stacked(scene, CARD, [0.0; 2], cols, rows);
        let ground = crate::chat_ui::pane(*theme).to_rgb();
        let (across, down) = (cols / 16, rows / 12);
        let mut blocks = Vec::new();
        for block_row in 0..12 {
            for block_col in 0..16 {
                let mut mean = [0.0f32; 3];
                for row in block_row * down..(block_row + 1) * down {
                    for col in block_col * across..(block_col + 1) * across {
                        let cell = cells[row * cols + col];
                        let own = share * cell[3];
                        mean[0] += ground.r * (1.0 - own) + cell[0] * own;
                        mean[1] += ground.g * (1.0 - own) + cell[1] * own;
                        mean[2] += ground.b * (1.0 - own) + cell[2] * own;
                    }
                }
                let count = (across * down) as f32;
                blocks.push(Hsla::from(Rgba { r: mean[0] / count, g: mean[1] / count, b: mean[2] / count, a: 1.0 }));
            }
        }
        blocks
    }

    /// Every look there is: the two of the house and each scheme.
    pub fn looks() -> Vec<(String, Theme)> {
        house().into_iter().map(|(name, theme)| (name.to_string(), theme)).chain(schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme)))).collect()
    }

    pub fn install(name: &str) -> Fixture {
        scene_plugin::install(name)
    }

    pub const LIGHTEST: &str = PALE;
    pub const DARKEST: &str = NIGHT;
}

#[cfg(feature = "offscreen")]
#[test]
fn the_words_of_the_thread_read_over_the_lightest_and_the_darkest_scene_in_every_look_and_a_scene_that_suits_the_look_shows() {
    let plugin = fixture::install("scene-paint-legible");
    let (lightest, darkest) = (plugin.scene(fixture::LIGHTEST), plugin.scene(fixture::DARKEST));
    let tones = [(&lightest, fixture::tones(&lightest)), (&darkest, fixture::tones(&darkest))];
    assert!(tones.iter().all(|(_, tones)| !tones.is_empty()), "both scenes have colours to read");
    let mut checked = 0;
    for (name, theme) in fixture::looks() {
        let ground = crate::chat_ui::pane(theme);
        for (scene, tones) in &tones {
            let share = share_for(&theme, tones);
            assert!((0.0..=1.0).contains(&share), "{name}: {}: a share is a share: {share}", scene.id);
            // The check is made on the scene as it is stacked over the card (layers in their boxes, over one another, blocks of the card), which is not how the share was found (the blocks of each picture).
            for (at, block) in fixture::blocks(scene, &theme, share).into_iter().enumerate() {
                for (word_name, word) in [("text", theme.text), ("dim", theme.text_dim), ("faint", theme.text_faint)] {
                    let held = reads(word, block);
                    let asked = reads(word, ground).min(crate::theme::FAINT_LEAST);
                    assert!(held + 0.02 >= asked, "{name}: {}: the {word_name} words read {held:.2} over block {at} with {share:.2} of the scene, and ask {asked:.2}", scene.id);
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, fixture::looks().len() * 2 * 16 * 12 * 3, "every block of both scenes was looked at in every look, for the three words");
    // The scene that suits the look shows: the darkest on the dark look and the lightest on the light one come up to a good part of what they are.
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    let share = |theme: &Theme, scene: &str| share_for(theme, &tones.iter().find(|(known, _)| known.id == scene).expect("a scene of the fixture").1);
    let (night_on_dark, pale_on_dark) = (share(&dark, fixture::DARKEST), share(&dark, fixture::LIGHTEST));
    let (night_on_light, pale_on_light) = (share(&light, fixture::DARKEST), share(&light, fixture::LIGHTEST));
    assert!(night_on_dark >= 0.9 && pale_on_light >= 0.9, "a scene that suits its look shows whole: the dark one on the dark look {night_on_dark:.2}, the light one on the light look {pale_on_light:.2}");
    // The one that does not suit shows quietly, which is what keeps the words of the Thread readable over it without a second picture of the same scene.
    assert!(pale_on_dark < night_on_dark - 0.3, "the light scene on the dark look is quieter than the dark one: {pale_on_dark:.2} against {night_on_dark:.2}");
    assert!(night_on_light < pale_on_light - 0.3, "the dark scene on the light look is quieter than the light one: {night_on_light:.2} against {pale_on_light:.2}");
}

/// The pictures that show a scene in the two looks of the house at one crop, 960 by 640 points, with the pictures of the fixture's two scenes at rest (what a window that asked for less motion draws) and with the pointer at
/// 620, 330 and the spring settled, and bars in the colours of the text, the dim words and the faint words where the greeting, its line, the card of the composer and the hint at the foot stand. Written only where
/// `CURSIO_SCENE_PICS` names a folder; the pixels are the painter's own arithmetic (`place`, `share_for` and the veil), so they show the colours, the depth and the veil, and not the window's own antialiasing.
#[cfg(feature = "offscreen")]
#[test]
fn the_pictures_of_the_scenes_are_written_where_a_folder_is_named() {
    let Ok(folder) = std::env::var("CURSIO_SCENE_PICS") else { return };
    std::fs::create_dir_all(&folder).expect("the folder of the pictures");
    let plugin = fixture::install("scene-paint-pictures");
    let size = (960u32, 640u32);
    let room = Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32);
    let spring = pull(Some((620.0, 330.0)), (size.0 as f32, size.1 as f32), 1.0);
    let mut written = 0;
    for (look, theme) in [("dark", Theme::new(Appearance::Dark)), ("light", Theme::new(Appearance::Light))] {
        let ground = crate::chat_ui::pane(theme);
        let bars = [
            (300u32, 252u32, 360u32, 22u32, theme.text, false),
            (340, 292, 280, 10, theme.text_dim, false),
            (220, 352, 520, 84, Hsla { a: theme.text_faint.a * 0.5, ..theme.text_faint }, true),
            (380, 596, 200, 8, theme.text_faint, false),
        ];
        // What a picture shows: the scene, how much of it shows over the look, and where the spring is.
        type Shown = (std::sync::Arc<SceneData>, f32, [f32; 2]);
        let mut pictures: Vec<(String, Option<Shown>)> = vec![("plain".to_string(), None)];
        for id in [fixture::LIGHTEST, fixture::DARKEST] {
            let scene = plugin.scene(id);
            let share = share_for(&theme, &fixture::tones(&scene));
            pictures.push((format!("{id}_still"), Some((scene.clone(), share, [0.0; 2]))));
            pictures.push((format!("{id}_moving"), Some((scene, share, spring))));
        }
        for (key, scene) in &pictures {
            let cells = scene.as_ref().map(|(scene, _, at)| fixture::stacked(scene, room, *at, size.0 as usize, size.1 as usize));
            let share = scene.as_ref().map_or(0.0, |(_, share, _)| *share);
            let mut image = image::RgbaImage::new(size.0, size.1);
            let under = ground.to_rgb();
            for y in 0..size.1 {
                for x in 0..size.0 {
                    let mut tone = Hsla::from(Rgba { a: 1.0, ..under });
                    if let Some(cells) = &cells {
                        let cell = cells[(y * size.0 + x) as usize];
                        tone = over(Hsla::from(Rgba { r: cell[0], g: cell[1], b: cell[2], a: cell[3] * share }), tone);
                    }
                    for (left, top, w, h, ink, frame) in bars {
                        if x >= left && x < left + w && y >= top && y < top + h && !(frame && x > left && x + 1 < left + w && y > top && y + 1 < top + h) {
                            tone = over(ink, tone);
                        }
                    }
                    let rgb = tone.to_rgb();
                    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
                    image.put_pixel(x, y, image::Rgba([byte(rgb.r), byte(rgb.g), byte(rgb.b), 255]));
                }
            }
            image.save(std::path::Path::new(&folder).join(format!("{key}_{look}.png"))).expect("the picture is written");
            written += 1;
        }
    }
    assert_eq!(written, 10, "five pictures in each of the two looks");
}


#[test]
fn a_picture_with_a_bleed_is_placed_so_that_what_the_room_shows_of_it_lies_where_it_would_without_one() {
    let plain = scene_of((0.0, 0.0), Follow::Normal, &[0.0]);
    let bled = |bleed: f32, picture: (f32, f32)| {
        let mut scene = scene_of((0.0, 0.0), Follow::Normal, &[0.0]);
        scene.layers[0].bleed = bleed;
        place(CARD, &scene.layers[0], &scene, picture, [0.0; 2]).expect("a picture with a size")
    };
    let without = place(CARD, &plain.layers[0], &plain, PICTURE, [0.0; 2]).expect("a picture with a size");
    // The picture of a bleed of a tenth is a fifth wider and higher than the window's own, and its middle is where the window's would be.
    let held = 1.2;
    let with = bled(0.1, (PICTURE.0 * held, PICTURE.1 * held));
    assert!((with.w - without.w * held).abs() < 0.01 && (with.h - without.h * held).abs() < 0.01, "{with:?} against {without:?}");
    let (a, b) = ((with.x + with.w / 2.0, with.y + with.h / 2.0), (without.x + without.w / 2.0, without.y + without.h / 2.0));
    assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "the middle stays: {a:?} {b:?}");
    // What the window shows of it is the part that has the window's proportions: the margin is a tenth of that part on each side.
    let (left, top) = ((without.x - with.x) / without.w, (without.y - with.y) / without.h);
    assert!((left - 0.1).abs() < 1e-3 && (top - 0.1).abs() < 1e-3, "{left} {top}");
    assert!(covers(with, without), "the picture with a bleed covers all that the one without did");
}
