//! `cursio plugin new ID --luau`: the template of a plugin that only changes how the window looks. It is no program and has nothing to build: a manifest with one scene for behind the Thread (three layers of
//! pictures, a sky, a far ridge and a near one from the back to the front, the way `plugins/project-grounds` lays its scenes), a few lines of Luau that put a chip in the head of a pane, and this guide as its README. The chip is a control
//! of the window's own, and its `tone` is a name of the Theme (`accent`, `good`, ...) that the window draws in the colours of the look that is worn, so the plugin names no colour and no size and looks right
//! in a light window and in a dark one. The pictures are made here, small and soft: the window stretches a picture over the whole Thread, and a soft one shows no edge.

use crate::plugin_host::is_valid_plugin_id;
use crate::plugin_proto::LUAU_SINCE;
use crate::plugin_scaffold::{VISUAL, title_from_id, toml_basic};
use std::fs;
use std::path::{Path, PathBuf};

/// The size of the pictures of the first scene, in pixels.
const WIDTH: u32 = 64;
const HEIGHT: u32 = 36;

/// The sky: a dusk that goes from a deep blue at the top to a warm violet at the horizon, with no see-through part.
fn sky() -> Vec<u8> {
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 3) as usize);
    for row in 0..HEIGHT {
        let share = row as f32 / (HEIGHT - 1) as f32;
        let mix = |top: f32, bottom: f32| (top + (bottom - top) * share).round() as u8;
        for _ in 0..WIDTH {
            pixels.extend_from_slice(&[mix(18.0, 104.0), mix(24.0, 70.0), mix(52.0, 122.0)]);
        }
    }
    crate::term_images::encode_uncompressed_png(WIDTH, HEIGHT, 2, &pixels).unwrap_or_default()
}

/// A ridge of one colour that stands `level` rows down the picture and rises and falls by its two waves, with a soft edge and nothing above it, so the layers behind show through where this one has none.
fn ridge(level: f32, long: f32, short: f32, colour: [u8; 3]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            let edge = level + 3.0 * (column as f32 / long).sin() + 2.0 * (column as f32 / short).cos();
            // A pixel is whole below the ridge, none above it, and one step of the edge is half.
            let alpha = (row as f32 - edge + 0.5).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[colour[0], colour[1], colour[2], (alpha * 255.0).round() as u8]);
        }
    }
    crate::term_images::encode_uncompressed_png(WIDTH, HEIGHT, 6, &pixels).unwrap_or_default()
}

/// The far ridge: a pale one a little below the middle, which the sky seems to fade into.
fn far() -> Vec<u8> {
    ridge(17.0, 9.0, 3.5, [58, 46, 94])
}

/// The near ridge: a dark one along the bottom, in front of the far one.
fn near() -> Vec<u8> {
    ridge(25.0, 6.0, 2.5, [16, 18, 34])
}

/// The manifest: a scene of three layers, and the one place that the Luau fills.
fn manifest(id: &str, description: &str) -> String {
    let name = toml_basic(&title_from_id(id));
    let description = toml_basic(description);
    format!(
        r#"id = "{id}"
name = "{name}"
version = "0.1.0"
description = "{description}"
kind = "luau"
capabilities = ["places"]
engines = {{ cursio = "{LUAU_SINCE}" }}

# A background for behind the Thread. Its layers are pictures of this folder, from the back to the front: `depth` is how far a layer follows the pointer (0 stands still, 8 follows
# it most), `bleed` is how much more picture a moving layer holds on each side so that its edge never shows, and `dark` is the kind of window the scene is made for. The window draws a
# scene itself, so it works whether or not `init.luau` runs. Add more scenes with more `[[backgrounds]]` tables.
[[backgrounds]]
id = "dusk"
name = "Dusk"
dark = true
parallax = {{ x = -24, y = -10 }}

[[backgrounds.layers]]
picture = "img/sky.png"
depth = 0.2

[[backgrounds.layers]]
picture = "img/far.png"
depth = 0.5
bleed = 0.05
motion = {{ period = 280, ease = "smooth", alternate = true, phase = 0.25, keys = [ {{ at = 0, x = -0.017 }}, {{ at = 1, x = 0.017 }} ] }}

[[backgrounds.layers]]
picture = "img/near.png"
depth = 0.8
bleed = 0.05
motion = {{ period = 220, ease = "smooth", alternate = true, phase = 0.25, keys = [ {{ at = 0, x = -0.0256 }}, {{ at = 1, x = 0.0256 }} ] }}
"#
    )
}

/// The Luau of the template: a chip in the head of each pane, with the tone of the Theme and a tip.
fn init_luau(id: &str) -> String {
    let words = title_from_id(id).replace('\\', "").replace('"', "");
    format!(
        "-- A chip in the head of each pane. It is a control of the window's own, drawn in the Theme that is worn: `tone` is one of neutral, accent, good, warn, bad and info, never a colour.\n\
         -- Take the line out to keep the scene only; the scenes in plugin.toml do not need this file.\n\
         cursio.place{{ place = \"pane.chip\", data = {{ text = \"{words}\", tone = \"accent\", tip = \"A look made with an agent\" }} }}\n\
         print(\"loaded\")\n"
    )
}

/// Scaffolds the plugin `id` at `plugins_dir/<id>` with the files of the template. Refuses an id that is not a plugin's and a folder that is there already, and leaves nothing where a file cannot be
/// written. The pictures are made by the call, and are the same each time.
pub fn scaffold_luau_in(plugins_dir: &Path, id: &str, description: Option<&str>) -> Result<PathBuf, String> {
    if !is_valid_plugin_id(id) {
        return Err(format!("invalid plugin id `{id}`: must be 1..=40 lowercase ASCII letters, digits, or hyphens (`[a-z0-9][a-z0-9-]{{0,39}}`)"));
    }
    if cfg!(windows) && crate::os_fs::names_a_device(id) {
        return Err(format!("plugin id `{id}` is a name that Windows keeps for a device, so no folder can be called that there"));
    }
    let dir = plugins_dir.join(id);
    let cannot = |error: &std::io::Error| format!("failed to create {}: {}", dir.display(), crate::io_words::why(error));
    // The folder is claimed in one step, as `plugin new` claims it: two that begin at one instant do not write into one folder.
    let mut claimed = fs::create_dir(&dir);
    if claimed.as_ref().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound) {
        fs::create_dir_all(plugins_dir).map_err(|error| cannot(&error))?;
        claimed = fs::create_dir(&dir);
    }
    match claimed {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(format!("plugin `{id}` already exists at {} (refusing to overwrite)", dir.display()));
        }
        Err(error) => return Err(cannot(&error)),
    }
    let description = description.map(str::trim).filter(|text| !text.is_empty()).unwrap_or("A look for Cursio");
    let readme = format!("# Writing a Cursio Plugin (Luau)\n\n{VISUAL}");
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("plugin.toml", manifest(id, description).into_bytes()),
        ("init.luau", init_luau(id).into_bytes()),
        ("README.md", readme.into_bytes()),
        ("img/sky.png", sky()),
        ("img/far.png", far()),
        ("img/near.png", near()),
    ];
    let written = fs::create_dir(dir.join("img")).map_err(|error| cannot(&error)).and_then(|()| {
        files.iter().try_for_each(|(rel, bytes)| {
            let path = dir.join(rel);
            fs::write(&path, bytes).map_err(|error| format!("failed to write {}: {}", path.display(), crate::io_words::why(&error)))
        })
    });
    if let Err(why) = written {
        let _ = fs::remove_dir_all(&dir);
        return Err(why);
    }
    Ok(dir)
}

#[cfg(test)]
#[path = "plugin_scaffold_visual_tests.rs"]
mod tests;
