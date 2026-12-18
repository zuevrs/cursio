//! Making a theme file from a plugin that gives scenes.
//!
//! Only what a scene is leaves the plugin's folder: the scene tables (read as the window reads them, so a scene that the window would leave out is not shared), the pictures that its layers name
//! (looked at and cleaned: `strip`), and the choices of motion and effect that the window answers itself. Not its code, its program, its access, its other files, its author's words, the places
//! where its pictures were kept (a picture is named by what it is made of), nor anything of the person's settings. What the plugin did besides is listed in the file as codes (`lost`) so that
//! whoever adds the theme can be told. The file that is made is read again by `read::check` before it is given back: a file that this Cursio would not take is not made.

use super::file::{self, Envelope, FORMAT, MOST_SCENES, Resource, ThemeSetting, VERSION};
use super::read::{self, WINDOW_CHOICES};
use super::{lost, strip};
use crate::plugin_host;
use crate::plugin_proto::{MAX_PICTURE_BYTES, PluginBackgroundSpec, SettingKind};
use crate::plugin_scenes;
use std::collections::HashMap;
use std::io::Read as _;
use std::path::Path;

/// What is asked of the export.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request<'a> {
    /// The plugin's id, which is its folder's name.
    pub id: &'a str,
    pub dir: &'a Path,
    /// The ids of the scenes to share; none means all of them.
    pub scenes: &'a [String],
    /// What the theme is called; none means the plugin's own name.
    pub name: Option<&'a str>,
}

/// A theme file that was made, and what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Built {
    /// The file's text.
    pub text: String,
    pub name: String,
    /// The scenes it holds, each as its id and its name.
    pub scenes: Vec<(String, String)>,
    pub pictures: usize,
    pub picture_bytes: u64,
    /// How many bytes of what is personal were taken out of the pictures.
    pub stripped: usize,
    /// What the plugin did besides, as codes (`lost::words`).
    pub left_out: Vec<String>,
}

/// The bytes of a picture's file, which `read_pack` has already looked at (it is whole, inside the plugin's folder and small enough); it is read again here with the same bound.
fn bytes_of(file: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|picture| picture.take(MAX_PICTURE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("a picture cannot be read: {}", crate::io_words::why_at(file, &error)))?;
    if bytes.len() as u64 > MAX_PICTURE_BYTES {
        return Err(format!("a picture is more than {} MiB", MAX_PICTURE_BYTES >> 20));
    }
    Ok(bytes)
}

/// The theme file for the scenes that `request` names.
pub(crate) fn build(request: &Request<'_>) -> Result<Built, String> {
    let plugin = plugin_host::discover_one(request.id, request.dir);
    let manifest = plugin.manifest.map_err(|why| format!("{} cannot be read: {why}", request.id))?;
    if manifest.backgrounds.is_empty() {
        return Err(format!("{} gives no scenes, so there is no theme to share", request.id));
    }
    let wanted: Vec<&PluginBackgroundSpec> = if request.scenes.is_empty() {
        manifest.backgrounds.iter().collect()
    } else {
        let mut chosen = Vec::new();
        for id in request.scenes {
            match manifest.backgrounds.iter().find(|spec| spec.id == *id) {
                Some(spec) if !chosen.iter().any(|one: &&PluginBackgroundSpec| one.id == *id) => chosen.push(spec),
                Some(_) => {}
                None => {
                    let has: Vec<&str> = manifest.backgrounds.iter().map(|spec| spec.id.as_str()).collect();
                    return Err(format!("{} has no scene `{id}`; its scenes are {}", request.id, has.join(", ")));
                }
            }
        }
        chosen
    };
    if wanted.len() > MOST_SCENES {
        return Err(format!("{} scenes are more than one file holds (at most {MOST_SCENES}): choose some of them", wanted.len()));
    }
    let found = plugin_scenes::read_pack(&manifest, request.dir);
    let mut scenes: Vec<PluginBackgroundSpec> = Vec::new();
    let mut resources: Vec<Resource> = Vec::new();
    let mut named: HashMap<String, String> = HashMap::new();
    let (mut stripped, mut picture_bytes) = (0usize, 0u64);
    for spec in &wanted {
        let Some(data) = found.scenes.iter().find(|scene| scene.id == spec.id) else {
            let why = found.skipped.iter().find(|left| left.scene == spec.id).map_or("the window does not give it", |left| left.why.as_str());
            return Err(format!("the scene `{}` cannot be shared: {why}", spec.id));
        };
        let mut scene = (*spec).clone();
        for (layer, held) in scene.layers.iter_mut().zip(&data.layers) {
            if layer.picture.is_empty() {
                continue;
            }
            let clean = strip::clean(&bytes_of(&held.file)?).map_err(|damage| format!("the picture `{}` {damage}", layer.picture))?;
            stripped += clean.left_out;
            let sum = crate::sha256::hex(&clean.bytes);
            let name = match named.get(&sum) {
                Some(name) => name.clone(),
                None => {
                    let ending = match clean.format {
                        plugin_scenes::PictureFormat::Png => "png",
                        plugin_scenes::PictureFormat::Jpeg => "jpg",
                        plugin_scenes::PictureFormat::Webp => "webp",
                    };
                    let name = format!("img/{}.{ending}", &sum[..16]);
                    picture_bytes += clean.bytes.len() as u64;
                    resources.push(Resource { name: name.clone(), bytes: clean.bytes.len() as u64, sha256: sum.clone(), data: crate::mcp::base64(&clean.bytes) });
                    named.insert(sum, name.clone());
                    name
                }
            };
            layer.picture = name;
        }
        scenes.push(scene);
    }
    // A twin that is not shared with it is a word about a scene that the file does not hold.
    let shared: Vec<String> = scenes.iter().map(|scene| scene.id.clone()).collect();
    for scene in &mut scenes {
        scene.twin = scene.twin.take().filter(|twin| shared.contains(twin));
    }
    let settings: Vec<ThemeSetting> = manifest
        .settings
        .iter()
        .filter(|spec| spec.kind == SettingKind::Choice && WINDOW_CHOICES.contains(&spec.key.as_str()) && !spec.choices.is_empty())
        .map(|spec| ThemeSetting {
            key: spec.key.clone(),
            label: crate::graphemes::head(&spec.title, 40).trim().to_string(),
            default: spec.default.as_str().filter(|word| spec.choices.iter().any(|choice| choice == word)).unwrap_or(&spec.choices[0]).to_string(),
            choices: spec.choices.clone(),
        })
        .collect();
    let name = crate::graphemes::head(request.name.unwrap_or(&manifest.name), plugin_host::MAX_NAME_LETTERS).trim().to_string();
    let left_out = lost::of_plugin(&manifest, request.dir);
    let listed: Vec<(String, String)> = scenes.iter().map(|scene| (scene.id.clone(), scene.name.clone())).collect();
    let pictures = resources.len();
    let envelope = Envelope { format: FORMAT.to_string(), version: VERSION, name: name.clone(), left_out: left_out.clone(), settings, scenes, resources };
    let text = file::render(&envelope).map_err(|why| format!("the theme cannot be written: {why}"))?;
    // What is made must be what this Cursio takes: a file that it would refuse (too big as a manifest, a picture it does not accept) is not handed out.
    read::check(text.as_bytes()).map_err(|refusal| format!("this theme cannot be shared as a file: {refusal}"))?;
    Ok(Built { text, name, scenes: listed, pictures, picture_bytes, stripped, left_out })
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
