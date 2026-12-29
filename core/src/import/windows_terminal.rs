//! Windows Terminal: `settings.json`, in the `LocalState` folder of its package. It is JSON that may have comments in it (the program starts every file
//! with a few lines of them) and a comma before a closing bracket, so it is read as OpenCode's file is (`mcp_setup::parse_lenient`).
//!
//! What a profile says is over what `profiles.defaults` says for all of them, and only the profile that opens by default is read: Cursio has one font
//! and one set of colours for all its tabs. The colours are those of the scheme that profile names, as the file holds it under `schemes`, with the
//! colours that the profile sets itself over them. Like the readers of the two plist files this one leaves `Imported::finish` to `import::load`, so
//! that what Cursio has no place for (the shell, the starting folder, the opacity) is said once and not twice.

use super::{Colours, Imported, Rgb, Source, colour};
use crate::config::CursorShapeSetting;
use serde_json::{Map, Value};

type Object = Map<String, Value>;

/// What a scheme calls its sixteen colours, in the order of ANSI (it says `purple` for magenta).
const ANSI: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "purple",
    "cyan",
    "white",
    "brightBlack",
    "brightRed",
    "brightGreen",
    "brightYellow",
    "brightBlue",
    "brightPurple",
    "brightCyan",
    "brightWhite",
];

/// A word of the file as it is shown to a person: no control characters (the line may be printed to a terminal), and not long.
fn shown(text: &str) -> String {
    let plain: String = text.chars().filter(|ch| !ch.is_control()).collect();
    crate::graphemes::head(plain.trim(), 100).to_string()
}

fn word<'a>(object: &'a Object, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

fn shade(object: &Object, key: &str) -> Option<Rgb> {
    word(object, key).and_then(colour)
}

/// The colours that a scheme holds: the text, the background, the cursor, the selection and the sixteen of ANSI. A colour that is not there is not said.
fn colours_of(scheme: &Object) -> Colours {
    let mut colours = Colours {
        fg: shade(scheme, "foreground"),
        bg: shade(scheme, "background"),
        cursor: shade(scheme, "cursorColor"),
        selection_bg: shade(scheme, "selectionBackground"),
        ..Colours::default()
    };
    for (slot, name) in colours.ansi.iter_mut().zip(ANSI) {
        *slot = shade(scheme, name);
    }
    colours
}

/// What one profile says, over what all of the profiles say.
struct Profile<'a> {
    own: Option<&'a Object>,
    shared: Option<&'a Object>,
}

impl<'a> Profile<'a> {
    /// What the profile says of `key`, or else what all profiles say. A `null` says nothing: the profile then has what the others have.
    fn get(&self, key: &str) -> Option<&'a Value> {
        [self.own, self.shared].into_iter().flatten().find_map(|object| object.get(key).filter(|value| !value.is_null()))
    }

    /// `key` inside the object `font`, or else the name that the first versions of the file gave it (`first_versions`: `fontFace`, `fontSize`).
    fn font(&self, key: &str, first_versions: &str) -> Option<&'a Value> {
        [self.own, self.shared].into_iter().flatten().find_map(|object| {
            let inside = object.get("font").and_then(Value::as_object).and_then(|font| font.get(key));
            inside.or_else(|| object.get(first_versions)).filter(|value| !value.is_null())
        })
    }
}

/// What a profile's `padding` says: one number for the four sides, two for the sides and then the top and the bottom, four for the left, the top, the right and the bottom. Cursio has the room at the
/// sides and the room under the last row, as Ghostty's two paddings are, so each is read as Ghostty's is (`ghostty::padding`): the two sides of an axis are one number, or it is skipped with its reason.
fn padding(out: &mut Imported, value: &Value) {
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => return,
    };
    let numbers: Vec<&str> = text.split(',').map(str::trim).collect();
    let (across, down) = match numbers.as_slice() {
        [all] => (all.to_string(), all.to_string()),
        [across, down] => (across.to_string(), down.to_string()),
        [left, top, right, bottom] => (format!("{left},{right}"), format!("{top},{bottom}")),
        _ => {
            out.skip(format!("padding ({})", shown(&text)), "a padding in Windows Terminal is one number, two or four of them");
            return;
        }
    };
    out.padding_x = super::ghostty::padding(out, "padding at the sides", &across).or(out.padding_x);
    out.padding_y = super::ghostty::padding(out, "padding above and below", &down).or(out.padding_y);
}

/// How many different keys the file binds, in `keybindings` and in `actions` (an action of the older files has its keys in it): a key is one word or a list of them.
fn bound_keys(root: &Object) -> usize {
    let mut keys: Vec<&str> = Vec::new();
    for binding in ["keybindings", "actions"].into_iter().filter_map(|name| root.get(name).and_then(Value::as_array)).flatten().filter_map(Value::as_object) {
        match binding.get("keys") {
            Some(Value::String(one)) => keys.push(one),
            Some(Value::Array(several)) => keys.extend(several.iter().filter_map(Value::as_str)),
            _ => {}
        }
    }
    keys.sort_unstable();
    keys.dedup();
    keys.len()
}

/// The settings of Windows Terminal, as far as Cursio has the same. A file that is no JSON, or is JSON that is no object, is said to be left whole.
pub fn parse(file: &str) -> Imported {
    let mut out = Imported::new(Source::WindowsTerminal);
    let root = match crate::mcp_setup::parse_lenient(file) {
        Ok((Value::Object(root), _)) => root,
        Ok(_) => {
            out.skip("the whole file", "it is JSON, but it is not the settings of Windows Terminal (an object with `profiles` in it)");
            return out;
        }
        // Where the text stops being JSON, in the words of a person (`line 5, column 9`) and not the parser's; the file's own comments are read past, so the line is the file's.
        Err(error) => {
            out.skip("the whole file", format!("it is not JSON that can be read ({})", crate::io_words::json_place(&error)));
            return out;
        }
    };
    let nothing: &[Value] = &[];
    let (shared, list) = match root.get("profiles") {
        // Since its first versions `profiles` is an object with the list in it and what the profiles have in common; before that it was the list.
        Some(Value::Object(profiles)) => {
            (profiles.get("defaults").and_then(Value::as_object), profiles.get("list").and_then(Value::as_array).map_or(nothing, Vec::as_slice))
        }
        Some(Value::Array(list)) => (None, list.as_slice()),
        _ => (None, nothing),
    };
    let profiles: Vec<&Object> = list.iter().filter_map(Value::as_object).collect();
    let find = |key: &str, wanted: &str| profiles.iter().copied().find(|profile| word(profile, key).is_some_and(|found| found.eq_ignore_ascii_case(wanted)));
    // The profile that opens by default is named by its guid (and, in the first versions of the file, by its name).
    let chosen = root.get("defaultProfile").and_then(Value::as_str).and_then(|wanted| find("guid", wanted).or_else(|| find("name", wanted)));
    let profile = Profile { own: chosen, shared };
    let others = profiles
        .iter()
        .filter(|other| !chosen.is_some_and(|picked| std::ptr::eq(picked, **other)) && other.get("hidden").and_then(Value::as_bool) != Some(true))
        .count();
    if others > 0 {
        let many = if others == 1 { "profile" } else { "profiles" };
        let why = "Cursio has one font and one set of colours for all its tabs";
        match chosen {
            Some(picked) => out.skip(
                format!("{others} other {many}"),
                format!("only the profile that opens by default ({}) is read: {why}", shown(word(picked, "name").unwrap_or("with no name"))),
            ),
            None => out.skip(
                format!("{others} {many}"),
                format!("the profile that opens by default is not one of those in the file, so only what they have in common (`defaults`) is read: {why}"),
            ),
        }
    }

    // The colours: the scheme that the profile names, if the file holds it, and the colours that the profile sets itself over it.
    let scheme_name = match profile.get("colorScheme") {
        Some(Value::String(name)) => Some(name.as_str()),
        // One scheme for each theme of the app: Cursio has the one look, so the dark one comes.
        Some(Value::Object(themes)) => {
            let (dark, light) = (word(themes, "dark"), word(themes, "light"));
            if let (Some(dark), Some(light)) = (dark, light)
                && dark != light
            {
                out.notes.push(format!("the file has a scheme for a dark theme ({}) and one for a light theme ({}): the dark one came", shown(dark), shown(light)));
            }
            dark.or(light)
        }
        _ => None,
    };
    let mut colours = Colours::default();
    if let Some(name) = scheme_name {
        let held = root.get("schemes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).find(|scheme| word(scheme, "name") == Some(name));
        match held {
            Some(scheme) => {
                colours = colours_of(scheme);
                out.palette_name = Some(shown(name));
            }
            None => out.skip(
                format!("colour scheme {}", shown(name)),
                "it is a scheme that is not in the file (Windows Terminal has some of its own, which its file does not hold), so its colours are not known here",
            ),
        }
    }
    for (slot, key) in [
        (&mut colours.fg, "foreground"),
        (&mut colours.bg, "background"),
        (&mut colours.cursor, "cursorColor"),
        (&mut colours.selection_bg, "selectionBackground"),
    ] {
        if let Some(own) = profile.get(key).and_then(Value::as_str).and_then(colour) {
            *slot = Some(own);
        }
    }
    out.set_colours(colours);

    out.set_font(
        profile.font("face", "fontFace").and_then(Value::as_str).unwrap_or(""),
        profile.font("size", "fontSize").and_then(Value::as_f64).map(|size| size as f32),
    );
    if let Some(lines) = profile.get("historySize").and_then(Value::as_f64).filter(|lines| lines.is_finite() && *lines >= 0.0) {
        out.set_scrollback(lines as usize);
    }
    if let Some(room) = profile.get("padding") {
        padding(&mut out, room);
    }
    out.copy_on_select = root.get("copyOnSelect").and_then(Value::as_bool);
    if let Some(shape) = profile.get("cursorShape").and_then(Value::as_str) {
        match shape.to_ascii_lowercase().as_str() {
            "bar" => out.cursor_shape = Some(CursorShapeSetting::Bar),
            "filledbox" => out.cursor_shape = Some(CursorShapeSetting::Block),
            "underscore" => out.cursor_shape = Some(CursorShapeSetting::Underline),
            // `emptyBox`, `doubleUnderscore` and `vintage` are shapes that Cursio does not draw.
            _ => out.cursor_style = Some(shown(shape)),
        }
    }
    // The opacity is a number of per cent; the first versions said a share of one, and only for the acrylic that they drew.
    let acrylic = profile.get("useAcrylic").and_then(Value::as_bool) == Some(true);
    out.opacity = match (profile.get("opacity").and_then(Value::as_f64), profile.get("acrylicOpacity").and_then(Value::as_f64)) {
        (Some(percent), _) => Some((percent / 100.0).clamp(0.0, 1.0) as f32),
        (None, Some(share)) if acrylic => Some(share.clamp(0.0, 1.0) as f32),
        _ => None,
    };
    out.shell = profile.get("commandline").and_then(Value::as_str).map(shown).filter(|shell| !shell.is_empty());
    out.working_dir = profile.get("startingDirectory").and_then(Value::as_str).map(shown).filter(|folder| !folder.is_empty());
    match bound_keys(&root) {
        0 => {}
        1 => out.keybinds_note.push("1 key binding: Cursio's keys are in Settings, Shortcuts".to_string()),
        keys => out.keybinds_note.push(format!("{keys} key bindings: Cursio's keys are in Settings, Shortcuts")),
    }
    out
}

#[cfg(test)]
mod profile_tests;
#[cfg(any(test, test_support))]
pub mod rollback_tests;
