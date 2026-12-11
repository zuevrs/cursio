//! The languages that are read by what each line is, and not by a stream of words: YAML, TOML, a terminal session, a Dockerfile,
//! a diff and Markdown. What they share is the helpers that put a string with its escapes in it and tell a number from a word.

use super::code;
use super::hunk::{Line, Reader};
use super::{Highlighter, Kind, Lang, State, Tiler};

/// YAML's memory: the indentation of the key whose value is a block scalar (`|` or `>`), whose lines are a string.
#[derive(Clone, Debug, Default)]
pub(crate) struct Yaml {
    block: Option<usize>,
}

/// TOML's memory: the quote of the multi-line string that is open.
#[derive(Clone, Debug, Default)]
pub(crate) struct Toml {
    multi: Option<u8>,
}

/// A fence of Markdown that is open: its mark, how long it is, and the lexer of what is inside, when the language is known.
#[derive(Clone, Debug)]
pub(crate) struct Fence {
    mark: u8,
    len: usize,
    inner: Option<Box<Highlighter>>,
}

/// Whether a plain word is a number the way YAML and TOML write them: `42`, `-3.5e10`, `0xff`, `1_000`, `.inf`.
pub(super) fn is_number(text: &str) -> bool {
    let text = text.strip_prefix(['-', '+']).unwrap_or(text);
    if text.is_empty() {
        return false;
    }
    if matches!(text, "inf" | "nan" | ".inf" | ".nan" | ".Inf" | ".NaN") {
        return true;
    }
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0o")).or_else(|| text.strip_prefix("0b")) {
        return !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'_');
    }
    let (mut digits, mut dot, mut exponent, mut after_e) = (0, false, false, false);
    for byte in text.bytes() {
        match byte {
            b'0'..=b'9' => {
                digits += 1;
                after_e = false;
            }
            b'_' => {}
            b'.' if !dot && !exponent => dot = true,
            b'e' | b'E' if !exponent && digits > 0 => {
                exponent = true;
                after_e = true;
            }
            b'+' | b'-' if after_e => after_e = false,
            _ => return false,
        }
    }
    digits > 0
}

/// Where the quoted string that begins at `at` ends (after its closing quote, or the line's end). A double-quoted one has
/// escapes, a single-quoted one does not.
fn quoted_end(bytes: &[u8], at: usize) -> usize {
    let quote = bytes[at];
    let mut i = at + 1;
    while i < bytes.len() {
        if quote == b'"' && bytes[i] == b'\\' {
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

/// Puts the string `start..end` with its escapes as their own spans (a string in single quotes has none).
fn string_pieces(t: &mut Tiler, line: &str, start: usize, end: usize, escapes: bool) {
    let bytes = line.as_bytes();
    let (mut seg, mut i) = (start, start);
    while i < end {
        if escapes && bytes[i] == b'\\' {
            t.put(seg, i, Kind::String);
            let stop = code::escape_end(line, i).min(end);
            t.put(i, stop, Kind::Escape);
            i = stop.max(i + 1);
            seg = i;
        } else {
            i += 1;
        }
    }
    t.put(seg, end, Kind::String);
}

// ---- YAML ---------------------------------------------------------------------------------------

pub(super) fn yaml(line: &str, state: &mut State, t: &mut Tiler) {
    let bytes = line.as_bytes();
    let indent = bytes.iter().take_while(|byte| **byte == b' ').count();
    if let State::Yaml(Yaml { block: Some(parent) }) = state {
        let parent = *parent;
        let blank = line.trim().is_empty();
        if blank || indent > parent {
            if !blank {
                t.put(indent, line.len(), Kind::String);
            }
            return;
        }
        *state = State::Code;
    }
    let mut at = indent;
    if at >= bytes.len() {
        return;
    }
    if bytes[at] == b'#' {
        t.put(at, bytes.len(), Kind::Comment);
        return;
    }
    if indent == 0 && (line.starts_with("---") || line.starts_with("...")) && bytes.get(3).is_none_or(|byte| *byte == b' ') {
        t.put(0, 3, Kind::Punct);
        at = 3;
    }
    // The dashes of a list, as many as are nested in one line.
    loop {
        while bytes.get(at) == Some(&b' ') {
            at += 1;
        }
        if bytes.get(at) == Some(&b'-') && bytes.get(at + 1).is_none_or(|byte| *byte == b' ') {
            t.put(at, at + 1, Kind::Operator);
            at += 1;
        } else {
            break;
        }
    }
    if let Some((end, colon)) = yaml_key(line, at) {
        t.put(at, end, Kind::Property);
        t.put(colon, colon + 1, Kind::Punct);
        at = colon + 1;
    }
    if yaml_value(line, at, t) {
        *state = State::Yaml(Yaml { block: Some(indent) });
    }
}

/// The key that the line has at `at`, as where it ends and where its colon is: a word (or a quoted one) up to a colon that a
/// space or the end of the line follows, so that a URL is not one.
fn yaml_key(line: &str, at: usize) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let first = *bytes.get(at)?;
    if matches!(first, b'"' | b'\'') {
        let end = quoted_end(bytes, at);
        let mut colon = end;
        while bytes.get(colon) == Some(&b' ') {
            colon += 1;
        }
        return (bytes.get(colon) == Some(&b':') && bytes.get(colon + 1).is_none_or(|byte| *byte == b' ')).then_some((end, colon));
    }
    if matches!(first, b'[' | b'{' | b'#' | b'|' | b'>' | b'&' | b'*' | b'!' | b'%' | b'@' | b'`') {
        return None;
    }
    let mut i = at;
    while i < bytes.len() {
        if bytes[i] == b':' && bytes.get(i + 1).is_none_or(|byte| *byte == b' ') {
            let key = line[at..i].trim_end();
            return (!key.is_empty() && !key.contains(['"', '\''])).then_some((at + key.len(), i));
        }
        if bytes[i] == b'#' && i > at && bytes[i - 1] == b' ' {
            return None;
        }
        i += 1;
    }
    None
}

/// Colours the rest of a line of YAML from `from`: strings, numbers, constants, a flow collection's keys and signs, anchors, tags
/// and aliases, a comment. Says whether it ended with the sign of a block scalar, whose lines are the string.
fn yaml_value(line: &str, from: usize, t: &mut Tiler) -> bool {
    let bytes = line.as_bytes();
    let (mut i, mut flow, mut opened, mut first) = (from, 0usize, false, true);
    while i < bytes.len() {
        let c = bytes[i];
        if matches!(c, b' ' | b'\t') {
            i += 1;
            continue;
        }
        if c == b'#' && (i == 0 || matches!(bytes[i - 1], b' ' | b'\t')) {
            t.put(i, bytes.len(), Kind::Comment);
            break;
        }
        match c {
            b'"' | b'\'' => {
                let end = quoted_end(bytes, i);
                let mut colon = end;
                while bytes.get(colon) == Some(&b' ') {
                    colon += 1;
                }
                if flow > 0 && bytes.get(colon) == Some(&b':') {
                    t.put(i, end, Kind::Property);
                } else {
                    string_pieces(t, line, i, end, c == b'"');
                }
                i = end;
            }
            b'[' | b'{' => {
                flow += 1;
                t.put(i, i + 1, Kind::Punct);
                i += 1;
            }
            b']' | b'}' => {
                flow = flow.saturating_sub(1);
                t.put(i, i + 1, Kind::Punct);
                i += 1;
            }
            b',' | b':' if flow > 0 => {
                t.put(i, i + 1, Kind::Punct);
                i += 1;
            }
            b'&' | b'*' | b'!' if first || flow > 0 => {
                let mut end = i + 1;
                while end < bytes.len() && !matches!(bytes[end], b' ' | b'\t' | b',' | b']' | b'}') {
                    end += 1;
                }
                t.put(i, end, Kind::Attribute);
                i = end;
            }
            b'|' | b'>' if first && flow == 0 => {
                let end = bytes[i + 1..].iter().position(|byte| !matches!(byte, b'+' | b'-' | b'0'..=b'9')).map_or(bytes.len(), |at| i + 1 + at);
                let rest = line[end..].trim_start();
                if rest.is_empty() || rest.starts_with('#') {
                    t.put(i, end, Kind::Operator);
                    opened = true;
                    i = end;
                } else {
                    i = yaml_scalar(line, i, flow, t);
                }
            }
            _ => i = yaml_scalar(line, i, flow, t),
        }
        first = false;
    }
    opened
}

/// A plain scalar from `start`: up to a comment, and in a flow collection up to its signs. It is a key before a colon there, a
/// number or a constant if it is one, and plain else (a word of YAML is mostly a string, and a page of green is not calm).
fn yaml_scalar(line: &str, start: usize, flow: usize, t: &mut Tiler) -> usize {
    let bytes = line.as_bytes();
    let mut end = start;
    while end < bytes.len() {
        if bytes[end] == b'#' && end > start && matches!(bytes[end - 1], b' ' | b'\t') {
            break;
        }
        if flow > 0 && matches!(bytes[end], b',' | b']' | b'}') {
            break;
        }
        if flow > 0 && bytes[end] == b':' && bytes.get(end + 1).is_none_or(|byte| matches!(byte, b' ' | b',' | b']' | b'}')) {
            break;
        }
        end += 1;
    }
    let text = line[start..end].trim_end();
    if text.is_empty() {
        // Nothing but space (a form feed, a space of more than a byte): go past all of it at once. Going past one character and
        // looking for the end again from there took the square of the length of the run.
        return end.max(start + line[start..].chars().next().map_or(1, char::len_utf8));
    }
    let stop = start + text.len();
    let kind = if flow > 0 && bytes.get(end) == Some(&b':') {
        Kind::Property
    } else if matches!(text, "true" | "false" | "True" | "False" | "TRUE" | "FALSE" | "yes" | "no" | "Yes" | "No" | "YES" | "NO" | "on" | "off" | "On" | "Off" | "ON" | "OFF" | "null" | "Null" | "NULL" | "~") {
        Kind::Constant
    } else if is_number(text) {
        Kind::Number
    } else {
        Kind::Plain
    };
    t.put(start, stop, kind);
    end.max(stop)
}

// ---- TOML ---------------------------------------------------------------------------------------

pub(super) fn toml(line: &str, state: &mut State, t: &mut Tiler) {
    let bytes = line.as_bytes();
    let mut at = 0;
    if let State::Toml(Toml { multi: Some(quote) }) = state {
        let quote = *quote;
        match find_triple(bytes, 0, quote) {
            Some(end) => {
                string_pieces(t, line, 0, end, quote == b'"');
                at = end;
                *state = State::Code;
            }
            None => {
                string_pieces(t, line, 0, bytes.len(), quote == b'"');
                return;
            }
        }
    }
    let (mut key_ok, mut inline) = (at == 0, 0usize);
    while at < bytes.len() {
        let c = bytes[at];
        if matches!(c, b' ' | b'\t') {
            at += 1;
            continue;
        }
        if c == b'#' {
            t.put(at, bytes.len(), Kind::Comment);
            break;
        }
        if c == b'[' && key_ok && inline == 0 && line[..at].trim().is_empty() {
            let end = if line[at..].starts_with("[[") { line[at..].find("]]").map(|found| at + found + 2) } else { line[at..].find(']').map(|found| at + found + 1) };
            let end = end.unwrap_or(bytes.len());
            t.put(at, end, Kind::Tag);
            at = end;
            key_ok = false;
            continue;
        }
        if key_ok && let Some(end) = toml_key(line, at) {
            t.put(at, end, Kind::Property);
            at = end;
            key_ok = false;
            continue;
        }
        match c {
            b'"' | b'\'' => {
                let triple = bytes.get(at + 1) == Some(&c) && bytes.get(at + 2) == Some(&c);
                if triple {
                    match find_triple(bytes, at + 3, c) {
                        Some(end) => {
                            string_pieces(t, line, at, end, c == b'"');
                            at = end;
                        }
                        None => {
                            string_pieces(t, line, at, bytes.len(), c == b'"');
                            *state = State::Toml(Toml { multi: Some(c) });
                            return;
                        }
                    }
                } else {
                    let end = quoted_end(bytes, at);
                    string_pieces(t, line, at, end, c == b'"');
                    at = end;
                }
            }
            b'=' => {
                t.put(at, at + 1, Kind::Operator);
                at += 1;
                key_ok = false;
            }
            b'[' | b']' | b'{' | b'}' | b',' | b'.' => {
                match c {
                    b'{' => {
                        inline += 1;
                        key_ok = true;
                    }
                    b'}' => inline = inline.saturating_sub(1),
                    b',' if inline > 0 => key_ok = true,
                    _ => {}
                }
                t.put(at, at + 1, Kind::Punct);
                at += 1;
            }
            _ => {
                let start = at;
                let mut end = at;
                while end < bytes.len() && !matches!(bytes[end], b' ' | b'\t' | b',' | b']' | b'}' | b'#' | b'=') {
                    end += 1;
                }
                if end == start {
                    end = start + 1;
                }
                let text = &line[start..end];
                let dated = text.as_bytes()[0].is_ascii_digit() && text.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b':' | b'-' | b'T' | b'Z' | b'+' | b'.'));
                let kind = if matches!(text, "true" | "false" | "inf" | "nan" | "+inf" | "-inf" | "+nan" | "-nan") {
                    Kind::Constant
                } else if is_number(text) || dated {
                    Kind::Number
                } else {
                    Kind::Plain
                };
                t.put(start, end, kind);
                at = end;
            }
        }
    }
}

/// Where the closing `"""` or `'''` is (after it), from `from`.
fn find_triple(bytes: &[u8], from: usize, quote: u8) -> Option<usize> {
    let mut i = from;
    while i < bytes.len() {
        if quote == b'"' && bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == quote && bytes.get(i + 1) == Some(&quote) && bytes.get(i + 2) == Some(&quote) {
            return Some(i + 3);
        }
        i += 1;
    }
    None
}

/// The key at `at`, dotted or quoted, that an `=` follows: where it ends.
fn toml_key(line: &str, at: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = at;
    loop {
        match bytes.get(i)? {
            b'"' | b'\'' => i = quoted_end(bytes, i),
            byte if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-') => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-')) {
                    i += 1;
                }
            }
            _ => return None,
        }
        let end = i;
        let mut next = i;
        while matches!(bytes.get(next), Some(b' ' | b'\t')) {
            next += 1;
        }
        match bytes.get(next) {
            Some(b'.') => {
                i = next + 1;
                while bytes.get(i) == Some(&b' ') {
                    i += 1;
                }
            }
            Some(b'=') => return Some(end),
            _ => return None,
        }
    }
}

// ---- a terminal session and a Dockerfile -----------------------------------------------------------

/// Where the command begins in a line of a terminal session that has a prompt: `$ `, `# `, `% `, `> `, or `user@host:~/dir$ `.
fn prompt_end(line: &str) -> Option<usize> {
    let lead = line.len() - line.trim_start().len();
    let rest = &line[lead..];
    if matches!(rest, "$" | "%" | "#" | ">") {
        return Some(line.len());
    }
    for prompt in ["$ ", "# ", "% ", "> ", "\u{276f} ", "\u{279c} "] {
        if rest.starts_with(prompt) {
            return Some(lead + prompt.len());
        }
    }
    let found = [rest.find("$ "), rest.find("% ")].into_iter().flatten().min()?;
    let prefix = &rest[..found];
    let marked = prefix.contains(['@', ':', '~', '/']);
    (found <= 80 && !prefix.is_empty() && !prefix.contains(char::is_whitespace) && marked).then_some(lead + found + 2)
}

/// A terminal session: the commands (what follows a prompt) are read as a shell's, and what they printed is plain. A command
/// that goes over lines (a backslash, a heredoc, a string) goes on as one.
pub(super) fn console(line: &str, state: &mut State, t: &mut Tiler) {
    if !matches!(state, State::Code | State::Docker(_)) {
        code::run(&code::SHELL, line, state, t);
        return;
    }
    let continued = matches!(state, State::Docker(true));
    let start = if continued {
        let lead = line.len() - line.trim_start().len();
        Some(if line[lead..].starts_with("> ") { lead + 2 } else { lead })
    } else {
        prompt_end(line)
    };
    let Some(start) = start else {
        *state = State::Code;
        return;
    };
    t.put(0, start, Kind::Punct);
    let mut shell = State::Code;
    code::run_from(&code::SHELL, line, start, !continued, &mut shell, t);
    *state = match shell {
        State::Code => State::Docker(line.trim_end().ends_with('\\')),
        other => other,
    };
}

const INSTRUCTIONS: &str = "FROM RUN CMD LABEL MAINTAINER EXPOSE ENV ADD COPY ENTRYPOINT VOLUME USER WORKDIR ARG ONBUILD STOPSIGNAL HEALTHCHECK SHELL";

/// A Dockerfile: the instruction is a keyword, the rest of the line is read as a shell's, and so are the lines that a backslash
/// carries on. `AS` of a `FROM` is a keyword too.
pub(super) fn dockerfile(line: &str, state: &mut State, t: &mut Tiler) {
    let continued = matches!(state, State::Docker(true));
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if trimmed.starts_with('#') {
        t.put(lead, line.len(), Kind::Comment);
        *state = State::Docker(continued);
        return;
    }
    let mut from = 0;
    let mut from_line = false;
    // Only the instructions that run something (RUN, CMD, ENTRYPOINT) begin with a command; for the others (`COPY a b`) the words are arguments.
    let mut command = false;
    if !continued {
        let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        let word = &trimmed[..end];
        if INSTRUCTIONS.split(' ').any(|known| known.eq_ignore_ascii_case(word)) {
            t.put(lead, lead + end, Kind::Keyword);
            from = lead + end;
            from_line = word.eq_ignore_ascii_case("FROM");
            command = ["RUN", "CMD", "ENTRYPOINT"].iter().any(|known| known.eq_ignore_ascii_case(word));
        }
    }
    let mut shell = State::Code;
    let as_at = from_line.then(|| line[from..].to_ascii_lowercase().find(" as ").map(|found| from + found + 1)).flatten();
    match as_at {
        Some(at) => {
            code::run_from(&code::SHELL, &line[..at], from, false, &mut shell, t);
            t.put(at, at + 2, Kind::Keyword);
            code::run_from(&code::SHELL, line, at + 2, false, &mut shell, t);
        }
        None => code::run_from(&code::SHELL, line, from, command, &mut shell, t),
    }
    *state = State::Docker(line.trim_end().ends_with('\\'));
}

// ---- a diff ---------------------------------------------------------------------------------------

/// A diff, a line at a time: a line that was added, one that was taken away, the heads of files and hunks. What a line says is
/// not read as code (the viewer that has the file's language may read it by itself, with a `Highlighter` of its own). The head of a
/// hunk says how many lines the hunk has, so a line that it still owes is a change whatever it begins with (`hunk`).
pub(super) fn diff(line: &str, state: &mut State, t: &mut Tiler) {
    let len = line.len();
    let mut reader = if let State::Hunk(reader) = &*state { *reader } else { Reader::default() };
    let kind = match reader.read(line) {
        Line::Names => Kind::Attribute,
        Line::Meta | Line::Note => Kind::Comment,
        Line::Hunk => {
            // The ranges are the head; what follows is the line of the code that the hunk is in.
            let end = line.strip_prefix("@@").and_then(|rest| rest.find("@@")).map_or(len, |found| found + 4);
            t.put(0, end, Kind::Tag);
            *state = if reader.open() { State::Hunk(reader) } else { State::Code };
            return;
        }
        Line::Added => Kind::Added,
        Line::Removed => Kind::Removed,
        Line::Context => Kind::Plain,
    };
    *state = if reader.open() { State::Hunk(reader) } else { State::Code };
    t.put(0, len, kind);
}

// ---- Markdown -------------------------------------------------------------------------------------

/// The mark and the length of the fence that a line opens (three or more backticks or tildes).
fn fence_start(rest: &str) -> Option<(u8, usize)> {
    let mark = *rest.as_bytes().first().filter(|byte| matches!(byte, b'`' | b'~'))?;
    let count = rest.bytes().take_while(|byte| *byte == mark).count();
    (count >= 3 && !(mark == b'`' && rest[count..].contains('`'))).then_some((mark, count))
}

pub(super) fn markdown(line: &str, state: &mut State, t: &mut Tiler) {
    let len = line.len();
    if let State::Md(Some(fence)) = state {
        let trimmed = line.trim();
        let closes = trimmed.len() >= fence.len && !trimmed.is_empty() && trimmed.bytes().all(|byte| byte == fence.mark);
        if closes {
            t.put(0, len, Kind::Punct);
            *state = State::Md(None);
        } else if let Some(inner) = fence.inner.as_mut() {
            for span in inner.line(line) {
                t.put(span.range.start, span.range.end, span.kind);
            }
        }
        return;
    }
    let lead = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[lead..];
    if lead <= 3 {
        if let Some((mark, count)) = fence_start(rest) {
            let after = &rest[count..];
            let gap = after.len() - after.trim_start().len();
            let word = after.split_whitespace().next().unwrap_or_default();
            t.put(lead, lead + count, Kind::Punct);
            t.put(lead + count + gap, lead + count + gap + word.len(), Kind::Attribute);
            let inner = Lang::from_fence(word).filter(|lang| *lang != Lang::Markdown).map(|lang| Box::new(Highlighter::new(lang)));
            *state = State::Md(Some(Box::new(Fence { mark, len: count, inner })));
            return;
        }
        let hashes = rest.bytes().take_while(|byte| *byte == b'#').count();
        if (1..=6).contains(&hashes) && rest[hashes..].starts_with([' ', '\t']) {
            t.put(lead, len, Kind::Keyword);
            return;
        }
        let rule: Vec<u8> = rest.bytes().filter(|byte| !matches!(byte, b' ' | b'\t')).collect();
        if rule.len() >= 3 && matches!(rule[0], b'-' | b'*' | b'_') && rule.iter().all(|byte| *byte == rule[0]) {
            t.put(lead, len, Kind::Punct);
            return;
        }
    }
    let mut from = lead;
    if rest.starts_with('>') {
        t.put(lead, lead + 1, Kind::Operator);
        from = lead + 1;
    } else if let Some(width) = list_marker(rest) {
        t.put(lead, lead + width - 1, Kind::Operator);
        from = lead + width;
    }
    inline(line, from, t);
}

/// How wide the marker of a list item is, with the space after it: `- `, `* `, `+ `, `12. `, `3) `.
fn list_marker(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    if matches!(bytes.first(), Some(b'-' | b'*' | b'+')) && bytes.get(1) == Some(&b' ') {
        return Some(2);
    }
    let digits = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
    ((1..=9).contains(&digits) && matches!(bytes.get(digits), Some(b'.' | b')')) && bytes.get(digits + 1) == Some(&b' ')).then_some(digits + 2)
}

/// The marks of Markdown inside a line: code in backticks, bold, and links.
fn inline(line: &str, from: usize, t: &mut Tiler) {
    let bytes = line.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        match bytes[i] {
            b'`' => {
                let run = bytes[i..].iter().take_while(|byte| **byte == b'`').count();
                let mut j = i + run;
                let mut end = None;
                // A span of code that is not closed within a few hundred bytes is not looked for to the end of the line from each tick.
                let limit = bytes.len().min(i + 600);
                while j < limit {
                    if bytes[j] == b'`' {
                        let count = bytes[j..].iter().take_while(|byte| **byte == b'`').count();
                        if count == run {
                            end = Some(j + count);
                            break;
                        }
                        j += count;
                    } else {
                        j += 1;
                    }
                }
                match end {
                    Some(end) => {
                        t.put(i, end, Kind::String);
                        i = end;
                    }
                    None => i += run,
                }
            }
            mark @ (b'*' | b'_') if bytes.get(i + 1) == Some(&mark) => {
                t.put(i, i + 2, Kind::Punct);
                i += 2;
            }
            b'[' => {
                let close = bytes[i..bytes.len().min(i + 400)].iter().position(|byte| *byte == b']').map(|found| i + found);
                match close.filter(|close| bytes.get(close + 1) == Some(&b'(')) {
                    Some(close) => match bytes[close..bytes.len().min(close + 400)].iter().position(|byte| *byte == b')') {
                        Some(found) => {
                            t.put(i, i + 1, Kind::Punct);
                            t.put(close, close + 1, Kind::Punct);
                            t.put(close + 1, close + found + 1, Kind::Property);
                            i = close + found + 1;
                        }
                        None => i += 1,
                    },
                    None => i += 1,
                }
            }
            b'<' if line[i..].starts_with("<http") => {
                let end = bytes[i..bytes.len().min(i + 400)].iter().position(|byte| *byte == b'>').map_or(bytes.len().min(i + 400), |found| i + found + 1);
                let mut end = end;
                while !line.is_char_boundary(end) {
                    end += 1;
                }
                t.put(i, end, Kind::Property);
                i = end;
            }
            _ => i += 1,
        }
    }
}
