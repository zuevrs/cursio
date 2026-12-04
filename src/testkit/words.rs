//! What the lints of the words read a Rust source with: its string literals, each with the calls it stands in and what is around it (`literals`), the source with
//! each item that only a test builds blanked (`without_test_items`), and the walk over its strings and brackets that both are made of. The lints of the window's
//! words (`words_test`) and the tests of the engine that grep its own source for words (`server_refusal_words_tests`) read with the same walk.

/// The macros of the window's language (`i18n.rs`) and which of their arguments, from the first to the last, are a text of the window: `tr!("a")`, `tr_f!("a {x}", x = ..)`
/// and `tr_const!("a")` have it first, `tr_n!(n, "one", "few", "many")` has the three forms after the count. A text inside one is read as it was before it was wrapped:
/// the macro is not a name of the chain (a button's label stays a button's label), and the table of a language is kept against these texts (`translations`).
pub(crate) const TRANSLATING: &[(&str, usize, usize)] = &[("tr!", 0, 0), ("tr_f!", 0, 0), ("tr_const!", 0, 0), ("tr_n!", 1, 3)];

/// A string literal of a source, and what surrounds it.
#[derive(Debug)]
pub(crate) struct Literal {
    pub(crate) line: usize,
    pub(crate) text: String,
    /// The names of the calls it is inside of, the innermost first, up to the nearest block, but for the macros of `TRANSLATING`.
    pub(crate) chain: Vec<String>,
    /// The code before it on its line, with the blanks cut off at both ends, and the code after it.
    pub(crate) before: String,
    pub(crate) after: String,
    /// The macro of `TRANSLATING` that holds it as a text of the window, and the place of its argument (from 0); none for any other string.
    pub(crate) wrapped: Option<(&'static str, usize)>,
}

pub(crate) enum Token {
    Text { at: usize, text: String },
    Mark { at: usize, ch: u8 },
}

/// A walk over the tokens of a Rust source that matter here: the strings, and the brackets. Comments and char literals are skipped.
pub(crate) struct Walk<'a> {
    src: &'a [u8],
    at: usize,
}

impl<'a> Walk<'a> {
    pub(crate) fn new(src: &'a str) -> Self {
        Walk { src: src.as_bytes(), at: 0 }
    }

    pub(crate) fn is_word_byte(b: u8) -> bool {
        b.is_ascii_alphanumeric() || b == b'_'
    }

    /// The text between quotes, with the escapes made what they say. A `\` before a newline takes the newline and the blanks that follow.
    pub(crate) fn decode(raw: &[u8]) -> String {
        let mut out: Vec<u8> = Vec::with_capacity(raw.len());
        let mut i = 0;
        while i < raw.len() {
            if raw[i] != b'\\' {
                out.push(raw[i]);
                i += 1;
                continue;
            }
            i += 1;
            match raw.get(i) {
                Some(b'n') => out.push(b'\n'),
                Some(b't') => out.push(b'\t'),
                Some(b'r') => out.push(b'\r'),
                Some(b'0') => out.push(0),
                Some(b'\n') | Some(b'\r') => {
                    while i < raw.len() && matches!(raw[i], b' ' | b'\t' | b'\n' | b'\r') {
                        i += 1;
                    }
                    continue;
                }
                Some(b'u') if raw.get(i + 1) == Some(&b'{') => {
                    let end = raw[i..].iter().position(|b| *b == b'}').map_or(raw.len(), |p| i + p);
                    let hex: String = raw[i + 2..end.min(raw.len())].iter().map(|b| *b as char).filter(|c| *c != '_').collect();
                    let ch = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('?');
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    i = end;
                }
                Some(b'x') => {
                    let hex: String = raw[i + 1..(i + 3).min(raw.len())].iter().map(|b| *b as char).collect();
                    out.push(u8::from_str_radix(&hex, 16).unwrap_or(b'?'));
                    i += 2;
                }
                Some(other) => out.push(*other),
                None => {}
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

impl Iterator for Walk<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let s = self.src;
        let n = s.len();
        while self.at < n {
            let i = self.at;
            let c = s[i];
            if c == b'/' && s.get(i + 1) == Some(&b'/') {
                self.at = s[i..].iter().position(|b| *b == b'\n').map_or(n, |p| i + p);
                continue;
            }
            if c == b'/' && s.get(i + 1) == Some(&b'*') {
                let mut depth = 1;
                let mut j = i + 2;
                while j < n && depth > 0 {
                    if s[j] == b'/' && s.get(j + 1) == Some(&b'*') {
                        depth += 1;
                        j += 2;
                    } else if s[j] == b'*' && s.get(j + 1) == Some(&b'/') {
                        depth -= 1;
                        j += 2;
                    } else {
                        j += 1;
                    }
                }
                self.at = j;
                continue;
            }
            // r"..", r#".."#, br"..", cr".." (not the end of a name such as `bar"`)
            if matches!(c, b'r' | b'b' | b'c') && (i == 0 || !Self::is_word_byte(s[i - 1])) {
                let mut j = i;
                if c != b'r' && s.get(j + 1) == Some(&b'r') {
                    j += 1;
                }
                if s[j] == b'r' {
                    let mut k = j + 1;
                    while s.get(k) == Some(&b'#') {
                        k += 1;
                    }
                    if s.get(k) == Some(&b'"') {
                        let hashes = k - j - 1;
                        let body = k + 1;
                        let mut close = vec![b'"'];
                        close.extend(std::iter::repeat_n(b'#', hashes));
                        let end = s[body..].windows(close.len()).position(|w| w == close.as_slice()).map_or(n, |p| body + p);
                        self.at = (end + close.len()).min(n);
                        return Some(Token::Text { at: i, text: String::from_utf8_lossy(&s[body..end.min(n)]).into_owned() });
                    }
                }
                if c != b'r' && s.get(i + 1) == Some(&b'"') {
                    self.at = i + 1;
                    continue;
                }
            }
            if c == b'"' {
                let mut j = i + 1;
                while j < n && s[j] != b'"' {
                    j += if s[j] == b'\\' { 2 } else { 1 };
                }
                self.at = (j + 1).min(n);
                return Some(Token::Text { at: i, text: Self::decode(&s[i + 1..j.min(n)]) });
            }
            if c == b'\'' {
                // A char literal, or a lifetime or a label.
                if s.get(i + 1) == Some(&b'\\') {
                    self.at = s[i + 2..].iter().position(|b| *b == b'\'').map_or(n, |p| i + 2 + p + 1);
                    continue;
                }
                let width = match s.get(i + 1) {
                    Some(b) if *b >= 0xF0 => 4,
                    Some(b) if *b >= 0xE0 => 3,
                    Some(b) if *b >= 0xC0 => 2,
                    Some(_) => 1,
                    None => 0,
                };
                if width > 0 && s.get(i + 1 + width) == Some(&b'\'') {
                    self.at = i + 2 + width;
                } else {
                    self.at = i + 1;
                }
                continue;
            }
            self.at = i + 1;
            if matches!(c, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b';' | b',') {
                return Some(Token::Mark { at: i, ch: c });
            }
        }
        None
    }
}

/// What a call is named, from the code before its `(`: `child`, `probe::named`, `format!`, or nothing for a bare group.
pub(crate) fn callee(before: &[u8]) -> String {
    let mut end = before.len();
    while end > 0 && before[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let mut name = String::new();
    let mut macro_bang = false;
    if end > 0 && before[end - 1] == b'!' {
        macro_bang = true;
        end -= 1;
    }
    let mut start = end;
    while start > 0 && Walk::is_word_byte(before[start - 1]) {
        start -= 1;
    }
    if start == end {
        return name;
    }
    name.push_str(&String::from_utf8_lossy(&before[start..end]));
    if macro_bang {
        name.push('!');
    }
    // One path segment before it: `probe::named`, `Command::new`.
    if start >= 2 && &before[start - 2..start] == b"::" {
        let mut p = start - 2;
        while p > 0 && Walk::is_word_byte(before[p - 1]) {
            p -= 1;
        }
        if p < start - 2 {
            name = format!("{}::{name}", String::from_utf8_lossy(&before[p..start - 2]));
        }
    }
    name
}

/// The string literals of a source that a person may read: not those of comments or of attributes (`#[cfg(feature = "gui")]`).
/// The `#[cfg(test)]` items are taken out before (`without_test_items`).
pub(crate) fn literals(source: &str) -> Vec<Literal> {
    let bytes = source.as_bytes();
    let mut starts = vec![0usize];
    starts.extend(bytes.iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i + 1));
    let line_of = |at: usize| starts.partition_point(|s| *s <= at);
    let line_text = |line: usize| -> &str {
        let from = starts[line - 1];
        let to = starts.get(line).copied().unwrap_or(bytes.len());
        &source[from..to]
    };

    let mut out = Vec::new();
    let mut stack: Vec<(u8, String)> = Vec::new();
    // The commas met so far in each open bracket: the place of the argument a text stands in.
    let mut commas: Vec<usize> = Vec::new();
    for token in Walk::new(source) {
        match token {
            Token::Mark { at, ch } => match ch {
                b'(' | b'[' | b'{' => {
                    let name = if ch == b'(' { callee(&bytes[..at]) } else { String::new() };
                    stack.push((ch, name));
                    commas.push(0);
                }
                b')' | b']' | b'}' => {
                    stack.pop();
                    commas.pop();
                }
                b',' => {
                    if let Some(met) = commas.last_mut() {
                        *met += 1;
                    }
                }
                _ => {}
            },
            Token::Text { at, text } => {
                let line = line_of(at);
                let row = line_text(line);
                let trimmed = row.trim_start();
                if trimmed.starts_with("#[") || trimmed.starts_with("#![") {
                    continue;
                }
                let col = at - starts[line - 1];
                let before = row[..col.min(row.len())].trim().to_string();
                let after = row[(col + 1).min(row.len())..].trim().to_string();
                let chain: Vec<String> = stack
                    .iter()
                    .rev()
                    .take_while(|(ch, _)| *ch != b'{')
                    .filter(|(ch, name)| *ch == b'(' && !name.is_empty() && !TRANSLATING.iter().any(|(macro_name, _, _)| *macro_name == name.as_str()))
                    .map(|(_, name)| name.clone())
                    .collect();
                let wrapped = match (stack.last(), commas.last()) {
                    (Some((b'(', name)), Some(&place)) => TRANSLATING
                        .iter()
                        .find(|(macro_name, first, last)| *macro_name == name.as_str() && (*first..=*last).contains(&place))
                        .map(|(macro_name, _, _)| (*macro_name, place)),
                    _ => None,
                };
                out.push(Literal { line, text, chain, before, after, wrapped });
            }
        }
    }
    out
}

/// The source with each `#[cfg(test)]` item blanked: what a test is made of is not what a person reads. The newlines stay, so the
/// lines of what is left are the lines of the file. A test that needs GPUI's test context is marked `#[cfg(all(test, feature =
/// "offscreen"))]` and is just as much a test.
pub(crate) fn without_test_items(source: &str) -> String {
    let once = blank_items_marked(source, "#[cfg(test)]");
    blank_items_marked(&once, "#[cfg(all(test, feature = \"offscreen\"))]")
}

/// `source` with each item that stands under the attribute `mark` blanked (see `without_test_items`).
pub(crate) fn blank_items_marked(source: &str, mark: &str) -> String {
    let bytes = source.as_bytes();
    let mut keep = bytes.to_vec();
    let mut pos = 0;
    while let Some(found) = source[pos..].find(mark) {
        let at = pos + found;
        let line_start = source[..at].rfind('\n').map_or(0, |p| p + 1);
        if !source[line_start..at].trim().is_empty() {
            pos = at + 1;
            continue;
        }
        // Walk from the end of the attribute to the end of the item it is on.
        let from = at + mark.len();
        let mut depth = 0i32;
        let mut parens = 0i32;
        let mut opened = false;
        let mut end = bytes.len();
        for token in Walk::new(&source[from..]) {
            if let Token::Mark { at: m, ch } = token {
                match ch {
                    b'(' | b'[' => parens += 1,
                    b')' | b']' => parens = (parens - 1).max(0),
                    b'{' => {
                        depth += 1;
                        opened = true;
                    }
                    b'}' => {
                        if !opened && depth == 0 {
                            end = from + m;
                            break;
                        }
                        depth -= 1;
                        if opened && depth == 0 {
                            end = from + m + 1;
                            break;
                        }
                    }
                    b';' | b',' if !opened && depth == 0 && parens == 0 => {
                        end = from + m + 1;
                        break;
                    }
                    _ => {}
                }
            }
        }
        for b in &mut keep[at..end] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
        pos = end;
    }
    String::from_utf8(keep).unwrap_or_else(|_| source.to_string())
}
