//! What the card of the scenes keeps of the pictures behind its tiles (b4900): each at the size of a tile and not at the size of its file, and none in the cache of the pictures that are drawn at their own size.
//! The plugin is the fixture of `scene_card` (two scenes, five layers); its pictures are made big after the scenes were read, as a plugin's own may be, and the card draws what the files hold.

use super::*;
use crate::chat_ui::backdrops;
use crate::chat_ui::scene_card::{SceneCard, pictures_held, pictures_weight, tile_room};
use crate::config::ThreadBackground;
use crate::testkit::scene_plugin::{self, Fixture};
use std::path::{Path, PathBuf};

/// The plugin's scenes given to the list for the length of a test, and none when the guard goes.
pub(super) struct Given {
    pub(super) plugin: Fixture,
}

impl Given {
    pub(super) fn scenes(name: &str) -> Given {
        let plugin = scene_plugin::install(name);
        backdrops::set_scenes(plugin.scenes.clone());
        Given { plugin }
    }

    /// Every file of every layer of the plugin's scenes.
    fn files(&self) -> Vec<PathBuf> {
        self.plugin.scenes.iter().flat_map(|scene| scene.layers.iter().map(|layer| layer.file.clone())).collect()
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
        backdrops::set_preview(None);
    }
}

/// A picture of a plugin's own, `width` by `height` pixels: squares of two colours, which a PNG holds in a few kilobytes.
fn big(path: &Path, width: u32, height: u32) {
    let squares = image::RgbaImage::from_fn(width, height, |x, y| image::Rgba(if (x / 100 + y / 100) % 2 == 0 { [200, 80, 40, 255] } else { [30, 60, 160, 255] }));
    squares.save(path).expect("a picture is written");
}

pub(super) fn card_in_a_window(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SceneCard>) {
    let guard = lock_window();
    backdrops::set_preview(None);
    let theme = Theme::new(Appearance::Dark);
    let (handle, card) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_window, cx| cx.new(|cx| SceneCard::new(theme, ThreadBackground::Glyphs, None, cx))).expect("a window")
    });
    (guard, handle, card)
}

/// The pictures of the tiles are read in the background: frames are drawn until they are in.
pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    drawn(cx, handle);
    for _ in 0..4 {
        cx.run_until_parked();
        drawn(cx, handle);
    }
}

#[gpui_kit::test]
fn the_card_keeps_the_pictures_of_its_tiles_at_the_size_of_a_tile_and_none_at_the_size_of_its_file(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-small-window");
    let files = given.files();
    assert_eq!(files.len(), 5, "the five layers of the fixture's two scenes");
    for file in &files {
        big(file, 1600, 1000);
    }
    let (_guard, handle, _card) = card_in_a_window(cx);
    settle(cx, handle);
    let scale = cx.update_window(handle, |_, window, _| window.scale_factor() * crate::scale::factor()).expect("the window is open");
    let (room_width, room_height) = tile_room(scale);
    let held = cx.update(|cx| pictures_held(cx));
    for file in &files {
        let sizes: Vec<(u32, u32)> = held.iter().filter(|(held, _)| held == file).map(|(_, size)| *size).collect();
        assert_eq!(sizes.len(), 1, "{}: the card holds the picture once", file.display());
        let (width, height) = sizes[0];
        assert!(width <= room_width && height <= room_height * 2, "{}: kept at {width} by {height} pixels, which is the room of a tile ({room_width} by {room_height}) and not the 1600 by 1000 of its file", file.display());
        assert!(width >= room_width || height >= room_height, "{}: and not smaller than its tile can show", file.display());
        assert!(!cx.update(|cx| crate::picture_cache::holds(cx, file)), "{}: no copy of it at the size of its file is held by the cache of the pictures that are drawn so", file.display());
    }
    let weight = cx.update(|cx| pictures_weight(cx));
    let whole = files.len() * 1600 * 1000 * 4;
    assert!(weight * 20 < whole, "the card holds {weight} bytes of pixels where its files' own size would be {whole}");
}

#[gpui_kit::test]
fn a_card_that_draws_a_picture_again_does_not_read_it_again(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-small-again");
    let files = given.files();
    for file in &files {
        big(file, 1200, 800);
    }
    let (_guard, handle, _card) = card_in_a_window(cx);
    settle(cx, handle);
    let before = cx.update(|cx| pictures_held(cx));
    assert_eq!(before.len(), files.len(), "every picture is in");
    // The files are gone: what is drawn now is drawn from what the card holds, as the next frame of a card that stays open is.
    for file in &files {
        std::fs::remove_file(file).expect("a picture taken away");
    }
    settle(cx, handle);
    let after = cx.update(|cx| pictures_held(cx));
    assert_eq!(after.len(), before.len(), "the pictures are still held, and none of them was asked for from the files again");
}
