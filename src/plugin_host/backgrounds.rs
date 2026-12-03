//! What `[[backgrounds]]` of `plugin.toml` may say (b2697): the scenes that a plugin gives for the ground behind an empty Thread.
//!
//! A scene is DATA ONLY. Its layers are pictures that lie in the plugin's own folder, from the back to the front, each with how deep it lies; the window moves them a little with the
//! pointer and draws them itself, and no program of the plugin runs for it. So a plugin may have no `run`: it is then only data, and the manifest may hold nothing else that a program
//! would have to answer. The settings that the window answers itself are `parallax` (b2700): how far the layers follow the pointer, a choice among the four steps of `plugin_scenes::Follow`
//! that the plugin may narrow to some of them, kept in the person's own file; and, besides it, `motion` (how fast the scene's own motion goes), `effect`, `effect_strength` and `effect_characters` (the
//! effect it wears), each a choice among the steps of `plugin_scenes::steps`; a data-only plugin may declare these and no other. What a layer does while its scene moves is a table of keys in the layer
//! (`LayerMotion`, whose limits are `plugin_proto::MAX_MOTION_KEYS` and the others): it is checked here too. What the manifest says is checked here in the words of its other
//! tables (`line N: ...`); the pictures themselves are looked at when the window reads them (`plugin_scenes`), not when the manifest is read.
//!
//! A manifest that has the table names, in `engines.cursio`, the Cursio that first reads it (`BACKGROUNDS_SINCE`). A Cursio that does not know the table would ignore the scenes of a plugin
//! that has a program and fail to read one that has none, so its turn-on refuses the plugin by the lowest build the manifest names (`needs::turn_on_refusal`), in words that say which
//! Cursio it needs; and this one refuses a manifest that has the table and does not name that build, so that no manifest it accepts can slip past an older one. Both are pinned in
//! `backgrounds_tests`.

use super::*;
use crate::plugin_scenes::steps::{Density, Effect, Pace, Step, Strength};
use crate::plugin_scenes::Follow;

/// Whether `name` is a plain name for a scene: one to `MAX_BACKGROUND_NAME` letters once the blanks at its ends are taken off, and no control character and no mark that shows nothing
/// among them. The name stands in the list of Settings in the plugin's own words.
pub fn is_plain_name(name: &str) -> bool {
    let name = name.trim();
    (1..=MAX_BACKGROUND_NAME).contains(&name.chars().count()) && !name.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch))
}

/// What is wrong with the path of a picture, in words that follow "picture `PATH` ": nothing when it stays below the plugin's folder and names a PNG, JPEG or WebP file. Only the
/// way it is written is looked at here; whether the file is there, how big it is and what it holds is for the window when it reads it (`plugin_scenes::read_pack`).
pub fn picture_path_problem(path: &str) -> Option<&'static str> {
    picture_path_problem_on(path, cfg!(windows))
}

/// `picture_path_problem` for a system that is said: on Windows a part of a path that is a name the system keeps for a device (`CON.png`, `nul/a.png`) is no file and no folder, as `library::check_name` says of a
/// name (b4886), so a manifest that names one is refused there in these words and not found missing at the first look. The rule of Windows is asked with a flag so that the tests run it on every system.
pub(crate) fn picture_path_problem_on(path: &str, windows: bool) -> Option<&'static str> {
    if path.is_empty() {
        return Some("is empty");
    }
    if path.len() > MAX_PICTURE_PATH {
        return Some("is too long");
    }
    if path.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch) || matches!(ch, '\\' | ':')) {
        return Some("has a character that a path in a manifest does not (a control character, `\\` or `:`)");
    }
    if path.starts_with('/') {
        return Some("must lie inside the plugin's folder, not at the root");
    }
    for part in path.split('/') {
        match part {
            "" => return Some("has an empty part (a doubled `/`, or one at the end)"),
            "." | ".." => return Some("must not use `.` or `..`: a picture lies below the plugin's folder"),
            part if windows && crate::os_fs::names_a_device(part) => {
                return Some("has a part (`CON`, `NUL`, `COM1` and the like, with or without an ending) that Windows keeps for a device, which no file or folder can be called there");
            }
            _ => {}
        }
    }
    let extension = Path::new(path).extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase);
    if !matches!(extension.as_deref(), Some("png" | "jpg" | "jpeg" | "webp")) {
        return Some("must be a PNG, JPEG or WebP picture (ending in `.png`, `.jpg`, `.jpeg` or `.webp`)");
    }
    None
}

/// Where the `index`-th scene begins in the text: its `[[backgrounds]]` line, or the key where the scenes are written as one array.
fn scene_offset(raw: &str, index: usize) -> usize {
    raw.match_indices("[[backgrounds]]").nth(index).map(|(at, _)| at).or_else(|| raw.find("backgrounds")).unwrap_or(0)
}

/// The line of the first `needle` at or after `from`, and the line of `from` itself when there is none.
fn line_after(raw: &str, from: usize, needle: &str) -> usize {
    let found = raw.get(from..).and_then(|rest| rest.find(needle)).map_or(from, |at| from + at);
    line_at_offset(raw, found)
}

/// The pieces of a koi that follow one path a few seconds apart play ONE table of keys each, and a table is a hundred keys; written out for every piece the manifest of a scene was most of what the host may
/// read (`MAX_MANIFEST_BYTES`). So a layer's `motion` may say `like = N`, the number of an EARLIER layer of its scene (counting from 0, as `follows` does), and it then plays that layer's table: the whole of it
/// is copied, and whatever the layer says itself besides (its own `phase` above all, a `pivot`, even a `period`) replaces what was copied. The copy is of the table as it is once the layer it names has been
/// read, so a layer may be like one that is like another. This is done on the text's own tables before anything is read from them, so that everything after it (the checks, the window) sees plain tables, and a
/// `like` that cannot be followed is a refusal in the words of the other tables: the scene's line, the scene, the layer and what is wrong.
pub(super) fn share_tables(table: &mut toml::map::Map<String, toml::Value>, raw: &str) -> Result<(), String> {
    share_tables_within(table, raw, MAX_COPIED_KEYS)
}

/// The most keys that the copies of `like` may make in one manifest, every scene of it together. A valid manifest of 315 KB made only of `like` layers (32 scenes of 96 layers, each a table of 128 keys)
/// took 379 MiB to read, the copies being what is read and not the text; the pieces of a real koi are about a thousand keys a scene, so 40,000 is thirty times what a scene of the kind needs (b4902).
/// A copy that would take the count over it is refused where it stands, in the words of the other tables, and nothing is copied for it.
pub const MAX_COPIED_KEYS: usize = 40_000;

/// `share_tables` with the bound of the caller's own (a test that cannot write forty thousand keys).
pub(super) fn share_tables_within(table: &mut toml::map::Map<String, toml::Value>, raw: &str, most_copied: usize) -> Result<(), String> {
    let Some(toml::Value::Array(scenes)) = table.get_mut("backgrounds") else {
        return Ok(());
    };
    // The keys that the copies made so far hold, over all the scenes: a table with no keys counts as one, as its copy costs that much.
    let mut copied = 0usize;
    // A manifest with more scenes, or a scene with more layers, than the host reads is refused by `check` whatever is in it: no copy is made for it.
    for (index, scene) in scenes.iter_mut().enumerate().take(MAX_BACKGROUNDS) {
        let id = scene.get("id").and_then(toml::Value::as_str).map(|id| shown(id, 40)).unwrap_or_default();
        let Some(layers) = scene.get_mut("layers").and_then(toml::Value::as_array_mut) else {
            continue;
        };
        // A layer that says only `like` is not a table the reader can refuse by its own words, so the count is refused here, in the words `check` has for it, and no copy is made for it.
        if layers.len() > MAX_BACKGROUND_LAYERS {
            let line = line_at_offset(raw, scene_offset(raw, index));
            return Err(format!("line {line}: background `{id}` has {} layers (at most {MAX_BACKGROUND_LAYERS} allowed)", layers.len()));
        }
        let like_of = |layer: &toml::Value| layer.get("motion").and_then(|motion| motion.get("like")).cloned();
        // Which layers a later one is like, so that only those tables are copied aside.
        let mut wanted: HashSet<usize> = HashSet::new();
        for layer in layers.iter() {
            if let Some(toml::Value::Integer(of)) = like_of(layer)
                && let Ok(of) = usize::try_from(of)
            {
                wanted.insert(of);
            }
        }
        let mut kept: std::collections::HashMap<usize, toml::map::Map<String, toml::Value>> = std::collections::HashMap::new();
        for (number, layer) in layers.iter_mut().enumerate() {
            let here = || line_at_offset(raw, scene_offset(raw, index));
            if let Some(like) = like_of(layer) {
                let Some(of) = (match like {
                    toml::Value::Integer(of) => usize::try_from(of).ok(),
                    _ => None,
                }) else {
                    return Err(format!("line {}: background `{id}`: layer {} says `like` of something that is not the number of an earlier layer (a whole number from 0)", here(), number + 1));
                };
                if of >= number {
                    return Err(format!("line {}: background `{id}`: layer {} says `like = {of}`, which is not before it (a layer is like an earlier one, counting from 0)", here(), number + 1));
                }
                let Some(source) = kept.get(&of) else {
                    return Err(format!("line {}: background `{id}`: layer {} says `like = {of}`, and that layer has no table of motion to play", here(), number + 1));
                };
                copied = copied.saturating_add(source.get("keys").and_then(toml::Value::as_array).map_or(1, |keys| keys.len().max(1)));
                if copied > most_copied {
                    return Err(format!(
                        "line {}: background `{id}`: layer {} says `like = {of}`, and the copies in this manifest would be more than {most_copied} keys together (the most that may be copied)",
                        here(),
                        number + 1
                    ));
                }
                let mut copy = source.clone();
                if let Some(own) = layer.get_mut("motion").and_then(toml::Value::as_table_mut) {
                    own.remove("like");
                    for (key, value) in std::mem::take(own) {
                        copy.insert(key, value);
                    }
                    *own = copy;
                }
            }
            // A table with more keys than the host reads is refused by `check` where it stands, and no layer is made like it.
            if wanted.contains(&number)
                && let Some(motion) = layer.get("motion").and_then(toml::Value::as_table)
                && motion.get("keys").and_then(toml::Value::as_array).is_none_or(|keys| keys.len() <= crate::plugin_proto::MAX_MOTION_KEYS)
            {
                kept.insert(number, motion.clone());
            }
        }
    }
    Ok(())
}

/// A line number that is worked out only when a refusal prints it. A scene made of parts has hundreds of layers in a manifest of hundreds of kilobytes, and counting the lines up to each of them,
/// or to each scene, before anything was wrong was most of the seconds that the window took to start, and it was done again at every look of the host at its plugins.
struct Lazy<F: Fn() -> usize>(F);

impl<F: Fn() -> usize> std::fmt::Display for Lazy<F> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}", (self.0)())
    }
}

/// What the scenes of a manifest may say: no more than `MAX_BACKGROUNDS`, each with an id that is plain and its own, a plain name, one to `MAX_BACKGROUND_LAYERS` layers whose pictures
/// are paths below the folder and whose depths lie from 0 to `MAX_LAYER_DEPTH`, and a parallax of at most `MAX_PARALLAX` points on each axis; and that the manifest names the Cursio
/// that reads them. A manifest with no scenes is not looked at.
pub(super) fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    if manifest.backgrounds.is_empty() {
        return Ok(());
    }
    let first = Lazy(|| line_at_offset(raw, scene_offset(raw, 0)));
    let named = manifest.engines.cursio.as_deref();
    if named.is_none_or(|needs| crate::update_version::is_newer(needs, BACKGROUNDS_SINCE)) {
        let said = named.map(|needs| format!(" (it names {})", shown(needs, 40))).unwrap_or_default();
        return Err(format!(
            "line {first}: `[[backgrounds]]` needs `engines.cursio = \"{BACKGROUNDS_SINCE}\"` or newer: a Cursio that does not know scenes would ignore them, or fail to read the plugin{said}"
        ));
    }
    if manifest.backgrounds.len() > MAX_BACKGROUNDS {
        return Err(format!("line {first}: plugin declares {} backgrounds (at most {MAX_BACKGROUNDS} allowed)", manifest.backgrounds.len()));
    }
    let mut seen = HashSet::new();
    for (index, spec) in manifest.backgrounds.iter().enumerate() {
        let here = Lazy(|| line_at_offset(raw, scene_offset(raw, index)));
        if !crate::plugin_scenes::is_valid_scene_id(&spec.id) {
            return Err(format!(
                "line {here}: background id `{}` must be lower-case letters and digits with `-` and `_`, from a letter or digit, at most 40 long",
                shown(&spec.id, 40)
            ));
        }
        if !seen.insert(spec.id.as_str()) {
            return Err(format!("line {here}: duplicate background id `{}`", spec.id));
        }
        if !is_plain_name(&spec.name) {
            return Err(format!(
                "line {here}: background `{}` needs a name of 1 to {MAX_BACKGROUND_NAME} letters, with no control or hidden character in it",
                spec.id
            ));
        }
        if spec.layers.is_empty() {
            return Err(format!("line {here}: background `{}` has no layers: a scene is at least one picture", spec.id));
        }
        if spec.layers.len() > MAX_BACKGROUND_LAYERS {
            return Err(format!("line {here}: background `{}` has {} layers (at most {MAX_BACKGROUND_LAYERS} allowed)", spec.id, spec.layers.len()));
        }
        if let Some(canvas) = spec.canvas
            && (!canvas.is_finite() || !(crate::plugin_scenes::MIN_CANVAS..=crate::plugin_scenes::MAX_CANVAS).contains(&canvas))
        {
            return Err(format!(
                "line {here}: background `{}`: canvas {canvas} must be from {} to {} (its width over its height)",
                spec.id,
                crate::plugin_scenes::MIN_CANVAS,
                crate::plugin_scenes::MAX_CANVAS
            ));
        }
        for (number, layer) in spec.layers.iter().enumerate() {
            let at = Lazy(|| line_after(raw, scene_offset(raw, index), &layer.picture));
            let node = layer.picture.is_empty();
            if node {
                if layer.motion.is_none() && layer.strokes.is_none() {
                    return Err(format!("line {at}: background `{}`: layer {} has no picture, so it only carries other layers, and needs a table of motion (or lines to draw)", spec.id, number + 1));
                }
            } else if let Some(problem) = picture_path_problem(&layer.picture) {
                return Err(format!("line {at}: background `{}`: picture `{}` {problem}", spec.id, shown(&layer.picture, 60)));
            }
            if let Some(strokes) = &layer.strokes {
                if !node {
                    return Err(format!("line {at}: background `{}`: layer {} has a picture and lines: a layer has the one or the other", spec.id, number + 1));
                }
                if let Some(problem) = strokes.problem() {
                    return Err(format!("line {at}: background `{}`: the lines of layer {} {problem}", spec.id, number + 1));
                }
            }
            if (node || layer.frame.is_some() || layer.follows.is_some()) && spec.canvas.is_none() {
                return Err(format!("line {at}: background `{}`: layer {} is a part of a drawing (a frame, no picture, or a layer it follows), so the scene needs a `canvas`", spec.id, number + 1));
            }
            if let Some(problem) = layer.frame.as_ref().and_then(|frame| frame.problem()) {
                return Err(format!("line {at}: background `{}`: the frame of layer {} {problem}", spec.id, number + 1));
            }
            if let Some(parent) = layer.follows
                && parent >= number
            {
                return Err(format!("line {at}: background `{}`: layer {} follows layer {}, which is not before it (a layer follows an earlier one, counting from 0)", spec.id, number + 1, parent));
            }
            if !layer.depth.is_finite() || !(0.0..=MAX_LAYER_DEPTH).contains(&layer.depth) {
                return Err(format!("line {at}: background `{}`: depth {} must be from 0 to {MAX_LAYER_DEPTH}", spec.id, layer.depth));
            }
            if let Some(opacity) = layer.opacity
                && (!opacity.is_finite() || !(0.0..=1.0).contains(&opacity))
            {
                return Err(format!("line {at}: background `{}`: picture `{}` has an opacity of {opacity}, which must be from 0 to 1", spec.id, shown(&layer.picture, 60)));
            }
            if let Some(bleed) = layer.bleed
                && (!bleed.is_finite() || !(0.0..=crate::plugin_proto::MAX_BLEED).contains(&bleed))
            {
                return Err(format!(
                    "line {at}: background `{}`: picture `{}` has a bleed of {bleed}, which must be from 0 to {}",
                    spec.id,
                    shown(&layer.picture, 60),
                    crate::plugin_proto::MAX_BLEED
                ));
            }
            if let Some(problem) = layer.motion.as_ref().and_then(|motion| motion.problem(layer.opacity.unwrap_or(1.0))) {
                let which = if node { format!("layer {}", number + 1) } else { format!("picture `{}`", shown(&layer.picture, 60)) };
                return Err(format!("line {at}: background `{}`: the motion of {which} {problem}", spec.id));
            }
        }
        for (axis, value) in [("x", spec.parallax.x), ("y", spec.parallax.y)] {
            if !value.is_finite() || value.abs() > MAX_PARALLAX {
                return Err(format!("line {here}: background `{}`: parallax {axis} {value} must be from -{MAX_PARALLAX} to {MAX_PARALLAX}", spec.id));
            }
        }
    }
    check_follow(manifest, raw)?;
    check_step::<Pace>(manifest, raw, "how fast the scene's own motion goes")?;
    check_step::<Effect>(manifest, raw, "the effect the scene wears")?;
    check_step::<Strength>(manifest, raw, "how strong that effect is")?;
    check_step::<Density>(manifest, raw, "how many characters the ascii effect draws")
}

/// What the manifest of a plugin that gives scenes says for one of the other settings that the window answers itself (`plugin_scenes::steps`): a choice, whose every choice is one of the steps of that
/// setting and each of them once. `about` says in a few words what the setting is, for the line of the refusal.
fn check_step<T: Step>(manifest: &PluginManifest, raw: &str, about: &str) -> Result<(), String> {
    let Some(spec) = manifest.settings.iter().find(|spec| spec.key == T::SETTING) else { return Ok(()) };
    let line = Lazy(|| line_of(raw, &format!("\"{}\"", T::SETTING)));
    let steps = T::ALL.iter().map(|step| step.word()).collect::<Vec<_>>().join(", ");
    if spec.kind != SettingKind::Choice {
        return Err(format!("line {line}: setting `{}` of a plugin that gives scenes is {about}, and the window reads it itself: it must be `kind = \"choice\"`", spec.key));
    }
    let mut seen = HashSet::new();
    for choice in &spec.choices {
        if T::from_word(choice).is_none() {
            return Err(format!("line {line}: setting `{}` has the choice `{}`, which is no step: the choices are some of {steps}", spec.key, shown(choice, 40)));
        }
        if !seen.insert(choice.as_str()) {
            return Err(format!("line {line}: setting `{}` has the choice `{choice}` more than once: each step is offered once", spec.key));
        }
    }
    Ok(())
}

/// What the manifest of a plugin that gives scenes says for the setting that the window answers itself, `parallax` (b2700): a choice, whose every choice is one of the steps of
/// `plugin_scenes::Follow` and each of them once (a plugin may offer some of the four). Another kind, or a word the window has no step for, would be a setting that nothing answers.
fn check_follow(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    let Some(spec) = manifest.settings.iter().find(|spec| spec.key == Follow::SETTING) else { return Ok(()) };
    let line = Lazy(|| line_of(raw, &format!("\"{}\"", Follow::SETTING)));
    let steps = Follow::ALL.map(Follow::word).join(", ");
    if spec.kind != SettingKind::Choice {
        return Err(format!("line {line}: setting `{}` of a plugin that gives scenes is how far the layers follow the pointer, and the window reads it itself: it must be `kind = \"choice\"`", spec.key));
    }
    let mut seen = HashSet::new();
    for choice in &spec.choices {
        if Follow::from_word(choice).is_none() {
            return Err(format!("line {line}: setting `{}` has the choice `{}`, which is no step: the choices are some of {steps}", spec.key, shown(choice, 40)));
        }
        if !seen.insert(choice.as_str()) {
            return Err(format!("line {line}: setting `{}` has the choice `{choice}` more than once: each step is offered once", spec.key));
        }
    }
    Ok(())
}

/// The keys of a manifest that a program would have to answer: what the plugin declares for its program to do or to hold.
fn what_a_program_answers(manifest: &PluginManifest) -> Vec<&'static str> {
    [
        ("build", manifest.build.is_some()),
        ("commands", !manifest.commands.is_empty()),
        ("rail", !manifest.rail.is_empty()),
        ("panels", !manifest.panels.is_empty()),
        ("fences", !manifest.fences.is_empty()),
        // The window answers `parallax` and the settings of the motion and the effect itself (`check_follow`, `check_step`), so a plugin that holds those alone is still data only.
        ("settings", manifest.settings.iter().any(|spec| ![Follow::SETTING, Pace::SETTING, Effect::SETTING, Strength::SETTING, Density::SETTING].contains(&spec.key.as_str()))),
        ("pane_actions", !manifest.pane_actions.is_empty()),
        ("composer_actions", !manifest.composer_actions.is_empty()),
        ("openers", !manifest.openers.is_empty()),
        ("tools", !manifest.tools.is_empty()),
        ("cli", !manifest.cli.is_empty()),
        ("checks_turns", manifest.checks_turns),
    ]
    .into_iter()
    .filter_map(|(key, held)| held.then_some(key))
    .collect()
}

/// A manifest with no `run`: the words that it always got when it gives no scene either, and for a plugin that gives scenes nothing when it holds nothing a program would answer, else
/// a refusal that names what it holds.
pub(super) fn check_without_run(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    if manifest.backgrounds.is_empty() {
        let line = line_of(raw, "run");
        return Err(format!("line {line}: `run` must be a non-empty argv list with no `..` path traversal"));
    }
    let held = what_a_program_answers(manifest);
    if held.is_empty() {
        return Ok(());
    }
    let first = line_at_offset(raw, scene_offset(raw, 0));
    let names: Vec<String> = held.iter().map(|key| format!("`{key}`")).collect();
    Err(format!("line {first}: a plugin with no `run` is data only, and {} would need a program to answer them: add `run`, or take them out", names.join(", ")))
}

// What a layer's opacity and its table of motion may say, and the choices of the motion and the effect that the window answers itself.
#[cfg(test)]
#[path = "backgrounds_motion_tests.rs"]
mod motion_tests;

// A layer that is like an earlier one (`like = N`) plays its table.
#[cfg(test)]
#[path = "backgrounds_like_tests.rs"]
mod like_tests;
