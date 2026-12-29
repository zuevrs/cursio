//! Ghostty: `key = value` lines, some keys repeated (`palette`, `font-family`, `keybind`), `#` comments on lines of their own.
//! A `theme` names a file in one of Ghostty's theme folders; it is read when it is there, and what the config says itself
//! is laid over it.

use super::keys::{self, Gather, KeyPlan, KeyRead, Rule, Stroke};
use super::{Colours, Imported, MOST_LINE, MOST_LINES, Source, colour};
use crate::config::{CellWidth, CursorBlink, CursorShapeSetting, OptionKey};
use std::path::{Path, PathBuf};

/// The folders a theme is looked for in, the person's own first.
pub fn theme_places(home: &Path, xdg: Option<&Path>, config_file: &Path) -> Vec<PathBuf> {
    let config = xdg.map_or_else(|| home.join(".config"), Path::to_path_buf);
    let mut places = vec![config.join("ghostty").join("themes"), home.join("Library").join("Application Support").join("com.mitchellh.ghostty").join("themes")];
    // Next to the file that was named, when it is somewhere else.
    if let Some(folder) = config_file.parent() {
        places.push(folder.join("themes"));
    }
    places.push(PathBuf::from("/Applications/Ghostty.app/Contents/Resources/ghostty/themes"));
    places
}

/// The text of the theme of that name, from the first folder that has it. A name is a file name, and nothing that goes up
/// or into another folder. The tests use this one: they have no use for the reason a theme was turned away.
#[cfg(any(test, test_support))]
#[cfg(unix)]
pub fn find_theme(places: &[PathBuf], name: &str) -> Option<String> {
    find_theme_noting(places, name, &|_| {})
}

/// `find_theme`, and a theme that is there but is saved as UTF-16 is turned away with its reason given to `note` (it is not text that comes back).
pub fn find_theme_noting(places: &[PathBuf], name: &str, note: &dyn Fn(String)) -> Option<String> {
    if name.is_empty() || name.len() > 100 || name.contains(['/', '\\', '\0']) || name.starts_with('.') {
        return None;
    }
    places.iter().find_map(|folder| {
        let (folder, path) = (crate::os_fs::canonical(folder).ok()?, crate::os_fs::canonical(folder.join(name)).ok()?);
        if !path.starts_with(&folder) {
            return None;
        }
        let bytes = super::read_limited(&path, 64 * 1024).ok()?;
        if let Some(line) = super::wide_line(&path, &bytes) {
            note(line);
            return None;
        }
        Some(String::from_utf8_lossy(&bytes).into_owned())
    })
}

/// A line as its key and value, with the quotes off the value.
fn pair(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.len() > MOST_LINE {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    let value = value.trim();
    let value = match value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
        Some(inner) => inner.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => value.to_string(),
    };
    Some((key.trim().to_ascii_lowercase(), value))
}

/// The number before the `=` of a `palette` entry, as Ghostty reads it: in decimal, or after `0x`, `0o` or `0b`, and with a plus sign ahead of it. None for words that are no such number.
fn palette_index(text: &str) -> Option<usize> {
    let text = text.trim();
    let text = text.strip_prefix('+').unwrap_or(text);
    let (digits, radix) = match text.get(..2) {
        Some("0x" | "0X") => (&text[2..], 16),
        Some("0o" | "0O") => (&text[2..], 8),
        Some("0b" | "0B") => (&text[2..], 2),
        _ => (text, 10),
    };
    // `from_str_radix` takes a sign of its own, and after a prefix (`0x+5`) or a first plus (`+-2`) there is none.
    if !digits.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    usize::from_str_radix(digits, radix).ok()
}

/// Takes a colour key of a config or a theme into `colours`. Whether the key was one.
fn colour_key(colours: &mut Colours, key: &str, value: &str, unread: &mut usize) -> bool {
    let target = match key {
        "background" => &mut colours.bg,
        "foreground" => &mut colours.fg,
        "cursor-color" => &mut colours.cursor,
        "selection-background" => &mut colours.selection_bg,
        "selection-foreground" => &mut colours.selection_fg,
        "palette" => {
            // `N=#rrggbb`: the 16 of ANSI are used, the rest of the 256 are not.
            if let Some((index, shade)) = value.split_once('=')
                && let Some(index) = palette_index(index)
            {
                match (colours.ansi.get_mut(index), colour(shade)) {
                    (Some(slot), Some(shade)) => *slot = Some(shade),
                    (None, _) if index < 256 => *unread += 1,
                    (Some(_), None) => *unread += 1,
                    _ => {}
                }
            }
            return true;
        }
        _ => return false,
    };
    match colour(value) {
        Some(shade) => *target = Some(shade),
        None => *unread += 1,
    }
    true
}

/// The theme a `theme` value names: `nord`, or `light:a,dark:b` (the dark one is used).
fn theme_name(value: &str) -> String {
    let mut chosen = value.trim();
    for part in value.split(',') {
        if let Some(dark) = part.trim().strip_prefix("dark:") {
            chosen = dark.trim();
        }
    }
    if let Some(only) = chosen.strip_prefix("light:") {
        chosen = only.trim();
    }
    chosen.to_string()
}

/// What `adjust-cell-width` says: a share added to the cell (`10%`, `-10%`, which is 110 and 90 per cent of the font's width) or a number of
/// pixels added to it (`2`, `-1`, which Cursio takes as points). Anything else, and a number that is not finite, says nothing.
fn cell_width(value: &str) -> Option<CellWidth> {
    let value = value.trim();
    match value.strip_suffix('%') {
        Some(share) => {
            let share = share.trim().parse::<f32>().ok().filter(|share| share.is_finite())?;
            Some(CellWidth::Percent(100.0 + share))
        }
        None => value.parse::<f32>().ok().filter(|pixels| pixels.is_finite()).map(CellWidth::Points),
    }
}

/// What `window-padding-x` or `window-padding-y` (`word`) says, in points: a number, or a pair (`left,right`, `top,bottom`) that is one number twice, held to what Cursio takes
/// (`config::PADDING_RANGE`, and a note where it was held). Cursio has one number for the room at the sides and one for the room under the last row, so a pair of two that differ has
/// no twin, and a value that is no number is none that can come: each of those is skipped with its reason. An empty value is Ghostty's own room again, and says nothing.
/// WezTerm's `window_padding` and the `padding` of a Windows Terminal profile are read the same way, each side of an axis as a number of its own (`wezterm::window_padding`, `windows_terminal::padding`).
pub(super) fn padding(out: &mut Imported, word: &str, value: &str) -> Option<f32> {
    if value.is_empty() {
        return None;
    }
    let numbers: Vec<Option<f32>> = value.split(',').map(|part| part.trim().parse::<f32>().ok().filter(|room| room.is_finite() && *room >= 0.0)).collect();
    let room = match numbers.as_slice() {
        [Some(room)] => *room,
        [Some(first), Some(second)] if (first - second).abs() <= f32::EPSILON => *first,
        [Some(_), Some(_)] => {
            out.skip(format!("{word} ({value})"), "Cursio has one number for this room, so a pair that says two different ones does not come: Settings, Terminal, Display");
            return None;
        }
        _ => {
            out.skip(format!("{word} ({value})"), "it is neither a number of points nor a pair of them");
            return None;
        }
    };
    let (least, most) = crate::config::PADDING_RANGE;
    let kept = room.clamp(least, most);
    if (kept - room).abs() > f32::EPSILON {
        out.notes.push(format!("{word} {room} is outside what Cursio takes ({least} to {most} points); {kept} is used"));
    }
    Some(kept)
}

pub fn parse(text: &str, theme: &dyn Fn(&str) -> Option<String>) -> Imported {
    let mut out = Imported::new(Source::Ghostty);
    let mut own = Colours::default();
    let mut families: Vec<String> = Vec::new();
    let mut theme_wanted: Option<String> = None;
    let mut keybinds = 0usize;
    let mut unread_colours = 0usize;
    let mut others: Vec<String> = Vec::new();
    let mut font_size = None;
    let mut harmonious = false;
    for (at, line) in text.lines().enumerate() {
        if at >= MOST_LINES {
            out.skip("the rest of the file", format!("it is longer than {MOST_LINES} lines, and only those are read"));
            break;
        }
        let Some((key, value)) = pair(line) else { continue };
        if colour_key(&mut own, &key, &value, &mut unread_colours) {
            continue;
        }
        match key.as_str() {
            "font-family" => {
                // An empty value begins the list again.
                if value.is_empty() {
                    families.clear();
                } else {
                    families.push(value);
                }
            }
            "font-size" => font_size = value.parse::<f32>().ok().or(font_size),
            "theme" => theme_wanted = Some(theme_name(&value)).filter(|name| !name.is_empty()),
            "scrollback-limit" => {
                if let Ok(bytes) = value.parse::<usize>() {
                    // Ghostty counts the bytes of the history, and Cursio its lines: about a thousand bytes to a line.
                    out.set_scrollback(bytes / 1000);
                    out.notes.push(format!("Ghostty keeps {bytes} bytes of history; that is taken as about {} lines", bytes / 1000));
                }
            }
            // Ghostty's four words are Cursio's `alt`, `special`, `left` and `right`: the side comes along.
            "macos-option-as-alt" => match value.to_ascii_lowercase().as_str() {
                "true" => out.set_option_key(OptionKey::Alt),
                "left" => out.set_option_key(OptionKey::Left),
                "right" => out.set_option_key(OptionKey::Right),
                "false" => out.set_option_key(OptionKey::Special),
                _ => {}
            },
            "copy-on-select" => match value.to_ascii_lowercase().as_str() {
                "true" | "clipboard" => out.copy_on_select = Some(true),
                "false" => out.copy_on_select = Some(false),
                _ => {}
            },
            // The three shapes that Cursio has the same of; `block_hollow` is an outline that Cursio draws only for a pane without the keyboard, and
            // no setting says it, so it (and a word that is not Ghostty's) stays as a cursor style that is skipped, with its reason.
            "cursor-style" => match value.to_ascii_lowercase().as_str() {
                "block" => out.cursor_shape = Some(CursorShapeSetting::Block),
                "bar" => out.cursor_shape = Some(CursorShapeSetting::Bar),
                "underline" => out.cursor_shape = Some(CursorShapeSetting::Underline),
                _ => out.cursor_style = Some(value).filter(|style| !style.is_empty()),
            },
            // `false` is a cursor that does not blink unless a program asks it to, as Cursio's `auto` with nothing asked. `true` is one that blinks
            // unless a program asks it not to, and Cursio has no blink that starts on and that a program may turn off.
            "cursor-style-blink" => match value.to_ascii_lowercase().as_str() {
                "false" => out.cursor_blink = Some(CursorBlink::Auto),
                "true" => out.skip(
                    "cursor blink (true)",
                    "Cursio has no blink that starts on and that a program may turn off: Settings, Terminal, Cursor, Blink has Off, On and Auto",
                ),
                _ => {}
            },
            // The width of a cell: Ghostty adds a share or some pixels to the font's own, and Cursio draws the same (`font.cell_width`).
            "adjust-cell-width" => match cell_width(&value) {
                Some(width) => {
                    out.set_cell_width(width, &value);
                    if matches!(width, CellWidth::Points(_)) && out.cell_width.is_some() {
                        out.notes.push(format!("Ghostty adds {value} pixels to a cell; Cursio takes the number as points"));
                    }
                }
                None => out.skip(format!("cell width ({value})"), "it is neither a share like 10% nor a number of pixels"),
            },
            // `true` is the thicker strokes of macOS; `false` is what Cursio draws when nothing is said.
            "font-thicken" => out.set_thicken(value.eq_ignore_ascii_case("true")),
            // Colours 16 to 255 made from the palette: the switch that Cursio calls `extended_palette`. A file that says nothing says nothing here.
            "palette-generate" => match value.to_ascii_lowercase().as_str() {
                "true" => out.extended_palette = Some(true),
                "false" => out.extended_palette = Some(false),
                _ => {}
            },
            // How the generated colours are ordered for a light or a dark ground: Cursio has one way for both, so it is told and not carried.
            "palette-harmonious" => harmonious = value.eq_ignore_ascii_case("true"),
            "command" => out.shell = Some(value).filter(|command| !command.is_empty()),
            "working-directory" => out.working_dir = Some(value).filter(|dir| !dir.is_empty()),
            "background-opacity" => out.opacity = value.parse::<f32>().ok().filter(|opacity| opacity.is_finite()),
            // The room round the text, in points: the two numbers that Cursio has, `terminal.padding_x` at the sides and `terminal.padding_y` under the last row (Settings, Terminal, Display).
            "window-padding-x" => out.padding_x = padding(&mut out, &key, &value).or(out.padding_x),
            "window-padding-y" => out.padding_y = padding(&mut out, &key, &value).or(out.padding_y),
            "keybind" => keybinds += 1,
            other => {
                if !others.iter().any(|name| name == other) {
                    others.push(other.to_string());
                }
            }
        }
    }
    if let Some(family) = families.first() {
        out.set_font(family, font_size);
        if families.len() > 1 {
            out.skip(
                crate::figures::counted_en(families.len() - 1, "more font family", "more font families"),
                "Cursio draws a glyph that the font lacks from the families of font.fallback in config.toml (Nerd Font symbols are found by themselves)",
            );
        }
    } else if font_size.is_some() {
        out.set_font("", font_size);
    }
    // The theme is what is under: what the config says is laid over it.
    if let Some(name) = &theme_wanted {
        match theme(name) {
            Some(text) => {
                let mut base = Colours::default();
                let mut ignored = 0;
                for line in text.lines().take(MOST_LINES) {
                    if let Some((key, value)) = pair(line) {
                        colour_key(&mut base, &key, &value, &mut ignored);
                    }
                }
                own.under(&base);
                out.palette_name = Some(name.clone());
            }
            None => out.skip(
                format!("theme \"{name}\""),
                format!("it is not in a theme folder of {} (Ghostty's own come with its app), so only its name is known; the colours the config itself names are used", crate::os_words::system_words("this Mac")),
            ),
        }
    }
    if unread_colours > 0 {
        out.skip(crate::figures::counted_en(unread_colours, "colour", "colours"), "a colour in a form that is not #rrggbb, or one of the 256 of the palette past the first 16");
    }
    out.set_colours(own);
    // The word that shapes a generated palette is of use only where one is generated, and Cursio has no switch for it: it says so, once.
    if harmonious && out.extended_palette == Some(true) {
        out.notes.push("palette-harmonious has no switch of its own: Cursio makes one palette for the light and the dark looks".to_string());
    }
    if keybinds > 0 {
        out.keybinds_note.push(format!("{} (`keybind`): Cursio's keys are in Settings, Shortcuts", crate::figures::counted_en(keybinds, "key binding", "key bindings")));
    }
    if !others.is_empty() {
        let shown: Vec<&str> = others.iter().take(8).map(String::as_str).collect();
        out.skip(
            crate::figures::counted_en(others.len(), "other setting", "other settings"),
            format!("Cursio has no place for them ({}{})", shown.join(", "), if others.len() > 8 { ", ..." } else { "" }),
        );
    }
    out.finish()
}

// ---- the keys ---------------------------------------------------------------------------------------------------------------------

/// Ghostty's actions, with the word that tells a kind of one from another (`new_split:right` is `new_split` and the word `right`), and the command of
/// Cursio's that does the same.
pub const KEY_RULES: &[Rule] = &[
    Rule { theirs: "new_tab", ours: "new-tab" },
    Rule { theirs: "close_tab", ours: "close-tab" },
    Rule { theirs: "close_surface", ours: "close-pane" },
    Rule { theirs: "next_tab", ours: "next-tab" },
    Rule { theirs: "previous_tab", ours: "previous-tab" },
    Rule { theirs: "move_tab -1", ours: "move-tab-left" },
    Rule { theirs: "move_tab 1", ours: "move-tab-right" },
    Rule { theirs: "new_split right", ours: "split-right" },
    Rule { theirs: "new_split down", ours: "split-down" },
    Rule { theirs: "goto_split left", ours: "focus-pane-left" },
    Rule { theirs: "goto_split right", ours: "focus-pane-right" },
    Rule { theirs: "goto_split up", ours: "focus-pane-up" },
    Rule { theirs: "goto_split down", ours: "focus-pane-down" },
    Rule { theirs: "goto_split next", ours: "next-pane" },
    Rule { theirs: "goto_split previous", ours: "previous-pane" },
    Rule { theirs: "toggle_split_zoom", ours: "zoom-pane" },
    Rule { theirs: "equalize_splits", ours: "equalize-panes" },
    Rule { theirs: "resize_split left", ours: "resize-pane-left" },
    Rule { theirs: "resize_split right", ours: "resize-pane-right" },
    Rule { theirs: "resize_split up", ours: "resize-pane-up" },
    Rule { theirs: "resize_split down", ours: "resize-pane-down" },
    Rule { theirs: "increase_font_size", ours: "bigger-text" },
    Rule { theirs: "decrease_font_size", ours: "smaller-text" },
    Rule { theirs: "reset_font_size", ours: "actual-text-size" },
    Rule { theirs: "copy_to_clipboard", ours: "copy" },
    Rule { theirs: "paste_from_clipboard", ours: "paste" },
    Rule { theirs: "select_all", ours: "select-all" },
    Rule { theirs: "clear_screen", ours: "clear-screen" },
    Rule { theirs: "jump_to_prompt -1", ours: "previous-prompt" },
    Rule { theirs: "jump_to_prompt 1", ours: "next-prompt" },
    Rule { theirs: "quit", ours: "quit" },
];

/// `cmd+t=new_tab` as the trigger and the action. The `=` that parts them is the first one that does not end a modifier: `ctrl+==increase_font_size`
/// is the key `ctrl+=`.
fn trigger_and_action(value: &str) -> Option<(&str, &str)> {
    let mut from = 0;
    while let Some(found) = value[from..].find('=') {
        let at = from + found;
        let trigger = &value[..at];
        if !trigger.is_empty() && !trigger.ends_with('+') && !trigger.ends_with('>') {
            return Some((trigger.trim(), value[at + 1..].trim()));
        }
        from = at + 1;
    }
    None
}

/// One key of a trigger: `ctrl+shift+t`, `cmd+physical:a`, `super+arrow_left`.
fn key_stroke(text: &str) -> Result<Stroke, String> {
    let (mods, key) = keys::split_plus(text);
    let mut stroke = Stroke::default();
    for word in mods.split('+').filter(|word| !word.is_empty()) {
        match keys::modifier(word) {
            Some(Ok(modifier)) => stroke.hold(modifier),
            Some(Err(why)) => return Err(why),
            None => return Err(format!("Cursio does not know the modifier {}", keys::shown(word))),
        }
    }
    stroke.key = keys::key_word(key.strip_prefix("physical:").unwrap_or(key))?;
    Ok(stroke)
}

/// What an action comes to: a command of Cursio's, or why there is none. `None` is `unbind`, which takes the key away.
fn key_action(action: &str) -> Option<Result<&'static str, String>> {
    let (name, arg) = action.split_once(':').map_or((action, ""), |(name, arg)| (name, arg.trim()));
    let words: Vec<String> = arg.split(',').map(|word| word.trim().to_string()).filter(|word| !word.is_empty()).collect();
    match name {
        "unbind" => return None,
        "ignore" => return Some(Err("It makes Ghostty ignore the key, and Cursio has no such key".to_string())),
        "text" | "csi" | "esc" => return Some(Err("It types text into the program, and Cursio's keys run commands of the window".to_string())),
        "goto_tab" => {
            return Some(match arg.parse::<i64>().ok().and_then(keys::tab_id) {
                Some(command) => Ok(command),
                None => Err("Cursio goes to a tab by its number from one to nine".to_string()),
            });
        }
        "close_tab" if !words.is_empty() && words[0] != "this" => return Some(Err("It closes other tabs than this one, and Cursio's key closes this one".to_string())),
        "new_split" if matches!(words.first().map(String::as_str), Some("left" | "up" | "auto")) => {
            return Some(Err("Cursio splits to the right or below, and Ghostty's key splits another way".to_string()));
        }
        _ => {}
    }
    Some(match keys::best(KEY_RULES, name, &words) {
        Some(rule) => Ok(rule.ours),
        None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "Ghostty", name = keys::shown(name))),
    })
}

/// The keys of a Ghostty config: its `keybind` lines.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (lines, long, cut) = keys::lines_of(text);
    keys::say_limits(&mut gather, long, cut);
    for (_, line) in lines {
        let Some((name, value)) = pair(line) else { continue };
        if name != "keybind" {
            continue;
        }
        if value == "clear" {
            gather.note("The file clears Ghostty's own keys: only the keys it writes are read");
            continue;
        }
        let Some((trigger, action)) = trigger_and_action(&value) else { continue };
        let (mut text, mut global) = (trigger, false);
        loop {
            match text.split_once(':') {
                Some(("global", rest)) => {
                    global = true;
                    text = rest;
                }
                Some(("all" | "unconsumed" | "performable", rest)) => text = rest,
                _ => break,
            }
        }
        let strokes: Vec<Result<Stroke, String>> = text.split('>').map(key_stroke).collect();
        // The key as one word whatever the file spelled: a binding and the unbind of it meet there.
        let id = if strokes.iter().all(Result::is_ok) {
            strokes.iter().flatten().map(Stroke::id).collect::<Vec<_>>().join(">")
        } else {
            text.to_ascii_lowercase()
        };
        let Some(outcome) = key_action(action) else {
            gather.unbind(&id);
            continue;
        };
        if global {
            gather.add(id, KeyPlan::left(trigger, action, "A key that works in every program of the Mac, and Cursio's keys work in its window"));
            continue;
        }
        if let Some(why) = strokes.iter().find_map(|stroke| stroke.as_ref().err()) {
            gather.add(id, KeyPlan::left(trigger, action, why.clone()));
            continue;
        }
        let strokes: Vec<Stroke> = strokes.into_iter().flatten().collect();
        match (strokes.as_slice(), outcome) {
            ([only], Ok(command)) => match only.chord() {
                Ok(word) => gather.add(id, KeyPlan::mapped(trigger, action, command, word)),
                Err(why) => gather.add(id, KeyPlan::left(trigger, action, why)),
            },
            ([first, second], Ok(command)) => match first.chord() {
                Ok(leader) => {
                    let first_text = text.split('>').next().unwrap_or(text).to_string();
                    gather.add_after(id, (leader, first_text), KeyPlan::mapped(trigger, action, command, second.chain()));
                }
                Err(why) => gather.add(id, KeyPlan::left(trigger, action, why)),
            },
            (more, Ok(_)) if more.len() > 2 => {
                gather.add(id, KeyPlan::left(trigger, action, format!("A sequence of {} keys, and Cursio has a prefix and one key after it", more.len())));
            }
            (_, Err(why)) => gather.add(id, KeyPlan::left(trigger, action, why)),
            (_, Ok(_)) => {}
        }
    }
    gather.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPICAL: &str = "# my ghostty
font-family = \"JetBrains Mono\"
font-family = Symbols Nerd Font
font-size = 14
theme = nord
background = #101010
palette = 1=#ff0000
palette = 2=0x00ff00
palette = 200=#123456
scrollback-limit = 50000000
macos-option-as-alt = left
copy-on-select = clipboard
cursor-style = bar
background-opacity = 0.9
keybind = cmd+t=new_tab
keybind = cmd+w=close_surface
window-padding-x = 8
shell-integration = zsh
";

    const NORD: &str = "palette = 0=#3b4252\npalette = 4=#81a1c1\nbackground = #2e3440\nforeground = #d8dee9\nselection-background = #434c5e\ncursor-color = #d8dee9\n";

    fn themes(name: &str) -> Option<String> {
        (name == "nord").then(|| NORD.to_string())
    }

    #[test]
    fn a_typical_config_comes_with_its_theme_under_what_it_says() {
        let imported = parse(TYPICAL, &themes);
        assert_eq!(imported.font_family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(imported.font_size, Some(14.0));
        assert_eq!(imported.scrollback, Some(50_000));
        assert_eq!(imported.option_as_meta, Some(true));
        // The file says `left`: the side is carried, and the old note that both Option keys became Meta is gone.
        assert_eq!(imported.option_key, Some(OptionKey::Left));
        assert!(!imported.notes.iter().any(|note| note.contains("only the")), "{:?}", imported.notes);
        assert_eq!(imported.copy_on_select, Some(true));
        assert_eq!(imported.palette_name.as_deref(), Some("nord"));
        let palette = imported.colours.as_ref().unwrap();
        assert_eq!(palette.bg, [0x10, 0x10, 0x10], "the config's own background is over the theme's");
        assert_eq!(palette.fg, [0xd8, 0xde, 0xe9], "the theme's text");
        assert_eq!(palette.ansi[0], [0x3b, 0x42, 0x52]);
        assert_eq!(palette.ansi[1], [0xff, 0, 0]);
        assert_eq!(palette.ansi[2], [0, 0xff, 0]);
        assert_eq!(palette.selection_bg, Some([0x43, 0x4c, 0x5e]));
        assert_eq!(imported.keybinds_note.len(), 1);
        assert!(imported.keybinds_note[0].starts_with("2 key bindings"));
        let skipped: Vec<&str> = imported.skipped.iter().map(|skipped| skipped.what.as_str()).collect();
        // The cursor's shape is not skipped any more (it was, before `cursor_kit`: "cursor style (bar)"): `bar` comes as Cursio's `bar`, and the
        // note says that the shape stays where a program asks for another.
        assert_eq!(imported.cursor_shape, Some(CursorShapeSetting::Bar));
        assert!(!skipped.iter().any(|what| what.starts_with("cursor style")), "{skipped:?}");
        assert!(imported.notes.iter().any(|note| note.contains("shape stays as it is set")), "{:?}", imported.notes);
        assert!(skipped.iter().any(|what| what.starts_with("window opacity")), "{skipped:?}");
        // Mended to the new fact: one family is `1 more font family`, and no longer `1 more font families`.
        assert!(skipped.iter().any(|what| what.starts_with("1 more font family")), "{skipped:?}");
        // MENDED to the NEW fact (b3895): `window-padding-x` comes as `terminal.padding_x` now and is no longer one of the settings that Cursio has no place for, so the other
        // settings are 1 (`shell-integration`) and were 2.
        assert_eq!(imported.padding_x, Some(8.0));
        // Mended to the new fact: one setting is `1 other setting`, and no longer `1 other settings`.
        assert!(skipped.iter().any(|what| what.starts_with("1 other setting")), "{skipped:?}");
        // Mended to the new fact: one colour is `1 colour`, and no longer `1 colours`.
        assert!(skipped.contains(&"1 colour"), "the palette entry 200 is past the 16: {skipped:?}");
    }

    #[test]
    fn a_theme_that_is_not_found_is_only_a_name() {
        let imported = parse("theme = Catppuccin Mocha\nfont-size = 12\n", &|_| None);
        assert!(imported.colours.is_none());
        assert_eq!(imported.font_size, Some(12.0));
        assert!(imported.skipped.iter().any(|skipped| skipped.what.contains("Catppuccin Mocha")), "{:?}", imported.skipped);
        // Two themes for the two looks of the system: the dark one.
        assert_eq!(theme_name("light:Day,dark:Night"), "Night");
        assert_eq!(theme_name("light:Day"), "Day");
        assert_eq!(theme_name("nord"), "nord");
    }

    #[test]
    fn a_minimal_config_brings_what_it_has() {
        let imported = parse("font-size = 9", &|_| None);
        assert_eq!(imported.font_size, Some(9.0));
        assert!(imported.font_family.is_none() && imported.colours.is_none());
        assert!(!imported.is_empty());
        let none = parse("", &|_| None);
        assert!(none.is_empty());
        let only_colours = parse("background = 000000\nforeground = ffffff\n", &|_| None);
        assert!(only_colours.colours.is_some());
        // 16 ANSI colours were not said.
        assert!(only_colours.notes.iter().any(|note| note.starts_with("16 of the colours")), "{:?}", only_colours.notes);
    }

    #[test]
    fn a_family_list_that_is_emptied_begins_again() {
        let imported = parse("font-family = A\nfont-family = \"\"\nfont-family = B\n", &|_| None);
        assert_eq!(imported.font_family.as_deref(), Some("B"));
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    }

    #[test]
    fn a_hostile_file_is_read_as_far_as_it_is_sane() {
        // Huge: only the lines up to the limit are read.
        let mut huge = String::new();
        for _ in 0..(MOST_LINES + 500) {
            huge.push_str("keybind = a=b\n");
        }
        huge.push_str("font-size = 40\n");
        let imported = parse(&huge, &|_| None);
        assert!(imported.font_size.is_none(), "after the limit nothing is read");
        assert!(imported.skipped.iter().any(|skipped| skipped.what == "the rest of the file"));
        // A line that is very long, binary rubbish, and a size that is not a size.
        let rubbish = format!("{}\n\u{0}\u{1}\u{2}=\u{3}\nfont-size = banana\nfont-size = -4\nscrollback-limit = 99999999999999999999999\nbackground = {}\n", "a".repeat(100_000), "#".repeat(10_000));
        let imported = parse(&rubbish, &|_| None);
        assert!(imported.font_size.is_none() && imported.scrollback.is_none());
        // A size outside what Cursio takes is clamped and said.
        let imported = parse("font-family = X\nfont-size = 500\n", &|_| None);
        assert_eq!(imported.font_size, Some(72.0));
        assert!(imported.notes.iter().any(|note| note.contains("outside")), "{:?}", imported.notes);
        // A line with only an equals sign, a key with no value, quotes that never close.
        let _ = parse("=\n=====\nfont-family\nfont-family = \"unclosed\n", &|_| None);
        // A control character in a family name does not get into the config.
        let imported = parse("font-family = \"Mono\u{7}space\"\n", &|_| None);
        assert_eq!(imported.font_family.as_deref(), Some("Monospace"));
    }

    #[cfg(unix)]
    #[test]
    fn a_theme_is_found_by_a_name_and_never_a_path() {
        let dir = super::super::tests::folder("ghostty-themes");
        std::fs::write(dir.join("nord"), NORD).unwrap();
        std::fs::write(dir.join("secret"), "background = #000000").unwrap();
        let places = vec![dir.clone()];
        assert!(find_theme(&places, "nord").is_some());
        assert!(find_theme(&places, "none").is_none());
        for bad in ["../nord", "a/../nord", "/etc/passwd", ".hidden", "", "nord\0", &"x".repeat(200)] {
            assert!(find_theme(&places, bad).is_none(), "{bad:?}");
        }
        let home = dir.join("home");
        let places = theme_places(&home, None, &home.join(".config/ghostty/config"));
        assert!(places[0].ends_with(".config/ghostty/themes"));
        let outside = super::super::tests::folder("ghostty-outside");
        std::fs::write(outside.join("out"), NORD).unwrap();
        crate::os_fs::symlink(outside.join("out"), dir.join("link")).unwrap();
        assert!(find_theme(&[dir], "link").is_none());
    }

    #[test]
    fn a_theme_file_alone_is_colours_only() {
        let imported = parse(NORD, &|_| None);
        assert!(imported.colours.is_some());
        assert!(imported.font_family.is_none() && imported.scrollback.is_none());
        assert_eq!(imported.colours.unwrap().ansi[4], [0x81, 0xa1, 0xc1]);
    }
}
