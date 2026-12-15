//! iTerm2 and Terminal.app keep their settings in property lists. A list in XML is read here, by a small reader of its own;
//! a binary one is turned into XML by `plutil` (macOS's own, with its arguments as a list and a limit on the time), which
//! is also how the colours and the font that Terminal.app archives in a profile (an NSKeyedArchiver blob) are read.

use super::keys::{self, Gather, KeyPlan, KeyRead, Stroke};
use super::{Colours, Imported, MOST_BYTES, Source, from_fractions};
use crate::config::CursorShapeSetting;
use std::path::Path;

const MOST_DEPTH: usize = 64;
const MOST_EVENTS: usize = 4_000_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Plist {
    Dict(Vec<(String, Plist)>),
    Array(Vec<Plist>),
    Str(String),
    Int(i64),
    Real(f64),
    Bool(bool),
    Data(Vec<u8>),
    /// A date, or a tag that is not known: kept as nothing.
    Other,
}

impl Plist {
    fn get(&self, key: &str) -> Option<&Plist> {
        match self {
            Plist::Dict(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Plist::Str(text) => Some(text),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Plist::Int(whole) => Some(*whole as f64),
            Plist::Real(real) => Some(*real),
            Plist::Str(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    fn whole(&self) -> Option<i64> {
        match self {
            Plist::Int(whole) => Some(*whole),
            Plist::Real(real) if real.is_finite() => Some(*real as i64),
            Plist::Str(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    fn flag(&self) -> Option<bool> {
        match self {
            Plist::Bool(on) => Some(*on),
            Plist::Int(whole) => Some(*whole != 0),
            _ => None,
        }
    }
}

// ---- the XML --------------------------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Event {
    Open(String),
    Close(String),
    Empty(String),
    Text(String),
}

/// A text with its `&amp;` and `&#65;` put in place.
fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // The `;` that closes an entity is one of its first eleven bytes (`&#x10FFFF;` is ten). To look for it past them is to read the rest of the text again
        // for each `&` of a text that is made of them.
        let Some(end) = rest.bytes().take(11).position(|byte| byte == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let replaced = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|number| number.parse().ok()))
                .and_then(char::from_u32),
        };
        match replaced {
            Some(ch) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn events(text: &str) -> Result<Vec<Event>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if out.len() > MOST_EVENTS {
            return Err("has more in it than is read".into());
        }
        match rest.find('<') {
            None => {
                out.push(Event::Text(unescape(rest)));
                break;
            }
            Some(0) => {}
            Some(at) => {
                out.push(Event::Text(unescape(&rest[..at])));
                rest = &rest[at..];
            }
        }
        // The tag, a comment, a declaration, or CDATA.
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
        } else if let Some(after) = rest.strip_prefix("<![CDATA[") {
            let end = after.find("]]>").unwrap_or(after.len());
            out.push(Event::Text(after[..end].to_string()));
            rest = after.get(end + 3..).unwrap_or("");
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = rest.find('>').map_or("", |end| &rest[end + 1..]);
        } else {
            let Some(end) = rest.find('>') else { return Err("has a tag that never ends".into()) };
            let inside = &rest[1..end];
            rest = &rest[end + 1..];
            if let Some(name) = inside.strip_prefix('/') {
                out.push(Event::Close(name.trim().to_string()));
            } else {
                let empty = inside.ends_with('/');
                let name = inside.trim_end_matches('/').split_whitespace().next().unwrap_or("").to_string();
                out.push(if empty { Event::Empty(name) } else { Event::Open(name) });
            }
        }
    }
    Ok(out)
}

struct Cursor {
    events: Vec<Event>,
    at: usize,
}

impl Cursor {
    /// The next tag, with the text between tags that are not leaves left behind.
    fn next_tag(&mut self) -> Option<&Event> {
        while matches!(self.events.get(self.at), Some(Event::Text(_))) {
            self.at += 1;
        }
        let event = self.events.get(self.at);
        self.at += 1;
        event
    }

    /// The text of a leaf, up to its closing tag.
    fn leaf(&mut self) -> String {
        let mut text = String::new();
        while let Some(event) = self.events.get(self.at) {
            self.at += 1;
            match event {
                Event::Text(more) => text.push_str(more),
                Event::Close(_) => break,
                _ => {}
            }
        }
        text
    }

    fn value(&mut self, depth: usize) -> Result<Option<Plist>, String> {
        if depth > MOST_DEPTH {
            return Err("is nested deeper than is read".into());
        }
        let name = match self.next_tag() {
            Some(Event::Open(name)) => name.clone(),
            Some(Event::Empty(name)) => {
                return Ok(Some(match name.as_str() {
                    "true" => Plist::Bool(true),
                    "false" => Plist::Bool(false),
                    "dict" => Plist::Dict(Vec::new()),
                    "array" => Plist::Array(Vec::new()),
                    "string" => Plist::Str(String::new()),
                    _ => Plist::Other,
                }));
            }
            Some(Event::Close(_)) | None => return Ok(None),
            Some(Event::Text(_)) => return Ok(None),
        };
        Ok(Some(match name.as_str() {
            "dict" => {
                let mut entries = Vec::new();
                loop {
                    match self.next_tag() {
                        Some(Event::Open(tag)) if tag == "key" => {
                            let key = self.leaf();
                            match self.value(depth + 1)? {
                                Some(value) => entries.push((key, value)),
                                None => break,
                            }
                        }
                        Some(Event::Close(_)) | None => break,
                        _ => {}
                    }
                }
                Plist::Dict(entries)
            }
            "array" => {
                let mut items = Vec::new();
                loop {
                    let before = self.at;
                    match self.value(depth + 1)? {
                        Some(item) => items.push(item),
                        None => break,
                    }
                    if self.at == before {
                        break;
                    }
                }
                Plist::Array(items)
            }
            "string" => Plist::Str(self.leaf()),
            "integer" => Plist::Int(self.leaf().trim().parse().unwrap_or(0)),
            "real" => Plist::Real(self.leaf().trim().parse().unwrap_or(0.0)),
            "data" => Plist::Data(base64(&self.leaf())),
            "plist" => return self.value(depth + 1),
            _ => {
                let _ = self.leaf();
                Plist::Other
            }
        }))
    }
}

/// A property list in XML.
pub fn parse_plist(text: &str) -> Result<Plist, String> {
    let mut cursor = Cursor { events: events(text)?, at: 0 };
    cursor.value(0)?.ok_or_else(|| "is not a property list".to_string())
}

/// What base64 says, without the characters that are not of it.
fn base64(text: &str) -> Vec<u8> {
    let (mut out, mut bits, mut count) = (Vec::new(), 0u32, 0);
    for ch in text.bytes() {
        let value = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
        if out.len() > MOST_BYTES as usize {
            break;
        }
    }
    out
}

// ---- plutil -----------------------------------------------------------------------------------------------------------

/// What `plutil` makes of these bytes (a property list in any form) as XML, if it can, in ten seconds.
pub fn plutil_xml(bytes: &[u8]) -> Option<String> {
    use std::io::{Read as _, Write as _};
    use std::process::{Command, Stdio};
    let mut child = Command::new("/usr/bin/plutil")
        .args(["-convert", "xml1", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?;
    let input = bytes.to_vec();
    // Written and read apart, so that neither waits for the other.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let (tell, hear) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut stdout).take(MOST_BYTES * 2).read_to_end(&mut text);
        let _ = tell.send(text);
    });
    let text = match hear.recv_timeout(std::time::Duration::from_secs(10)) {
        Ok(text) => text,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
    };
    let ok = child.wait().is_ok_and(|status| status.success());
    let _ = writer.join();
    let _ = reader.join();
    ok.then(|| String::from_utf8_lossy(&text).into_owned())
}

/// The XML of the property list at `path`: read as it is when it is XML, and turned into XML by `plutil` when it is binary.
pub fn read_xml(path: &Path) -> Result<String, String> {
    let bytes = super::read_limited(path, MOST_BYTES)?;
    if let Some(line) = super::wide_line(path, &bytes) {
        return Err(line);
    }
    let head: String = String::from_utf8_lossy(&bytes[..bytes.len().min(64)]).into_owned();
    if head.trim_start().starts_with('<') {
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    if !head.starts_with("bplist") {
        return Err(format!("{} is not a property list", path.display()));
    }
    if !cfg!(target_os = "macos") {
        return Err(format!("{} is a binary property list, and only macOS's plutil can read those", path.display()));
    }
    plutil_xml(&bytes).ok_or_else(|| format!("plutil could not read {}", path.display()))
}

// ---- iTerm2 -----------------------------------------------------------------------------------------------------------

/// A colour of iTerm2's: components from 0 to 1.
fn iterm_colour(value: &Plist, spaces: &mut Vec<String>) -> Option<[u8; 3]> {
    let part = |key: &str| value.get(key).and_then(Plist::number);
    let shade = from_fractions(part("Red Component")?, part("Green Component")?, part("Blue Component")?);
    if let Some(space) = value.get("Color Space").and_then(Plist::text)
        && !spaces.iter().any(|known| known == space)
    {
        spaces.push(space.to_string());
    }
    Some(shade)
}

/// The settings of a profile (or the colours of a `.itermcolors` file, which is one without the rest).
fn iterm_profile(profile: &Plist, out: &mut Imported, spaces: &mut Vec<String>) {
    let mut colours = Colours::default();
    let get = |key: &str| profile.get(key);
    colours.fg = get("Foreground Color").and_then(|value| iterm_colour(value, spaces));
    colours.bg = get("Background Color").and_then(|value| iterm_colour(value, spaces));
    colours.cursor = get("Cursor Color").and_then(|value| iterm_colour(value, spaces));
    colours.selection_bg = get("Selection Color").and_then(|value| iterm_colour(value, spaces));
    colours.selection_fg = get("Selected Text Color").and_then(|value| iterm_colour(value, spaces));
    for (at, slot) in colours.ansi.iter_mut().enumerate() {
        *slot = get(&format!("Ansi {at} Color")).and_then(|value| iterm_colour(value, spaces));
    }
    if let Some(name) = get("Name").and_then(Plist::text).map(str::trim).filter(|name| !name.is_empty() && name.len() < 60) {
        out.palette_name = Some(name.chars().filter(|ch| !ch.is_control()).collect());
    }
    out.set_colours(colours);
    // "Name Size", where Name is the font's PostScript name: JetBrainsMono-Regular 14.
    if let Some(font) = get("Normal Font").and_then(Plist::text)
        && let Some((name, size)) = font.rsplit_once(' ')
    {
        let family = name.split('-').next().unwrap_or(name);
        if family != name {
            out.notes.push(format!("iTerm2 names the font by its PostScript name ({name}); Cursio is given the family {family}, and Settings, Terminal, Font can pick it again"));
        }
        out.set_font(family, size.trim().parse().ok());
    }
    if get("Unlimited Scrollback").and_then(Plist::flag) == Some(true) {
        out.set_scrollback(usize::MAX);
    } else if let Some(lines) = get("Scrollback Lines").and_then(Plist::whole) {
        out.set_scrollback(lines.max(0) as usize);
    }
    // 0 is Normal, 1 is Meta, 2 is Esc+.
    if let Some(sends) = get("Option Key Sends").and_then(Plist::whole) {
        out.option_as_meta = Some(sends != 0);
    }
    // iTerm2's own `CURSOR_UNDERLINE` (0), `CURSOR_VERTICAL` (1) and `CURSOR_BOX` (2): the three shapes that Cursio has a setting for. It was said as
    // skipped before `cursor_kit` and was never brought, the way Ghostty's and Alacritty's are (b330).
    out.cursor_shape = get("Cursor Type").and_then(Plist::whole).map(|kind| match kind {
        0 => CursorShapeSetting::Underline,
        1 => CursorShapeSetting::Bar,
        _ => CursorShapeSetting::Block,
    });
    if let Some(blinks) = get("Blinking Cursor").and_then(Plist::flag) {
        out.set_blinks(blinks, "on");
    }
    if let Some(transparency) = get("Transparency").and_then(Plist::number).filter(|transparency| *transparency > 0.0) {
        out.opacity = Some((1.0 - transparency) as f32);
    }
    if get("Custom Command").and_then(Plist::text) == Some("Yes") {
        out.shell = get("Command").and_then(Plist::text).map(str::to_string).filter(|command| !command.is_empty());
    }
    if get("Custom Directory").and_then(Plist::text) == Some("Yes") {
        out.working_dir = get("Working Directory").and_then(Plist::text).map(str::to_string).filter(|dir| !dir.is_empty());
    }
    let mappings = match get("Keyboard Map") {
        Some(Plist::Dict(entries)) => entries.len(),
        _ => 0,
    };
    if mappings > 0 {
        out.keybinds_note.push(format!("{} of the profile: Cursio's keys are in Settings, Shortcuts", crate::figures::counted_en(mappings, "key mapping", "key mappings")));
    }
    if let Some(Plist::Array(triggers)) = get("Triggers")
        && !triggers.is_empty()
    {
        out.skip(crate::figures::counted_en(triggers.len(), "trigger", "triggers"), "Cursio has nothing like iTerm2's triggers");
    }
}

/// The preferences of iTerm2 (`com.googlecode.iterm2.plist`): the default profile, and the setting that is for all of them.
/// A `.itermcolors` file is read too: colours and nothing else.
pub fn parse_iterm(xml: &str) -> Result<Imported, String> {
    let root = parse_plist(xml)?;
    let mut out = Imported::new(Source::Iterm);
    let mut spaces = Vec::new();
    match root.get("New Bookmarks") {
        Some(Plist::Array(profiles)) => {
            let wanted = root.get("Default Bookmark Guid").and_then(Plist::text);
            let chosen = profiles.iter().find(|profile| wanted.is_some() && profile.get("Guid").and_then(Plist::text) == wanted).or(profiles.first());
            match chosen {
                Some(profile) => iterm_profile(profile, &mut out, &mut spaces),
                None => out.skip("the profiles", "there are none in the file"),
            }
            if profiles.len() > 1 {
                out.notes.push(format!("{} profiles are in the file; the default one, {}, is read", profiles.len(), out.palette_name.as_deref().unwrap_or("the first")));
            }
            if let Some(copy) = root.get("CopySelection").and_then(Plist::flag) {
                out.copy_on_select = Some(copy);
            }
        }
        _ if root.get("Ansi 0 Color").is_some() || root.get("Foreground Color").is_some() || root.get("Background Color").is_some() => {
            iterm_profile(&root, &mut out, &mut spaces);
            out.palette_name = None;
        }
        _ => return Err("has no profiles and no colours of iTerm2's".into()),
    }
    if spaces.iter().any(|space| space != "sRGB") {
        out.notes.push(format!("iTerm2's colour space ({}) is ignored: the numbers are used as they are, as sRGB", spaces.join(", ")));
    }
    Ok(out)
}

// ---- the keys of iTerm2 -----------------------------------------------------------------------------------------------

/// One action of iTerm2's key map by its number: the words for the person, the command of Cursio's that does the same, and why there is none.
pub(crate) struct ItermAction {
    pub(crate) number: i64,
    pub(crate) name: &'static str,
    pub(crate) ours: Option<&'static str>,
    pub(crate) why: &'static str,
}

const NO_TEXT: &str = "It types text into the program, and Cursio's keys run commands of the window";
const NO_NUMBER: &str = "The sources that Cursio has do not agree on what this number is, and Cursio does not guess";

/// The numbers of iTerm2's actions (`Action` of an entry of `GlobalKeyMap` or of a profile's `Keyboard Map`). A number that is not here is listed with that
/// said. Numbers 0 to 3 are the cycle of tabs, panes or windows, and the sources do not agree which: they are listed, not mapped.
pub(crate) const ITERM_ACTIONS: &[ItermAction] = &[
    ItermAction { number: 0, name: "next (number 0)", ours: None, why: NO_NUMBER },
    ItermAction { number: 1, name: "next (number 1)", ours: None, why: NO_NUMBER },
    ItermAction { number: 2, name: "previous (number 2)", ours: None, why: NO_NUMBER },
    ItermAction { number: 3, name: "previous (number 3)", ours: None, why: NO_NUMBER },
    ItermAction { number: 10, name: "escape sequence", ours: None, why: NO_TEXT },
    ItermAction { number: 11, name: "hex code", ours: None, why: NO_TEXT },
    ItermAction { number: 12, name: "text", ours: None, why: NO_TEXT },
    ItermAction { number: 13, name: "ignore", ours: None, why: "It makes iTerm2 ignore the key, and Cursio has no such key" },
    ItermAction { number: 18, name: "select pane left", ours: Some("focus-pane-left"), why: "" },
    ItermAction { number: 19, name: "select pane right", ours: Some("focus-pane-right"), why: "" },
    ItermAction { number: 20, name: "select pane above", ours: Some("focus-pane-up"), why: "" },
    ItermAction { number: 21, name: "select pane below", ours: Some("focus-pane-down"), why: "" },
    ItermAction { number: 23, name: "toggle full screen", ours: None, why: "Cursio's full screen command has no key: it is in the palette and the View menu" },
    ItermAction { number: 25, name: "select menu item", ours: None, why: "It chooses an item of iTerm2's menu, and Cursio's keys name commands" },
    ItermAction { number: 26, name: "new window with profile", ours: None, why: "Cursio has no command for a window of its own" },
    ItermAction { number: 27, name: "new tab with profile", ours: Some("new-tab"), why: "" },
    ItermAction { number: 28, name: "split horizontally", ours: Some("split-down"), why: "" },
    ItermAction { number: 29, name: "split vertically", ours: Some("split-right"), why: "" },
    ItermAction { number: 30, name: "next pane", ours: Some("next-pane"), why: "" },
    ItermAction { number: 31, name: "previous pane", ours: Some("previous-pane"), why: "" },
    ItermAction { number: 33, name: "move tab left", ours: Some("move-tab-left"), why: "" },
    ItermAction { number: 34, name: "move tab right", ours: Some("move-tab-right"), why: "" },
    ItermAction { number: 35, name: "run coprocess", ours: None, why: "It starts a program, and Cursio's keys run commands of the window" },
    ItermAction { number: 36, name: "find", ours: Some("find"), why: "" },
    ItermAction { number: 49, name: "resize the pane", ours: None, why: "The sources do not say which way this number resizes, and Cursio does not guess" },
    ItermAction { number: 50, name: "resize the pane", ours: None, why: "The sources do not say which way this number resizes, and Cursio does not guess" },
    ItermAction { number: 51, name: "resize the pane", ours: None, why: "The sources do not say which way this number resizes, and Cursio does not guess" },
    ItermAction { number: 52, name: "resize the pane", ours: None, why: "The sources do not say which way this number resizes, and Cursio does not guess" },
    ItermAction { number: 53, name: "swap panes", ours: None, why: "The sources do not say which way this number swaps, and Cursio does not guess" },
    ItermAction { number: 54, name: "swap panes", ours: None, why: "The sources do not say which way this number swaps, and Cursio does not guess" },
    ItermAction { number: 55, name: "swap panes", ours: None, why: "The sources do not say which way this number swaps, and Cursio does not guess" },
    ItermAction { number: 56, name: "swap panes", ours: None, why: "The sources do not say which way this number swaps, and Cursio does not guess" },
    ItermAction { number: 63, name: "send snippet", ours: None, why: NO_TEXT },
    ItermAction { number: 66, name: "sequence of actions", ours: None, why: "It runs more than one action, and a key of Cursio runs one" },
    ItermAction { number: 73, name: "copy mode", ours: Some("copy-mode"), why: "" },
];

fn hex(text: &str) -> Option<u32> {
    u32::from_str_radix(text.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

/// The key of an entry of the map: `0x63-0x140000` is the character (or the arrow, or the function key) and the modifier flags added together, with a
/// third number after them that is the keycode and is not read. Flags that are not one of the four modifiers (the number pad's, the function key's) are
/// not read.
fn iterm_stroke(name: &str) -> Result<Stroke, String> {
    let mut parts = name.split('-');
    let (Some(code), Some(flags)) = (parts.next().and_then(hex), parts.next().and_then(hex)) else {
        return Err("It is not a key that Cursio can read".to_string());
    };
    let mut stroke = Stroke { ctrl: flags & 0x40000 != 0, alt: flags & 0x80000 != 0, cmd: flags & 0x100000 != 0, shift: flags & 0x20000 != 0, key: String::new() };
    stroke.key = match code {
        0xf700 => "up".to_string(),
        0xf701 => "down".to_string(),
        0xf702 => "left".to_string(),
        0xf703 => "right".to_string(),
        0xf704..=0xf726 => format!("f{}", code - 0xf704 + 1),
        0xf727 => "insert".to_string(),
        0xf728 => "delete".to_string(),
        0xf729 => "home".to_string(),
        0xf72b => "end".to_string(),
        0xf72c => "pageup".to_string(),
        0xf72d => "pagedown".to_string(),
        0x0d | 0x03 => "enter".to_string(),
        0x1b => "escape".to_string(),
        0x09 => "tab".to_string(),
        0x20 => "space".to_string(),
        0x7f => "backspace".to_string(),
        0x01..=0x1f => return Err("It is a control character, not a key that has a name Cursio knows".to_string()),
        other => {
            let ch = char::from_u32(other).ok_or_else(|| "It is not a key that Cursio can read".to_string())?;
            // iTerm2 stores the character that the key types, so with Shift held it is `}` where the key is `]`.
            keys::key_word(&(if stroke.shift { keys::unshifted(ch) } else { ch }).to_string())?
        }
    };
    Ok(stroke)
}

fn iterm_entries(map: Option<&Plist>, gather: &mut Gather) {
    let Some(Plist::Dict(entries)) = map else { return };
    for (name, entry) in entries {
        let number = entry.get("Action").and_then(Plist::whole).unwrap_or(-1);
        let action = ITERM_ACTIONS.iter().find(|action| action.number == number);
        let does = action.map_or_else(|| format!("action {number}"), |action| action.name.to_string());
        let stroke = iterm_stroke(name);
        let shown = match &stroke {
            Ok(stroke) => stroke.id(),
            Err(_) => name.clone(),
        };
        let plan = match (stroke, action) {
            (Ok(stroke), Some(ItermAction { ours: Some(command), .. })) => match stroke.chord() {
                Ok(word) => KeyPlan::mapped(&shown, &does, command, word),
                Err(why) => KeyPlan::left(&shown, &does, why),
            },
            (Err(why), _) => KeyPlan::left(&shown, &does, why),
            (_, Some(action)) => KeyPlan::left(&shown, &does, action.why),
            (_, None) => KeyPlan::left(&shown, &does, format!("Cursio has no command for iTerm2's action {number}")),
        };
        let id = match iterm_stroke(name) {
            Ok(stroke) => stroke.id(),
            Err(_) => name.to_ascii_lowercase(),
        };
        gather.add(id, plan);
    }
}

/// The keys of iTerm2's preferences: `GlobalKeyMap`, then the `Keyboard Map` of the profile that `parse_iterm` reads (a key of the profile is over one of
/// the global map). Nothing else of the file is looked at.
pub fn keys_iterm(xml: &str) -> Result<KeyRead, String> {
    let root = parse_plist(xml)?;
    let mut gather = Gather::default();
    iterm_entries(root.get("GlobalKeyMap"), &mut gather);
    if let Some(Plist::Array(profiles)) = root.get("New Bookmarks") {
        let wanted = root.get("Default Bookmark Guid").and_then(Plist::text);
        let chosen = profiles.iter().find(|profile| wanted.is_some() && profile.get("Guid").and_then(Plist::text) == wanted).or(profiles.first());
        iterm_entries(chosen.and_then(|profile| profile.get("Keyboard Map")), &mut gather);
        if profiles.len() > 1 {
            gather.note("Only the keys of the default profile are read");
        }
    }
    Ok(gather.finish())
}

// ---- Terminal.app -----------------------------------------------------------------------------------------------------

/// The object an archive's UID points at.
fn object<'a>(objects: &'a [Plist], value: &'a Plist) -> &'a Plist {
    match value.get("CF$UID").and_then(Plist::whole) {
        Some(at) if at >= 0 => objects.get(at as usize).unwrap_or(value),
        _ => value,
    }
}

/// The colour of an NSKeyedArchiver archive of an NSColor, as XML: its `NSRGB` is text, "0.5 0.5 0.5".
fn archived_colour(xml: &str) -> Option<[u8; 3]> {
    let archive = parse_plist(xml).ok()?;
    let Some(Plist::Array(objects)) = archive.get("$objects") else { return None };
    for one in objects {
        if let Some(Plist::Data(bytes)) = one.get("NSRGB") {
            let text = String::from_utf8_lossy(bytes);
            let parts: Vec<f64> = text.trim_matches('\0').split_whitespace().filter_map(|part| part.trim_matches('\0').parse().ok()).collect();
            if parts.len() >= 3 {
                return Some(from_fractions(parts[0], parts[1], parts[2]));
            }
        }
        if let Some(Plist::Data(bytes)) = one.get("NSWhite") {
            let text = String::from_utf8_lossy(bytes);
            let grey: f64 = text.trim_matches('\0').split_whitespace().next()?.trim_matches('\0').parse().ok()?;
            return Some(from_fractions(grey, grey, grey));
        }
    }
    None
}

/// The font of an archive of an NSFont: its name and size.
fn archived_font(xml: &str) -> Option<(String, f32)> {
    let archive = parse_plist(xml).ok()?;
    let Some(Plist::Array(objects)) = archive.get("$objects") else { return None };
    for one in objects {
        if let Some(name) = one.get("NSName") {
            let name = object(objects, name).text()?.to_string();
            let size = one.get("NSSize").map(|size| object(objects, size)).and_then(Plist::number)?;
            return Some((name, size as f32));
        }
    }
    None
}

/// The default profile of Terminal.app's preferences. A colour or a font is an archive in a `<data>`: `decode` turns it into XML
/// (`plutil_xml`, or whatever a test says), and one that cannot be read is skipped with the reason.
pub fn parse_terminal(xml: &str, decode: &dyn Fn(&[u8]) -> Option<String>) -> Result<Imported, String> {
    let root = parse_plist(xml)?;
    let mut out = Imported::new(Source::Terminal);
    let Some(Plist::Dict(profiles)) = root.get("Window Settings") else { return Err("has no profiles of Terminal.app's".into()) };
    let wanted = root.get("Default Window Settings").and_then(Plist::text).or_else(|| root.get("Startup Window Settings").and_then(Plist::text));
    let Some((name, profile)) = profiles.iter().find(|(name, _)| Some(name.as_str()) == wanted).or(profiles.first()) else {
        return Err("has no profile".into());
    };
    // The same cut as a look file's name (`SchemeFile::parse`): the id of the look is made of this name, so a name torn in half made an id of the half (b163).
    let name: String = name.chars().filter(|ch| !ch.is_control()).collect();
    out.palette_name = Some(crate::graphemes::head(&name, 40).to_string());
    let mut undecoded = Vec::new();
    let mut colour_of = |key: &str| -> Option<[u8; 3]> {
        match profile.get(key) {
            Some(Plist::Data(bytes)) => match decode(bytes).as_deref().and_then(archived_colour) {
                Some(shade) => Some(shade),
                None => {
                    undecoded.push(key.to_string());
                    None
                }
            },
            _ => None,
        }
    };
    let mut colours = Colours {
        fg: colour_of("TextColor"),
        bg: colour_of("BackgroundColor"),
        cursor: colour_of("CursorColor"),
        selection_bg: colour_of("SelectionColor"),
        ..Colours::default()
    };
    let names = ["Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"];
    for (at, slot) in colours.ansi.iter_mut().enumerate() {
        let key = if at < 8 { format!("ANSI{}Color", names[at]) } else { format!("ANSIBright{}Color", names[at - 8]) };
        *slot = colour_of(&key);
    }
    out.set_colours(colours);
    if let Some(Plist::Data(bytes)) = profile.get("Font") {
        match decode(bytes).as_deref().and_then(archived_font) {
            Some((name, size)) => {
                let family = name.split('-').next().unwrap_or(&name).to_string();
                out.set_font(&family, Some(size));
            }
            None => undecoded.push("Font".to_string()),
        }
    }
    if !undecoded.is_empty() {
        out.skip(
            format!("{} of the profile ({})", crate::figures::counted_en(undecoded.len(), "colour or font", "colours or fonts"), undecoded.iter().take(4).cloned().collect::<Vec<_>>().join(", ")),
            "they are archived by macOS in a form that plutil could not turn into text here",
        );
    }
    if let Some(on) = profile.get("useOptionAsMetaKey").and_then(Plist::flag) {
        out.option_as_meta = Some(on);
    }
    // The profiles that Terminal.app ships say it: `CursorType` is 0 for a block (Homebrew, Grass) and 1 for an underline (Red Sands), 2 is the vertical
    // bar of Settings, Text, Cursor; `CursorBlink` is a flag that only Homebrew has (b330). A number that is none of the three stays as it stands.
    match profile.get("CursorType").and_then(Plist::whole) {
        Some(0) => out.cursor_shape = Some(CursorShapeSetting::Block),
        Some(1) => out.cursor_shape = Some(CursorShapeSetting::Underline),
        Some(2) => out.cursor_shape = Some(CursorShapeSetting::Bar),
        Some(other) => out.cursor_style = Some(format!("CursorType {other}")),
        None => {}
    }
    if let Some(blinks) = profile.get("CursorBlink").and_then(Plist::flag) {
        out.set_blinks(blinks, "on");
    }
    if profile.get("shouldLimitScrollback").and_then(Plist::flag) == Some(false) {
        out.set_scrollback(usize::MAX);
    } else if let Some(lines) = profile.get("ScrollbackLines").and_then(Plist::whole) {
        out.set_scrollback(lines.max(0) as usize);
    }
    if let Some(command) = profile.get("CommandString").and_then(Plist::text).filter(|command| !command.is_empty()) {
        out.shell = Some(command.to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod entity_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn color_xml(red: &str, green: &str, blue: &str, space: &str) -> String {
        format!(
            "<dict><key>Red Component</key><real>{red}</real><key>Green Component</key><real>{green}</real><key>Blue Component</key><real>{blue}</real><key>Alpha Component</key><real>1</real><key>Color Space</key><string>{space}</string></dict>"
        )
    }

    fn iterm_file() -> String {
        let mut ansi = String::new();
        for at in 0..16 {
            let level = f64::from(at) / 15.0;
            ansi.push_str(&format!("<key>Ansi {at} Color</key>{}", color_xml(&level.to_string(), "0.5", "0.25", "Calibrated")));
        }
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CopySelection</key><false/>
  <key>Default Bookmark Guid</key><string>GUID-2</string>
  <key>New Bookmarks</key>
  <array>
    <dict><key>Guid</key><string>GUID-1</string><key>Name</key><string>Other</string><key>Scrollback Lines</key><integer>1</integer></dict>
    <dict>
      <key>Guid</key><string>GUID-2</string>
      <key>Name</key><string>Solarized &amp; Co</string>
      <key>Normal Font</key><string>JetBrainsMono-Regular 14</string>
      <key>Foreground Color</key>{fg}
      <key>Background Color</key>{bg}
      {ansi}
      <key>Scrollback Lines</key><integer>25000</integer>
      <key>Option Key Sends</key><integer>2</integer>
      <key>Cursor Type</key><integer>1</integer>
      <key>Transparency</key><real>0.25</real>
      <key>Custom Command</key><string>Yes</string>
      <key>Command</key><string>/bin/fish</string>
      <key>Keyboard Map</key><dict><key>0x61-0x100000</key><dict/><key>0x62-0x100000</key><dict/></dict>
      <key>Triggers</key><array><dict/></array>
      <key>Badge Text</key><string>x</string>
    </dict>
  </array>
</dict>
</plist>"#,
            fg = color_xml("0.9", "0.9", "0.9", "sRGB"),
            bg = color_xml("0.1", "0.1", "0.1", "sRGB"),
        )
    }

    #[test]
    fn the_default_profile_of_a_typical_iterm_file_comes() {
        let imported = parse_iterm(&iterm_file()).unwrap();
        assert_eq!(imported.font_family.as_deref(), Some("JetBrainsMono"));
        assert_eq!(imported.font_size, Some(14.0));
        assert_eq!(imported.scrollback, Some(25_000), "the profile of the default guid, and not the first");
        assert_eq!(imported.option_as_meta, Some(true));
        assert_eq!(imported.copy_on_select, Some(false));
        assert_eq!(imported.palette_name.as_deref(), Some("Solarized & Co"));
        let palette = imported.colours.as_ref().unwrap();
        assert_eq!(palette.fg, [230, 230, 230]);
        assert_eq!(palette.bg, [26, 26, 26]);
        assert_eq!(palette.ansi[0], [0, 128, 64]);
        assert_eq!(palette.ansi[15], [255, 128, 64]);
        assert!(imported.notes.iter().any(|note| note.contains("colour space (sRGB, Calibrated)") || note.contains("colour space (Calibrated")), "{:?}", imported.notes);
        assert!(imported.notes.iter().any(|note| note.contains("PostScript")), "{:?}", imported.notes);
        assert_eq!(imported.opacity, Some(0.75));
        assert_eq!(imported.shell.as_deref(), Some("/bin/fish"));
        assert!(imported.keybinds_note[0].starts_with("2 key mappings"));
        // Mended to the new fact: one trigger is `1 trigger`, and no longer `1 triggers`.
        assert!(imported.skipped.iter().any(|skipped| skipped.what == "1 trigger"));
    }

    #[test]
    fn the_first_profile_is_read_when_no_default_is_named() {
        let xml = "<plist><dict><key>New Bookmarks</key><array><dict><key>Name</key><string>A</string><key>Scrollback Lines</key><integer>7</integer></dict></array></dict></plist>";
        let imported = parse_iterm(xml).unwrap();
        assert_eq!(imported.scrollback, Some(7));
        let none = parse_iterm("<plist><dict><key>New Bookmarks</key><array/></dict></plist>").unwrap();
        assert!(none.is_empty() && !none.skipped.is_empty());
        assert!(parse_iterm("<plist><dict><key>Something</key><string>x</string></dict></plist>").is_err());
        assert!(parse_iterm("not a plist at all").is_err());
        assert!(parse_iterm("").is_err());
    }

    #[test]
    fn an_itermcolors_file_is_colours_alone() {
        let mut body = String::new();
        for at in 0..16 {
            body.push_str(&format!("<key>Ansi {at} Color</key>{}", color_xml("0.2", "0.4", "0.6", "sRGB")));
        }
        let xml = format!("<plist version=\"1.0\"><dict>{body}<key>Background Color</key>{}<key>Foreground Color</key>{}</dict></plist>", color_xml("0", "0", "0", "sRGB"), color_xml("1", "1", "1", "sRGB"));
        let imported = parse_iterm(&xml).unwrap();
        assert!(imported.palette_name.is_none());
        assert!(imported.font_family.is_none() && imported.scrollback.is_none());
        let palette = imported.colours.unwrap();
        assert_eq!(palette.ansi[3], [51, 102, 153]);
        assert_eq!(palette.fg, [255, 255, 255]);
    }

    #[test]
    fn a_hostile_plist_is_not_a_crash_or_a_hang() {
        let deep = format!("<plist>{}{}</plist>", "<dict><key>a</key>".repeat(5000), "</dict>".repeat(5000));
        assert!(parse_iterm(&deep).is_err());
        let arrays = format!("<plist>{}{}</plist>", "<array>".repeat(100_000), "</array>".repeat(100_000));
        assert!(parse_plist(&arrays).is_err());
        let _ = parse_plist(&"<".repeat(100_000));
        let _ = parse_plist("<plist><dict><key>a</key><string>unclosed");
        let _ = parse_plist("<plist><dict><key>a</key><integer>99999999999999999999</integer><key>b</key><real>nan</real></dict></plist>");
        let _ = parse_plist("\u{0}\u{1}\u{2}<\u{3}>&#xFFFFFFFF;&#99999999999;");
        let _ = parse_plist(&format!("<plist><dict>{}</dict></plist>", "<key>k</key><true/>".repeat(200_000)));
        // Components outside 0 to 1 and not numbers stay inside a colour.
        let xml = format!("<plist><dict><key>Foreground Color</key>{}<key>Background Color</key>{}</dict></plist>", color_xml("5", "-3", "nan", "x"), color_xml("a", "b", "c", "y"));
        let imported = parse_iterm(&xml).unwrap();
        assert!(imported.colours.is_some());
        // A scrollback that is huge, or negative, is held to what Cursio keeps.
        let xml = "<plist><dict><key>New Bookmarks</key><array><dict><key>Scrollback Lines</key><integer>-5</integer></dict></array></dict></plist>";
        assert_eq!(parse_iterm(xml).unwrap().scrollback, Some(0));
        let xml = "<plist><dict><key>New Bookmarks</key><array><dict><key>Unlimited Scrollback</key><true/></dict></array></dict></plist>";
        assert_eq!(parse_iterm(xml).unwrap().scrollback, Some(100_000));
    }

    #[test]
    fn entities_and_cdata_and_comments_are_read() {
        assert_eq!(unescape("a &amp; b &lt;c&gt; &#65;&#x42; &bogus; &"), "a & b <c> AB &bogus; &");
        let plist = parse_plist("<?xml version=\"1.0\"?><!-- a comment --><plist><dict><key>k</key><string><![CDATA[<raw & text>]]></string></dict></plist>").unwrap();
        assert_eq!(plist.get("k").and_then(Plist::text), Some("<raw & text>"));
        assert_eq!(base64("SGVsbG8="), b"Hello");
        assert_eq!(base64("SGVs\nbG8"), b"Hello");
        assert!(base64("!!!").is_empty());
    }

    /// The keyed archive of a colour, as XML: what `plutil` makes of the data of Terminal.app's profile.
    fn archive_of_colour(rgb: &str) -> String {
        let data = crate::mcp::base64(format!("{rgb}\0").as_bytes());
        format!("<plist><dict><key>$objects</key><array><string>$null</string><dict><key>NSRGB</key><data>{data}</data><key>NSColorSpace</key><integer>1</integer></dict></array></dict></plist>")
    }

    fn archive_of_font(name: &str, size: &str) -> String {
        format!("<plist><dict><key>$objects</key><array><string>$null</string><dict><key>NSName</key><dict><key>CF$UID</key><integer>2</integer></dict><key>NSSize</key><real>{size}</real></dict><string>{name}</string></array></dict></plist>")
    }

    /// In a test the data of a profile is already XML, which `plutil` also takes.
    fn as_text(bytes: &[u8]) -> Option<String> {
        String::from_utf8(bytes.to_vec()).ok()
    }

    fn data_of(xml: &str) -> String {
        format!("<data>{}</data>", crate::mcp::base64(xml.as_bytes()))
    }

    #[test]
    fn the_default_profile_of_terminal_app_comes_with_its_archives_read() {
        let xml = format!(
            "<plist><dict><key>Default Window Settings</key><string>Pro</string><key>Window Settings</key><dict>\
             <key>Basic</key><dict><key>ScrollbackLines</key><integer>1</integer></dict>\
             <key>Pro</key><dict><key>Font</key>{font}<key>TextColor</key>{text}<key>BackgroundColor</key>{back}\
             <key>ANSIRedColor</key>{red}<key>ANSIBrightWhiteColor</key>{white}<key>useOptionAsMetaKey</key><true/>\
             <key>ScrollbackLines</key><integer>8000</integer><key>shouldLimitScrollback</key><integer>1</integer></dict>\
             </dict></dict></plist>",
            font = data_of(&archive_of_font("Menlo-Regular", "12.0")),
            text = data_of(&archive_of_colour("0.9 0.9 0.9")),
            back = data_of(&archive_of_colour("0 0 0")),
            red = data_of(&archive_of_colour("1 0 0")),
            white = data_of(&archive_of_colour("1 1 1")),
        );
        let imported = parse_terminal(&xml, &as_text).unwrap();
        assert_eq!(imported.font_family.as_deref(), Some("Menlo"));
        assert_eq!(imported.font_size, Some(12.0));
        assert_eq!(imported.scrollback, Some(8000), "the profile that is the default, and not the first");
        assert_eq!(imported.option_as_meta, Some(true));
        assert_eq!(imported.palette_name.as_deref(), Some("Pro"));
        let palette = imported.colours.unwrap();
        assert_eq!(palette.fg, [230, 230, 230]);
        assert_eq!(palette.bg, [0, 0, 0]);
        assert_eq!(palette.ansi[1], [255, 0, 0]);
        assert_eq!(palette.ansi[15], [255, 255, 255]);
    }

    #[test]
    fn archives_that_cannot_be_decoded_are_skipped_with_the_reason() {
        let xml = format!(
            "<plist><dict><key>Window Settings</key><dict><key>Basic</key><dict><key>Font</key>{}<key>TextColor</key>{}<key>ScrollbackLines</key><integer>500</integer></dict></dict></dict></plist>",
            data_of("bplist00 binary rubbish"),
            data_of("more rubbish")
        );
        let imported = parse_terminal(&xml, &|_| None).unwrap();
        assert!(imported.font_family.is_none() && imported.colours.is_none());
        assert_eq!(imported.scrollback, Some(500));
        assert_eq!(imported.skipped.len(), 1);
        assert!(imported.skipped[0].what.starts_with("2 colours or fonts") && imported.skipped[0].why.contains("plutil"), "{:?}", imported.skipped);
        // A decode that says something that is not an archive.
        let imported = parse_terminal(&xml, &|_| Some("<plist><dict/></plist>".into())).unwrap();
        assert!(imported.colours.is_none());
        assert!(parse_terminal("<plist><dict/></plist>", &|_| None).is_err());
        assert!(parse_terminal("", &|_| None).is_err());
    }

    #[test]
    fn plutil_reads_a_binary_plist_where_the_system_has_it() {
        if !cfg!(target_os = "macos") || !Path::new("/usr/bin/plutil").exists() {
            eprintln!("SKIPPED: no plutil here");
            return;
        }
        // A binary list made by plutil from a hand-made XML one, read back by read_xml.
        let dir = super::super::tests::folder("plutil");
        let xml = dir.join("a.plist");
        std::fs::write(&xml, iterm_file()).unwrap();
        let binary = dir.join("b.plist");
        let made = std::process::Command::new("/usr/bin/plutil").args(["-convert", "binary1", "-o"]).arg(&binary).arg(&xml).status();
        if !made.is_ok_and(|status| status.success()) {
            eprintln!("SKIPPED: plutil would not make a binary list");
            return;
        }
        assert!(std::fs::read(&binary).unwrap().starts_with(b"bplist"));
        let imported = parse_iterm(&read_xml(&binary).unwrap()).unwrap();
        assert_eq!(imported.scrollback, Some(25_000));
        // What is not a property list is refused, and a text that is not one is told by plutil's silence.
        let rubbish = dir.join("c.plist");
        std::fs::write(&rubbish, b"bplist00 not really").unwrap();
        assert!(read_xml(&rubbish).is_err());
        std::fs::write(&rubbish, b"just words").unwrap();
        assert!(read_xml(&rubbish).unwrap_err().contains("not a property list"));
    }
}
