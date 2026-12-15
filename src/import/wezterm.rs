//! WezTerm: `~/.wezterm.lua` is a program, and it is not run. It is read as text, for the assignments that are written out
//! (`config.font_size = 13.0`, `config.font = wezterm.font("Name")`, `config.colors = { ... }`) and only where they are at the
//! top of the file: what is computed, or set inside an `if` or a function (which depends on the computer it runs on), is
//! left, and listed with the reason.

use super::keys::{self, Gather, KeyPlan, KeyRead, Rule, Stroke};
use super::{Colours, Imported, Source, colour};
use crate::config::{CursorBlink, CursorShapeSetting, OptionKey};

/// The most tokens read, and the deepest a table goes.
const MOST_TOKENS: usize = 200_000;
const MOST_DEPTH: usize = 24;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    Num(f64),
    Punct(char),
}

/// A Lua text as tokens. Comments are left out; a string that does not end ends with its line.
fn lex(text: &str) -> Vec<Tok> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    // `[==[` at `from`: how many `=` it has, and where its text begins.
    let long_open = |from: usize| -> Option<(usize, usize)> {
        if chars.get(from) != Some(&'[') {
            return None;
        }
        let mut level = 0;
        while chars.get(from + 1 + level) == Some(&'=') {
            level += 1;
        }
        (chars.get(from + 1 + level) == Some(&'[')).then_some((level, from + 2 + level))
    };
    let long_end = |from: usize, level: usize| -> usize {
        let mut cursor = from;
        while cursor < chars.len() {
            if chars[cursor] == ']' && (1..=level).all(|offset| chars.get(cursor + offset) == Some(&'=')) && chars.get(cursor + level + 1) == Some(&']') {
                return cursor;
            }
            cursor += 1;
        }
        chars.len()
    };
    while at < chars.len() && tokens.len() < MOST_TOKENS {
        let ch = chars[at];
        if ch.is_whitespace() {
            at += 1;
        } else if ch == '-' && chars.get(at + 1) == Some(&'-') {
            match long_open(at + 2) {
                Some((level, begins)) => at = long_end(begins, level) + level + 2,
                None => {
                    while at < chars.len() && chars[at] != '\n' {
                        at += 1;
                    }
                }
            }
        } else if ch == '"' || ch == '\'' {
            let mut text = String::new();
            at += 1;
            while at < chars.len() && chars[at] != ch && chars[at] != '\n' {
                if chars[at] == '\\' && at + 1 < chars.len() {
                    at += 1;
                    text.push(match chars[at] {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                } else {
                    text.push(chars[at]);
                }
                at += 1;
            }
            at += 1;
            tokens.push(Tok::Str(text));
        } else if let Some((level, begins)) = long_open(at) {
            let end = long_end(begins, level);
            tokens.push(Tok::Str(chars[begins..end.min(chars.len())].iter().collect()));
            at = end + level + 2;
        } else if ch.is_ascii_digit() || (ch == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit)) {
            let begins = at;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '.') {
                at += 1;
            }
            let word: String = chars[begins..at].iter().collect();
            let number = match word.strip_prefix("0x").or_else(|| word.strip_prefix("0X")) {
                Some(hex) => i64::from_str_radix(hex, 16).map_or(f64::NAN, |whole| whole as f64),
                None => word.parse().unwrap_or(f64::NAN),
            };
            tokens.push(Tok::Num(number));
        } else if ch.is_alphabetic() || ch == '_' {
            let begins = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            tokens.push(Tok::Name(chars[begins..at].iter().collect()));
        } else {
            tokens.push(Tok::Punct(ch));
            at += 1;
        }
    }
    tokens
}

/// What a value in the file comes to, as far as it is written out.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Str(String),
    Num(f64),
    Bool(bool),
    /// `{ a = 1, "b", ["c"] = 2 }`: the entries, each with its key if it has one.
    Table(Vec<(Option<String>, Value)>),
    /// `wezterm.font("X")`, `wezterm.font { ... }`: the name and its arguments.
    Call(String, Vec<Value>),
    /// Anything else: a variable, a sum, a function, a call that is not known.
    Computed,
}

struct Reader<'a> {
    tokens: &'a [Tok],
    at: usize,
    /// A name of a path that is no call (`act.ToggleFullScreen`) is kept as a call with no arguments: the reading of keys wants it, the reading of
    /// the look does not.
    keep_paths: bool,
}

fn opens_block(word: &str) -> bool {
    matches!(word, "function" | "if" | "do" | "repeat")
}

fn closes_block(word: &str) -> bool {
    matches!(word, "end" | "until")
}

impl Reader<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }

    fn is(&self, punct: char) -> bool {
        self.peek() == Some(&Tok::Punct(punct))
    }

    /// Past the end of the block that was opened just before.
    fn skip_block(&mut self) {
        let mut depth = 1usize;
        while let Some(token) = self.peek() {
            if let Tok::Name(word) = token {
                if opens_block(word) {
                    depth += 1;
                } else if closes_block(word) {
                    depth -= 1;
                }
            }
            self.at += 1;
            if depth == 0 {
                break;
            }
        }
    }

    /// Past brackets that were opened just before, whatever is inside.
    fn skip_brackets(&mut self, open: char, close: char) {
        let mut depth = 1usize;
        while let Some(token) = self.peek() {
            if token == &Tok::Punct(open) {
                depth += 1;
            } else if token == &Tok::Punct(close) {
                depth -= 1;
            }
            self.at += 1;
            if depth == 0 {
                break;
            }
        }
    }

    fn value(&mut self, depth: usize) -> Value {
        let first = self.primary(depth);
        let mut computed = false;
        // `a .. b`, `a + b`, `a or b`: a value that is made, not written.
        while match self.peek() {
            Some(Tok::Punct(ch)) => "+-*/%^#<>~=.:&|".contains(*ch),
            Some(Tok::Name(word)) => word == "and" || word == "or",
            _ => false,
        } {
            computed = true;
            self.at += 1;
            let before = self.at;
            let _ = self.primary(depth);
            if self.at == before {
                self.at += 1;
            }
        }
        if computed { Value::Computed } else { first }
    }

    fn primary(&mut self, depth: usize) -> Value {
        let Some(token) = self.peek().cloned() else { return Value::Computed };
        match token {
            Tok::Str(text) => {
                self.at += 1;
                Value::Str(text)
            }
            Tok::Num(number) => {
                self.at += 1;
                Value::Num(number)
            }
            Tok::Punct('-') if matches!(self.tokens.get(self.at + 1), Some(Tok::Num(_))) => {
                self.at += 1;
                match self.primary(depth) {
                    Value::Num(number) => Value::Num(-number),
                    other => other,
                }
            }
            Tok::Punct('{') => self.table(depth),
            Tok::Punct('(') => {
                self.at += 1;
                self.skip_brackets('(', ')');
                Value::Computed
            }
            Tok::Name(word) if word == "true" || word == "false" => {
                self.at += 1;
                Value::Bool(word == "true")
            }
            Tok::Name(word) if word == "function" => {
                self.at += 1;
                self.skip_block();
                Value::Computed
            }
            Tok::Name(word) if word == "nil" => {
                self.at += 1;
                Value::Computed
            }
            Tok::Name(word) if opens_block(&word) || closes_block(&word) || word == "return" || word == "local" => Value::Computed,
            Tok::Name(name) => {
                let mut path = name;
                self.at += 1;
                while self.is('.') && matches!(self.tokens.get(self.at + 1), Some(Tok::Name(_))) {
                    if let Some(Tok::Name(next)) = self.tokens.get(self.at + 1) {
                        path.push('.');
                        path.push_str(next);
                    }
                    self.at += 2;
                }
                if self.is('(') {
                    self.at += 1;
                    // A call in a call in a call: the file can go on as long as its tokens last, and each is a level of the stack. It is held to the depth that a
                    // table is, and what is inside past it is left as computed (the brackets are skipped without going down).
                    if depth >= MOST_DEPTH {
                        self.skip_brackets('(', ')');
                        return Value::Computed;
                    }
                    let mut args = Vec::new();
                    while self.peek().is_some() && !self.is(')') {
                        let before = self.at;
                        args.push(self.value(depth + 1));
                        if self.is(',') {
                            self.at += 1;
                        }
                        if self.at == before {
                            self.at += 1;
                        }
                    }
                    self.at += 1;
                    Value::Call(path, args)
                } else if self.is('{') {
                    let table = self.table(depth);
                    Value::Call(path, vec![table])
                } else if let Some(Tok::Str(text)) = self.peek().cloned() {
                    self.at += 1;
                    Value::Call(path, vec![Value::Str(text)])
                } else if self.keep_paths {
                    Value::Call(path, Vec::new())
                } else {
                    Value::Computed
                }
            }
            Tok::Punct(_) => {
                self.at += 1;
                Value::Computed
            }
        }
    }

    fn table(&mut self, depth: usize) -> Value {
        // The `{`.
        self.at += 1;
        if depth >= MOST_DEPTH {
            self.skip_brackets('{', '}');
            return Value::Computed;
        }
        let mut entries = Vec::new();
        while let Some(token) = self.peek().cloned() {
            let before = self.at;
            match token {
                Tok::Punct('}') => {
                    self.at += 1;
                    break;
                }
                Tok::Punct(',' | ';') => self.at += 1,
                Tok::Name(name) if self.tokens.get(self.at + 1) == Some(&Tok::Punct('=')) && self.tokens.get(self.at + 2) != Some(&Tok::Punct('=')) => {
                    self.at += 2;
                    entries.push((Some(name), self.value(depth + 1)));
                }
                Tok::Punct('[') => {
                    self.at += 1;
                    let key = match (self.tokens.get(self.at), self.tokens.get(self.at + 1)) {
                        (Some(Tok::Str(key)), Some(Tok::Punct(']'))) => {
                            self.at += 2;
                            Some(key.clone())
                        }
                        _ => {
                            self.skip_brackets('[', ']');
                            None
                        }
                    };
                    if self.is('=') {
                        self.at += 1;
                        entries.push((key, self.value(depth + 1)));
                    }
                }
                _ => entries.push((None, self.value(depth + 1))),
            }
            if self.at == before {
                self.at += 1;
            }
        }
        Value::Table(entries)
    }
}

/// An assignment found in the file: the key under `config` (`font_size`, `colors.foreground`), what it is set to, and
/// whether it stands inside a block (an `if`, a loop, a function).
struct Assignment {
    key: String,
    value: Value,
    inside: bool,
}

fn scan(tokens: &[Tok]) -> Vec<Assignment> {
    scan_with(tokens, false)
}

/// `scan`, and with `for_keys` also what the reading of keys wants: bare action names kept, and `table.insert(config.keys, { ... })` as the
/// assignment `keys+`.
fn scan_with(tokens: &[Tok], for_keys: bool) -> Vec<Assignment> {
    let mut reader = Reader { tokens, at: 0, keep_paths: for_keys };
    let mut found = Vec::new();
    let mut block = 0usize;
    while let Some(token) = reader.peek().cloned() {
        match &token {
            Tok::Name(word) if opens_block(word) => {
                block += 1;
                reader.at += 1;
            }
            Tok::Name(word) if closes_block(word) => {
                block = block.saturating_sub(1);
                reader.at += 1;
            }
            // `return { font_size = 13 }`: the table is the config.
            Tok::Name(word) if word == "return" && reader.tokens.get(reader.at + 1) == Some(&Tok::Punct('{')) => {
                reader.at += 1;
                if let Value::Table(entries) = reader.table(0) {
                    for (key, value) in entries {
                        if let Some(key) = key {
                            found.push(Assignment { key, value, inside: block > 0 });
                        }
                    }
                }
            }
            // `table.insert(config.keys, { ... })`: one more key, after the ones before it.
            Tok::Name(word)
                if for_keys
                    && word == "table"
                    && matches!(
                        reader.tokens.get(reader.at + 1..reader.at + 8),
                        Some([Tok::Punct('.'), Tok::Name(insert), Tok::Punct('('), Tok::Name(config), Tok::Punct('.'), Tok::Name(keys), Tok::Punct(',')])
                            if insert == "insert" && config == "config" && keys == "keys"
                    ) =>
            {
                reader.at += 8;
                let value = reader.value(0);
                found.push(Assignment { key: "keys+".to_string(), value, inside: block > 0 });
            }
            Tok::Name(word) if word == "config" => {
                // config . name [ . name ] =
                let mut key = String::new();
                let mut cursor = reader.at + 1;
                while let (Some(Tok::Punct('.')), Some(Tok::Name(part))) = (reader.tokens.get(cursor), reader.tokens.get(cursor + 1)) {
                    if !key.is_empty() {
                        key.push('.');
                    }
                    key.push_str(part);
                    cursor += 2;
                }
                if !key.is_empty() && reader.tokens.get(cursor) == Some(&Tok::Punct('=')) && reader.tokens.get(cursor + 1) != Some(&Tok::Punct('=')) {
                    reader.at = cursor + 1;
                    let value = reader.value(0);
                    found.push(Assignment { key, value, inside: block > 0 });
                } else {
                    reader.at += 1;
                }
            }
            _ => reader.at += 1,
        }
    }
    found
}

fn text_of(value: &Value) -> Option<&str> {
    match value {
        Value::Str(text) => Some(text),
        _ => None,
    }
}

fn entry<'a>(entries: &'a [(Option<String>, Value)], key: &str) -> Option<&'a Value> {
    entries.iter().find(|(name, _)| name.as_deref() == Some(key)).map(|(_, value)| value)
}

/// The family that a `wezterm.font(...)`, `wezterm.font { family = ... }` or `wezterm.font_with_fallback { ... }` names first.
fn family_of(value: &Value) -> Option<String> {
    let Value::Call(name, args) = value else { return None };
    if name != "wezterm.font" && name != "wezterm.font_with_fallback" {
        return None;
    }
    let first = args.first()?;
    let named = |value: &Value| -> Option<String> {
        match value {
            Value::Str(family) => Some(family.clone()),
            Value::Table(entries) => entry(entries, "family").and_then(text_of).map(str::to_string),
            _ => None,
        }
    };
    match first {
        Value::Table(entries) if name == "wezterm.font_with_fallback" => entries.first().and_then(|(_, value)| named(value)),
        other => named(other),
    }
}

/// What `default_cursor_style` and `cursor_blink_rate` say of the cursor (b330). The style is one of WezTerm's six words, `Steady` or `Blinking` and then
/// `Block`, `Underline` or `Bar`; a program may change it (vim does), so a steady one is Cursio's `auto` with nothing asked, and a blinking one has no twin
/// (`Imported::set_blinks`). A rate of 0 turns the blink off whatever a program asks, which is Cursio's `off`; any other rate is the time between blinks
/// that Cursio's `cursor_blink_interval` is too, brought in where it is 100 to 2000 and said as skipped where it is not. A word that is none of the six stays as a cursor style that is skipped, with its reason.
fn set_cursor(out: &mut Imported, style: Option<&str>, rate: Option<f64>) {
    let mut blinking = None;
    if let Some(word) = style {
        let (blinks, shape) = match (word.strip_prefix("Steady"), word.strip_prefix("Blinking")) {
            (Some(shape), _) => (false, shape),
            (_, Some(shape)) => (true, shape),
            _ => (false, ""),
        };
        match shape {
            "Block" => out.cursor_shape = Some(CursorShapeSetting::Block),
            "Underline" => out.cursor_shape = Some(CursorShapeSetting::Underline),
            "Bar" => out.cursor_shape = Some(CursorShapeSetting::Bar),
            _ => out.cursor_style = Some(word.to_string()).filter(|word| !word.is_empty()),
        }
        if out.cursor_shape.is_some() {
            blinking = Some((blinks, word));
        }
    }
    match rate {
        Some(0.0) => out.cursor_blink = Some(CursorBlink::Off),
        other => {
            if let Some((blinks, word)) = blinking {
                out.set_blinks(blinks, word);
            }
            if let Some(rate) = other.filter(|rate| (*rate - 800.0).abs() > f64::EPSILON) {
                out.set_blink_interval("blink rate", rate);
            }
        }
    }
}

/// The colours of a table in WezTerm's own words: `foreground`, `background`, `cursor_bg`, `selection_bg`, `ansi`, `brights`.
fn colours_of(entries: &[(Option<String>, Value)], colours: &mut Colours) {
    let shade = |key: &str| entry(entries, key).and_then(text_of).and_then(colour);
    colours.fg = shade("foreground").or(colours.fg);
    colours.bg = shade("background").or(colours.bg);
    colours.cursor = shade("cursor_bg").or(colours.cursor);
    colours.selection_bg = shade("selection_bg").or(colours.selection_bg);
    colours.selection_fg = shade("selection_fg").or(colours.selection_fg);
    for (first, key) in [(0, "ansi"), (8, "brights")] {
        if let Some(Value::Table(eight)) = entry(entries, key) {
            for (at, (_, value)) in eight.iter().take(8).enumerate() {
                if let Some(shade) = text_of(value).and_then(colour) {
                    colours.ansi[first + at] = Some(shade);
                }
            }
        }
    }
}

/// What `window_padding` says: a table of `left`, `right`, `top` and `bottom`. Cursio has the room at the sides and the room under the last row, as Ghostty's two paddings are, so each axis is read as
/// Ghostty's is (`ghostty::padding`): its two sides are one number, or the axis is skipped with its reason. A side that the table leaves out is nothing, as it is for WezTerm, and an axis of which
/// the table names no side says nothing.
fn window_padding(out: &mut Imported, entries: &[(Option<String>, Value)]) {
    let pair = |first: &str, second: &str| {
        if entry(entries, first).is_none() && entry(entries, second).is_none() {
            return None;
        }
        let said = |side: &str| match entry(entries, side) {
            None => "0".to_string(),
            Some(Value::Num(number)) => number.to_string(),
            Some(Value::Str(text)) => text.clone(),
            Some(_) => String::new(),
        };
        Some(format!("{},{}", said(first), said(second)))
    };
    if let Some(sides) = pair("left", "right") {
        out.padding_x = super::ghostty::padding(out, "window_padding at the sides", &sides).or(out.padding_x);
    }
    if let Some(sides) = pair("top", "bottom") {
        out.padding_y = super::ghostty::padding(out, "window_padding above and below", &sides).or(out.padding_y);
    }
}

/// The settings `parse` has a place for.
const READ: &[&str] = &[
    "font",
    "font_size",
    "window_padding",
    "color_scheme",
    "color_schemes",
    "colors",
    "scrollback_lines",
    "window_background_opacity",
    "default_prog",
    "default_cursor_style",
    "cursor_blink_rate",
    "default_cwd",
    "send_composed_key_when_left_alt_is_pressed",
    "send_composed_key_when_right_alt_is_pressed",
];

pub fn parse(text: &str) -> Imported {
    let mut out = Imported::new(Source::WezTerm);
    let tokens = lex(text);
    if tokens.len() >= MOST_TOKENS {
        out.skip("the rest of the file", "it is longer than what is read");
    }
    let mut family = None;
    let mut size = None;
    let mut scheme_wanted: Option<String> = None;
    let mut schemes: Vec<(String, Colours)> = Vec::new();
    let mut own = Colours::default();
    let mut others: Vec<String> = Vec::new();
    let mut computed: Vec<String> = Vec::new();
    let mut cursor_style: Option<String> = None;
    let mut blink_rate: Option<f64> = None;
    let (mut left_composes, mut right_composes): (Option<bool>, Option<bool>) = (None, None);
    for assignment in scan(&tokens) {
        let Assignment { key, value, inside } = assignment;
        if inside {
            computed.push(format!("config.{key} (set inside an `if`, a loop or a function: it depends on the computer, and nothing is run)"));
            continue;
        }
        if value == Value::Computed {
            computed.push(format!("config.{key} (computed in Lua, which Cursio does not run)"));
            continue;
        }
        match (key.as_str(), &value) {
            ("font", value) => match family_of(value) {
                Some(name) => family = Some(name),
                None => computed.push("config.font (not a plain wezterm.font(\"Name\"))".to_string()),
            },
            ("font_size", Value::Num(number)) if number.is_finite() => size = Some(*number as f32),
            ("color_scheme", Value::Str(name)) => scheme_wanted = Some(name.clone()),
            ("color_schemes", Value::Table(entries)) => {
                for (name, value) in entries {
                    if let (Some(name), Value::Table(fields)) = (name, value) {
                        let mut colours = Colours::default();
                        colours_of(fields, &mut colours);
                        schemes.push((name.clone(), colours));
                    }
                }
            }
            ("colors", Value::Table(entries)) => colours_of(entries, &mut own),
            (field, Value::Str(text)) if field.starts_with("colors.") => {
                let one = [(field.trim_start_matches("colors."), Value::Str(text.clone()))];
                let entries: Vec<(Option<String>, Value)> = one.into_iter().map(|(key, value)| (Some(key.to_string()), value)).collect();
                colours_of(&entries, &mut own);
            }
            ("scrollback_lines", Value::Num(number)) if number.is_finite() && *number >= 0.0 => out.set_scrollback(*number as usize),
            ("window_background_opacity", Value::Num(number)) if number.is_finite() => out.opacity = Some(*number as f32),
            ("window_padding", Value::Table(entries)) => window_padding(&mut out, entries),
            ("default_prog", Value::Table(entries)) => out.shell = entries.first().and_then(|(_, value)| text_of(value)).map(str::to_string),
            ("default_cwd", Value::Str(dir)) => out.working_dir = Some(dir.clone()),
            ("default_cursor_style", Value::Str(word)) => cursor_style = Some(word.clone()),
            ("cursor_blink_rate", Value::Num(number)) if number.is_finite() && *number >= 0.0 => blink_rate = Some(*number),
            // On the Mac each Option key either composes (accents) or is a Meta key; the two together say which side is Alt.
            ("send_composed_key_when_left_alt_is_pressed", Value::Bool(composes)) => left_composes = Some(*composes),
            ("send_composed_key_when_right_alt_is_pressed", Value::Bool(composes)) => right_composes = Some(*composes),
            ("keys" | "key_tables" | "mouse_bindings", Value::Table(entries)) => {
                out.keybinds_note.push(format!("{} of config.{key}: Cursio's keys are in Settings, Shortcuts", crate::figures::counted_en(entries.len(), "entry", "entries")));
            }
            // A setting that Cursio reads, in a form that has to be run to know it (a call, a sum): left, and said so.
            (other, _) if READ.contains(&other) || other.starts_with("colors.") => {
                computed.push(format!("config.{other} (computed in Lua, which Cursio does not run)"));
            }
            (other, _) => {
                if !others.iter().any(|name| name == other) {
                    others.push(other.to_string());
                }
            }
        }
    }
    if let Some(name) = family {
        out.set_font(&name, size);
    } else if size.is_some() {
        out.set_font("", size);
    }
    // A scheme the file defines is the colours; one WezTerm has in itself is only a name. What `colors` says is over it.
    if let Some(name) = &scheme_wanted {
        match schemes.iter().find(|(known, _)| known == name) {
            Some((_, colours)) => {
                own.under(colours);
                out.palette_name = Some(name.clone());
            }
            None => out.skip(
                format!("color_scheme \"{name}\""),
                "it is one of WezTerm's own, whose colours are not in the file; pick a look that is close in Settings, Appearance",
            ),
        }
    }
    out.set_colours(own);
    if left_composes.is_some() || right_composes.is_some() {
        // What a key that the file does not name has: on a Mac the left Option key is a Meta key and the right one composes.
        out.set_option_key(match (left_composes.unwrap_or(false), right_composes.unwrap_or(true)) {
            (false, false) => OptionKey::Alt,
            (true, true) => OptionKey::Special,
            (false, true) => OptionKey::Left,
            (true, false) => OptionKey::Right,
        });
    }
    set_cursor(&mut out, cursor_style.as_deref(), blink_rate);
    for what in computed {
        out.skip(what, "left as it is");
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

/// WezTerm's actions (`act.Name`), with the words that tell a kind of one from another, and the command of Cursio's that does the same. A split is named
/// by the line it makes in WezTerm: `SplitHorizontal` puts a pane to the right and `SplitVertical` one below.
pub(crate) const KEY_RULES: &[Rule] = &[
    Rule { theirs: "SpawnTab CurrentPaneDomain", ours: "new-tab" },
    Rule { theirs: "SpawnTab DefaultDomain", ours: "new-tab" },
    Rule { theirs: "CloseCurrentTab", ours: "close-tab" },
    Rule { theirs: "CloseCurrentPane", ours: "close-pane" },
    Rule { theirs: "ActivateTabRelative 1", ours: "next-tab" },
    Rule { theirs: "ActivateTabRelative -1", ours: "previous-tab" },
    Rule { theirs: "MoveTabRelative -1", ours: "move-tab-left" },
    Rule { theirs: "MoveTabRelative 1", ours: "move-tab-right" },
    Rule { theirs: "SplitHorizontal", ours: "split-right" },
    Rule { theirs: "SplitVertical", ours: "split-down" },
    Rule { theirs: "SplitPane Right", ours: "split-right" },
    Rule { theirs: "SplitPane Down", ours: "split-down" },
    Rule { theirs: "ActivatePaneDirection Left", ours: "focus-pane-left" },
    Rule { theirs: "ActivatePaneDirection Right", ours: "focus-pane-right" },
    Rule { theirs: "ActivatePaneDirection Up", ours: "focus-pane-up" },
    Rule { theirs: "ActivatePaneDirection Down", ours: "focus-pane-down" },
    Rule { theirs: "ActivatePaneDirection Next", ours: "next-pane" },
    Rule { theirs: "ActivatePaneDirection Prev", ours: "previous-pane" },
    Rule { theirs: "AdjustPaneSize Left", ours: "resize-pane-left" },
    Rule { theirs: "AdjustPaneSize Right", ours: "resize-pane-right" },
    Rule { theirs: "AdjustPaneSize Up", ours: "resize-pane-up" },
    Rule { theirs: "AdjustPaneSize Down", ours: "resize-pane-down" },
    Rule { theirs: "TogglePaneZoomState", ours: "zoom-pane" },
    Rule { theirs: "IncreaseFontSize", ours: "bigger-text" },
    Rule { theirs: "DecreaseFontSize", ours: "smaller-text" },
    Rule { theirs: "ResetFontSize", ours: "actual-text-size" },
    Rule { theirs: "CopyTo Clipboard", ours: "copy" },
    Rule { theirs: "CopyTo ClipboardAndPrimarySelection", ours: "copy" },
    Rule { theirs: "PasteFrom Clipboard", ours: "paste" },
    Rule { theirs: "Search", ours: "find" },
    Rule { theirs: "ScrollToPrompt -1", ours: "previous-prompt" },
    Rule { theirs: "ScrollToPrompt 1", ours: "next-prompt" },
    Rule { theirs: "QuitApplication", ours: "quit" },
    Rule { theirs: "HideApplication", ours: "hide" },
];

/// The words that an action's arguments say: strings, whole numbers, and the strings and numbers of a table (`{ 'Left', 5 }`, `{ direction = 'Right' }`).
fn words_of(args: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for value in args {
        match value {
            Value::Str(text) => out.push(text.clone()),
            Value::Num(number) if number.is_finite() && number.fract() == 0.0 => out.push(format!("{}", *number as i64)),
            Value::Table(entries) => out.extend(words_of(&entries.iter().map(|(_, value)| value.clone()).collect::<Vec<_>>())),
            _ => {}
        }
    }
    out
}

/// The action of an entry as a few words for the person: `SpawnTab CurrentPaneDomain`.
fn action_words(value: &Value) -> String {
    match value {
        Value::Call(path, args) => {
            let name = path.rsplit('.').next().unwrap_or(path);
            let words = words_of(args);
            if words.is_empty() { name.to_string() } else { format!("{name} {}", words.join(" ")) }
        }
        _ => "an action that is computed".to_string(),
    }
}

/// What an action comes to: a command of Cursio's, or why there is none. `None` is `DisableDefaultAssignment`, which takes the key away.
fn action_of(value: &Value) -> Option<Result<&'static str, String>> {
    let Value::Call(path, args) = value else { return Some(Err("The action is computed in the file, and Cursio does not run it".to_string())) };
    let name = path.rsplit('.').next().unwrap_or(path);
    let from_actions = path.starts_with("act.") || path.starts_with("wezterm.action.") || path.starts_with("action.");
    if !from_actions {
        return Some(Err("The action is computed in the file, and Cursio does not run it".to_string()));
    }
    let words = words_of(args);
    match name {
        "DisableDefaultAssignment" => return None,
        "Multiple" => return Some(Err("It runs more than one action, and a key of Cursio runs one".to_string())),
        "SendString" | "SendKey" => return Some(Err("It types text into the program, and Cursio's keys run commands of the window".to_string())),
        "SpawnCommandInNewTab" | "SpawnCommandInNewWindow" | "SpawnWindow" => return Some(Err("It starts a program or a window, and Cursio's keys run commands of the window".to_string())),
        "SpawnTab" if !words.iter().any(|word| word == "CurrentPaneDomain" || word == "DefaultDomain") => {
            return Some(Err("It opens the tab on another domain of WezTerm's, and Cursio has none".to_string()));
        }
        "ActivateTab" => {
            // WezTerm counts its tabs from 0.
            let number = words.first().and_then(|word| word.parse::<i64>().ok()).and_then(|zero| zero.checked_add(1));
            return Some(number.and_then(keys::tab_id).ok_or_else(|| "Cursio goes to a tab by its number from one to nine".to_string()));
        }
        _ => {}
    }
    Some(match keys::best(KEY_RULES, name, &words) {
        Some(rule) => Ok(rule.ours),
        None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "WezTerm", name = keys::shown(name))),
    })
}

/// A key of WezTerm's: its `mods` (`CTRL|SHIFT`, with `LEADER` among them for a key after the leader) and its `key`. Whether it follows the leader is the
/// second thing it returns.
fn stroke_of(key: &str, mods: &str) -> Result<(Stroke, bool), String> {
    let mut stroke = Stroke::default();
    let mut after_leader = false;
    for word in mods.split('|').map(str::trim).filter(|word| !word.is_empty() && !word.eq_ignore_ascii_case("none")) {
        if word.eq_ignore_ascii_case("leader") {
            after_leader = true;
        } else if word.eq_ignore_ascii_case("meta") {
            stroke.alt = true;
        } else {
            match keys::modifier(word) {
                Some(Ok(modifier)) => stroke.hold(modifier),
                Some(Err(why)) => return Err(why),
                None => return Err(format!("Cursio does not know the modifier {}", keys::shown(word))),
            }
        }
    }
    let name = key.strip_prefix("mapped:").unwrap_or(key);
    if name.len() == 1 && name.chars().all(|ch| ch.is_ascii_uppercase()) && !stroke.shift {
        return Err("WezTerm reads a capital letter with no Shift in a way that depends on the layout: write the small letter and Shift".to_string());
    }
    stroke.key = keys::key_word(name)?;
    Ok((stroke, after_leader))
}

/// One entry of `config.keys` (or of a key table): the keys that the entry names.
fn one_key(gather: &mut Gather, entry: &[(Option<String>, Value)], leader: &Option<Result<(String, String), String>>, table: Option<&str>, inside: bool) {
    let get = |name: &str| entry.iter().find(|(key, _)| key.as_deref() == Some(name)).map(|(_, value)| value);
    let key = match get("key") {
        Some(Value::Str(key)) => key.as_str(),
        _ => "",
    };
    let mods = match get("mods") {
        Some(Value::Str(mods)) => mods.as_str(),
        _ => "",
    };
    let action = get("action").cloned().unwrap_or(Value::Computed);
    let shown = if mods.is_empty() { key.to_string() } else { format!("{} + {key}", mods.replace('|', " + ")) };
    let does = action_words(&action);
    let id = format!("{}|{}|{}", table.unwrap_or(""), key, mods).to_ascii_lowercase();
    if key.is_empty() {
        gather.add(id, KeyPlan::left("a key that is computed", &does, "The key is computed in the file, and Cursio does not run it"));
        return;
    }
    if let Some(name) = table {
        gather.add(id, KeyPlan::left(&shown, &does, format!("A key of WezTerm's key table {}, and Cursio has no key tables", keys::shown(name))));
        return;
    }
    let outcome = action_of(&action);
    let parsed = stroke_of(key, mods);
    if outcome.is_none() {
        gather.unbind(&parsed.as_ref().map_or(id.clone(), |(stroke, after)| format!("{}{}", if *after { "leader " } else { "" }, stroke.id())));
        return;
    }
    let outcome = outcome.unwrap_or(Err(String::new()));
    if inside {
        gather.add(id, KeyPlan::left(&shown, &does, "It is set inside an if, a loop or a function, which depends on where WezTerm runs"));
        return;
    }
    match (parsed, outcome) {
        (Ok((stroke, false)), Ok(command)) => {
            let id = stroke.id();
            match stroke.chord() {
                Ok(word) => gather.add(id, KeyPlan::mapped(&shown, &does, command, word)),
                Err(why) => gather.add(id, KeyPlan::left(&shown, &does, why)),
            }
        }
        (Ok((stroke, true)), Ok(command)) => match leader {
            Some(Ok((word, text))) => {
                let id = format!("leader {}", stroke.id());
                gather.add_after(id, (word.clone(), text.clone()), KeyPlan::mapped(&shown, &does, command, stroke.chain()));
            }
            Some(Err(why)) => gather.add(id, KeyPlan::left(&shown, &does, why.clone())),
            None => gather.add(id, KeyPlan::left(&shown, &does, "It follows the leader key, and the file sets none")),
        },
        (Err(why), _) | (_, Err(why)) => gather.add(id, KeyPlan::left(&shown, &does, why)),
    }
}

/// The keys of a `.wezterm.lua`: what is written out in `config.keys`, `table.insert(config.keys, ...)` and a returned table. The file is not run.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (_, long, cut) = keys::lines_of(text);
    keys::say_limits(&mut gather, long, cut);
    let tokens = lex(text);
    let found = scan_with(&tokens, true);
    // `config.leader = { key = 'a', mods = 'CTRL' }`: the key that the keys with LEADER follow.
    let leader = found.iter().rev().find(|one| one.key == "leader").map(|one| match &one.value {
        Value::Table(entries) => {
            let (key, mods) = (entry(entries, "key").and_then(text_of), entry(entries, "mods").and_then(text_of));
            match (key, stroke_of(key.unwrap_or(""), mods.unwrap_or(""))) {
                (Some(text), Ok((stroke, false))) => stroke.chord().map(|word| (word, format!("{} + {text}", mods.unwrap_or("").replace('|', " + ")))),
                (_, Ok(_)) => Err("The leader key itself follows the leader".to_string()),
                (_, Err(why)) => Err(why),
            }
        }
        _ => Err("The leader key is computed in the file".to_string()),
    });
    let mut computed = false;
    for one in &found {
        match (one.key.as_str(), &one.value) {
            ("keys", Value::Table(entries)) => {
                for (_, value) in entries {
                    if let Value::Table(fields) = value {
                        one_key(&mut gather, fields, &leader, None, one.inside);
                    } else {
                        computed = true;
                    }
                }
            }
            // `table.insert(config.keys, { ... })`: the table is the one entry.
            ("keys+", Value::Table(fields)) => one_key(&mut gather, fields, &leader, None, one.inside),
            ("key_tables", Value::Table(tables)) => {
                for (name, value) in tables {
                    if let (Some(name), Value::Table(entries)) = (name, value) {
                        for (_, entry_value) in entries {
                            if let Value::Table(fields) = entry_value {
                                one_key(&mut gather, fields, &leader, Some(name), one.inside);
                            }
                        }
                    }
                }
            }
            ("keys" | "keys+", _) => computed = true,
            _ => {}
        }
    }
    if computed {
        gather.note("Some entries of the keys are made by the file's code (a loop, a function), and Cursio does not run it: they are not read");
    }
    gather.finish()
}

#[cfg(test)]
mod nesting_tests;
#[cfg(test)]
mod tests {
    use super::*;

    const TYPICAL: &str = r##"
-- my wezterm
local wezterm = require 'wezterm'
local config = wezterm.config_builder()

config.font = wezterm.font("JetBrains Mono", { weight = "Medium" })
config.font_size = 14.0
config.color_scheme = "Nord (mine)"
config.color_schemes = {
  ["Nord (mine)"] = {
    foreground = "#d8dee9",
    background = "#2e3440",
    cursor_bg = "#d8dee9",
    selection_bg = "#434c5e",
    ansi = { "#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0" },
    brights = { "#4c566a", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#eceff4" },
  },
}
config.colors = { background = "#101010" }
config.scrollback_lines = 30000
config.window_background_opacity = 0.92
config.send_composed_key_when_left_alt_is_pressed = false
config.default_prog = { "/bin/zsh", "-l" }
config.enable_tab_bar = false
config.keys = {
  { key = "t", mods = "CMD", action = wezterm.action.SpawnTab "CurrentPaneDomain" },
  { key = "w", mods = "CMD", action = wezterm.action.CloseCurrentTab { confirm = true } },
}
config.window_padding = { left = 4, right = 4 }

return config
"##;

    #[test]
    fn a_typical_file_comes_as_far_as_it_is_written_out() {
        let imported = parse(TYPICAL);
        assert_eq!(imported.font_family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(imported.font_size, Some(14.0));
        assert_eq!(imported.scrollback, Some(30_000));
        assert_eq!(imported.option_as_meta, Some(true));
        assert_eq!(imported.palette_name.as_deref(), Some("Nord (mine)"));
        let palette = imported.colours.as_ref().unwrap();
        assert_eq!(palette.bg, [0x10, 0x10, 0x10], "colors is over the scheme");
        assert_eq!(palette.fg, [0xd8, 0xde, 0xe9]);
        assert_eq!(palette.ansi[1], [0xbf, 0x61, 0x6a]);
        assert_eq!(palette.ansi[15], [0xec, 0xef, 0xf4]);
        assert_eq!(palette.selection_bg, Some([0x43, 0x4c, 0x5e]));
        assert_eq!(imported.keybinds_note.len(), 1);
        assert!(imported.keybinds_note[0].starts_with("2 entries"));
        let skipped: Vec<&str> = imported.skipped.iter().map(|skipped| skipped.what.as_str()).collect();
        assert!(skipped.iter().any(|what| what.starts_with("window opacity")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("shell (/bin/zsh)")), "{skipped:?}");
        // Mended to the NEW fact: `window_padding` is read now (its two sides are the room at the sides, and the table names none for the top and the bottom), so the one setting that Cursio has no
        // place for is the tab bar.
        // Mended to the new fact: one setting is `1 other setting`, and no longer `1 other settings`.
        assert!(skipped.iter().any(|what| what.starts_with("1 other setting")), "{skipped:?}");
        assert_eq!((imported.padding_x, imported.padding_y), (Some(4.0), None));
    }

    #[test]
    fn what_is_computed_is_left_and_said() {
        let source = r##"
local config = {}
config.font_size = tonumber(os.getenv("FONT")) or 13
config.color_scheme = "Builtin Solarized Dark"
config.font = wezterm.font(my_font_name)
config.scrollback_lines = 5000 * 2
if wezterm.target_triple == "aarch64-apple-darwin" then
  config.font_size = 16
end
local function on_a_mac() config.scrollback_lines = 99 end
config.window_background_opacity = 0.9
return config
"##;
        let imported = parse(source);
        assert!(imported.font_size.is_none(), "{:?}", imported.font_size);
        assert!(imported.scrollback.is_none());
        assert!(imported.colours.is_none());
        let skipped: Vec<String> = imported.skipped.iter().map(|skipped| skipped.what.clone()).collect();
        assert!(skipped.iter().any(|what| what.starts_with("config.font_size (computed")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("config.scrollback_lines (computed")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("config.font_size (set inside")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("config.scrollback_lines (set inside")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("config.font (not a plain")), "{skipped:?}");
        assert!(skipped.iter().any(|what| what.starts_with("color_scheme \"Builtin Solarized Dark\"")), "{skipped:?}");
        assert_eq!(imported.opacity, Some(0.9));
    }

    #[test]
    fn the_table_form_of_a_config_is_read() {
        let imported = parse("return {\n  font = wezterm.font_with_fallback { 'Fira Code', 'Noto' },\n  font_size = 12.5,\n  scrollback_lines = 100,\n}\n");
        assert_eq!(imported.font_family.as_deref(), Some("Fira Code"));
        assert_eq!(imported.font_size, Some(12.5));
        assert_eq!(imported.scrollback, Some(100));
        let imported = parse("config.font = wezterm.font { family = 'Monaco', weight = 'Bold' }\nconfig.colors.foreground = '#ffffff'\nconfig.colors.background = '#000000'\n");
        assert_eq!(imported.font_family.as_deref(), Some("Monaco"));
        assert_eq!(imported.colours.unwrap().fg, [255, 255, 255]);
    }

    #[test]
    fn a_minimal_file_and_an_empty_one() {
        assert!(parse("").is_empty());
        assert!(parse("-- nothing\n").is_empty());
        assert_eq!(parse("config.font_size = 11").font_size, Some(11.0));
        assert!(parse("return {}").is_empty());
    }

    #[test]
    fn a_config_that_runs_things_is_only_read_and_nothing_is_run() {
        // The marker is in a folder of the test's own, which goes with the test when the assert below fails because a config was run.
        let marker = crate::testkit::scratch::fresh("import-lua-ran").join("marker");
        let source = format!(
            "os.execute('touch {0}')\nio.popen('touch {0}')\nconfig.font_size = os.execute('touch {0}')\nconfig.default_prog = {{ os.getenv('SHELL') }}\nconfig.scrollback_lines = 4000\nlocal x = load('os.execute(\"touch {0}\")')()\n",
            marker.display()
        );
        let imported = parse(&source);
        assert!(!marker.exists(), "the file was run");
        assert_eq!(imported.scrollback, Some(4000));
        assert!(imported.font_size.is_none());
        assert!(imported.skipped.iter().any(|skipped| skipped.what.starts_with("config.font_size (computed")), "{:?}", imported.skipped);
    }

    #[test]
    fn a_hostile_file_is_not_a_crash_or_a_hang() {
        // Very deep tables, brackets that never close, binary, a huge file of one line.
        let deep = format!("config.colors = {}{}", "{ a = ".repeat(5000), "}".repeat(5000));
        let _ = parse(&deep);
        let _ = parse(&format!("config.keys = {}", "{".repeat(100_000)));
        let _ = parse(&format!("config.font = wezterm.font({}", "(".repeat(50_000)));
        let _ = parse("\u{0}\u{1}\u{2}\u{ffff}[[ never ends");
        let _ = parse("--[==[ never ends");
        let _ = parse(&"config.font_size = 1 + ".repeat(20_000));
        let _ = parse(&"function ".repeat(50_000));
        let _ = parse(&"x = '".repeat(100_000));
        let _ = parse(&format!("config.font_size = {}", "9".repeat(100_000)));
        let imported = parse("config.font_size = 9999\nconfig.scrollback_lines = 1e12\nconfig.font = wezterm.font('A\u{7}B')\n");
        assert_eq!(imported.font_size, Some(72.0));
        assert_eq!(imported.scrollback, Some(100_000));
        assert_eq!(imported.font_family.as_deref(), Some("AB"));
        // Comments and strings do not hide or invent assignments.
        let imported = parse("-- config.font_size = 30\n--[[ config.font_size = 31 ]]\nlocal s = 'config.font_size = 32'\nconfig.font_size = 12\n");
        assert_eq!(imported.font_size, Some(12.0));
    }
}
