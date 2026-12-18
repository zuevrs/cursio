//! Looking at a theme file before anything is written: all of it is checked in memory, and what comes out is either a refusal that says why or a `Checked` theme whose every part has been through
//! the rules that a plugin's own scenes are held to. Nothing here touches the disk.
//!
//! What is looked at, in this order, and where it stops: the shape of the file (`file::parse`: text, TOML, ours, a version that is read, no key that is not in the shape); the name and the words
//! about what the maker's plugin did besides; the window's own choices; each picture (its name, size, checksum, its structure and pixels: `strip::clean`) and the weight of what each scene holds;
//! the way each layer names its picture (a name that is a plain one, held by the file); and last the scenes and the choices written as the manifest that a copy will have and read back by the very
//! reader that reads any plugin's manifest, so that every rule of a scene (its layers, its motion, its numbers) is asked of it there, and what is read must be the scenes that were written.

use super::file::{self, Envelope, MOST_LEFT_OUT, MOST_PICTURE_BYTES, MOST_PICTURES, MOST_SCENES, Resource, ThemeSetting};
use super::refusal::{Reason, Refusal};
use super::{manifest, strip};
use crate::plugin_host::backgrounds::picture_path_problem;
use crate::plugin_proto::picture::{MOST_BASE64, MOST_PIXELS};
use crate::plugin_proto::{MAX_MANIFEST_BYTES, MAX_PICTURE_BYTES, MAX_SCENE_BYTES, MAX_SCENE_PIXELS, PluginBackgroundSpec, PluginSettingSpec, SettingKind};
use crate::plugin_scenes::{PictureFormat, is_valid_scene_id};
use crate::term_images::{decode_base64, image_dimensions};
use std::collections::{HashMap, HashSet};

/// The id that a theme is read as while it is only being looked at: it is never a folder.
const LOOKED_AT_AS: &str = "theme-check";

/// The choices that the window answers by itself for a scene, which are the only settings a theme may carry: `parallax`, `motion`, `effect`, `effect_strength` and `effect_characters`.
pub(super) const WINDOW_CHOICES: [&str; 5] = ["parallax", "motion", "effect", "effect_strength", "effect_characters"];

/// One picture that a theme brings, whole and clean, under the name that its copy will give it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    /// Where it lies in the copy's folder: `img/1.png`, `img/2.webp`. Made here, from the order in which the scenes use pictures: nothing of the file's own names is kept.
    pub name: String,
    pub bytes: Vec<u8>,
}

/// A theme file that passed: what a copy of it is made of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Checked {
    pub name: String,
    /// The scenes, each layer naming its picture as the copy will (`Picture::name`).
    pub scenes: Vec<PluginBackgroundSpec>,
    /// The window's own choices, as a plugin declares them.
    pub settings: Vec<PluginSettingSpec>,
    /// The pictures, in the order in which the scenes first use them.
    pub pictures: Vec<Picture>,
    /// What the file says its maker's plugin did besides (codes for `lost::words`).
    pub left_out: Vec<String>,
}

impl Checked {
    /// How many bytes the pictures weigh together.
    pub(crate) fn picture_bytes(&self) -> u64 {
        self.pictures.iter().map(|picture| picture.bytes.len() as u64).sum()
    }
}

/// The ending that a copy gives a picture of this kind.
fn ending(format: PictureFormat) -> &'static str {
    match format {
        PictureFormat::Png => "png",
        PictureFormat::Jpeg => "jpg",
        PictureFormat::Webp => "webp",
    }
}

/// What kind of picture the ending of a name says it is.
fn kind_by_ending(name: &str) -> Option<PictureFormat> {
    match std::path::Path::new(name).extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some(PictureFormat::Png),
        "jpg" | "jpeg" => Some(PictureFormat::Jpeg),
        "webp" => Some(PictureFormat::Webp),
        _ => None,
    }
}

/// A line of the production reader's words without the place it names (`line 12: `), which is a place in a text that no one wrote.
fn without_line(why: &str) -> String {
    match why.strip_prefix("line ").and_then(|rest| rest.split_once(": ")) {
        Some((number, rest)) if number.chars().all(|digit| digit.is_ascii_digit()) => rest.to_string(),
        _ => why.to_string(),
    }
}

fn shown(text: &str) -> String {
    crate::program_status::shown(text, 40)
}

/// A name a person reads: some letters, none that do not show, and not more than `most`.
fn plain(text: &str, most: usize) -> Option<String> {
    let text = text.trim();
    let letters = text.chars().count();
    ((1..=most).contains(&letters) && !text.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch))).then(|| text.to_string())
}

/// The file's words about what its maker's plugin did besides: short words of a fixed alphabet, each once.
fn left_out_of(codes: &[String]) -> Result<Vec<String>, Refusal> {
    if codes.len() > MOST_LEFT_OUT {
        return Err(Refusal::new(Reason::TooBig, format!("it lists {} things that its maker's plugin did besides (at most {MOST_LEFT_OUT})", codes.len())));
    }
    let mut kept: Vec<String> = Vec::new();
    for code in codes {
        let fits = (1..=40).contains(&code.len())
            && code.bytes().next().is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
            && code.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b':' | b'.' | b'_' | b'-'));
        if !fits {
            return Err(Refusal::new(Reason::Corrupt, format!("`left_out` holds `{}`, which is not a short word of lower-case letters, digits and `:._-`", shown(code))));
        }
        if !kept.contains(code) {
            kept.push(code.clone());
        }
    }
    Ok(kept)
}

/// The window's choices that a theme carries, as a plugin declares them. A key that the window does not answer by itself is one that a program would have to: it is refused, and said so.
fn settings_of(rows: &[ThemeSetting]) -> Result<Vec<PluginSettingSpec>, Refusal> {
    let mut specs = Vec::new();
    for row in rows {
        if !WINDOW_CHOICES.contains(&row.key.as_str()) {
            return Err(Refusal::new(
                Reason::Code,
                format!("the setting `{}` would need a program to answer it; a theme offers only the choices that the window answers itself ({})", shown(&row.key), WINDOW_CHOICES.join(", ")),
            ));
        }
        if specs.iter().any(|spec: &PluginSettingSpec| spec.key == row.key) {
            return Err(Refusal::new(Reason::Scene, format!("the setting `{}` is there twice", row.key)));
        }
        let title = plain(&row.label, 40).ok_or_else(|| Refusal::new(Reason::Scene, format!("the label of the setting `{}` is empty, too long or has a character that does not show", row.key)))?;
        let word = |text: &str| !text.is_empty() && text.len() <= 24 && text.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-'));
        if row.choices.is_empty() || row.choices.len() > 8 || !row.choices.iter().all(|choice| word(choice)) || !word(&row.default) || !row.choices.contains(&row.default) {
            return Err(Refusal::new(Reason::Scene, format!("the setting `{}` needs from one to eight choices that are plain words, and its default must be one of them", row.key)));
        }
        specs.push(PluginSettingSpec {
            key: row.key.clone(),
            kind: SettingKind::Choice,
            title,
            default: serde_json::Value::String(row.default.clone()),
            choices: row.choices.clone(),
            min: None,
            max: None,
            description: None,
        });
    }
    Ok(specs)
}

/// A picture of the file that passed, under the name that the file gives it.
struct Held {
    name: String,
    format: PictureFormat,
    bytes: Vec<u8>,
    pixels: u64,
}

/// The pictures of the file, each one looked at on its own: the name, the size it says and the one it has, the SHA-256, and what the bytes are (`strip::clean`, which also takes off what is personal).
fn pictures_of(resources: &[Resource]) -> Result<Vec<Held>, Refusal> {
    if resources.len() > MOST_PICTURES {
        return Err(Refusal::new(Reason::TooBig, format!("it holds {} pictures (at most {MOST_PICTURES})", resources.len())));
    }
    let mut seen = HashSet::new();
    let mut together = 0u64;
    let mut held = Vec::with_capacity(resources.len());
    for resource in resources {
        let name = shown(&resource.name);
        if let Some(problem) = picture_path_problem(&resource.name) {
            return Err(Refusal::new(Reason::UnsafePath, format!("the picture name `{name}` {problem}")));
        }
        if !seen.insert(resource.name.to_ascii_lowercase()) {
            return Err(Refusal::new(Reason::Corrupt, format!("the picture `{name}` is there twice")));
        }
        if resource.bytes > MAX_PICTURE_BYTES || resource.data.len() > MOST_BASE64 {
            return Err(Refusal::new(Reason::TooBig, format!("the picture `{name}` is more than {} MiB", MAX_PICTURE_BYTES >> 20)));
        }
        let decoded = decode_base64(resource.data.as_bytes()).ok_or_else(|| Refusal::new(Reason::Corrupt, format!("the picture `{name}` is not base64")))?;
        if decoded.len() as u64 != resource.bytes {
            return Err(Refusal::new(Reason::Corrupt, format!("the picture `{name}` says it is {} bytes and holds {}", resource.bytes, decoded.len())));
        }
        if resource.sha256.len() != 64 || crate::sha256::hex(&decoded) != resource.sha256 {
            return Err(Refusal::new(Reason::Corrupt, format!("the picture `{name}` does not match its checksum")));
        }
        let clean = strip::clean(&decoded).map_err(|damage| Refusal::new(Reason::BadPicture, format!("the picture `{name}` {damage}")))?;
        if kind_by_ending(&resource.name) != Some(clean.format) {
            return Err(Refusal::new(Reason::BadPicture, format!("the picture `{name}` is named as one kind of picture and is another ({})", clean.format.word())));
        }
        let (width, height) = image_dimensions(&clean.bytes).ok_or_else(|| {
            Refusal::new(Reason::BadPicture, format!("the picture `{name}` has a size that cannot be read (cut short, damaged, or more than {} pixels on a side)", crate::term_images::MAX_IMAGE_DIM))
        })?;
        let pixels = u64::from(width) * u64::from(height);
        if pixels > MOST_PIXELS {
            return Err(Refusal::new(Reason::BadPicture, format!("the picture `{name}` is {width} by {height} pixels (at most {MOST_PIXELS} are allowed)")));
        }
        together += clean.bytes.len() as u64;
        if together > MOST_PICTURE_BYTES {
            return Err(Refusal::new(Reason::TooBig, format!("the pictures weigh more than {} MiB together", MOST_PICTURE_BYTES >> 20)));
        }
        held.push(Held { name: resource.name.clone(), format: clean.format, bytes: clean.bytes, pixels });
    }
    Ok(held)
}

/// The scenes joined to the pictures: each layer's picture is looked for in the file and given the name that the copy will have, in the order of first use; a picture that no layer uses is a refusal, and so is
/// a scene that holds more than a scene may.
fn join(mut scenes: Vec<PluginBackgroundSpec>, held: Vec<Held>) -> Result<(Vec<PluginBackgroundSpec>, Vec<Picture>), Refusal> {
    if scenes.is_empty() {
        return Err(Refusal::new(Reason::Scene, "it holds no scene"));
    }
    if scenes.len() > MOST_SCENES {
        return Err(Refusal::new(Reason::TooBig, format!("it holds {} scenes (at most {MOST_SCENES})", scenes.len())));
    }
    let by_name: HashMap<&str, usize> = held.iter().enumerate().map(|(at, picture)| (picture.name.as_str(), at)).collect();
    let mut slot: Vec<Option<usize>> = vec![None; held.len()];
    let mut order: Vec<usize> = Vec::new();
    let mut ids = HashSet::new();
    for scene in &mut scenes {
        scene.id = scene.id.trim().to_string();
        scene.name = scene.name.trim().to_string();
        if !is_valid_scene_id(&scene.id) || !ids.insert(scene.id.clone()) {
            return Err(Refusal::new(Reason::Scene, format!("the scene id `{}` is not a plain id, or is there twice", shown(&scene.id))));
        }
        let (mut weight, mut pixels) = (0u64, 0u64);
        for layer in &mut scene.layers {
            if layer.picture.is_empty() {
                continue;
            }
            if let Some(problem) = picture_path_problem(&layer.picture) {
                return Err(Refusal::new(Reason::UnsafePath, format!("scene `{}` has a layer whose picture name `{}` {problem}", scene.id, shown(&layer.picture))));
            }
            let at = *by_name
                .get(layer.picture.as_str())
                .ok_or_else(|| Refusal::new(Reason::Corrupt, format!("scene `{}` uses the picture `{}`, which the file does not hold", scene.id, shown(&layer.picture))))?;
            weight += held[at].bytes.len() as u64;
            pixels += held[at].pixels;
            if weight > MAX_SCENE_BYTES || pixels > MAX_SCENE_PIXELS {
                return Err(Refusal::new(Reason::TooBig, format!("the pictures of scene `{}` weigh more than {} MiB or hold more than {} million pixels together", scene.id, MAX_SCENE_BYTES >> 20, MAX_SCENE_PIXELS / 1_000_000)));
            }
            let number = *slot[at].get_or_insert_with(|| {
                order.push(at);
                order.len()
            });
            layer.picture = format!("img/{number}.{}", ending(held[at].format));
        }
    }
    if order.len() < held.len() {
        let unused = held.iter().enumerate().find(|(at, _)| slot[*at].is_none()).map(|(_, picture)| shown(&picture.name)).unwrap_or_default();
        return Err(Refusal::new(Reason::Corrupt, format!("the picture `{unused}` is held by the file and used by no scene")));
    }
    let mut held: Vec<Option<Held>> = held.into_iter().map(Some).collect();
    let pictures = order
        .iter()
        .enumerate()
        .filter_map(|(at, from)| {
            let picture = held[*from].take()?;
            Some(Picture { name: format!("img/{}.{}", at + 1, ending(picture.format)), bytes: picture.bytes })
        })
        .collect();
    Ok((scenes, pictures))
}

/// The theme in `bytes`, looked at as a whole and not written anywhere; or why it is not taken.
pub(crate) fn check(bytes: &[u8]) -> Result<Checked, Refusal> {
    let Envelope { name, left_out, settings, scenes, resources, .. } = file::parse(bytes)?;
    let name = plain(&name, crate::plugin_host::MAX_NAME_LETTERS)
        .ok_or_else(|| Refusal::new(Reason::Scene, format!("its name is empty, longer than {} letters, or has a character that does not show", crate::plugin_host::MAX_NAME_LETTERS)))?;
    let left_out = left_out_of(&left_out)?;
    let settings = settings_of(&settings)?;
    let held = pictures_of(&resources)?;
    let (scenes, pictures) = join(scenes, held)?;
    // The scenes and the choices as a copy's manifest says them, read back by the reader that every plugin's manifest goes through: its rules for a scene are asked of it here, and what it reads is
    // what was written or the file is not taken.
    let text = manifest::render(LOOKED_AT_AS, &name, &scenes, &settings).map_err(|why| Refusal::new(Reason::Corrupt, why))?;
    if text.len() > MAX_MANIFEST_BYTES {
        return Err(Refusal::new(Reason::TooBig, format!("its scenes take {} KiB as a manifest (at most {} KiB)", text.len() >> 10, MAX_MANIFEST_BYTES >> 10)));
    }
    let read = crate::plugin_host::parse_manifest(&text, LOOKED_AT_AS).map_err(|why| Refusal::new(Reason::Scene, without_line(&why)))?;
    let only_a_look = read.is_data_only() && !read.is_luau() && read.unknown.is_empty() && read.capabilities == ["places"] && read.backgrounds == scenes && read.settings.len() == settings.len();
    if !only_a_look {
        return Err(Refusal::new(Reason::Corrupt, "it cannot be written as a plugin that holds a look and nothing else"));
    }
    Ok(Checked { name, scenes, settings, pictures, left_out })
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
