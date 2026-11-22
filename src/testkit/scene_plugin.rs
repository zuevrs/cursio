//! Tests only: a plugin that gives two scenes, written into a folder of the test's own with its pictures drawn by the test (b2699). It is data only (no `run`), as a plugin that gives scenes may be, and
//! it is read the way the window reads a plugin of its own computer (`plugin_scenes::scenes_on`), so what a test paints is what the window would be given. Nothing of it comes from anywhere else.
//!
//! The two scenes are the extremes of what a scene may be, for the tests that say the words of the Thread stay legible over any scene: `PALE` is the lightest (a pale sky, pale hills and a pale
//! field in front, three layers) and `NIGHT` the darkest (a night sky with a few stars and a black row of pines, two layers). The pictures are small (160 by 100 pixels), which is all a test needs.

use crate::plugin_host::{ApprovalStore, discover_one};
use crate::plugin_proto::BACKGROUNDS_SINCE;
use crate::plugin_scenes::{SceneData, scenes_on};
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The plugin's id.
pub const PLUGIN: &str = "scene-fixture";
/// The id of the lightest scene and of the darkest.
pub const PALE: &str = "pale-morning";
pub const NIGHT: &str = "night-pines";

/// The size of every picture, in pixels.
pub const WIDTH: u32 = 160;
pub const HEIGHT: u32 = 100;

/// A colour between two, `along` of the way (0 to 1).
fn between(from: [u8; 3], to: [u8; 3], along: f32) -> [u8; 3] {
    let part = |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * along.clamp(0.0, 1.0)).round() as u8;
    [part(from[0], to[0]), part(from[1], to[1]), part(from[2], to[2])]
}

/// A picture drawn pixel by pixel: `pixel` is given the column and the row and says the colour with its alpha.
fn drawn(pixel: impl Fn(u32, u32) -> [u8; 4]) -> image::RgbaImage {
    image::RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| image::Rgba(pixel(x, y)))
}

/// A ridge across the picture: its height at the column `x`, as a share of the picture's height, from `base` with `rise` of a wave that has `waves` of them across and begins at `phase`.
fn ridge(x: u32, base: f32, rise: f32, waves: f32, phase: f32) -> f32 {
    (base + rise * (x as f32 / WIDTH as f32 * std::f32::consts::TAU * waves + phase).sin()) * HEIGHT as f32
}

/// The pictures of both scenes, by the path under the plugin's folder: (path, picture).
fn pictures() -> Vec<(&'static str, image::RgbaImage)> {
    let down = |y: u32| y as f32 / (HEIGHT - 1) as f32;
    vec![
        // The pale scene: a sky from white to peach, hills of a pale green-grey, and a pale field in front.
        ("pictures/pale-sky.png", drawn(|_, y| {
            let [r, g, b] = between([250, 248, 240], [252, 226, 200], down(y));
            [r, g, b, 255]
        })),
        ("pictures/pale-hills.png", drawn(|x, y| {
            if y as f32 > ridge(x, 0.55, 0.08, 1.5, 0.0) {
                let [r, g, b] = between([222, 232, 216], [200, 214, 196], down(y));
                [r, g, b, 255]
            } else {
                [0, 0, 0, 0]
            }
        })),
        ("pictures/pale-field.png", drawn(|x, y| if y as f32 > ridge(x, 0.8, 0.05, 3.0, 1.0) { [240, 243, 230, 255] } else { [0, 0, 0, 0] })),
        // The dark scene: a night sky with a few stars, and a row of pines in front that is nearly black.
        ("pictures/night-sky.png", drawn(|x, y| {
            if (x * 7 + y * 13) % 211 == 0 && y < HEIGHT / 2 {
                [235, 238, 255, 255]
            } else {
                let [r, g, b] = between([3, 5, 12], [12, 16, 34], down(y));
                [r, g, b, 255]
            }
        })),
        ("pictures/night-pines.png", drawn(|x, y| {
            let tooth = ((x % 24) as f32 - 12.0).abs() * 1.6;
            if y as f32 > HEIGHT as f32 * 0.55 + tooth || y as f32 > HEIGHT as f32 * 0.9 { [1, 3, 6, 255] } else { [0, 0, 0, 0] }
        })),
    ]
}

/// The setting that a plugin writes for how far its layers follow the pointer (b2700): the four steps of the window, `normal` the one it begins as. A plugin that gives scenes may declare this one and
/// no other without a program, since the window answers it itself (`plugin_scenes::FollowSetting`).
pub const STEPS: &str = "[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"off\", \"subtle\", \"normal\", \"deep\"]\ndefault = \"normal\"\n";

/// The word that the fixture declares to fill the ground behind an empty Thread (`plugin_host::places::PERMISSION`): a plugin that gives scenes must have it, and a test of the refusal takes the line out.
pub const DECLARES: &str = "capabilities = [\"places\"]\n";

/// The manifest of the plugin: the word `places` that it declares, both scenes, each with its layers from the back to the front, the shift of a layer one step deep, and what the scene does for a window
/// that asks for less motion; then `settings`, the tables of its own `[[settings]]` that a test gives it.
fn manifest(settings: &str) -> String {
    let scenes = format!(
        "id = \"{PLUGIN}\"\nname = \"Scene fixture\"\nversion = \"0.1.0\"\nprotocol = 1\n{DECLARES}[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n\
         [[backgrounds]]\nid = \"{PALE}\"\nname = \"Pale morning\"\nparallax = {{ x = 14, y = 9 }}\n\
         [[backgrounds.layers]]\npicture = 'pictures/pale-sky.png'\ndepth = 0\n\
         [[backgrounds.layers]]\npicture = 'pictures/pale-hills.png'\ndepth = 1\n\
         [[backgrounds.layers]]\npicture = 'pictures/pale-field.png'\ndepth = 3\n\
         [[backgrounds]]\nid = \"{NIGHT}\"\nname = \"Night pines\"\nparallax = {{ x = 14, y = 9 }}\n\
         [[backgrounds.layers]]\npicture = 'pictures/night-sky.png'\ndepth = 0\n\
         [[backgrounds.layers]]\npicture = 'pictures/night-pines.png'\ndepth = 2\n"
    );
    format!("{scenes}{settings}")
}

/// The plugin, installed in a folder of the test's own and read as the window reads it.
pub struct Fixture {
    _folder: Scratch,
    /// The folder of this computer's plugins that it was written into, and the plugin's own folder in it.
    pub plugins: PathBuf,
    pub dir: PathBuf,
    /// What the person approved: the plugin, as its manifest stands.
    pub approvals: ApprovalStore,
    /// The scenes that were read, in the order of the manifest.
    pub scenes: Vec<Arc<SceneData>>,
}

impl Fixture {
    /// The scene that has this id.
    pub fn scene(&self, id: &str) -> Arc<SceneData> {
        self.scenes.iter().find(|scene| scene.id == id).cloned().unwrap_or_else(|| panic!("the fixture has no scene `{id}`"))
    }

    /// The file of a layer's picture of the plugin's folder.
    pub fn file(&self, path: &str) -> PathBuf {
        self.dir.join(path)
    }
}

/// Writes the plugin into a folder named for the test, approves it as it stands and reads its scenes: both of them must be there. It declares no setting of its own.
pub fn install(name: &str) -> Fixture {
    install_with(name, "")
}

/// The same, with the tables of `[[settings]]` that `settings` holds written at the end of its manifest (`STEPS` is the one that a plugin that gives scenes may have).
pub fn install_with(name: &str, settings: &str) -> Fixture {
    let folder = Scratch::new(name);
    // The real path of the folder (a temporary folder is a link on a Mac): a scene holds the real path of each picture, and a test names the pictures by this one.
    let plugins = folder.create().canonicalize().expect("the folder of the plugins");
    let dir = plugins.join(PLUGIN);
    std::fs::create_dir_all(dir.join("pictures")).expect("the plugin's folder");
    std::fs::write(dir.join("plugin.toml"), manifest(settings)).expect("the manifest");
    for (path, picture) in pictures() {
        picture.save(dir.join(path)).expect("a picture is written");
    }
    let mut approvals = ApprovalStore::default();
    let sha = discover_one(PLUGIN, &dir).manifest_sha256.expect("a manifest that is there");
    approvals.approve(PLUGIN, &sha, "test", 1);
    let found = scenes_on(&plugins, &[PLUGIN.to_string()], &approvals, false);
    assert!(found.skipped.is_empty(), "no scene of the fixture is left out: {:?}", found.skipped);
    assert_eq!(found.scenes.len(), 2, "both scenes are read");
    Fixture { _folder: folder, plugins, dir, approvals, scenes: found.scenes.into_iter().map(Arc::new).collect() }
}

/// The picture of a file as the window holds its pixels: blue, green, red and alpha of each, the colour not multiplied by the alpha, with the size.
pub fn bgra_of(path: &Path) -> (Vec<u8>, usize, usize) {
    let picture = image::open(path).expect("a picture of the fixture").into_rgba8();
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let mut bytes = picture.into_raw();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    (bytes, width, height)
}
