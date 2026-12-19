//! Tests only: a computer's places made in a folder of the test's own, plugins that give scenes, whole pictures, and the parts of a theme file to put together by hand, so that a test can make
//! the file that a careful maker would write and the files that a careless or a hostile one would. The few items that the window's own tests of the sheet that adds a theme (`settings_ui`) need are
//! `pub(crate)`.

use crate::plugin_customize::Places;
use crate::plugin_proto::{BACKGROUNDS_SINCE, LUAU_SINCE};
use crate::term_images::encode_uncompressed_png;
use crate::testkit::scratch::Scratch;
use std::fs;
use std::path::{Path, PathBuf};

/// A computer's places in one folder that goes away with the test.
pub(crate) struct Home {
    _folder: Scratch,
    pub places: Places,
}

impl Home {
    /// The folder that holds all of it: the plugins' folder and the data folder are inside.
    pub(crate) fn root(&self) -> &Path {
        self.places.plugins_dir.parent().expect("the folder of the plugins has a parent")
    }
}

/// The places of a computer with no plugin, no approval and no settings file.
pub(crate) fn home(name: &str) -> Home {
    let folder = Scratch::new(name);
    folder.create();
    let places = Places { plugins_dir: folder.join("plugins"), data_dir: folder.join("data"), config_file: Some(folder.join("config.toml")), included: None };
    fs::create_dir_all(&places.plugins_dir).expect("the folder of the plugins");
    fs::create_dir_all(places.data_dir.join("plugins")).expect("the folder of the data");
    Home { _folder: folder, places }
}

/// A whole PNG of `width` by `height` pixels in one flat colour.
pub(super) fn png(width: u32, height: u32, shade: u8) -> Vec<u8> {
    encode_uncompressed_png(width, height, 6, &vec![shade; (width * height * 4) as usize]).expect("a PNG")
}

/// One part of a PNG, with its length and its checksum.
pub(super) fn part(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let mut crc = !0u32;
    for byte in kind.iter().chain(body) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
    out
}

/// A PNG that carries what a camera, an editor and a person's computer write into a picture: words, a time, a place, and the maker's own path.
pub(super) fn png_with_personal_parts(shade: u8) -> Vec<u8> {
    let clean = png(4, 3, shade);
    let header_end = 8 + 12 + 13;
    let mut out = clean[..header_end].to_vec();
    out.extend(part(b"tEXt", b"Author\0Maker Person"));
    out.extend(part(b"tEXt", b"Source\0/Users/maker/Pictures/private/sky.psd"));
    out.extend(part(b"eXIf", b"MM\0*GPS 55.75N 37.61E"));
    out.extend(part(b"tIME", &[7, 234, 12, 18, 1, 2, 3]));
    out.extend_from_slice(&clean[header_end..]);
    out
}

/// A PNG whose parts are whole and whose checksums are right, and whose header says it is `width` by `height` pixels: a picture that would be a great weight to draw, in a few bytes.
pub(super) fn png_declaring(width: u32, height: u32) -> Vec<u8> {
    let plain = png(4, 3, 7);
    let header_end = 8 + 12 + 13;
    let mut header = plain[16..29].to_vec();
    header[0..4].copy_from_slice(&width.to_be_bytes());
    header[4..8].copy_from_slice(&height.to_be_bytes());
    let mut out = plain[..8].to_vec();
    out.extend(part(b"IHDR", &header));
    out.extend_from_slice(&plain[header_end..]);
    out
}

/// What a plugin of the tests is made of.
pub(super) enum Kind {
    /// Scenes and words only.
    Scenes,
    /// Luau code (`init.luau`) and scenes.
    Luau(String),
    /// A program that is run (`run`), and scenes.
    Program,
}

/// A plugin called `id` in the folder `plugins`: its manifest, a scene for each `(scene id, picture bytes)` that it is given (the picture is a file of its own, `img/SCENE.png`), the extra
/// lines of `extra` at the end of the manifest, the code if it has some. Returns its folder.
pub(super) fn plugin(plugins: &Path, id: &str, kind: Kind, extra: &str, scenes: &[(&str, Vec<u8>)]) -> PathBuf {
    let dir = plugins.join(id);
    fs::create_dir_all(dir.join("img")).expect("the plugin's folder");
    let engine = if matches!(kind, Kind::Luau(_)) { LUAU_SINCE } else { BACKGROUNDS_SINCE };
    let mut text = format!("id = \"{id}\"\nname = \"Demo plugin\"\nversion = \"0.1.0\"\ndescription = \"A demo by Maker Person, kept in /Users/maker/work/demo\"\n");
    match &kind {
        Kind::Luau(_) => text.push_str("kind = \"luau\"\n"),
        Kind::Program => text.push_str("run = [\"sh\", \"-c\", \"exit 0\"]\n"),
        Kind::Scenes => {}
    }
    text.push_str(&format!("capabilities = [\"places\"]\n\n[engines]\ncursio = \"{engine}\"\n"));
    for (scene, bytes) in scenes {
        text.push_str(&format!("\n[[backgrounds]]\nid = \"{scene}\"\nname = \"Scene {scene}\"\n[[backgrounds.layers]]\npicture = \"img/{scene}.png\"\ndepth = 0\n"));
        fs::write(dir.join("img").join(format!("{scene}.png")), bytes).expect("the picture");
    }
    text.push_str(extra);
    fs::write(dir.join("plugin.toml"), text).expect("the manifest");
    if let Kind::Luau(code) = kind {
        fs::write(dir.join("init.luau"), code).expect("the code");
    }
    dir
}

/// Every file under `dir` with its bytes, by path: what a test sets against what it was before to see that nothing was changed.
pub(crate) fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).expect("the folder").flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).expect("what the entry is");
            if meta.is_dir() {
                out.push((format!("{}/", path.strip_prefix(root).expect("below the root").display()), Vec::new()));
                walk(root, &path, out);
            } else if meta.is_file() {
                out.push((path.strip_prefix(root).expect("below the root").display().to_string(), fs::read(&path).expect("the file")));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

/// A plugin that gives two scenes, written into a folder of the test's own with pictures that the test draws: the shape of `testkit::scene_plugin`, which only a build with a window has, so that the
/// tests of sharing a look run in a build that has none. It is data only, and the window's own words about it are in its manifest (`protocol`, `capabilities`, `engines`) for a test to see that none of them is shared.
pub(super) mod looks {
    use crate::plugin_proto::BACKGROUNDS_SINCE;
    use crate::testkit::scratch::Scratch;
    use std::path::PathBuf;

    /// The plugin's id, and the ids of its two scenes.
    pub const PLUGIN: &str = "scene-fixture";
    pub const PALE: &str = "pale-morning";
    pub const NIGHT: &str = "night-pines";

    /// The one setting that a plugin that gives scenes may declare without a program: how far its layers follow the pointer.
    pub const STEPS: &str = "[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"off\", \"subtle\", \"normal\", \"deep\"]\ndefault = \"normal\"\n";

    /// The plugin as it stands in the folder of a computer's plugins.
    pub struct Fixture {
        _folder: Scratch,
        /// The folder of the computer's plugins, and the plugin's own folder in it.
        pub plugins: PathBuf,
        pub dir: PathBuf,
    }

    /// A picture of 24 by 16 pixels that no other `seed` draws the same, with a few clear pixels in it, as the bytes of a PNG.
    fn picture(seed: u32) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(24 * 16 * 4);
        for y in 0..16u32 {
            for x in 0..24u32 {
                pixels.extend([(x * 9 + seed * 40) as u8, (y * 14 + seed * 17) as u8, ((x + y) * 5 + seed * 29) as u8, if (x + y + seed) % 7 == 0 { 0 } else { 255 }]);
            }
        }
        super::encode_uncompressed_png(24, 16, 6, &pixels).expect("a PNG")
    }

    /// The manifest: both scenes with their layers from the back to the front, then `settings`.
    fn manifest(settings: &str) -> String {
        format!(
            "id = \"{PLUGIN}\"\nname = \"Scene fixture\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n\
             [[backgrounds]]\nid = \"{PALE}\"\nname = \"Pale morning\"\nparallax = {{ x = 14, y = 9 }}\n\
             [[backgrounds.layers]]\npicture = 'pictures/pale-sky.png'\ndepth = 0\n\
             [[backgrounds.layers]]\npicture = 'pictures/pale-hills.png'\ndepth = 1\n\
             [[backgrounds.layers]]\npicture = 'pictures/pale-field.png'\ndepth = 3\n\
             [[backgrounds]]\nid = \"{NIGHT}\"\nname = \"Night pines\"\nparallax = {{ x = 14, y = 9 }}\n\
             [[backgrounds.layers]]\npicture = 'pictures/night-sky.png'\ndepth = 0\n\
             [[backgrounds.layers]]\npicture = 'pictures/night-pines.png'\ndepth = 2\n{settings}"
        )
    }

    /// The plugin with no setting of its own.
    pub fn install(name: &str) -> Fixture {
        install_with(name, "")
    }

    /// The plugin with the tables of `[[settings]]` that `settings` holds at the end of its manifest.
    pub fn install_with(name: &str, settings: &str) -> Fixture {
        let folder = Scratch::new(name);
        let plugins = folder.create().canonicalize().expect("the folder of the plugins");
        let dir = plugins.join(PLUGIN);
        std::fs::create_dir_all(dir.join("pictures")).expect("the plugin's folder");
        for (seed, file) in ["pale-sky", "pale-hills", "pale-field", "night-sky", "night-pines"].iter().enumerate() {
            std::fs::write(dir.join("pictures").join(format!("{file}.png")), picture(seed as u32)).expect("a picture is written");
        }
        std::fs::write(dir.join("plugin.toml"), manifest(settings)).expect("the manifest");
        Fixture { _folder: folder, plugins, dir }
    }
}

// ---- the parts of a theme file ----

/// One picture as a `[[resources]]` table, with its size and checksum and bytes as a maker's Cursio writes them.
pub(super) fn resource(name: &str, bytes: &[u8]) -> String {
    format!("[[resources]]\nname = \"{name}\"\nbytes = {}\nsha256 = \"{}\"\ndata = \"{}\"\n", bytes.len(), crate::sha256::hex(bytes), crate::mcp::base64(bytes))
}

/// A scene as a `[[scenes]]` table with one layer over `picture`, and `more` lines at the end of the layer.
pub(super) fn scene(id: &str, picture: &str, more: &str) -> String {
    format!("[[scenes]]\nid = \"{id}\"\nname = \"Scene {id}\"\n[[scenes.layers]]\npicture = \"{picture}\"\ndepth = 0\n{more}")
}

/// A theme file: the header lines that every file has, `head` after them, and then each of `parts` as a block of its own.
pub(super) fn file_of(head: &str, parts: &[String]) -> String {
    format!("format = \"cursio-thread-theme\"\nversion = 1\nname = \"Demo theme\"\n{head}\n{}", parts.join("\n"))
}

/// The theme file of one scene over one 4 by 3 picture, the smallest file that is whole.
pub(crate) fn small_file() -> String {
    file_of("", &[scene("dawn", "img/first.png", ""), resource("img/first.png", &png(4, 3, 120))])
}

/// The same with `head` lines added to the header.
pub(crate) fn small_file_with(head: &str) -> String {
    file_of(head, &[scene("dawn", "img/first.png", ""), resource("img/first.png", &png(4, 3, 120))])
}
