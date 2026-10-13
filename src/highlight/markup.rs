//! HTML and XML (tags, attributes, entities, comments) and CSS (selectors, properties, values). Both are read a line at a time with
//! a little memory: whether a comment or a tag is open, and for CSS how deep in braces the line is.

use super::{Kind, State, Tiler};

/// What is open at the end of a line of HTML: a comment, a tag (its attributes may be over lines), a quoted value.
#[derive(Clone, Debug, Default)]
pub(crate) struct Markup {
    comment: bool,
    tag: bool,
    quote: u8,
}

/// What is open at the end of a line of CSS: how many braces, a comment, and whether the line ended in the value of a property.
#[derive(Clone, Debug, Default)]
pub(crate) struct Css {
    depth: u32,
    comment: bool,
    value: bool,
}

pub(super) fn html(line: &str, state: &mut State, t: &mut Tiler) {
    let mut open = match std::mem::take(state) {
        State::Markup(open) => open,
        _ => Markup::default(),
    };
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if open.comment {
            match line[i..].find("-->") {
                Some(found) => {
                    t.put(i, i + found + 3, Kind::Comment);
                    i += found + 3;
                    open.comment = false;
                }
                None => {
                    t.put(i, len, Kind::Comment);
                    i = len;
                }
            }
            continue;
        }
        if open.quote != 0 {
            match bytes[i..].iter().position(|byte| *byte == open.quote) {
                Some(found) => {
                    t.put(i, i + found + 1, Kind::String);
                    i += found + 1;
                    open.quote = 0;
                }
                None => {
                    t.put(i, len, Kind::String);
                    i = len;
                }
            }
            continue;
        }
        let c = bytes[i];
        if open.tag {
            match c {
                b' ' | b'\t' | b'\r' | b'\n' => i += 1,
                b'>' => {
                    t.put(i, i + 1, Kind::Punct);
                    i += 1;
                    open.tag = false;
                }
                b'/' | b'?' if bytes.get(i + 1) == Some(&b'>') => {
                    t.put(i, i + 2, Kind::Punct);
                    i += 2;
                    open.tag = false;
                }
                b'=' | b'/' => {
                    t.put(i, i + 1, Kind::Punct);
                    i += 1;
                }
                b'"' | b'\'' => {
                    open.quote = c;
                    t.put(i, i + 1, Kind::String);
                    i += 1;
                }
                _ => {
                    let start = i;
                    while i < len && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n' | b'=' | b'>' | b'/' | b'"' | b'\'') {
                        i += 1;
                    }
                    t.put(start, i, Kind::Property);
                }
            }
            continue;
        }
        match c {
            b'<' => {
                if line[i..].starts_with("<!--") {
                    open.comment = true;
                    t.put(i, i + 4, Kind::Comment);
                    i += 4;
                    continue;
                }
                let next = bytes.get(i + 1).copied();
                if matches!(next, Some(b'!' | b'?')) {
                    // A doctype, a CDATA section, a processing instruction: to the `>`.
                    let end = line[i..].find('>').map_or(len, |found| i + found + 1);
                    t.put(i, end, Kind::Attribute);
                    i = end;
                    continue;
                }
                let name = i + 1 + usize::from(next == Some(b'/'));
                if bytes.get(name).is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_') {
                    t.put(i, name, Kind::Punct);
                    let mut end = name;
                    while end < len && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'-' | b'_' | b':' | b'.')) {
                        end += 1;
                    }
                    t.put(name, end, Kind::Tag);
                    i = end;
                    open.tag = true;
                } else {
                    i += 1;
                }
            }
            b'&' => {
                let entity = line[i..].find(';').filter(|found| (2..=10).contains(found) && line[i + 1..i + found].bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'#'));
                match entity {
                    Some(found) => {
                        t.put(i, i + found + 1, Kind::Escape);
                        i += found + 1;
                    }
                    None => i += 1,
                }
            }
            _ => i += 1,
        }
    }
    *state = State::Markup(open);
}

fn css_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-') || byte >= 0x80
}

/// Whether the word at `at` is the name of a property: a colon follows it, and no brace follows the colon on the line (that would
/// be a selector with a pseudo-class, `a:hover {`). Inside parentheses (`@media (min-width: 10px) {`) the `)` ends what is looked at.
fn css_declaration(line: &str, at: usize, in_paren: bool) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut end = at;
    while end < bytes.len() && css_ident_byte(bytes[end]) {
        end += 1;
    }
    let mut colon = end;
    while matches!(bytes.get(colon), Some(b' ' | b'\t')) {
        colon += 1;
    }
    if end == at || bytes.get(colon) != Some(&b':') {
        return None;
    }
    // Up to the next `;` or `}` there is no `{`: `a:hover {` is a selector, `color: red; a { }` is a declaration, then a rule.
    // Only a few hundred bytes are looked at, so that a long line of `a:a:a:` is not read to its end from each colon.
    let window = &bytes[colon..bytes.len().min(colon + 300)];
    let upto = window.iter().position(|byte| matches!(byte, b';' | b'}') || (in_paren && *byte == b')')).unwrap_or(window.len());
    (!window[..upto].contains(&b'{')).then_some((end, colon))
}

pub(super) fn css(line: &str, state: &mut State, t: &mut Tiler) {
    let mut now = match std::mem::take(state) {
        State::Css(now) => now,
        _ => Css::default(),
    };
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut paren = 0u32;
    let mut i = 0;
    while i < len {
        if now.comment {
            match line[i..].find("*/") {
                Some(found) => {
                    t.put(i, i + found + 2, Kind::Comment);
                    i += found + 2;
                    now.comment = false;
                }
                None => {
                    t.put(i, len, Kind::Comment);
                    i = len;
                }
            }
            continue;
        }
        let c = bytes[i];
        let next = bytes.get(i + 1).copied();
        let in_value = now.value || paren > 0;
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'/' if next == Some(b'*') => {
                now.comment = true;
                t.put(i, i + 2, Kind::Comment);
                i += 2;
            }
            b'/' if next == Some(b'/') => {
                t.put(i, len, Kind::Comment);
                i = len;
            }
            b'"' | b'\'' => {
                let end = css_quoted_end(bytes, i);
                t.put(i, end, Kind::String);
                i = end;
            }
            b'{' | b'}' | b';' => {
                match c {
                    b'{' => now.depth += 1,
                    b'}' => now.depth = now.depth.saturating_sub(1),
                    _ => {}
                }
                now.value = false;
                t.put(i, i + 1, Kind::Punct);
                i += 1;
            }
            b'(' | b')' | b',' => {
                if c == b'(' {
                    paren += 1;
                } else if c == b')' {
                    paren = paren.saturating_sub(1);
                }
                t.put(i, i + 1, Kind::Punct);
                i += 1;
            }
            b'@' => {
                let mut end = i + 1;
                while end < len && css_ident_byte(bytes[end]) {
                    end += 1;
                }
                t.put(i, end, Kind::Keyword);
                i = end;
            }
            b'$' => {
                let mut end = i + 1;
                while end < len && css_ident_byte(bytes[end]) {
                    end += 1;
                }
                t.put(i, end, Kind::Variable);
                i = end;
            }
            b'!' => {
                let mut end = i + 1;
                while end < len && bytes[end].is_ascii_alphabetic() {
                    end += 1;
                }
                t.put(i, end, if end > i + 1 { Kind::Keyword } else { Kind::Operator });
                i = end;
            }
            b'#' => {
                let mut end = i + 1;
                while end < len && css_ident_byte(bytes[end]) {
                    end += 1;
                }
                t.put(i, end, if in_value { Kind::Number } else { Kind::Type });
                i = end.max(i + 1);
            }
            b'.' if next.is_some_and(|byte| byte.is_ascii_digit()) && in_value => i = css_number(line, i, t),
            b'.' if next.is_some_and(|byte| css_ident_byte(byte) && !byte.is_ascii_digit()) && !in_value => {
                let mut end = i + 1;
                while end < len && css_ident_byte(bytes[end]) {
                    end += 1;
                }
                t.put(i, end, Kind::Type);
                i = end;
            }
            b':' if !in_value && next.is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b':' || byte == b'-') => {
                let mut end = i + 1;
                while end < len && (bytes[end] == b':' || css_ident_byte(bytes[end])) {
                    end += 1;
                }
                t.put(i, end, Kind::Attribute);
                i = end;
            }
            b'0'..=b'9' => i = css_number(line, i, t),
            b'-' | b'+' if in_value && next.is_some_and(|byte| byte.is_ascii_digit() || byte == b'.') => i = css_number(line, i, t),
            _ if css_ident_byte(c) && !(c == b'-' && !next.is_some_and(|byte| css_ident_byte(byte))) => {
                let mut end = i;
                while end < len && css_ident_byte(bytes[end]) {
                    end += 1;
                }
                let word = &line[i..end];
                if (now.depth > 0 || paren > 0) && !now.value && let Some((word_end, colon)) = css_declaration(line, i, paren > 0) {
                    t.put(i, word_end, Kind::Property);
                    t.put(colon, colon + 1, Kind::Punct);
                    if paren == 0 {
                        now.value = true;
                    }
                    i = colon + 1;
                    continue;
                }
                if word.eq_ignore_ascii_case("url") && bytes.get(end) == Some(&b'(') && !matches!(bytes.get(end + 1), Some(b'"' | b'\'')) {
                    // url(http://example.com/x.png): what is inside is one string, with no comment in it.
                    let close = bytes[end..].iter().position(|byte| *byte == b')').map_or(len, |found| end + found);
                    t.put(i, end, Kind::Function);
                    t.put(end, end + 1, Kind::Punct);
                    t.put(end + 1, close, Kind::String);
                    i = close;
                    continue;
                }
                let kind = if bytes.get(end) == Some(&b'(') {
                    Kind::Function
                } else if in_value {
                    Kind::Plain
                } else {
                    Kind::Tag
                };
                t.put(i, end, kind);
                i = end;
            }
            b'&' | b'>' | b'+' | b'~' | b'*' | b'=' | b'|' | b'/' | b'%' => {
                t.put(i, i + 1, Kind::Operator);
                i += 1;
            }
            _ => {
                // A character that is not an ASCII sign: the whole character is plain.
                i += line[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    *state = State::Css(now);
}

/// Where a quoted CSS string ends (after its quote, or the line's end).
fn css_quoted_end(bytes: &[u8], at: usize) -> usize {
    let quote = bytes[at];
    let mut i = at + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

/// A number with its unit (`12px`, `1.5em`, `100%`, `-0.5s`): all of it is the number.
fn css_number(line: &str, at: usize, t: &mut Tiler) -> usize {
    let bytes = line.as_bytes();
    let mut end = at;
    if matches!(bytes[end], b'-' | b'+') {
        end += 1;
    }
    while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
        end += 1;
    }
    while end < bytes.len() && (bytes[end].is_ascii_alphabetic() || bytes[end] == b'%') {
        end += 1;
    }
    let end = end.max(at + 1);
    t.put(at, end, Kind::Number);
    end
}
