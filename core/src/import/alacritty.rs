//! Alacritty: `alacritty.toml` (a table for each part), the older `alacritty.yml` (a small part of YAML: nested keys and
//! plain values), and the colour files that either of them `import`s.

use super::keys::{self, Gather, KeyPlan, KeyRead, Rule, Stroke};
use super::{Colours, Imported, MOST_LINE, MOST_LINES, Source, colour};
use crate::config::{CursorBlink, CursorShapeSetting, OptionKey};
use std::path::Path;

/// The text of a colour file that a config names (`import = ["~/.config/alacritty/themes/nord.toml"]`): only a file under
/// the person's home, and a small one. The tests use this one: they have no use for the reason a file was turned away.
#[cfg(any(test, test_support))]
#[cfg(unix)]
pub fn read_import(home: &Path, named: &str) -> Option<String> {
    read_import_noting(home, named, &|_| {})
}

/// `read_import`, and a file that is there but is saved as UTF-16 is turned away with its reason given to `note` (it is not text that comes back).
pub fn read_import_noting(home: &Path, named: &str, note: &dyn Fn(String)) -> Option<String> {
    let path = match crate::os_paths::tilde_below(named) {
        Some(rest) => crate::os_paths::below(home, rest),
        None => Path::new(named).to_path_buf(),
    };
    // From the letters of the path alone, before the system is asked about it (a share would be a call to another computer). Windows does not tell
    // a capital letter of a folder from its small one, so a path written in the other letters is below the home all the same.
    if !path.is_absolute() || path.components().any(|part| part == std::path::Component::ParentDir) || !crate::os_fs::is_within(&path, home) {
        return None;
    }
    let (home, path) = (crate::os_fs::canonical(home).ok()?, crate::os_fs::canonical(&path).ok()?);
    if !path.starts_with(&home) {
        return None;
    }
    let bytes = super::read_limited(&path, 64 * 1024).ok()?;
    if let Some(line) = super::wide_line(&path, &bytes) {
        note(line);
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// What Alacritty's `option_as_alt` says, in Cursio's words: `Both` is `alt`, `OnlyLeft` and `OnlyRight` are `left` and `right`, `None` is
/// `special`. A word that is not one of its four is none.
fn option_key_of(word: &str) -> Option<OptionKey> {
    match word {
        "Both" => Some(OptionKey::Alt),
        "OnlyLeft" => Some(OptionKey::Left),
        "OnlyRight" => Some(OptionKey::Right),
        "None" => Some(OptionKey::Special),
        _ => None,
    }
}

/// The colours in a table `{ black = "#..", red = .. }` of the eight, into the slots from `first`.
fn eight(table: Option<&toml::Value>, first: usize, colours: &mut Colours) {
    let Some(table) = table.and_then(toml::Value::as_table) else { return };
    for (at, name) in ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"].into_iter().enumerate() {
        if let Some(shade) = table.get(name).and_then(toml::Value::as_str).and_then(colour) {
            colours.ansi[first + at] = Some(shade);
        }
    }
}

fn colours_of(root: &toml::Table, colours: &mut Colours) {
    let Some(table) = root.get("colors").and_then(toml::Value::as_table) else { return };
    let text = |parent: Option<&toml::Value>, key: &str| -> Option<[u8; 3]> {
        parent.and_then(toml::Value::as_table)?.get(key)?.as_str().and_then(colour)
    };
    colours.bg = text(table.get("primary"), "background").or(colours.bg);
    colours.fg = text(table.get("primary"), "foreground").or(colours.fg);
    colours.cursor = text(table.get("cursor"), "cursor").or(colours.cursor);
    colours.selection_bg = text(table.get("selection"), "background").or(colours.selection_bg);
    colours.selection_fg = text(table.get("selection"), "text").or(colours.selection_fg);
    eight(table.get("normal"), 0, colours);
    eight(table.get("bright"), 8, colours);
}

/// What `cursor.style` says of the cursor: its `shape` (`Block`, `Underline` or `Beam`, which is Cursio's `bar`) and its `blinking` (`Never`, `Off`,
/// `On` or `Always`), as far as Cursio has the same. `Never` and `Always` are a cursor that never or always blinks, whatever a program asks, as
/// Cursio's `off` and `on`; `Off` is one that does not blink until a program asks it to, as `auto` with nothing asked; `On` is one that blinks until
/// a program asks it not to, which Cursio has no word for, so it is skipped with its reason, as is a shape that is none of the three.
fn set_cursor(out: &mut Imported, shape: Option<&str>, blinking: Option<&str>) {
    match shape.map(str::to_ascii_lowercase).as_deref() {
        Some("block") => out.cursor_shape = Some(CursorShapeSetting::Block),
        Some("underline") => out.cursor_shape = Some(CursorShapeSetting::Underline),
        Some("beam") => out.cursor_shape = Some(CursorShapeSetting::Bar),
        _ => out.cursor_style = shape.map(str::to_string),
    }
    match blinking.map(str::to_ascii_lowercase).as_deref() {
        Some("never") => out.cursor_blink = Some(CursorBlink::Off),
        Some("off") => out.cursor_blink = Some(CursorBlink::Auto),
        Some("always") => out.cursor_blink = Some(CursorBlink::On),
        Some("on") => out.skip(
            "cursor blink (On)",
            "Cursio has no blink that starts on and that a program may turn off: Settings, Terminal, Cursor, Blink has Off, On and Auto",
        ),
        _ => {}
    }
}

/// `alacritty.toml`, with the colour files that it imports read by `read_import` (the first of them is under the others).
pub fn parse_toml(text: &str, read_import: &dyn Fn(&str) -> Option<String>) -> Imported {
    let mut out = Imported::new(Source::Alacritty);
    let root: toml::Table = match toml::from_str(text) {
        Ok(root) => root,
        Err(error) => {
            out.skip("the whole file", format!("it is not TOML that can be read ({})", error.message()));
            return out.finish();
        }
    };
    let section = |name: &str| root.get(name).and_then(toml::Value::as_table);
    let mut colours = Colours::default();
    // What is imported is under what the file says itself, and a later import is over an earlier one.
    let imports: Vec<String> = root
        .get("import")
        .or_else(|| section("general").and_then(|general| general.get("import")))
        .and_then(toml::Value::as_array)
        .map(|list| list.iter().filter_map(|one| one.as_str().map(str::to_string)).take(8).collect())
        .unwrap_or_default();
    for named in &imports {
        match read_import(named).and_then(|text| toml::from_str::<toml::Table>(&text).ok()) {
            Some(table) => colours_of(&table, &mut colours),
            None => out.skip(format!("import {named}"), "the file is not under your home folder, or is not there, or is not TOML"),
        }
    }
    colours_of(&root, &mut colours);
    out.set_colours(colours);
    if let Some(font) = section("font") {
        let family = font.get("normal").and_then(toml::Value::as_table).and_then(|normal| normal.get("family")).and_then(toml::Value::as_str);
        let size = font.get("size").and_then(|size| size.as_float().or_else(|| size.as_integer().map(|whole| whole as f64)));
        out.set_font(family.unwrap_or(""), size.map(|size| size as f32));
    }
    let history = section("scrolling").and_then(|scrolling| scrolling.get("history")).and_then(toml::Value::as_integer);
    if let Some(history) = history {
        out.set_scrollback(history.max(0) as usize);
    }
    let window = section("window");
    // `option_as_alt` is the Mac's: Both, or only the left or the right one, is a Meta key; the side comes along.
    if let Some(word) = window.and_then(|window| window.get("option_as_alt")).and_then(toml::Value::as_str)
        && let Some(key) = option_key_of(word)
    {
        out.set_option_key(key);
    }
    out.opacity = window.and_then(|window| window.get("opacity")).and_then(|opacity| opacity.as_float()).map(|opacity| opacity as f32);
    if let Some(save) = section("selection").and_then(|selection| selection.get("save_to_clipboard")).and_then(toml::Value::as_bool) {
        out.copy_on_select = Some(save);
    }
    let style = section("cursor").and_then(|cursor| cursor.get("style"));
    let shape = style.and_then(|style| style.as_table().and_then(|table| table.get("shape")).or(Some(style))).and_then(toml::Value::as_str);
    let blinking = style.and_then(toml::Value::as_table).and_then(|table| table.get("blinking")).and_then(toml::Value::as_str);
    set_cursor(&mut out, shape, blinking);
    // `blink_interval` is how long the cursor stays lit or dark, in milliseconds (750 unless the file says): the same time as Cursio's
    // `cursor_blink_interval`, which takes it where it is 100 to 2000.
    if let Some(interval) = section("cursor").and_then(|cursor| cursor.get("blink_interval")).and_then(toml::Value::as_integer) {
        out.set_blink_interval("blink interval", interval as f64);
    }
    let program = section("terminal").and_then(|terminal| terminal.get("shell")).or_else(|| section("shell").map(|_| &root["shell"]));
    out.shell = program
        .and_then(|shell| shell.as_table().and_then(|table| table.get("program")).or(Some(shell)))
        .and_then(toml::Value::as_str)
        .map(str::to_string);
    let bindings = root.get("keyboard").and_then(toml::Value::as_table).and_then(|keyboard| keyboard.get("bindings")).or_else(|| root.get("key_bindings")).and_then(toml::Value::as_array).map_or(0, Vec::len);
    if bindings > 0 {
        out.keybinds_note.push(format!("{}: Cursio's keys are in Settings, Shortcuts", crate::figures::counted_en(bindings, "key binding", "key bindings")));
    }
    out.finish()
}

/// The part of YAML that `alacritty.yml` is written in: nested keys by indent, and plain or quoted values on one line.
/// Anything with a list, an anchor or a block is left, and said to be.
fn yaml_pairs(text: &str, skipped: &mut Vec<String>) -> Vec<(String, String)> {
    let mut path: Vec<(usize, String)> = Vec::new();
    let mut out = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if at >= MOST_LINES || line.len() > MOST_LINE {
            break;
        }
        let without_comment = match line.find(" #") {
            Some(cut) => &line[..cut],
            None => line,
        };
        let trimmed = without_comment.trim_end();
        let indent = trimmed.len() - trimmed.trim_start().len();
        let body = trimmed.trim_start();
        if body.is_empty() || body.starts_with('#') || body == "---" {
            continue;
        }
        if body.starts_with('-') || body.starts_with('&') || body.starts_with('*') || body.starts_with('|') || body.starts_with('>') {
            if let Some((_, key)) = path.last() {
                let note = format!("a list or an anchor under {key}");
                if !skipped.contains(&note) {
                    skipped.push(note);
                }
            }
            continue;
        }
        let Some((key, value)) = body.split_once(':') else { continue };
        let key = key.trim().trim_matches(|ch| ch == '"' || ch == '\'').to_string();
        while path.last().is_some_and(|(deeper, _)| *deeper >= indent) {
            path.pop();
        }
        let value = value.trim().trim_matches(|ch| ch == '"' || ch == '\'');
        if value.is_empty() {
            path.push((indent, key));
        } else {
            let mut full: Vec<&str> = path.iter().map(|(_, key)| key.as_str()).collect();
            full.push(&key);
            out.push((full.join("."), value.to_string()));
        }
        if path.len() > 12 {
            break;
        }
    }
    out
}

/// `alacritty.yml`.
pub fn parse_yaml(text: &str) -> Imported {
    let mut out = Imported::new(Source::Alacritty);
    let mut unread = Vec::new();
    let pairs = yaml_pairs(text, &mut unread);
    let get = |key: &str| pairs.iter().rev().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
    let mut colours = Colours {
        bg: get("colors.primary.background").and_then(colour),
        fg: get("colors.primary.foreground").and_then(colour),
        cursor: get("colors.cursor.cursor").and_then(colour),
        selection_bg: get("colors.selection.background").and_then(colour),
        selection_fg: get("colors.selection.text").and_then(colour),
        ..Colours::default()
    };
    for (first, group) in [(0, "normal"), (8, "bright")] {
        for (at, name) in ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"].into_iter().enumerate() {
            colours.ansi[first + at] = get(&format!("colors.{group}.{name}")).and_then(colour);
        }
    }
    out.set_colours(colours);
    out.set_font(get("font.normal.family").unwrap_or(""), get("font.size").and_then(|size| size.parse().ok()));
    if let Some(history) = get("scrolling.history").and_then(|history| history.parse::<usize>().ok()) {
        out.set_scrollback(history);
    }
    out.opacity = get("window.opacity").and_then(|opacity| opacity.parse().ok());
    if let Some(key) = get("window.option_as_alt").and_then(option_key_of) {
        out.set_option_key(key);
    }
    out.copy_on_select = get("selection.save_to_clipboard").map(|word| word == "true");
    // The older file says `cursor: style: Beam`, the newer one has `shape:` and `blinking:` under `style:` (an inline `{ ... }` is a value that this
    // small reader of YAML does not follow, and is said as it stands).
    set_cursor(&mut out, get("cursor.style.shape").or_else(|| get("cursor.style")), get("cursor.style.blinking"));
    if let Some(interval) = get("cursor.blink_interval").and_then(|interval| interval.parse::<u64>().ok()) {
        out.set_blink_interval("blink interval", interval as f64);
    }
    out.shell = get("shell.program").or_else(|| get("shell")).map(str::to_string);
    for what in unread {
        out.skip(what, "it is written in a form that this small reader of YAML does not follow");
    }
    out.finish()
}

// ---- the keys ---------------------------------------------------------------------------------------------------------------------

/// Alacritty's actions, and the command of Cursio's that does the same. `None` is not here: it takes the key away.
pub const KEY_RULES: &[Rule] = &[
    Rule { theirs: "Copy", ours: "copy" },
    Rule { theirs: "Paste", ours: "paste" },
    Rule { theirs: "IncreaseFontSize", ours: "bigger-text" },
    Rule { theirs: "DecreaseFontSize", ours: "smaller-text" },
    Rule { theirs: "ResetFontSize", ours: "actual-text-size" },
    Rule { theirs: "Minimize", ours: "minimize" },
    Rule { theirs: "Hide", ours: "hide" },
    Rule { theirs: "HideOtherApplications", ours: "hide-others" },
    Rule { theirs: "Quit", ours: "quit" },
    Rule { theirs: "SearchForward", ours: "find" },
    Rule { theirs: "SearchNext", ours: "find-next" },
    Rule { theirs: "SearchPrevious", ours: "find-previous" },
];

/// What one binding of the file makes when the key is pressed.
enum Does {
    Action(String),
    Program,
    Chars,
}

/// A key with its modifiers (`Control|Shift`) as a stroke.
fn stroke_of(key: &str, mods: &str) -> Result<Stroke, String> {
    let mut stroke = Stroke::default();
    for word in mods.split(['|', ',']).map(str::trim).filter(|word| !word.is_empty() && !word.eq_ignore_ascii_case("none")) {
        match keys::modifier(word) {
            Some(Ok(modifier)) => stroke.hold(modifier),
            Some(Err(why)) => return Err(why),
            None => return Err(format!("Cursio does not know the modifier {}", keys::shown(word))),
        }
    }
    stroke.key = keys::key_word(key)?;
    Ok(stroke)
}

/// One binding: its key, its modifiers (`Control|Shift`), the modes it is for and what it does.
fn binding(gather: &mut Gather, key: &str, mods: &str, mode: &str, does: Does) {
    let found = match &does {
        Does::Action(action) => action.clone(),
        Does::Program => "a program".to_string(),
        Does::Chars => "text".to_string(),
    };
    let shown = if mods.trim().is_empty() { key.to_string() } else { format!("{key} + {}", mods.replace('|', " + ")) };
    let stroke = stroke_of(key, mods);
    let id = match &stroke {
        Ok(stroke) => format!("{}|{}", stroke.id(), mode.to_ascii_lowercase()),
        Err(_) => format!("{}|{}|{}", key.to_ascii_lowercase(), mods.to_ascii_lowercase(), mode.to_ascii_lowercase()),
    };
    let left = |why: String| KeyPlan::left(&shown, &found, why);
    let action = match &does {
        Does::Action(action) if action == "None" => {
            gather.unbind(&id);
            return;
        }
        Does::Action(action) => action,
        Does::Program => return gather.add(id, left("It starts a program, and Cursio's keys run commands of the window".to_string())),
        Does::Chars => return gather.add(id, left("It types text into the program, and Cursio's keys run commands of the window".to_string())),
    };
    for word in mode.split('|').map(str::trim).filter(|word| !word.is_empty()) {
        let (negated, name) = word.strip_prefix('~').map_or((false, word), |name| (true, name));
        let is_vi_or_search = name.eq_ignore_ascii_case("Vi") || name.eq_ignore_ascii_case("Search");
        if !negated && is_vi_or_search {
            return gather.add(id, left(format!("A key of Alacritty's {name} mode, and Cursio has no key modes")));
        }
        if !is_vi_or_search {
            return gather.add(id, left("Only while the program is in a given state, and Cursio's keys do not depend on it".to_string()));
        }
    }
    let outcome = match keys::best(KEY_RULES, action, &[]) {
        Some(rule) => Ok(rule.ours),
        None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "Alacritty", name = keys::shown(action))),
    };
    match (outcome, stroke.and_then(|stroke| stroke.chord())) {
        (Ok(command), Ok(word)) => gather.add(id, KeyPlan::mapped(&shown, &found, command, word)),
        (Err(why), _) | (_, Err(why)) => gather.add(id, left(why)),
    }
}

/// The bindings of an `alacritty.yml`: the items of its `key_bindings:` list, each a `{ key: V, mods: Command, action: Paste }` or a block of lines.
fn yaml_bindings(text: &str) -> Vec<Vec<(String, String)>> {
    let unquote = |text: &str| text.trim().trim_matches(|ch| ch == '"' || ch == '\'').to_string();
    let pair = |text: &str| text.split_once(':').map(|(key, value)| (unquote(key), unquote(value)));
    let mut out: Vec<Vec<(String, String)>> = Vec::new();
    let (mut inside, mut base, mut current) = (false, 0usize, None::<Vec<(String, String)>>);
    for (at, line) in text.lines().enumerate() {
        if at >= MOST_LINES || line.len() > MOST_LINE {
            break;
        }
        let without_comment = line.find(" #").map_or(line, |cut| &line[..cut]).trim_end();
        let (body, indent) = (without_comment.trim_start(), without_comment.len() - without_comment.trim_start().len());
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        if !inside {
            if body == "key_bindings:" || body == "bindings:" {
                (inside, base) = (true, indent);
            }
            continue;
        }
        if indent < base || (indent == base && !body.starts_with('-')) {
            out.extend(current.take());
            inside = body == "key_bindings:" || body == "bindings:";
            base = indent;
            continue;
        }
        if let Some(item) = body.strip_prefix('-') {
            out.extend(current.take());
            let item = item.trim();
            if let Some(flow) = item.strip_prefix('{') {
                let flow = flow.trim_end_matches('}');
                let (mut parts, mut depth, mut quote, mut start) = (Vec::new(), 0i32, None::<char>, 0usize);
                for (index, ch) in flow.char_indices() {
                    match (quote, ch) {
                        (Some(open), c) if c == open => quote = None,
                        (Some(_), _) => {}
                        (None, '"' | '\'') => quote = Some(ch),
                        (None, '{' | '[') => depth += 1,
                        (None, '}' | ']') => depth -= 1,
                        (None, ',') if depth == 0 => {
                            parts.push(&flow[start..index]);
                            start = index + 1;
                        }
                        _ => {}
                    }
                }
                parts.push(&flow[start..]);
                out.push(parts.into_iter().filter_map(pair).collect());
            } else {
                current = Some(item.is_empty().then(Vec::new).unwrap_or_else(|| pair(item).into_iter().collect()));
            }
        } else if let Some(open) = current.as_mut() {
            open.extend(pair(body));
        }
    }
    out.extend(current);
    out
}

/// The keys of an `alacritty.toml` or of an `alacritty.yml`.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (_, long, cut) = keys::lines_of(text);
    keys::say_limits(&mut gather, long, cut);
    match toml::from_str::<toml::Table>(text) {
        Ok(root) => {
            let list = root.get("keyboard").and_then(toml::Value::as_table).and_then(|keyboard| keyboard.get("bindings")).or_else(|| root.get("key_bindings"));
            for one in list.and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_table) {
                let text_of = |name: &str| one.get(name).and_then(toml::Value::as_str).unwrap_or("");
                let does = match (one.get("action").and_then(toml::Value::as_str), one.get("command"), one.get("chars")) {
                    (Some(action), _, _) => Does::Action(action.to_string()),
                    (None, Some(_), _) => Does::Program,
                    (None, None, Some(_)) => Does::Chars,
                    _ => continue,
                };
                binding(&mut gather, text_of("key"), text_of("mods"), text_of("mode"), does);
            }
        }
        Err(_) => {
            for one in yaml_bindings(text) {
                let get = |name: &str| one.iter().find(|(key, _)| key == name).map_or("", |(_, value)| value.as_str());
                let does = if !get("action").is_empty() {
                    Does::Action(get("action").to_string())
                } else if !get("command").is_empty() {
                    Does::Program
                } else if !get("chars").is_empty() {
                    Does::Chars
                } else {
                    continue;
                };
                binding(&mut gather, get("key"), get("mods"), get("mode"), does);
            }
        }
    }
    gather.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPICAL: &str = r##"
import = ["~/.config/alacritty/themes/nord.toml"]

[font]
size = 13.5
[font.normal]
family = "MesloLGS NF"
style = "Regular"

[colors.primary]
background = "#101010"

[colors.normal]
red = "#ff0000"

[scrolling]
history = 20000

[window]
opacity = 0.95
option_as_alt = "OnlyLeft"

[selection]
save_to_clipboard = true

[cursor]
style = { shape = "Beam", blinking = "On" }

[terminal.shell]
program = "/bin/zsh"
args = ["-l"]

[[keyboard.bindings]]
key = "N"
mods = "Command"
action = "CreateNewWindow"
"##;

    const NORD: &str = "[colors.primary]\nbackground = \"#2e3440\"\nforeground = \"#d8dee9\"\n[colors.normal]\nblack = \"#3b4252\"\nred = \"#bf616a\"\n[colors.bright]\nwhite = \"#eceff4\"\n";

    fn imports(name: &str) -> Option<String> {
        name.ends_with("nord.toml").then(|| NORD.to_string())
    }

    #[test]
    fn a_typical_toml_comes_with_the_colour_file_it_imports_under_it() {
        let imported = parse_toml(TYPICAL, &imports);
        assert_eq!(imported.font_family.as_deref(), Some("MesloLGS NF"));
        assert_eq!(imported.font_size, Some(13.5));
        assert_eq!(imported.scrollback, Some(20_000));
        assert_eq!(imported.option_as_meta, Some(true));
        assert_eq!(imported.copy_on_select, Some(true));
        let palette = imported.colours.as_ref().unwrap();
        assert_eq!(palette.bg, [0x10, 0x10, 0x10]);
        assert_eq!(palette.fg, [0xd8, 0xde, 0xe9]);
        assert_eq!(palette.ansi[1], [0xff, 0, 0]);
        assert_eq!(palette.ansi[0], [0x3b, 0x42, 0x52]);
        assert_eq!(palette.ansi[15], [0xec, 0xef, 0xf4]);
        assert_eq!(imported.keybinds_note.len(), 1);
        let skipped: Vec<&str> = imported.skipped.iter().map(|skipped| skipped.what.as_str()).collect();
        // The cursor's shape is not skipped any more (it was, before `cursor_kit`: "cursor style (Beam)"): Beam comes as Cursio's `bar`. Its
        // blinking = "On" has no twin (a cursor that blinks until a program asks it not to), and is the one thing of the cursor that is skipped.
        assert_eq!(imported.cursor_shape, Some(CursorShapeSetting::Bar));
        assert!(!skipped.iter().any(|what| what.starts_with("cursor style")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("cursor blink (On)")), "{skipped:?}");
        assert_eq!(imported.cursor_blink, None);
        assert!(skipped.iter().any(|what| what.starts_with("shell (/bin/zsh)")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("window opacity")), "{skipped:?}");
        // `OnlyLeft` is carried now (it was a note that Cursio made both Option keys a Meta key): the left one is Alt and the right one types characters.
        assert_eq!(imported.option_key, Some(OptionKey::Left));
        assert!(!imported.notes.iter().any(|note| note.contains("only one Option key")), "{:?}", imported.notes);
    }

    #[test]
    fn a_minimal_toml_and_an_empty_one() {
        let imported = parse_toml("[font]\nsize = 12\n", &|_| None);
        assert_eq!(imported.font_size, Some(12.0));
        assert!(imported.font_family.is_none());
        assert!(parse_toml("", &|_| None).is_empty());
        // A colour file alone.
        let colours = parse_toml(NORD, &|_| None);
        assert!(colours.colours.is_some() && colours.font_size.is_none());
    }

    #[test]
    fn a_toml_that_is_broken_or_hostile_is_said_and_not_a_crash() {
        let imported = parse_toml("[font\nsize = ", &|_| None);
        assert!(imported.is_empty());
        assert_eq!(imported.skipped.len(), 1);
        assert!(imported.skipped[0].why.contains("not TOML"), "{:?}", imported.skipped);
        let nested = format!("{}1{}", "[".repeat(5000), "]".repeat(5000));
        let _ = parse_toml(&format!("a = {nested}"), &|_| None);
        let _ = parse_toml(&"x".repeat(200_000), &|_| None);
        let _ = parse_toml("history = \u{0}\u{1}", &|_| None);
        // Numbers of the wrong kind or size.
        let imported = parse_toml("[scrolling]\nhistory = -5\n[font]\nsize = \"big\"\n[colors.primary]\nbackground = 12\n", &|_| None);
        assert_eq!(imported.scrollback, Some(0));
        assert!(imported.font_size.is_none() && imported.colours.is_none());
        let imported = parse_toml("[scrolling]\nhistory = 9999999999\n", &|_| None);
        assert_eq!(imported.scrollback, Some(100_000));
        // An import that cannot be read is said.
        let imported = parse_toml("import = [\"/etc/passwd\", \"../../x.toml\"]\n[font]\nsize = 11\n", &|_| None);
        assert_eq!(imported.skipped.len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn an_import_is_read_only_from_under_the_home_folder() {
        let home = super::super::tests::folder("alacritty-home");
        std::fs::create_dir_all(home.join(".config/alacritty/themes")).unwrap();
        std::fs::write(home.join(".config/alacritty/themes/nord.toml"), NORD).unwrap();
        assert!(read_import(&home, "~/.config/alacritty/themes/nord.toml").is_some());
        assert!(read_import(&home, &format!("{}/.config/alacritty/themes/nord.toml", home.display())).is_some());
        assert!(read_import(&home, "~/../../etc/passwd").is_none());
        assert!(read_import(&home, "/etc/passwd").is_none());
        assert!(read_import(&home, "relative/nord.toml").is_none());
        assert!(read_import(&home, "~/.config/alacritty/themes/none.toml").is_none());
        let outside = super::super::tests::folder("alacritty-outside");
        std::fs::write(outside.join("out.toml"), NORD).unwrap();
        crate::os_fs::symlink(outside.join("out.toml"), home.join(".config/alacritty/themes/link.toml")).unwrap();
        assert!(read_import(&home, "~/.config/alacritty/themes/link.toml").is_none());
    }

    const YAML: &str = "# old
font:
  normal:
    family: Monaco   # the one I like
    style: Regular
  size: 11.0
colors:
  primary:
    background: '0x1d1f21'
    foreground: '#c5c8c6'
  normal:
    black:   '0x1d1f21'
    red:     '0xcc6666'
  bright:
    white:   '0xffffff'
scrolling:
  history: 5000
window:
  opacity: 0.9
  option_as_alt: Both
key_bindings:
  - { key: V, mods: Command, action: Paste }
";

    #[test]
    fn the_old_yaml_is_read_as_far_as_it_goes() {
        let imported = parse_yaml(YAML);
        assert_eq!(imported.font_family.as_deref(), Some("Monaco"));
        assert_eq!(imported.font_size, Some(11.0));
        assert_eq!(imported.scrollback, Some(5000));
        assert_eq!(imported.option_as_meta, Some(true));
        let palette = imported.colours.as_ref().unwrap();
        assert_eq!(palette.bg, [0x1d, 0x1f, 0x21]);
        assert_eq!(palette.fg, [0xc5, 0xc8, 0xc6]);
        assert_eq!(palette.ansi[1], [0xcc, 0x66, 0x66]);
        assert_eq!(palette.ansi[15], [0xff, 0xff, 0xff]);
        assert!(imported.skipped.iter().any(|skipped| skipped.what.contains("key_bindings")), "{:?}", imported.skipped);
    }

    #[test]
    fn a_hostile_yaml_is_not_a_crash() {
        assert!(parse_yaml("").is_empty());
        let mut deep = String::new();
        for level in 0..400 {
            deep.push_str(&format!("{}k{level}:\n", " ".repeat(level)));
        }
        let _ = parse_yaml(&deep);
        let _ = parse_yaml(&format!("font:\n  size: {}\n", "9".repeat(10_000)));
        let _ = parse_yaml("\u{0}: \u{1}\n::::\n- - -\n&a *a\n");
        let imported = parse_yaml("scrolling:\n  history: -1\nfont:\n  size: nan\n");
        assert!(imported.scrollback.is_none() && imported.font_size.is_none());
    }
}
