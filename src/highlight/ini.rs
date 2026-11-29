//! INI files and `.properties` files, which are lines of `key = value` and nothing else of any size: a comment is a whole line, a key stands before
//! the first `=` or `:`, and what is after it is the value. Read a line at a time with nothing kept between lines (a value that goes on over a line that ends in a
//! backslash is not followed: the next line is read as it stands).
//!
//! The two differ in a few signs: an INI file has `[section]` heads and takes `;` and `#` for a comment, quotes its strings, and says `%(name)s` and `${name}` for what
//! is put into a value; a `.properties` file takes `#` and `!`, ends a key at a space too, writes `\u00e9` and `\=` with a backslash, and says `${name}`.

use super::{Kind, Tiler};

/// Colours one line: `properties` is whether it is a line of a `.properties` file (else of an INI file).
pub(super) fn run(properties: bool, line: &str, t: &mut Tiler) {
    let b = line.as_bytes();
    let start = b.iter().position(|byte| !matches!(byte, b' ' | b'\t' | 0x0c)).unwrap_or(b.len());
    let Some(&first) = b.get(start) else { return };
    if first == b'#' || (!properties && first == b';') || (properties && first == b'!') {
        t.put(start, line.len(), Kind::Comment);
        return;
    }
    if !properties && first == b'[' {
        // The head of a section: to the bracket that closes it, or the line's end. What follows the bracket is not read.
        let end = line[start..].find(']').map_or(line.len(), |at| start + at + 1);
        t.put(start, end, Kind::Tag);
        return;
    }
    let key_end = if properties { properties_key_end(b, start) } else { b[start..].iter().position(|byte| matches!(byte, b'=' | b':')).map_or(b.len(), |at| start + at) };
    // A key may be followed by spaces before its sign, and they are not part of it.
    let mut name_end = key_end;
    while name_end > start && matches!(b[name_end - 1], b' ' | b'\t') {
        name_end -= 1;
    }
    t.put(start, name_end, Kind::Property);
    let mut at = key_end;
    while b.get(at).is_some_and(|byte| matches!(byte, b' ' | b'\t')) {
        at += 1;
    }
    if matches!(b.get(at), Some(b'=' | b':')) {
        t.put(at, at + 1, Kind::Operator);
        at += 1;
    }
    while b.get(at).is_some_and(|byte| matches!(byte, b' ' | b'\t')) {
        at += 1;
    }
    value(properties, line, at, t);
}

/// Where the key of a `.properties` line that begins at `start` ends: at the first `=`, `:` or space that no backslash is in front of.
fn properties_key_end(b: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'=' | b':' | b' ' | b'\t' | 0x0c => return i,
            _ => i += 1,
        }
    }
    b.len()
}

/// The value that begins at `from`: its escapes, what is put into it, and a value that is nothing but a number or a word for yes and no.
fn value(properties: bool, line: &str, from: usize, t: &mut Tiler) {
    let b = line.as_bytes();
    let end = line.trim_end_matches([' ', '\t', '\r']).len().max(from);
    if from >= end {
        return;
    }
    let text = &line[from..end];
    if !properties && matches!(b[from], b'"' | b'\'') {
        // A quoted value is a string, to its closing quote or to the line's end.
        let quote = b[from];
        let close = b[from + 1..end].iter().position(|byte| *byte == quote).map_or(end, |at| from + 1 + at + 1);
        t.put(from, close, Kind::String);
        return;
    }
    if is_number(text) {
        t.put(from, end, Kind::Number);
        return;
    }
    if is_word_for_yes_or_no(text) {
        t.put(from, end, Kind::Constant);
        return;
    }
    let mut i = from;
    while i < end {
        match b[i] {
            b'\\' if properties => {
                let stop = if b.get(i + 1) == Some(&b'u') && b[i + 2..end].len() >= 4 && b[i + 2..i + 6].iter().all(u8::is_ascii_hexdigit) {
                    i + 6
                } else {
                    // A backslash before any character, which may be more than a byte, is that character's.
                    i + 1 + line[i + 1..end].chars().next().map_or(0, char::len_utf8)
                };
                t.put(i, stop.min(end), Kind::Escape);
                i = stop.max(i + 1);
            }
            b'$' if b.get(i + 1) == Some(&b'{') => {
                let stop = b[i..end].iter().position(|byte| *byte == b'}').map_or(end, |at| i + at + 1);
                t.put(i, stop, Kind::Variable);
                i = stop;
            }
            b'%' if !properties && b.get(i + 1) == Some(&b'(') => {
                // `%(name)s`, as the interpolation of the INI files of Python's `configparser` is written.
                match b[i..end].iter().position(|byte| *byte == b')') {
                    Some(at) if b.get(i + at + 1) == Some(&b's') => {
                        t.put(i, i + at + 2, Kind::Variable);
                        i += at + 2;
                    }
                    _ => i += 1,
                }
            }
            _ => i += 1,
        }
    }
}

/// `3`, `-4`, `3.14`, `0x1F`: all of the value.
fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        return !hex.is_empty() && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    let mut dots = 0;
    !digits.is_empty()
        && digits.bytes().all(|byte| {
            dots += usize::from(byte == b'.');
            byte.is_ascii_digit() || byte == b'.'
        })
        && dots <= 1
        && digits.bytes().next().is_some_and(|byte| byte.is_ascii_digit())
}

fn is_word_for_yes_or_no(text: &str) -> bool {
    ["true", "false", "yes", "no", "on", "off", "null", "none"].iter().any(|word| text.eq_ignore_ascii_case(word))
}
