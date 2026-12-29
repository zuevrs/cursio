//! The scenes that plugins give for the background of an empty Thread (b2695, b2697, b2698): what a scene IS, and the key it is chosen by in `thread_background`.
//!
//! A scene is DATA ONLY: layers of pictures from the back to the front, each with a depth, how far the layers follow the pointer, and what the scene does when the window asks for less
//! motion. A plugin never computes its own animation and no program of a plugin runs for a scene: the window draws the layers itself (`chat_ui::backdrops`) from what its own plugin
//! folder holds, so a window that shows another Computer wears the scenes of THIS computer's plugins, and nothing of the other machine's folder is read or sent.
//!
//! The server of a computer with no window has the data types (the manifest's `[[backgrounds]]` is read and checked by every build) and no use for the rest.

use crate::plugin_host::{ApprovalStore, discover_one, is_valid_plugin_id, places};
use crate::plugin_included::Roots;
use crate::plugin_proto::{
    LayerAnswer, LayerFrame, LayerMotion, LayerStrokes, MAX_BACKGROUND_LAYERS, MAX_BLEED, MAX_LAYER_DEPTH, MAX_PARALLAX, MAX_PICTURE_BYTES, MAX_SCENE_BYTES, MAX_SCENE_PIXELS, PluginBackgroundLayer, PluginBackgroundSpec, PluginManifest, PluginSettingSpec, PointerAnswer, SettingKind,
};
use crate::plugin_proto::picture::MOST_PIXELS;
use crate::term_images::{MAX_IMAGE_DIM, image_dimensions};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

// What a layer does while its scene moves, worked out from the scene's clock; and the choices that the window answers for a scene itself (how fast it moves, the effect it wears).
#[path = "plugin_scenes_motion.rs"]
pub mod motion;
#[path = "plugin_scenes_nest.rs"]
pub mod nest;
#[path = "plugin_scenes_steps.rs"]
pub mod steps;
pub use steps::{Answers, Pace, Step};
// Only the window's rows and its painter name these four, so a build with no window has no use for them.
#[allow(unused_imports)]
pub use steps::{Density, Effect, Offer, Strength};

/// The shapes of canvas that a scene may have, its width over its height: from a tall phone to an ultrawide screen.
pub const MIN_CANVAS: f32 = 0.25;
pub const MAX_CANVAS: f32 = 4.0;

/// How far a layer's answer may go: the slowest it may be at the full pace of work (a layer never stands still, so the window keeps a floor under it as well), the quickest, and the furthest it may lean
/// towards a morsel, in shares of its own width.
pub const MIN_BUSY: f32 = -0.85;
pub const MAX_BUSY: f32 = 3.0;
pub const MAX_LURE: f32 = 0.08;

/// What a scene does when the window asks for less motion (the system's setting, and a scripted run): `still` draws the picture with its layers at rest, as the pictures of Cursio's own
/// backgrounds do, and `off` draws nothing, as the field of letters does. A scene that says nothing is `still`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReducedMotion {
    #[default]
    Still,
    Off,
}

impl ReducedMotion {
    /// The word the manifest has for it.
    pub fn word(self) -> &'static str {
        match self {
            ReducedMotion::Still => "still",
            ReducedMotion::Off => "off",
        }
    }
}

/// How much of the shift that a scene's own `parallax` gives the person lets the layers make (the plugin's `parallax` setting, b2700): `normal` is the scene as its author made it, `off`
/// leaves every layer where it lies at rest, and the two others are a half more or less of it. The window reads this word from the plugin's own `[[settings]]` and the person's file, so a
/// scene needs no program to answer it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Follow {
    Off,
    Subtle,
    #[default]
    Normal,
    Deep,
}

impl Follow {
    /// The four, in the order the setting lists them.
    pub const ALL: [Follow; 4] = [Follow::Off, Follow::Subtle, Follow::Normal, Follow::Deep];

    /// The key of the plugin's setting that says it, in `[[settings]]` of its manifest and in `[plugin.ID]` of the file.
    pub const SETTING: &'static str = "parallax";

    /// The word the setting has for it.
    pub fn word(self) -> &'static str {
        match self {
            Follow::Off => "off",
            Follow::Subtle => "subtle",
            Follow::Normal => "normal",
            Follow::Deep => "deep",
        }
    }

    /// The step that a word of the setting says, none for any other word.
    pub fn from_word(word: &str) -> Option<Follow> {
        Follow::ALL.into_iter().find(|follow| follow.word() == word)
    }

    /// What the scene's own shift is multiplied by.
    pub fn factor(self) -> f32 {
        match self {
            Follow::Off => 0.0,
            Follow::Subtle => 0.5,
            Follow::Normal => 1.0,
            Follow::Deep => 1.8,
        }
    }
}

/// What a plugin's own `[[settings]]` offers for `parallax` (b2700): the steps it lets a person choose from, in its own order, and the one the setting begins as. The window reads it from the manifest
/// itself, with no program of the plugin asked, so a plugin that is data only has it too; the row `Scene parallax` of Settings is made of it, and the step that a file says is read through it (`chosen`).
#[derive(Clone, Debug, PartialEq)]
pub struct FollowSetting {
    /// The steps the plugin offers, each once.
    pub steps: Vec<Follow>,
    /// Where the setting begins for a person who has said nothing: the plugin's own default where that is one of its steps, else the first it offers.
    pub begins_as: Follow,
}

impl FollowSetting {
    /// What a `[[settings]]` entry declares, if it is the setting that the window reads: `parallax`, a choice. Only a word that is a step (`Follow`) is one of the steps, and a choice with none left is
    /// no setting.
    pub fn of(spec: &PluginSettingSpec) -> Option<FollowSetting> {
        if spec.key != Follow::SETTING || spec.kind != SettingKind::Choice {
            return None;
        }
        let mut steps: Vec<Follow> = Vec::new();
        for step in spec.choices.iter().filter_map(|word| Follow::from_word(word)) {
            if !steps.contains(&step) {
                steps.push(step);
            }
        }
        let first = *steps.first()?;
        let begins_as = spec.default.as_str().and_then(Follow::from_word).filter(|step| steps.contains(step)).unwrap_or(first);
        Some(FollowSetting { steps, begins_as })
    }

    /// The step that a word of the person's file comes to: the word when it is one of the steps, else where the setting begins.
    pub fn chosen(&self, word: Option<&str>) -> Follow {
        word.and_then(Follow::from_word).filter(|step| self.steps.contains(step)).unwrap_or(self.begins_as)
    }
}

/// The kinds of picture that a layer may be: the ones the window's picture decoder reads without a program of anyone's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFormat {
    Png,
    Jpeg,
    Webp,
}

impl PictureFormat {
    /// What the picture is called in a line of words.
    pub fn word(self) -> &'static str {
        match self {
            PictureFormat::Png => "png",
            PictureFormat::Jpeg => "jpeg",
            PictureFormat::Webp => "webp",
        }
    }
}

/// What the first bytes of a file say it is: the file's own start, never its name. None for anything but a PNG, a JPEG or a WebP.
pub fn sniff(start: &[u8]) -> Option<PictureFormat> {
    match start {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some(PictureFormat::Png),
        [0xFF, 0xD8, 0xFF, ..] => Some(PictureFormat::Jpeg),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(PictureFormat::Webp),
        _ => None,
    }
}

/// One layer of a scene: a picture of the plugin's folder and how deep it lies. Layers are kept from the back to the front, the order the plugin wrote them in, which is the order they are painted in.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneLayer {
    /// The picture's file, whole and inside the plugin's folder (the reader looked: no link of it leads out).
    pub file: PathBuf,
    /// How deep the layer lies, in steps: 0 stands still, and a layer that lies deeper follows the pointer further.
    pub depth: f32,
    /// What the file weighed when it was read, in bytes.
    pub bytes: u64,
    /// What the file's own start said it is.
    pub format: PictureFormat,
    /// How much of the layer shows at rest, 0 to 1: the whole of it where the manifest says nothing. A layer that shows nothing at rest is one that only a moving scene shows.
    pub rest: f32,
    /// What the layer does while the scene moves, where its table is one the window can work out (`LayerMotion::problem`); a layer with a table that is not stays where it lies.
    pub motion: Option<LayerMotion>,
    /// How much more than the window shows the picture holds on each side, in shares of the window's width and height (0 for a picture that is the window's own): the window places the picture so that the part
    /// it would have shown without the bleed is where it was, and what is more of it lies beyond, ready for the layer's shift.
    pub bleed: f32,
    /// How the layer answers the session behind the scene (`LayerAnswer`, each number held to its bounds): nothing where the manifest says none.
    pub answer: LayerAnswer,
    /// Where the picture lies on the scene's canvas (`PluginBackgroundLayer::frame`), where it is a part of the drawing and not the whole: none for a picture that is the whole canvas.
    pub frame: Option<LayerFrame>,
    /// The earlier layer, counted as in `SceneData::layers`, whose turn, growth and shift carry this layer along (`PluginBackgroundLayer::follows`): none for a layer that moves by itself.
    pub follows: Option<usize>,
    /// How many pixels the file's own start says the picture has (0 for a node): what the window decodes of it, four bytes each, and what the scene's total is held to (`MAX_SCENE_PIXELS`).
    pub pixels: u64,
    /// The lines that the layer draws in place of a picture (`PluginBackgroundLayer::strokes`), where the manifest gave lines that `LayerStrokes::problem` finds nothing wrong with: none for a layer with a picture
    /// and for a node. A layer with lines has no picture, so it is a node as far as pictures go (`is_node`), and draws.
    pub strokes: Option<Arc<LayerStrokes>>,
}

impl SceneLayer {
    /// Whether the layer draws nothing and only carries the layers that follow it (a layer with no picture).
    pub fn is_node(&self) -> bool {
        self.file.as_os_str().is_empty()
    }

    /// Whether the layer draws lines (`strokes`) and not a picture: it is a node for the pictures, and its lines are what it shows.
    pub fn draws_lines(&self) -> bool {
        self.strokes.is_some()
    }

    /// Whether the layer is laid out by the scene's canvas (it is a node, has a frame, or follows another layer) and not as the whole picture that fills the window.
    pub fn is_part(&self) -> bool {
        self.is_node() || self.frame.is_some() || self.follows.is_some()
    }
}

/// A scene that a plugin gives: everything the window needs to draw it, and nothing that runs.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneData {
    /// The plugin's id, and the scene's own id inside it: together they are the key (`key`).
    pub plugin: String,
    pub id: String,
    /// What the row of Settings calls it: the plugin's own words, shown as they are.
    pub name: String,
    pub layers: Vec<SceneLayer>,
    /// How far, in points across and down, a layer one step deep follows the pointer when it is at the edge of the room, towards the pointer where the number is more than nothing and away from it
    /// where it is less; no shift is `(0.0, 0.0)`.
    pub parallax: (f32, f32),
    pub reduced_motion: ReducedMotion,
    /// How much of that shift the person lets the layers make (`Follow`): what the plugin's `parallax` setting says, `normal` where it says nothing.
    pub follow: Follow,
    /// What the plugin's own `[[settings]]` offer for it (`FollowSetting`), where the plugin declares `parallax`: the steps that the row `Scene parallax` of Settings lists for this scene. None where it declares none,
    /// and the scene is then drawn as it was made.
    pub follow_setting: Option<FollowSetting>,
    /// What the window answers for the scene besides that (`Answers`): the pace of its motion and the effect it wears, each with what the plugin offers for it.
    pub answers: Answers,
    /// What the window draws over the scene where the hand is in the margins beside the reading column (`PointerAnswer`): none where the manifest says none.
    pub pointer: Option<PointerAnswer>,
    /// The shape of the canvas that the scene's parts are cut from, its width over its height (`PluginBackgroundSpec::canvas`): set for a scene that has a part, a node or a layer that follows another.
    pub canvas: Option<f32>,
    /// The program of the app that draws the scene by the pixel (`PluginBackgroundSpec::shader`), by its name. The window runs the program only where it carries one of that name and the computer can;
    /// otherwise the first layer is what shows.
    pub shader: Option<String>,
    /// The kind of window the scene says it is made for (`PluginBackgroundSpec::dark`): none where the manifest does not say, and the card then measures its first picture.
    pub dark: Option<bool>,
    /// The id of the scene of the same plugin that is this one's twin for the other kind of window (`PluginBackgroundSpec::twin`).
    pub twin: Option<String>,
}

impl SceneData {
    /// Whether the scene moves at all: some layer has a table that changes its pose, and the person has not turned the motion off. A scene that does not has nothing to ask a frame for.
    pub fn moves(&self) -> bool {
        self.answers.pace != Pace::Off && self.layers.iter().any(|layer| layer.motion.as_ref().is_some_and(|motion| motion.is_alive(layer.rest)))
    }

    /// Whether some layer of the scene needs an element of its own: it has a table of motion, or it shows only part of itself at rest (an opacity between nothing and the whole). A scene that has none is
    /// painted as one picture of its layers, as the scenes of the first plugins were.
    pub fn blends(&self) -> bool {
        self.layers.iter().any(|layer| layer.motion.is_some() || layer.strokes.is_some() || (layer.rest > 0.0 && layer.rest < 1.0) || layer.answer.waiting != 0.0 || layer.answer.lure > 0.0)
    }

    /// Whether some layer answers the session or a morsel (`LayerAnswer`): the scene is then posed even where none of its layers has a table of motion of its own.
    pub fn reacts(&self) -> bool {
        self.layers.iter().any(|layer| layer.answer != LayerAnswer::default())
    }

    /// Whether any layer of the scene can move with the pointer at all: the scene has a shift, a layer that lies deeper than the first step of rest, and the person has not turned it off. A scene that
    /// cannot has no use for the pointer, so the pointer's going about over the room asks for no frame.
    pub fn travels(&self) -> bool {
        self.follow != Follow::Off && (self.parallax.0 != 0.0 || self.parallax.1 != 0.0) && self.layers.iter().any(|layer| layer.depth > 0.0)
    }

    /// The key the scene is chosen by: `thread_background = "plugin-id/scene-id"`.
    pub fn key(&self) -> String {
        key_of(&self.plugin, &self.id)
    }

    /// What the window read of the scene, as one line for the dump that scripts read (`SettingsView::describe`): the key and the name, each layer from the back to the front (its file's
    /// name, depth, kind and size), the shift that follows the pointer and what reduced motion does.
    pub fn dump_line(&self) -> String {
        let layers: Vec<String> = self
            .layers
            .iter()
            .map(|layer| {
                let file = layer.file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                format!("{file} depth {} {} {} bytes", layer.depth, layer.format.word(), layer.bytes)
            })
            .collect();
        format!("{} \"{}\" layers [{}] parallax {} {} reduced motion {}", self.key(), self.name, layers.join("; "), self.parallax.0, self.parallax.1, self.reduced_motion.word())
    }

    /// A scene as the window holds one once a plugin has given it, for the tests of what is made of the data (no file is read for it: its one layer names a path that is not there).
    #[cfg(any(test, test_support))]
    pub fn sample(plugin: &str, id: &str, name: &str) -> SceneData {
        SceneData {
            plugin: plugin.to_string(),
            id: id.to_string(),
            name: name.to_string(),
            layers: vec![SceneLayer { file: PathBuf::from("/nowhere/back.png"), depth: 0.0, bytes: 1, format: PictureFormat::Png, rest: 1.0, motion: None, bleed: 0.0, answer: LayerAnswer::default(), frame: None, follows: None, pixels: 1, strokes: None }],
            parallax: (14.0, 9.0),
            reduced_motion: ReducedMotion::Still,
            follow: Follow::Normal,
            follow_setting: None,
            answers: Answers::default(),
            pointer: None,
            canvas: None,
            shader: None,
            dark: None,
            twin: None,
        }
    }
}

/// Whether `id` is a plain id for a scene: the same as a plugin's (`[a-z0-9][a-z0-9_-]{0,39}`), so that a key is one word of the file and a path of nothing.
pub fn is_valid_scene_id(id: &str) -> bool {
    is_valid_plugin_id(id)
}

/// The key of a scene in the setting `thread_background`: the plugin's id and the scene's, one `/` between them (`forest/dawn`).
pub fn key_of(plugin: &str, scene: &str) -> String {
    format!("{plugin}/{scene}")
}

/// The plugin and the scene that a key names, when it is written as a key is: an id on each side of one `/`. Whether that plugin is there, is on, or has such a scene is not asked here: a
/// key is read as it stands, and looked for when the Thread is drawn, so that turning a plugin off does not lose the person's choice.
pub fn parse_key(key: &str) -> Option<(&str, &str)> {
    let (plugin, scene) = key.split_once('/')?;
    (is_valid_plugin_id(plugin) && is_valid_scene_id(scene)).then_some((plugin, scene))
}

// ---- reading a plugin's scenes from its folder (b2698) -----------------------------------------------------

/// A scene that a manifest names and that is not given to the list, and why, in the words of a line that could show it: one scene's fault is that scene's alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub plugin: String,
    pub scene: String,
    pub why: String,
}

/// What plugins gave: the scenes that are good, in the order of the plugins' ids and then of each manifest, and each scene that was left out with its reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub scenes: Vec<SceneData>,
    pub skipped: Vec<Skipped>,
}

/// Whole mebibytes of a size, for a line of words.
fn mib(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

/// A number the window may use: one that is finite, held between the two ends (a manifest that was built by hand and not read has not been held to them).
fn held(value: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() { value.clamp(low, high) } else { 0.0 }
}

/// One layer, looked at: the path is written as a manifest's must be, and the file is a plain file that lies inside `root` once every link is followed, of at most `MAX_PICTURE_BYTES`,
/// starts as a PNG, a JPEG or a WebP does, and says in its head a size of at most `MOST_PIXELS` (b2966): the window decodes what a file says, four bytes for each pixel, and a few dozen bytes can say a hundred thousand
/// pixels on a side, which the bytes' own bound does not see. It is the bound and the reading of a picture that a plugin's process sends (`plugin_proto::picture`). The file is read once, whole, which its weight bounds.
/// A layer that names no picture is a NODE, which only carries the layers that follow it, and needs a table of motion that the window can work out.
fn read_layer(root: &Path, layer: &PluginBackgroundLayer) -> Result<SceneLayer, String> {
    let rest = layer.opacity.map_or(1.0, |opacity| held(opacity, 0.0, 1.0));
    // A table that the window cannot work out is no motion: the manifest's check refuses it when the plugin is turned on, and a manifest that was built by hand is not trusted to have been checked.
    let motion = layer.motion.clone().filter(|motion| motion.problem(rest).is_none());
    let depth = held(layer.depth, 0.0, MAX_LAYER_DEPTH);
    // Lines that the window can work out are kept; lines that it cannot are no lines (the manifest's check refuses them when the plugin is turned on, and one built by hand is not trusted to have been checked).
    let strokes = layer.strokes.as_ref().filter(|strokes| strokes.problem().is_none()).map(|strokes| Arc::new(strokes.clone()));
    // What the layer says of the work and of a morsel holds for a layer with no picture too: the carrier of a creature's way is a layer of that kind, and a creature whose way did not speed up with the work
    // while its pieces did (or that did not lean while its pieces did) came apart.
    let answer = layer.answer.map_or_else(LayerAnswer::default, |answer| LayerAnswer {
        busy: held(answer.busy, MIN_BUSY, MAX_BUSY),
        waiting: held(answer.waiting, -1.0, 1.0),
        lure: held(answer.lure, 0.0, MAX_LURE),
    });
    if layer.picture.is_empty() {
        if motion.is_none() && strokes.is_none() {
            return Err("a layer with no picture only carries other layers, and has no table of motion that the window can work out (and no lines)".to_string());
        }
        return Ok(SceneLayer {
            file: PathBuf::new(),
            depth,
            bytes: 0,
            format: PictureFormat::Png,
            rest,
            motion,
            bleed: 0.0,
            answer,
            frame: None,
            follows: layer.follows,
            pixels: 0,
            strokes,
        });
    }
    let shown = crate::program_status::shown(&layer.picture, 60);
    if let Some(problem) = crate::plugin_host::backgrounds::picture_path_problem(&layer.picture) {
        return Err(format!("picture `{shown}` {problem}"));
    }
    if let Some(problem) = layer.frame.as_ref().and_then(|frame| frame.problem()) {
        return Err(format!("picture `{shown}` has a frame that {problem}"));
    }
    let joined = root.join(&layer.picture);
    let real = std::fs::canonicalize(&joined).map_err(|error| format!("picture `{shown}` cannot be read: {}", crate::io_words::why_at(&joined, &error)))?;
    if !real.starts_with(root) {
        return Err(format!("picture `{shown}` lies outside the plugin's folder (a link leads out of it)"));
    }
    let meta = std::fs::metadata(&real).map_err(|error| format!("picture `{shown}` cannot be read: {}", crate::io_words::why_at(&real, &error)))?;
    if !meta.is_file() {
        return Err(format!("picture `{shown}` is not a file"));
    }
    if meta.len() > MAX_PICTURE_BYTES {
        return Err(format!("picture `{shown}` is {} bytes (at most {} MiB allowed)", meta.len(), mib(MAX_PICTURE_BYTES)));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&real)
        .and_then(|file| file.take(MAX_PICTURE_BYTES).read_to_end(&mut bytes))
        .map_err(|error| format!("picture `{shown}` cannot be read: {}", crate::io_words::why_at(&real, &error)))?;
    let format = sniff(&bytes).ok_or_else(|| format!("picture `{shown}` is not a PNG, JPEG or WebP picture (the start of the file says it is something else)"))?;
    let (width, height) =
        image_dimensions(&bytes).ok_or_else(|| format!("picture `{shown}` has a size that cannot be read (cut short, damaged, or more than {MAX_IMAGE_DIM} pixels on a side)"))?;
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(format!("picture `{shown}` is {width} by {height} pixels (at most {MOST_PIXELS} allowed)"));
    }
    let bleed = layer.bleed.map_or(0.0, |bleed| held(bleed, 0.0, MAX_BLEED));
    Ok(SceneLayer {
        file: real,
        depth,
        bytes: meta.len(),
        format,
        rest,
        motion,
        bleed,
        answer,
        frame: layer.frame,
        follows: layer.follows,
        pixels: u64::from(width) * u64::from(height),
        strokes: None,
    })
}

/// One scene, whole or not at all: its id and name are plain (the manifest's reader says so, and a manifest that was built by hand is asked again), every layer is a picture that
/// `read_layer` took (or a node), the pictures together weigh at most `MAX_SCENE_BYTES` and hold at most `MAX_SCENE_PIXELS`, and a layer that is a part of a drawing (a frame, a node, a layer that follows
/// another) lies in a scene that says its canvas, and follows a layer that is before it.
fn read_scene(plugin: &str, spec: &PluginBackgroundSpec, root: &Path) -> Result<SceneData, String> {
    if !is_valid_scene_id(&spec.id) {
        return Err("its id is not a plain one".to_string());
    }
    if !crate::plugin_host::backgrounds::is_plain_name(&spec.name) {
        return Err("its name is not a plain one".to_string());
    }
    if spec.layers.is_empty() || spec.layers.len() > MAX_BACKGROUND_LAYERS {
        return Err(format!("it has {} layers (from 1 to {MAX_BACKGROUND_LAYERS} are allowed)", spec.layers.len()));
    }
    let canvas = spec.canvas.filter(|aspect| aspect.is_finite() && (MIN_CANVAS..=MAX_CANVAS).contains(aspect));
    let mut layers = Vec::with_capacity(spec.layers.len());
    let mut weight = 0u64;
    let mut pixels = 0u64;
    for (number, layer) in spec.layers.iter().enumerate() {
        let layer = read_layer(root, layer)?;
        if layer.is_part() && canvas.is_none() {
            return Err(format!("layer {} is a part of a drawing and the scene says no canvas (a shape from {MIN_CANVAS} to {MAX_CANVAS}, its width over its height)", number + 1));
        }
        if layer.follows.is_some_and(|parent| parent >= number) {
            return Err(format!("layer {} follows a layer that is not before it", number + 1));
        }
        weight += layer.bytes;
        if weight > MAX_SCENE_BYTES {
            return Err(format!("its pictures weigh more than {} MiB together", mib(MAX_SCENE_BYTES)));
        }
        pixels += layer.pixels;
        if pixels > MAX_SCENE_PIXELS {
            return Err(format!("its pictures hold more than {} million pixels together", MAX_SCENE_PIXELS / 1_000_000));
        }
        layers.push(layer);
    }
    Ok(SceneData {
        plugin: plugin.to_string(),
        id: spec.id.clone(),
        name: spec.name.trim().to_string(),
        layers,
        parallax: (held(spec.parallax.x, -MAX_PARALLAX, MAX_PARALLAX), held(spec.parallax.y, -MAX_PARALLAX, MAX_PARALLAX)),
        reduced_motion: spec.reduced_motion,
        follow: Follow::Normal,
        follow_setting: None,
        answers: Answers::default(),
        pointer: spec.pointer,
        canvas,
        shader: spec.shader.as_deref().map(str::trim).filter(|name| is_valid_scene_id(name)).map(str::to_string),
        dark: spec.dark,
        twin: spec.twin.as_deref().map(str::trim).filter(|id| is_valid_scene_id(id)).map(str::to_string),
    })
}

/// The scenes that one plugin's manifest names, read from its folder `dir`: each is whole or left out with its reason, and a scene that is left out stops no other. The ground behind an
/// empty Thread is a place, so a plugin that did not declare `places` gives none (`places::BACKGROUND`): every scene of it is left out with `permission_denied` and its folder is not read.
pub fn read_pack(manifest: &PluginManifest, dir: &Path) -> Found {
    let mut found = Found::default();
    if manifest.backgrounds.is_empty() {
        return found;
    }
    if let Err(denied) = places::check(manifest, &places::BACKGROUND) {
        for spec in &manifest.backgrounds {
            found.skipped.push(Skipped { plugin: manifest.id.clone(), scene: spec.id.clone(), why: denied.reason() });
        }
        return found;
    }
    let root = match std::fs::canonicalize(dir) {
        Ok(root) => root,
        Err(error) => {
            let why = format!("its folder cannot be read: {}", crate::io_words::why_at(dir, &error));
            for spec in &manifest.backgrounds {
                found.skipped.push(Skipped { plugin: manifest.id.clone(), scene: spec.id.clone(), why: why.clone() });
            }
            return found;
        }
    };
    for spec in &manifest.backgrounds {
        match read_scene(&manifest.id, spec, &root) {
            Ok(scene) => found.scenes.push(scene),
            Err(why) => found.skipped.push(Skipped { plugin: manifest.id.clone(), scene: spec.id.clone(), why }),
        }
    }
    found
}

/// The scenes that the plugins ON THIS COMPUTER give now. `plugins_dir` is this computer's own plugin folder, `enabled` the ids that its file turns on and `approvals` what its person approved:
/// a plugin gives scenes while it is on AND its `plugin.toml` is as it was approved (and the program it names, where it has one), which is when it would run (`Engine::sync`), and none in safe
/// mode. The plugins come in the order of their ids. A folder that is not a plugin's id, a plugin that is not there or whose manifest does not read gives nothing and stops nothing.
/// No program runs and nothing goes over a wire: the folder is read where the window is, and a window that shows another Computer asks this and not that Computer. The window itself asks
/// `scenes_in_kept` (by `here`), which also reads the words of the person's file and the folder of the app's plugins; this is the same reading with no word said and no folder of the app's, for the tests of the reading.
#[cfg(any(test, test_support))]
pub fn scenes_on(plugins_dir: &Path, enabled: &[String], approvals: &ApprovalStore, safe_mode: bool) -> Found {
    scenes_with(plugins_dir, enabled, approvals, safe_mode, &|_| None)
}

/// The same, with what the person lets each plugin's scenes make of their shift: `chosen` says, for a plugin's id, the word of its `parallax` setting that the person's file holds (`[plugin.ID]`), if it
/// holds one. Where it holds none, or one that is not among the steps the plugin offers (`FollowSetting`), the plugin's own `[[settings]]` say what the setting begins as, and `normal` where it declares none.
/// The window reads this word itself, so no program of the plugin is asked, and each scene carries what its plugin offers for the row of Settings. Only the person's own folder is read here; the window
/// asks `scenes_in_kept`, which reads the app's too.
#[cfg(any(test, test_support))]
pub fn scenes_with(plugins_dir: &Path, enabled: &[String], approvals: &ApprovalStore, safe_mode: bool, chosen: &dyn Fn(&str) -> Option<String>) -> Found {
    scenes_in(&Roots::of(plugins_dir), enabled, approvals, safe_mode, chosen)
}

/// The same, from the two places that plugins are in: the person's own folder, and the app's after it (`plugin_included`), where a folder of the person's with the name of one of the app's is the plugin. The window asks
/// `scenes_in_kept`, which takes every word of the person's file; this one takes only the step, for the tests.
#[cfg(any(test, test_support))]
pub fn scenes_in(roots: &Roots, enabled: &[String], approvals: &ApprovalStore, safe_mode: bool, chosen: &dyn Fn(&str) -> Option<String>) -> Found {
    scenes_in_with(roots, enabled, approvals, safe_mode, &|plugin, key| if key == Follow::SETTING { chosen(plugin) } else { None })
}

/// The same, with every word of the person's file that the window answers for a scene itself: `words` says, for a plugin's id and the key of one of its settings (`parallax`, `motion`, `effect`, ...), the word that
/// the file holds in `[plugin.ID]`, if it holds one. Where it holds none, or one that is no step the plugin offers, the plugin's own `[[settings]]` say where the setting begins, and a plugin that declares none
/// has the scene as it was made. The window asks `scenes_in_kept` (by `here`), which is this with a memory of its last look; this one has none, so it reads every folder, for the tests.
#[cfg(any(test, test_support))]
pub fn scenes_in_with(roots: &Roots, enabled: &[String], approvals: &ApprovalStore, safe_mode: bool, words: &dyn Fn(&str, &str) -> Option<String>) -> Found {
    scenes_in_kept(roots, enabled, approvals, safe_mode, words, None)
}

/// The same, with the readings of the plugins' folders that `memo` holds given again while the manifest and every picture stand as they were (`kept::Kept`, b4916): the window's own pass takes one, so that a
/// change of a chip of some plugin is not a reading of every picture of every scene. With none, every folder is read.
pub fn scenes_in_kept(roots: &Roots, enabled: &[String], approvals: &ApprovalStore, safe_mode: bool, words: &dyn Fn(&str, &str) -> Option<String>, memo: Option<&kept::Kept>) -> Found {
    let mut found = Found::default();
    if safe_mode {
        return found;
    }
    // The plugins that were given a reading from `memo` in this pass: what is kept of any other is let go of at the end.
    let mut read_for: Vec<String> = Vec::new();
    let mut ids: Vec<&String> = enabled.iter().filter(|id| is_valid_plugin_id(id)).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let plugin = discover_one(id, &roots.folder(id));
        let Ok(manifest) = &plugin.manifest else { continue };
        if manifest.backgrounds.is_empty() || !approvals.is_approved(id, plugin.manifest_sha256.as_deref(), plugin.run_sha256.as_deref()) {
            continue;
        }
        let offered = manifest.settings.iter().find_map(FollowSetting::of);
        let word = words(id, Follow::SETTING);
        let answers = Answers::read(&manifest.settings, &|key| words(id, key));
        let follow = match &offered {
            Some(setting) => setting.chosen(word.as_deref()),
            None => word.as_deref().and_then(Follow::from_word).unwrap_or_default(),
        };
        let mut pack = match memo {
            Some(memo) => {
                read_for.push(id.clone());
                memo.pack(&plugin, manifest, std::time::SystemTime::now())
            }
            None => read_pack(manifest, &plugin.dir),
        };
        for scene in &mut pack.scenes {
            scene.follow = follow;
            scene.follow_setting = offered.clone();
            scene.answers = answers.clone();
        }
        found.scenes.extend(pack.scenes);
        found.skipped.extend(pack.skipped);
    }
    if let Some(memo) = memo {
        memo.keep_only(&read_for);
    }
    found
}

/// The word of a plugin's `parallax` setting that the person's file holds (`[plugin.ID]`), if it holds one: the window reads it itself, as it reads the scenes, so that no program of the plugin is asked.
pub fn parallax_word(config: &crate::config::Config, plugin: &str) -> Option<String> {
    setting_word(config, plugin, Follow::SETTING)
}

/// The word of one of a plugin's settings that the person's file holds (`[plugin.ID]`), if it holds one that is a word: `parallax`, `motion`, `effect` and the others that the window answers for a scene itself.
pub fn setting_word(config: &crate::config::Config, plugin: &str, key: &str) -> Option<String> {
    config.plugin.get(plugin)?.settings.get(key)?.as_str().map(str::to_string)
}

/// Whether what the window reads of the scenes can differ between two states of the person's file: the plugins that are on, or any plugin's own table, which is where the step of its `parallax` is kept.
/// The window reads its scenes again when this is true (`Shell::apply_config`), so that a step that was picked takes effect at once.
pub fn scenes_may_differ(old: &crate::config::Config, new: &crate::config::Config) -> bool {
    old.plugins != new.plugins || old.plugin != new.plugin
}

/// The scenes of the plugins on this computer, from its own folder and its own file: what the window gives the list of backgrounds. A window that shows another Computer asks this too, and
/// never that Computer's server, so no code and no picture of a foreign machine is read.
pub fn here(config: &crate::config::Config) -> Vec<std::sync::Arc<SceneData>> {
    let roots = Roots::here();
    let on = crate::plugin_included::on(config, &roots);
    // A window with no plugin on reads nothing from the disk beyond the names of the folders.
    if on.is_empty() {
        return Vec::new();
    }
    let approvals = ApprovalStore::load(&crate::config::data_dir());
    // What was read of a plugin's folder is kept for the next look: the window looks at every change of the list of plugins, a chip's included, and most of them change no picture.
    static KEPT: kept::Kept = kept::Kept::new();
    let found = scenes_in_kept(&roots, &on, &approvals, crate::plugin_host::is_safe_mode(), &|id, key| setting_word(config, id, key), Some(&KEPT));
    // A scene that is left out says why for whoever runs with `CURSIO_LOG=1` (`logging`): a plugin's author has nowhere else to look.
    for left_out in &found.skipped {
        crate::host::info(module_path!(), format_args!("the scene `{}/{}` is left out: {}", left_out.plugin, left_out.scene, left_out.why));
    }
    found.scenes.into_iter().map(std::sync::Arc::new).collect()
}

// What the window keeps of a plugin's scenes between two looks, by the stamps of the files (b4916).
#[path = "plugin_scenes_kept.rs"]
pub mod kept;

#[cfg(test)]
#[path = "plugin_scenes_kept_tests.rs"]
mod kept_tests;

#[cfg(test)]
#[path = "plugin_scenes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "plugin_scenes_follow_tests.rs"]
mod follow_tests;

#[cfg(test)]
#[path = "plugin_scenes_pixels_tests.rs"]
mod pixel_tests;

// The opacity at rest and the table of motion of a layer, as the window keeps them.
#[cfg(test)]
#[path = "plugin_scenes_motion_tests.rs"]
mod motion_tests;

#[cfg(test)]
#[path = "plugin_scenes_answer_tests.rs"]
mod answer_tests;

// The lines that a layer draws in place of a picture, and the two numbers of a table that only they and the tilted ribbons use.
#[cfg(test)]
#[path = "plugin_scenes_strokes_tests.rs"]
mod strokes_tests;

// What the scenes that ship say of their time: the waves of the Halftone scenes (the rings of the sun, one layer for each, and the sun at rest that is put away while they run) and the letters of the departure board.
#[cfg(test)]
#[path = "plugin_scenes_shipped_tests.rs"]
mod shipped_tests;

#[cfg(test)]
#[path = "plugin_scenes_program_tests.rs"]
mod program_tests;

#[cfg(all(test, windows))]
#[path = "plugin_scenes_junction_tests.rs"]
mod junction_tests;

// It builds the plugin of the scene tests, which the offscreen build alone has (it draws the pictures with the `image` crate).
#[cfg(all(test, feature = "offscreen"))]
#[path = "plugin_scenes_guard_tests.rs"]
mod guard_tests;
