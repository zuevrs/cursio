//! A VS Code colour theme (`.json`, or `.jsonc` with comments in it), read for its colours and nothing else.
//!
//! A theme file of VS Code is one JSON object: `name`, `type` (`dark`, `light`, `hc`), `colors` (a few hundred keys such as `editor.background` and `terminal.ansiRed`, each a
//! colour written `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`), `tokenColors` (the rules that colour code by its syntax) and sometimes an `include` of another file. Cursio's look
//! has twenty-one colours (the background, the text, the accent, the cursor, the selection and the sixteen of ANSI) and every other colour of the window is derived from them, so
//! a theme is read down to those: each takes the first key of its list (`BACKGROUND`, `TEXT`, ...) that the file has and that is a colour, and a colour with a part of see-through
//! is laid over the background the way VS Code lays it. What the file did not say is filled in with what VS Code itself shows when a theme says nothing, and every key and rule that
//! has no place in a look is counted and named in the report, so that a person sees what came and what did not before anything is kept.
//!
//! This is data only. The file is parsed as JSON and never run; an `include` or a path in `tokenColors` is a word in the report and is never opened; nothing is fetched; a file
//! over `MOST_BYTES` or with over `MOST_KEYS` colours is turned away before it is used. The look it gives has no id: the sheet that shows it names the look when it is kept.

use super::{Palette, Rgb, SchemeFile, luminance};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The most of a theme file that is read: the themes of the marketplace are a few hundred kilobytes, so a file of megabytes is not one.
pub const MOST_BYTES: usize = 2 * 1024 * 1024;
/// The most colours a theme file may say: VS Code has about six hundred places for a colour.
pub const MOST_KEYS: usize = 4000;
/// The most groups of unused keys that the report keeps, by name.
const MOST_GROUPS: usize = 40;
/// The longest of a name or a path that is kept for the report.
const NAMED_LETTERS: usize = 60;

/// Where a colour is in a look: the five that make the window, and the sixteen of the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Background,
    Text,
    Accent,
    Cursor,
    Selection,
    Ansi(u8),
}

/// A colour of the look that a key of the file gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub place: Place,
    pub key: &'static str,
    /// The colour had a part of see-through, and was laid over the background: the look holds the colour that is seen.
    pub laid: bool,
}

/// Colours of the file with no place in a look that begin with the same word (`tab`, `activityBar`, `editor`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub count: usize,
}

/// What of the file came into the look and what did not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub taken: Vec<Taken>,
    /// Places the file said nothing of, which hold what VS Code shows when a theme says nothing.
    pub filled: Vec<Place>,
    /// Colours of the file that no place of a look takes, how many in all and the groups they are in, the biggest first.
    pub left_keys: usize,
    pub left: Vec<Group>,
    /// Keys that a place would have taken, but that say no colour (a word, a malformed number, or a colour that is all see-through). They are told here only: `left_keys` does not count them.
    pub unreadable: Vec<String>,
    /// The rules that colour code and the words in it, which a look does not hold.
    pub syntax_rules: usize,
    pub semantic_rules: usize,
    /// Files and paths that the theme names and that are never opened: its `include`, and a `tokenColors` that is a path.
    pub not_followed: Vec<String>,
}

/// A theme, read: the look it makes (with no id) and the report.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub look: SchemeFile,
    pub report: Report,
}

// The keys that can give a colour of the look, the first that the file has first. The window, the code and the terminal each have their own for the same thing, and a theme that
// says one of them says the others as a rule; a theme that says only the terminal's still gives its colours.
const BACKGROUND: &[&str] = &["editor.background", "terminal.background", "panel.background", "sideBar.background"];
const TEXT: &[&str] = &["editor.foreground", "terminal.foreground", "foreground"];
const ACCENT: &[&str] = &["textLink.foreground", "button.background", "focusBorder", "progressBar.background", "activityBarBadge.background"];
const CURSOR: &[&str] = &["terminalCursor.foreground", "editorCursor.foreground"];
const SELECTION: &[&str] = &["terminal.selectionBackground", "editor.selectionBackground"];
/// The sixteen of ANSI, in the order of the palette.
const ANSI: [&str; 16] = [
    "terminal.ansiBlack",
    "terminal.ansiRed",
    "terminal.ansiGreen",
    "terminal.ansiYellow",
    "terminal.ansiBlue",
    "terminal.ansiMagenta",
    "terminal.ansiCyan",
    "terminal.ansiWhite",
    "terminal.ansiBrightBlack",
    "terminal.ansiBrightRed",
    "terminal.ansiBrightGreen",
    "terminal.ansiBrightYellow",
    "terminal.ansiBrightBlue",
    "terminal.ansiBrightMagenta",
    "terminal.ansiBrightCyan",
    "terminal.ansiBrightWhite",
];

/// What the terminal of VS Code shows for each of the sixteen when a dark theme says nothing of it.
const ANSI_DARK: [Rgb; 16] = [
    [0x00, 0x00, 0x00],
    [0xcd, 0x31, 0x31],
    [0x0d, 0xbc, 0x79],
    [0xe5, 0xe5, 0x10],
    [0x24, 0x72, 0xc8],
    [0xbc, 0x3f, 0xbc],
    [0x11, 0xa8, 0xcd],
    [0xe5, 0xe5, 0xe5],
    [0x66, 0x66, 0x66],
    [0xf1, 0x4c, 0x4c],
    [0x23, 0xd1, 0x8b],
    [0xf5, 0xf5, 0x43],
    [0x3b, 0x8e, 0xea],
    [0xd6, 0x70, 0xd6],
    [0x29, 0xb8, 0xdb],
    [0xe5, 0xe5, 0xe5],
];

/// The same for a light theme.
const ANSI_LIGHT: [Rgb; 16] = [
    [0x00, 0x00, 0x00],
    [0xcd, 0x31, 0x31],
    [0x00, 0xbc, 0x00],
    [0x94, 0x98, 0x00],
    [0x04, 0x51, 0xa5],
    [0xbc, 0x05, 0xbc],
    [0x05, 0x98, 0xbc],
    [0x55, 0x55, 0x55],
    [0x66, 0x66, 0x66],
    [0xcd, 0x31, 0x31],
    [0x14, 0xce, 0x14],
    [0xb5, 0xba, 0x00],
    [0x04, 0x51, 0xa5],
    [0xbc, 0x05, 0xbc],
    [0x05, 0x98, 0xbc],
    [0xa5, 0xa5, 0xa5],
];

/// Whether a text is JSON that may have comments, and so a theme of VS Code and no other kind of file: past a byte-order mark, the white space and any comments, it begins with a
/// brace. A Ghostty file begins with a key or a `#`, an iTerm file with `<`.
pub fn looks_like(text: &str) -> bool {
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.split_once('\n').map_or("", |(_, tail)| tail);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.split_once("*/").map_or("", |(_, tail)| tail);
        } else {
            return rest.starts_with('{');
        }
    }
}

/// A colour as a theme writes it, and how much of it is seen (255 is all): `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, and nothing else.
fn shade(value: &Value) -> Option<(Rgb, u8)> {
    let digits = value.as_str()?.trim().strip_prefix('#')?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let nibble = |at: usize| u8::from_str_radix(&digits[at..=at], 16).ok().map(|part| part * 17);
    let pair = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    match digits.len() {
        3 => Some(([nibble(0)?, nibble(1)?, nibble(2)?], 255)),
        4 => Some(([nibble(0)?, nibble(1)?, nibble(2)?], nibble(3)?)),
        6 => Some(([pair(0)?, pair(2)?, pair(4)?], 255)),
        8 => Some(([pair(0)?, pair(2)?, pair(4)?], pair(6)?)),
        _ => None,
    }
}

/// A colour with `alpha` of it seen, laid over `under`.
fn lay(top: Rgb, alpha: u8, under: Rgb) -> Rgb {
    let part = |top: u8, under: u8| ((u32::from(top) * u32::from(alpha) + u32::from(under) * u32::from(255 - alpha) + 127) / 255) as u8;
    [part(top[0], under[0]), part(top[1], under[1]), part(top[2], under[2])]
}

/// A word of the file as it is shown to a person: no control character (the report may be printed on a terminal), and not long.
fn shown(text: &str) -> String {
    let plain: String = text.chars().filter(|ch| !ch.is_control() && !crate::wire::is_turning(*ch)).collect();
    crate::graphemes::head(plain.trim(), NAMED_LETTERS).to_string()
}

/// The keys of `colors` that a place takes, looked for in order, and the ones that were looked at and were not a colour.
struct Finder<'a> {
    colors: &'a Map<String, Value>,
    used: Vec<&'static str>,
    unreadable: Vec<String>,
}

impl Finder<'_> {
    /// The first key of `keys` that the file has with a colour in it: the key, the colour and how much of it is seen.
    fn first(&mut self, keys: &[&'static str]) -> Option<(&'static str, Rgb, u8)> {
        for &key in keys {
            let Some(value) = self.colors.get(key) else { continue };
            match shade(value) {
                Some((colour, alpha)) if alpha > 0 => {
                    self.used.push(key);
                    return Some((key, colour, alpha));
                }
                _ => self.unreadable.push(key.to_string()),
            }
        }
        None
    }
}

/// The colours of the theme in `text`, and the report of how they came. `fallback` is the name of the look when the file has none. A text that is not JSON, is not one object, or has
/// no `colors` in it is an error, in words that go after the file's name.
pub fn read(text: &str, fallback: &str) -> Result<Reading, String> {
    if text.len() > MOST_BYTES {
        return Err(format!("is {:.1} MB, and a theme file over {} MB is not read: it is no VS Code theme", text.len() as f64 / 1_048_576.0, MOST_BYTES / 1_048_576));
    }
    let (root, _) = crate::mcp_setup::parse_lenient(text).map_err(|error| format!("is not valid JSON ({})", crate::io_words::json_place(&error)))?;
    let Value::Object(root) = root else {
        return Err("is JSON, and no VS Code theme: a theme is one object that says `colors`".into());
    };
    let Some(Value::Object(colors)) = root.get("colors") else {
        return Err("has no `colors` in it: a VS Code theme says its colours there".into());
    };
    if colors.len() > MOST_KEYS {
        return Err(format!("has {} colours, and a theme has about six hundred: it is no VS Code theme", colors.len()));
    }
    let said_light = root.get("type").and_then(Value::as_str).map(|kind| kind.trim().to_ascii_lowercase()).map(|kind| kind == "light" || kind == "hclight");
    let mut finder = Finder { colors, used: Vec::new(), unreadable: Vec::new() };
    let mut taken = Vec::new();
    let mut filled = Vec::new();

    // The background first: what the rest is laid over, and what the family is when the file says nothing of it.
    let background = finder.first(BACKGROUND);
    let beneath = if said_light == Some(true) { [0xff; 3] } else { [0x00; 3] };
    let bg = match background {
        Some((key, colour, alpha)) => {
            taken.push(Taken { place: Place::Background, key, laid: alpha < 255 });
            lay(colour, alpha, beneath)
        }
        None => {
            filled.push(Place::Background);
            if said_light == Some(true) { [0xff; 3] } else { [0x1e; 3] }
        }
    };
    let light = luminance(bg) > 0.35;
    let seen = |finder: &mut Finder, place: Place, keys: &[&'static str], taken: &mut Vec<Taken>, filled: &mut Vec<Place>| match finder.first(keys) {
        Some((key, colour, alpha)) => {
            taken.push(Taken { place, key, laid: alpha < 255 });
            Some(lay(colour, alpha, bg))
        }
        None => {
            filled.push(place);
            None
        }
    };
    let fg = seen(&mut finder, Place::Text, TEXT, &mut taken, &mut filled).unwrap_or(if light { [0x33; 3] } else { [0xcc; 3] });
    let accent = seen(&mut finder, Place::Accent, ACCENT, &mut taken, &mut filled);
    let cursor = seen(&mut finder, Place::Cursor, CURSOR, &mut taken, &mut filled);
    let selection = seen(&mut finder, Place::Selection, SELECTION, &mut taken, &mut filled);
    let stand_in = if light { &ANSI_LIGHT } else { &ANSI_DARK };
    let mut ansi = *stand_in;
    for (at, keys) in ANSI.iter().enumerate() {
        if let Some(colour) = seen(&mut finder, Place::Ansi(at as u8), std::slice::from_ref(keys), &mut taken, &mut filled) {
            ansi[at] = colour;
        }
    }

    if taken.is_empty() {
        let not = if finder.unreadable.is_empty() { String::new() } else { format!(" (these say no colour: {})", finder.unreadable.join(", ")) };
        return Err(format!("has no colour that a look takes: a theme says a background, a text colour or a palette (`editor.background`, `editor.foreground`, `terminal.ansiRed`){not}"));
    }
    let name = root.get("name").and_then(Value::as_str).map(shown).filter(|name| !name.is_empty()).unwrap_or_else(|| shown(fallback));
    let name = if name.is_empty() { "Imported theme".to_string() } else { name };
    let palette = Palette { fg, bg, cursor, selection_bg: selection, selection_fg: None, ansi };
    let mut look = SchemeFile::from_palette(String::new(), name, &palette);
    // The accent of a theme is what it says; one that does not say is the blue of ANSI that stands out most, as in every look that is made of a terminal's colours.
    if let Some(accent) = accent {
        look.accent = accent;
    }

    let Finder { used, unreadable, .. } = finder;
    let (left_keys, left) = unused(colors, &used, &unreadable);
    let count = |key: &str| match root.get(key) {
        Some(Value::Array(rules)) => rules.len(),
        Some(Value::Object(rules)) => rules.len(),
        _ => 0,
    };
    let mut not_followed = Vec::new();
    for (word, value) in [("include", root.get("include")), ("tokenColors", root.get("tokenColors"))] {
        if let Some(Value::String(path)) = value {
            not_followed.push(format!("{word} {}", shown(path)));
        }
    }
    let syntax_rules = count("tokenColors") + count("settings");
    let report = Report { taken, filled, left_keys, left, unreadable, syntax_rules, semantic_rules: count("semanticTokenColors"), not_followed };
    Ok(Reading { look, report })
}

/// The colours of the file that were not used: how many, and the groups they are in by the word they begin with, the biggest first. A key that a place looked at and that says no
/// colour (`unreadable`) is told on its own and is not counted here: it has a place, and a report that also said it has none would tell one key twice, and wrongly the second time.
fn unused(colors: &Map<String, Value>, used: &[&'static str], unreadable: &[String]) -> (usize, Vec<Group>) {
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    let mut left = 0;
    for key in colors.keys().filter(|key| !used.contains(&key.as_str()) && !unreadable.iter().any(|bad| bad == key.as_str())) {
        left += 1;
        let group = key.split_once('.').map_or(key.as_str(), |(group, _)| group);
        *groups.entry(group).or_default() += 1;
    }
    let mut groups: Vec<Group> = groups.into_iter().map(|(name, count)| Group { name: shown(name), count }).collect();
    groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    groups.truncate(MOST_GROUPS);
    (left, groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_three_four_six_or_eight_digits_and_no_other_word() {
        let read = |text: &str| shade(&Value::String(text.into()));
        assert_eq!(read("#fa0"), Some(([0xff, 0xaa, 0x00], 255)));
        assert_eq!(read("#fa08"), Some(([0xff, 0xaa, 0x00], 0x88)));
        assert_eq!(read("#FFAA00"), Some(([0xff, 0xaa, 0x00], 255)));
        assert_eq!(read(" #ffaa0080 "), Some(([0xff, 0xaa, 0x00], 0x80)));
        for not in ["ffaa00", "#ffaa0", "#ffaa00800", "#gg0000", "red", "transparent", "#", "", "#ffé00"] {
            assert_eq!(read(not), None, "{not:?} is no colour of a theme");
        }
        assert_eq!(shade(&Value::from(12)), None);
    }

    #[test]
    fn a_text_is_a_theme_of_vs_code_when_it_begins_with_a_brace_past_comments() {
        assert!(looks_like("{ \"colors\": {} }"));
        assert!(looks_like("\u{feff}  \n// a theme\n/* by me */ {\"a\": 1}"));
        assert!(!looks_like("background = #2e3440\n"));
        assert!(!looks_like("<?xml version=\"1.0\"?><plist/>"));
        assert!(!looks_like("# {not json}\n"));
        assert!(!looks_like(""));
        assert!(!looks_like("// only a comment"));
    }
}
