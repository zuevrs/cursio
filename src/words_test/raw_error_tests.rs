//! One rule of the words, and the scanner that holds it: an `io::Error` is never put bare into a line that a person reads, whether it is a hole of a line (`{error}`) or is made a `String` by `error.to_string()`, which is the same words passed on.
//!
//! What the system says of a failed file, folder, program or socket is `No such file or directory (os error 2)`: a number that says nothing to a
//! person, in the language of the PC and not of the program. `io_words` has the words of a person for it, so a line that tells of such a failure
//! says what was being done and then `io_words::why(&error)` (or `why_at(path, &error)` where the failing call had a path), never `{error}`.
//!
//! The scanner has no types. It reads the code of the program (not a test, not a comment, not a string) for the macros that make a line (`format!`,
//! `tr_f!`, `write!`, `println!` and the like), and for each hole of theirs that is a variable by itself (`{error}`, `{error:?}`, or `{}` with `error`
//! after it) it asks where the variable came from. It is an `io::Error` where the text says so, and only there: the variable is bound by `Err(error)`
//! of a `match` or an `if let` over a call that returns one, or by the closure of a `map_err` (or `unwrap_or_else`, ...) over such a call, or it is
//! given as `error: &io::Error`. A call that is made into a variable first (`let read = if .. { io::read_to_string(..) } else { fs::read_to_string(..) };`)
//! is followed that one step. A call returns an `io::Error` when it is a function of `std::fs` or `std::io`, of a `File` or a socket, a program that is
//! started (`spawn()`, `output`, `status`) or a thread that a `thread::Builder` starts (`spawn(..)`), a method of `Read` or `Write`, a function of a type of this program that is declared to return an `io::Result`
//! (`Line::open`), a function of this program that is, or a function of another module that the file of that module declares so (`os_fs::canonical`,
//! `crate::os_fs::canonical`), a function that a parameter holds and is declared to give one (`connect: impl Fn(bool) -> io::Result<Session>`), or a chain that makes an
//! `io::Error` itself (`Err(io::Error::other(..))`). The other way that the words get into a text, `error.to_string()`,
//! is looked for in the same way, anywhere in the code, and a `String` that is made of the words of `why` has none.
//!
//! What it does not see is not found, and is not said to be fine: an error that went through a method of a type of the program (`line.call(..)`), a function
//! that a variable holds (a `let`, a field), an `Option` or a tuple of results, what a thread gave back, a function that is not declared to return an `io::Result` (or that
//! has a name that the program declares another way somewhere else and is called by that name alone), `?` into another kind of error, or a `write!` that is
//! asked for its error. The places it finds are in `NOT_YET_MENDED`, by file: a table that only shrinks (a place mended takes its number down, a new place
//! cannot be added).
use std::collections::{BTreeMap, BTreeSet};

use super::{Walk, blank_items_marked, is_test_file, without_test_items};

/// The macros that make a line, and how many arguments stand before its text (`write!(out, "..")` has the writer first).
const LINE_MACROS: &[(&str, usize)] = &[("format", 0), ("tr_f", 0), ("print", 0), ("println", 0), ("eprint", 0), ("eprintln", 0), ("write", 1), ("writeln", 1)];

/// The methods that return an `io::Result` on whatever they are called: those of `Read`, `Write` and `Seek`, of a file, a socket and a child program.
const IO_METHODS: &[&str] = &[
    "write_all",
    "write_vectored",
    "flush",
    "read_line",
    "read_to_string",
    "read_to_end",
    "read_exact",
    "sync_all",
    "sync_data",
    "set_len",
    "set_nonblocking",
    "set_read_timeout",
    "set_write_timeout",
    "set_modified",
    "local_addr",
    "peer_addr",
    "accept",
    "shutdown",
    "try_clone",
    "try_wait",
    "wait_with_output",
    "seek",
    "metadata",
    "modified",
    "created",
    "accessed",
    "read_dir",
    "read_link",
    "canonicalize",
    "set_permissions",
];

/// The types whose `open`, `create`, `bind` and `connect` return an `io::Result`.
const IO_TYPES: &[&str] = &["File", "OpenOptions", "TcpListener", "TcpStream", "UdpSocket", "UnixListener", "UnixStream"];

/// What a method does to a `Result` without changing its error.
const KEEPS_THE_ERROR: &[&str] = &["map", "and_then", "inspect", "as_ref", "as_mut"];

/// The methods whose closure is given the error of the `Result` they are called on.
const GIVES_THE_ERROR: &[&str] = &["map_err", "or_else", "unwrap_or_else", "inspect_err", "is_err_and"];

/// The functions that read the words of the system to tell what happened and say it in words of their own: the text that one of them is given is read and not shown
/// (`remote::explain` reads what ssh said).
const READS_THE_TEXT: &[&str] = &["explain"];

/// The files that still put an `io::Error` into a line bare, and in how many places each: what the scanner found when the rule was made, and what it
/// found when it learned to see more, less what has been mended since. The table only goes down: a place that is mended takes its number down (a
/// file with none leaves the table), and a place that is new is a fault whatever the table says.
const NOT_YET_MENDED: &[(&str, usize)] = &[
];

/// A place that puts an `io::Error` into a line bare.
#[derive(Debug, PartialEq)]
pub(super) struct Site {
    pub(super) line: usize,
    /// The variable that is put into the line.
    pub(super) name: String,
    /// The line of the code, with the blanks cut off at both ends.
    pub(super) text: String,
}

/// What the program declares to return an `io::Result`: the names by file, the names that every declaration of the name in the program has so,
/// and by file the variants of an enum that hold an `io::Error` (a name of a variant is the same in other enums).
pub(super) struct Declared {
    in_file: BTreeMap<String, BTreeSet<String>>,
    everywhere: BTreeSet<String>,
    variants: BTreeMap<String, BTreeSet<String>>,
    /// The functions of a type (`Line::open`) that every declaration of them in the program gives an `io::Result`.
    assoc: BTreeSet<String>,
}

/// The code of a source with each comment, string and character blanked to spaces (the newlines stay, so a place has the line it had), and
/// the strings as they read, by the place of their first byte.
struct Masked {
    code: String,
    strings: BTreeMap<usize, String>,
}

fn blank(code: &mut [u8], from: usize, to: usize) {
    let to = to.min(code.len());
    for byte in &mut code[from.min(to)..to] {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

fn mask(source: &str) -> Masked {
    let s = source.as_bytes();
    let n = s.len();
    let mut code = s.to_vec();
    let mut strings = BTreeMap::new();
    let mut i = 0;
    while i < n {
        let c = s[i];
        if c == b'/' && s.get(i + 1) == Some(&b'/') {
            let end = s[i..].iter().position(|b| *b == b'\n').map_or(n, |p| i + p);
            blank(&mut code, i, end);
            i = end;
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
            blank(&mut code, i, j);
            i = j.min(n);
            continue;
        }
        // r"..", r#".."#, br"..", cr".." (not the end of a name such as `bar"`)
        if matches!(c, b'r' | b'b' | b'c') && (i == 0 || !Walk::is_word_byte(s[i - 1])) {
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
                    let stop = (end + close.len()).min(n);
                    strings.insert(i, String::from_utf8_lossy(&s[body..end.min(n)]).into_owned());
                    blank(&mut code, i, stop);
                    code[i] = b'"';
                    code[stop - 1] = b'"';
                    i = stop;
                    continue;
                }
            }
            if c != b'r' && s.get(i + 1) == Some(&b'"') {
                i += 1;
                continue;
            }
        }
        if c == b'"' {
            let mut j = i + 1;
            while j < n && s[j] != b'"' {
                j += if s[j] == b'\\' { 2 } else { 1 };
            }
            let end = j.min(n);
            strings.insert(i, Walk::decode(&s[i + 1..end]));
            blank(&mut code, i + 1, end);
            i = (j + 1).min(n);
            continue;
        }
        if c == b'\'' {
            // A char literal, or a lifetime or a label.
            if s.get(i + 1) == Some(&b'\\') {
                let end = s[i + 2..].iter().position(|b| *b == b'\'').map_or(n, |p| i + 2 + p + 1);
                blank(&mut code, i + 1, end.saturating_sub(1));
                i = end;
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
                blank(&mut code, i + 1, i + 1 + width);
                i += 2 + width;
            } else {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    Masked { code: String::from_utf8(code).unwrap_or_else(|_| source.to_string()), strings }
}

fn skip_blank_forward(code: &[u8], mut at: usize) -> usize {
    while code.get(at).is_some_and(|b| b.is_ascii_whitespace()) {
        at += 1;
    }
    at
}

/// The place just after the last byte before `at` that is not blank.
fn skip_blank_back(code: &[u8], mut at: usize) -> usize {
    while at > 0 && code[at - 1].is_ascii_whitespace() {
        at -= 1;
    }
    at
}

/// The name that ends at `end`.
fn word_ending_at(code: &[u8], end: usize) -> &[u8] {
    let mut start = end;
    while start > 0 && Walk::is_word_byte(code[start - 1]) {
        start -= 1;
    }
    &code[start..end]
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The place of the last whole word `word` in `window`.
fn last_word(window: &[u8], word: &[u8]) -> Option<usize> {
    let mut end = window.len();
    while end >= word.len() {
        let start = end - word.len();
        if &window[start..end] == word && (start == 0 || !Walk::is_word_byte(window[start - 1])) && window.get(end).is_none_or(|b| !Walk::is_word_byte(*b)) {
            return Some(start);
        }
        end -= 1;
    }
    None
}

/// The bracket that closes the one at `open`.
fn matching(code: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in code.iter().enumerate().skip(open) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The bracket that opens the one that closes at `close`, not before `floor`.
fn matching_open(code: &[u8], close: usize, floor: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in (floor..=close).rev() {
        match code[i] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the function that holds `at` begins (its `fn`), or the start of the source.
fn function_start(code: &[u8], at: usize) -> usize {
    let mut i = at.min(code.len());
    while i >= 2 {
        i -= 1;
        if code[i] == b'f' && code[i..].starts_with(b"fn") && code.get(i + 2).is_some_and(|b| b.is_ascii_whitespace()) && (i == 0 || !Walk::is_word_byte(code[i - 1])) {
            return i;
        }
    }
    0
}

/// The type of the `impl` block that the item at `at` is in: `Line` for a function of `impl Line {` and of `impl Drop for Line {`.
fn impl_type_of(code: &[u8], at: usize) -> Option<String> {
    // The brace that opens the block `at` is in.
    let mut depth = 0usize;
    let mut open = None;
    for i in (0..at).rev() {
        match code[i] {
            b'}' => depth += 1,
            b'{' => {
                if depth == 0 {
                    open = Some(i);
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let open = open?;
    // Its header runs from the end of the item before it.
    let start = (0..open).rev().find(|i| matches!(code[*i], b';' | b'}' | b'{')).map_or(0, |i| i + 1);
    let header = text(&code[start..open]);
    let mut at_impl = None;
    for (i, _) in header.match_indices("impl") {
        let before_ok = i == 0 || !Walk::is_word_byte(header.as_bytes()[i - 1]);
        let after_ok = header.as_bytes().get(i + 4).is_some_and(|b| b.is_ascii_whitespace() || *b == b'<');
        if before_ok && after_ok {
            at_impl = Some(i + 4);
            break;
        }
    }
    let mut rest = header[at_impl?..].trim_start();
    // The generics of the block: `impl<T: Foo> Line<T>`.
    if rest.starts_with('<') {
        let mut depth = 0usize;
        let end = rest.char_indices().find(|(_, c)| {
            match c {
                '<' => depth += 1,
                '>' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0
        })?;
        rest = rest[end.0 + 1..].trim_start();
    }
    // `impl Trait for Type`: the type is after the `for`.
    if let Some(at) = rest.find(" for ") {
        rest = rest[at + 5..].trim_start();
    }
    let rest = rest.trim_start_matches('&').trim_start();
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).unwrap_or(rest.len());
    let path = &rest[..end];
    let name = path.rsplit("::").next().unwrap_or("");
    (!name.is_empty()).then(|| name.to_string())
}

/// What the program declares, from one file's code: each function by name, whether it gives an `io::Result` (or an `io::Error`), and the type of the `impl`
/// block that it is in, if it is in one.
fn signatures(code: &str) -> Vec<(String, bool, Option<String>)> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    for (p, _) in code.match_indices("fn ") {
        if p > 0 && Walk::is_word_byte(bytes[p - 1]) {
            continue;
        }
        let name_start = skip_blank_forward(bytes, p + 2);
        let mut name_end = name_start;
        while name_end < bytes.len() && Walk::is_word_byte(bytes[name_end]) {
            name_end += 1;
        }
        if name_end == name_start {
            continue;
        }
        let mut angle = 0usize;
        let mut open = None;
        for (i, b) in bytes.iter().enumerate().skip(name_end) {
            match b {
                b'<' => angle += 1,
                b'>' if bytes[i - 1] != b'-' => angle = angle.saturating_sub(1),
                b'(' if angle == 0 => {
                    open = Some(i);
                    break;
                }
                b'{' | b';' => break,
                _ => {}
            }
        }
        let Some(close) = open.and_then(|open| matching(bytes, open)) else { continue };
        let after = skip_blank_forward(bytes, close + 1);
        let io = bytes[after.min(bytes.len())..].starts_with(b"->") && {
            let end = (after..bytes.len()).find(|i| matches!(bytes[*i], b'{' | b';')).unwrap_or(bytes.len());
            contains(&bytes[after..end], b"io::Result") || contains(&bytes[after..end], b"io::Error")
        };
        out.push((text(&bytes[name_start..name_end]), io, impl_type_of(bytes, p)));
    }
    out
}

/// The names of the parameters that hold a function that returns an `io::Result` (`connect: impl Fn(bool) -> std::io::Result<Session>`): a call of one gives an `io::Error`.
fn closure_names(code: &str) -> BTreeSet<String> {
    let bytes = code.as_bytes();
    let mut out = BTreeSet::new();
    for keyword in ["Fn(", "FnMut(", "FnOnce("] {
        for (p, _) in code.match_indices(keyword) {
            if p > 0 && Walk::is_word_byte(bytes[p - 1]) {
                continue;
            }
            let Some(close) = matching(bytes, p + keyword.len() - 1) else { continue };
            let after = skip_blank_forward(bytes, close + 1);
            if !bytes[after.min(bytes.len())..].starts_with(b"->") {
                continue;
            }
            let mut angle = 0usize;
            let mut end = bytes.len();
            for (i, b) in bytes.iter().enumerate().skip(after + 2) {
                match b {
                    b'<' => angle += 1,
                    b'>' => angle = angle.saturating_sub(1),
                    b',' | b')' | b'{' | b';' if angle == 0 => {
                        end = i;
                        break;
                    }
                    _ => {}
                }
            }
            if !(contains(&bytes[after..end], b"io::Result") || contains(&bytes[after..end], b"io::Error")) {
                continue;
            }
            // The name that the type is given to: the word before the `:` that stands before the type (`connect: impl Fn(..)`, `write: &mut dyn FnMut(..)`).
            let floor = p.saturating_sub(40);
            let Some(colon) = (floor..p).rev().find(|i| bytes[*i] == b':' && bytes.get(i + 1) != Some(&b':') && (*i == 0 || bytes[i - 1] != b':')) else { continue };
            if !bytes[colon + 1..p].iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'&' | b'<' | b' ')) {
                continue;
            }
            let name = word_ending_at(bytes, skip_blank_back(bytes, colon));
            if !name.is_empty() {
                out.insert(text(name));
            }
        }
    }
    out
}
/// The variants that hold an `io::Error`: `Io(io::Error)`, `Io(std::io::Error)`.
fn io_variants(code: &str) -> BTreeSet<String> {
    let bytes = code.as_bytes();
    let mut out = BTreeSet::new();
    for (p, _) in code.match_indices("io::Error") {
        let mut b = skip_blank_back(bytes, p);
        while b >= 2 && &bytes[b - 2..b] == b"::" {
            b = skip_blank_back(bytes, b - 2 - word_ending_at(bytes, b - 2).len());
        }
        if b > 0 && bytes[b - 1] == b'&' {
            b = skip_blank_back(bytes, b - 1);
        }
        let after = skip_blank_forward(bytes, p + "io::Error".len());
        if b > 0 && bytes[b - 1] == b'(' && bytes.get(after) == Some(&b')') {
            let name = word_ending_at(bytes, skip_blank_back(bytes, b - 1));
            if name.first().is_some_and(|c| c.is_ascii_uppercase()) {
                out.insert(text(name));
            }
        }
    }
    out
}

pub(super) fn declared(sources: &[(&str, String)]) -> Declared {
    let mut in_file: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut with_io: BTreeSet<String> = BTreeSet::new();
    let mut without_io: BTreeSet<String> = BTreeSet::new();
    let mut assoc_with_io: BTreeSet<String> = BTreeSet::new();
    let mut assoc_without_io: BTreeSet<String> = BTreeSet::new();
    let mut variants = BTreeMap::new();
    for (path, source) in sources {
        let masked = mask(source);
        let mut here = BTreeSet::new();
        let mut elsewhere = BTreeSet::new();
        for (name, io, owner) in signatures(&masked.code) {
            if let Some(owner) = owner {
                let key = format!("{owner}::{name}");
                if io {
                    assoc_with_io.insert(key);
                } else {
                    assoc_without_io.insert(key);
                }
            }
            if io {
                here.insert(name.clone());
                with_io.insert(name);
            } else {
                elsewhere.insert(name.clone());
                without_io.insert(name);
            }
        }
        // In a file, a name that is declared both ways is not said to be an io function.
        here.retain(|name| !elsewhere.contains(name));
        in_file.insert(path.to_string(), here);
        variants.insert(path.to_string(), io_variants(&masked.code));
    }
    let everywhere = with_io.difference(&without_io).cloned().collect();
    let assoc = assoc_with_io.difference(&assoc_without_io).cloned().collect();
    Declared { in_file, everywhere, variants, assoc }
}

/// One link of a chain of calls: `File::open(p)` is `open` with the path `File::`, `.map(f)` is a method.
struct Elem {
    name: String,
    path: String,
    method: bool,
    /// The parentheses hold something (`read(&mut buffer)`, not `read()`).
    args: bool,
    /// A name with no call: a variable (or a field), where the chain begins.
    variable: bool,
    at: usize,
}

enum Bound {
    /// The name is an `io::Error`.
    Io,
    /// The name is bound here to something that is not known to be one.
    Other,
    /// The name is the error of a `Result` that the text does not tell the kind of: it is one only if the code asks it its `io::ErrorKind`.
    Unknown,
    /// The place is no binding of the name: the search goes on.
    Use,
}

/// What binds a name at a place, and how far it holds: up to the last byte of the block of an `if let`, of the arm of a `match` or of the closure
/// that the name is bound for (a binding that has ended before the line that is asked about is no binding of it).
struct Binding {
    kind: Bound,
    until: usize,
}

impl Binding {
    fn of(kind: Bound) -> Binding {
        Binding { kind, until: usize::MAX }
    }

    fn until(kind: Bound, until: usize) -> Binding {
        Binding { kind, until }
    }
}

struct Scan<'a> {
    code: &'a [u8],
    declared: &'a Declared,
    /// The functions this file declares with an `io::Result`, and the variants it declares that hold an `io::Error`.
    file: Option<&'a BTreeSet<String>>,
    variants: Option<&'a BTreeSet<String>>,
}

impl Scan<'_> {
    fn is_declared(&self, name: &str) -> bool {
        self.file.is_some_and(|names| names.contains(name)) || self.declared.everywhere.contains(name)
    }

    /// Whether `name` is a parameter of the function that the place `at` is in, whose type is a function that gives an `io::Result`.
    fn is_closure_param(&self, name: &str, at: usize) -> bool {
        let start = function_start(self.code, at);
        let end = (start..at.min(self.code.len())).find(|i| self.code[*i] == b'{').unwrap_or(at);
        closure_names(&String::from_utf8_lossy(&self.code[start..end])).contains(name)
    }
    /// Whether the variable `name`, as it stands at `at`, is an `io::Error`, by the nearest place before it that binds it.
    fn is_io_error(&self, name: &str, at: usize) -> bool {
        let floor = function_start(self.code, at);
        let mut end = at;
        while let Some(p) = last_word(&self.code[floor..end], name.as_bytes()) {
            let p = floor + p;
            end = p;
            let found = self.binding(p, name, floor);
            if at > found.until {
                continue;
            }
            match found.kind {
                Bound::Io => return true,
                Bound::Other => return false,
                Bound::Unknown => return self.asked_its_kind(name, floor, at),
                Bound::Use => {}
            }
        }
        false
    }

    /// How far the bindings of a pattern that ends at `from` hold: the body of the arm that `=>` follows it with, or the block of the `if let` that `=` does.
    fn scope_after_pattern(&self, from: usize) -> usize {
        let code = self.code;
        let mut depth = 0usize;
        for i in from..code.len() {
            match code[i] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                b'=' if depth == 0 && code.get(i + 1) == Some(&b'>') => return self.arm_scope(i + 2),
                b'=' if depth == 0 && code.get(i + 1) != Some(&b'=') && !matches!(code[i - 1], b'=' | b'!' | b'<' | b'>') => return self.block_scope(i + 1),
                b'{' | b'}' | b';' if depth == 0 => return usize::MAX,
                _ => {}
            }
        }
        usize::MAX
    }

    /// The end of the body of an arm that begins at `from`: its block, or the expression up to the comma that ends the arm (or the brace that ends the `match`).
    fn arm_scope(&self, from: usize) -> usize {
        let code = self.code;
        let start = skip_blank_forward(code, from);
        if code.get(start) == Some(&b'{') {
            return matching(code, start).unwrap_or(usize::MAX);
        }
        let mut depth = 0usize;
        for (i, &byte) in code.iter().enumerate().skip(start) {
            match byte {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' if depth == 0 => return i,
                b')' | b']' | b'}' => depth -= 1,
                b',' if depth == 0 => return i,
                _ => {}
            }
        }
        usize::MAX
    }

    /// The end of the block that an `if let`, a `while let` or a `for` has after what it is over (`from` is where that begins); for a `let` that has no block, the end
    /// of the block it stands in.
    fn block_scope(&self, from: usize) -> usize {
        let code = self.code;
        let mut depth = 0usize;
        for i in from..code.len() {
            match code[i] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                b'{' if depth == 0 => return matching(code, i).unwrap_or(usize::MAX),
                b';' if depth == 0 => return self.enclosing_close(i),
                _ => {}
            }
        }
        usize::MAX
    }

    /// The first `}` after `from` that closes a block that `from` is in.
    fn enclosing_close(&self, from: usize) -> usize {
        let mut depth = 0usize;
        for i in from..self.code.len() {
            match self.code[i] {
                b'{' => depth += 1,
                b'}' if depth == 0 => return i,
                b'}' => depth -= 1,
                _ => {}
            }
        }
        usize::MAX
    }

    /// Whether the code, between `floor` and `at`, compares what `name.kind()` says with an `io::ErrorKind`: then it is an `io::Error`.
    fn asked_its_kind(&self, name: &str, floor: usize, at: usize) -> bool {
        let asked = format!("{name}.kind()");
        let window = &self.code[floor..at];
        window.windows(asked.len()).enumerate().any(|(i, w)| {
            let from = i + asked.len();
            w == asked.as_bytes() && contains(&window[from..(from + 60).min(window.len())], b"ErrorKind")
        })
    }

    /// Whether the variable `name`, as it stands at `at`, is given as an `io::Result` (or an `io::Error`) where the function takes it.
    fn is_typed_io(&self, name: &str, at: usize) -> bool {
        let code = self.code;
        let floor = function_start(code, at);
        let mut end = at;
        while let Some(p) = last_word(&code[floor..end], name.as_bytes()) {
            let p = floor + p;
            let after = skip_blank_forward(code, p + name.len());
            if code.get(after) == Some(&b':') && code.get(after + 1) != Some(&b':') {
                let stop = (after + 1..code.len()).find(|i| matches!(code[*i], b',' | b')' | b'|' | b'{' | b'=' | b';')).unwrap_or(code.len());
                return contains(&code[after + 1..stop], b"io::Result") || contains(&code[after + 1..stop], b"io::Error");
            }
            end = p;
        }
        false
    }

    fn binding(&self, p: usize, name: &str, floor: usize) -> Binding {
        let code = self.code;
        let after = skip_blank_forward(code, p + name.len());
        let before = skip_blank_back(code, p);
        let prev = if before > 0 { code[before - 1] } else { 0 };
        let next = code.get(after).copied().unwrap_or(0);
        if prev == b'.' {
            return Binding::of(Bound::Use);
        }
        if prev == b'(' && next == b')' {
            let word = word_ending_at(code, before - 1);
            if word == b"Err" {
                return self.err_pattern(before - 1 - word.len(), after + 1, floor);
            }
            // A variant in a pattern binds what it holds; a variant that is made, or a call, only uses the name.
            if word.first().is_some_and(|c| c.is_ascii_uppercase()) && pattern_ends_at(code, after + 1) {
                let kind = if self.variants.is_some_and(|names| names.contains(&text(word))) { Bound::Io } else { Bound::Other };
                return Binding::until(kind, self.scope_after_pattern(after + 1));
            }
            return Binding::of(Bound::Use);
        }
        // A parameter of a closure: `|error|`, `|&error|`, `move |error|`, `|error: io::Error|`.
        let mut b = before;
        loop {
            if b > 0 && code[b - 1] == b'&' {
                b = skip_blank_back(code, b - 1);
                continue;
            }
            let w = word_ending_at(code, b);
            if w == b"mut" || w == b"ref" {
                b = skip_blank_back(code, b - w.len());
                continue;
            }
            break;
        }
        if b > 0 && code[b - 1] == b'|' && (next == b'|' || next == b':') {
            if next == b':' {
                return Binding::of(typed(code, after));
            }
            return self.closure_parameter(b - 1, floor);
        }
        // A parameter of the function: `error: &io::Error`.
        if next == b':' && code.get(after + 1) != Some(&b':') && matches!(prev, b'(' | b',') {
            let close = (floor..code.len()).find(|i| code[*i] == b'(').and_then(|open| matching(code, open));
            if close.is_some_and(|close| p < close) {
                return Binding::of(typed(code, after));
            }
        }
        let w = word_ending_at(code, before);
        if w == b"let" || (w == b"mut" && word_ending_at(code, skip_blank_back(code, before - w.len())) == b"let") {
            return Binding::until(Bound::Other, self.enclosing_close(p));
        }
        if w == b"for" {
            return Binding::until(Bound::Other, self.block_scope(p));
        }
        Binding::of(Bound::Use)
    }

    /// The closure whose first bar is at `open_bar`: it gives the error to its parameter when it is the argument of `map_err` and the like, and
    /// then the parameter is what the call it is called on returns as its error. The parameter holds up to the end of that call.
    fn closure_parameter(&self, open_bar: usize, floor: usize) -> Binding {
        let code = self.code;
        let mut b = skip_blank_back(code, open_bar);
        if word_ending_at(code, b) == b"move" {
            b = skip_blank_back(code, b - 4);
        }
        if b == 0 || code[b - 1] != b'(' {
            return Binding::of(Bound::Other);
        }
        let until = matching(code, b - 1).unwrap_or(usize::MAX);
        let callee_end = skip_blank_back(code, b - 1);
        let callee = word_ending_at(code, callee_end);
        let dot = skip_blank_back(code, callee_end - callee.len());
        if dot == 0 || code[dot - 1] != b'.' || !GIVES_THE_ERROR.contains(&text(callee).as_str()) {
            return Binding::until(Bound::Other, until);
        }
        Binding::until(if self.io_result(floor, dot - 1) { Bound::Io } else { Bound::Other }, until)
    }

    /// `Err(error)` at `err_at` (the pattern ends before `after`): the error of what a `match` or an `if let` is over.
    fn err_pattern(&self, err_at: usize, after: usize, floor: usize) -> Binding {
        let code = self.code;
        let before = skip_blank_back(code, err_at);
        let next = skip_blank_forward(code, after);
        let rest = &code[next.min(code.len())..];
        let until = self.scope_after_pattern(after);
        // `Some(Err(error))`: the error of an inner Result, which is not followed.
        if before > 0 && code[before - 1] == b'(' {
            return if pattern_ends_at(code, after) { Binding::until(Bound::Other, until) } else { Binding::of(Bound::Use) };
        }
        if word_ending_at(code, before) == b"let" {
            if rest.starts_with(b"=") && !rest.starts_with(b"==") && !rest.starts_with(b"=>") {
                let from = next + 1;
                let to = scrutinee_end(code, from);
                return Binding::until(if self.io_result(from, to) { Bound::Io } else { Bound::Unknown }, until);
            }
            return Binding::until(Bound::Other, until);
        }
        if rest.starts_with(b"=>") || rest.starts_with(b"if ") {
            let kind = match self.scrutinee_of_arm(err_at, floor) {
                Some((from, to)) if self.io_result(from, to) => Bound::Io,
                _ => Bound::Unknown,
            };
            return Binding::until(kind, until);
        }
        Binding::of(Bound::Use)
    }

    /// What the `match` is over, whose arm begins at `arm_at`.
    fn scrutinee_of_arm(&self, arm_at: usize, floor: usize) -> Option<(usize, usize)> {
        let code = self.code;
        let mut depth = 0usize;
        let mut open = None;
        for i in (floor..arm_at).rev() {
            match code[i] {
                b'}' => depth += 1,
                b'{' => {
                    if depth == 0 {
                        open = Some(i);
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        let head = skip_blank_back(code, open?);
        let low = head.saturating_sub(600).max(floor);
        let window = &code[low..head];
        let m = last_word(window, b"match")?;
        if window[m + 5..].iter().any(|b| matches!(b, b';' | b'{' | b'}')) {
            return None;
        }
        Some((low + m + 5, head))
    }

    /// The links of the chain of calls that `code[from..to]` is, the last first, as far back as they are known.
    fn chain(&self, from: usize, to: usize) -> Vec<Elem> {
        let code = self.code;
        let mut out = Vec::new();
        let mut end = skip_blank_back(code, to).max(from);
        while end > from {
            end = skip_blank_back(code, end).max(from);
            if end <= from {
                break;
            }
            match code[end - 1] {
                b')' => {
                    let Some(open) = matching_open(code, end - 1, from) else { break };
                    let args = code[open + 1..end - 1].iter().any(|b| !b.is_ascii_whitespace());
                    let mut name_end = skip_blank_back(code, open);
                    // A turbofish: `parse::<u32>(`.
                    if name_end > from && code[name_end - 1] == b'>' {
                        let mut depth = 0usize;
                        let mut i = name_end;
                        while i > from {
                            i -= 1;
                            match code[i] {
                                b'>' => depth += 1,
                                b'<' => {
                                    depth = depth.saturating_sub(1);
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                        name_end = skip_blank_back(code, i);
                        if name_end >= 2 && &code[name_end - 2..name_end] == b"::" {
                            name_end -= 2;
                        }
                    }
                    let name = word_ending_at(code, name_end);
                    if name.is_empty() || name_end - name.len() < from {
                        break;
                    }
                    let name_start = name_end - name.len();
                    let mut path_start = name_start;
                    while path_start >= from + 2 && &code[path_start - 2..path_start] == b"::" {
                        let segment = word_ending_at(code, path_start - 2);
                        if segment.is_empty() {
                            break;
                        }
                        path_start = path_start - 2 - segment.len();
                    }
                    let before = skip_blank_back(code, path_start).max(from);
                    let method = before > from && code[before - 1] == b'.';
                    out.push(Elem { name: text(name), path: text(&code[path_start..name_start]), method, args, variable: false, at: name_start });
                    if !method {
                        break;
                    }
                    end = before - 1;
                }
                // A variable, or a field: what it was given as tells it; a `?` or anything else tells nothing.
                c if Walk::is_word_byte(c) => {
                    let name = word_ending_at(code, end);
                    out.push(Elem { name: text(name), path: String::new(), method: false, args: false, variable: true, at: end - name.len() });
                    break;
                }
                _ => break,
            }
        }
        out
    }

    /// Whether `code[from..to]` is a `Result` whose error is an `io::Error`, by the last call of its chain that makes it.
    fn io_result(&self, from: usize, to: usize) -> bool {
        let chain = self.chain(from, to);
        // An `io::Error` that the chain makes itself (`.unwrap_or_else(|_| Err(io::Error::other("..")))`, `.ok_or_else(|| io::Error::new(..))`) is what its error is.
        let begins = chain.last().map_or(to, |elem| elem.at);
        if contains(&self.code[begins.min(to)..to], b"io::Error::") {
            return true;
        }
        for elem in &chain {
            if elem.method && KEEPS_THE_ERROR.contains(&elem.name.as_str()) {
                continue;
            }
            if elem.variable {
                return self.is_typed_io(&elem.name, elem.at) || self.is_made_io(&elem.name, elem.at);
            }
            return self.returns_io(elem, &chain);
        }
        false
    }

    /// Whether the variable `name`, as it stands at `at`, was made by a `let` of this function from a `Result` whose error is an `io::Error` (or from an `if`
    /// whose every block ends so): the last `let` of the name before `at` tells it.
    fn is_made_io(&self, name: &str, at: usize) -> bool {
        let code = self.code;
        let floor = function_start(code, at);
        let mut end = at;
        while let Some(p) = last_word(&code[floor..end], name.as_bytes()) {
            let p = floor + p;
            end = p;
            let before = skip_blank_back(code, p);
            let w = word_ending_at(code, before);
            let by_let = w == b"let" || (w == b"mut" && word_ending_at(code, skip_blank_back(code, before - w.len())) == b"let");
            if !by_let {
                continue;
            }
            let after = skip_blank_forward(code, p + name.len());
            if code.get(after) == Some(&b':') && code.get(after + 1) != Some(&b':') {
                let stop = (after + 1..code.len()).find(|i| matches!(code[*i], b'=' | b';')).unwrap_or(code.len());
                return contains(&code[after + 1..stop], b"io::Result") || contains(&code[after + 1..stop], b"io::Error");
            }
            if code.get(after) != Some(&b'=') || code.get(after + 1) == Some(&b'=') {
                return false;
            }
            let from = skip_blank_forward(code, after + 1);
            let to = self.statement_end(from);
            return self.is_io_value(from, to);
        }
        false
    }

    /// The end of the expression that begins at `from` and ends at the `;` of its statement.
    fn statement_end(&self, from: usize) -> usize {
        let code = self.code;
        let mut depth = 0usize;
        for i in from..code.len() {
            match code[i] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' if depth == 0 => return skip_blank_back(code, i),
                b')' | b']' | b'}' => depth -= 1,
                b';' if depth == 0 => return skip_blank_back(code, i),
                _ => {}
            }
        }
        code.len()
    }

    /// Whether the expression `code[from..to]` is an `io::Result`: a chain of calls, or an `if` of which every block ends in one.
    fn is_io_value(&self, from: usize, to: usize) -> bool {
        let code = self.code;
        if !code[from..to].starts_with(b"if ") {
            return self.io_result(from, to);
        }
        let mut at = from;
        loop {
            let Some(open) = (at..to).find(|i| code[*i] == b'{') else { return false };
            let Some(close) = matching(code, open) else { return false };
            let tail = (open + 1..close).rev().find(|i| code[*i] == b';').map_or(open + 1, |i| i + 1);
            let tail = skip_blank_forward(code, tail);
            if !self.io_result(tail, skip_blank_back(code, close)) {
                return false;
            }
            let rest = skip_blank_forward(code, close + 1);
            if rest >= to || !code[rest..].starts_with(b"else") {
                return false;
            }
            let next = skip_blank_forward(code, rest + 4);
            if code.get(next) == Some(&b'{') {
                let Some(last) = matching(code, next) else { return false };
                let tail = (next + 1..last).rev().find(|i| code[*i] == b';').map_or(next + 1, |i| i + 1);
                return self.io_result(skip_blank_forward(code, tail), skip_blank_back(code, last));
            }
            at = next;
        }
    }

    fn returns_io(&self, elem: &Elem, chain: &[Elem]) -> bool {
        let name = elem.name.as_str();
        if elem.method {
            return match name {
                // `spawn` with nothing in its parentheses is the start of a program; a thread that is started with the function it runs gives an `io::Result` only from a `Builder`
                // (`std::thread::spawn` panics where the system has no thread to give), and that is read too.
                "spawn" | "output" | "status" => {
                    (name == "spawn" && !elem.args)
                        || (name == "spawn" && chain.iter().any(|e| e.path.ends_with("Builder::") && e.name == "new"))
                        || chain.iter().any(|e| {
                            e.path.contains("Command")
                                || matches!(e.name.as_str(), "arg" | "args" | "current_dir" | "env" | "envs" | "env_remove" | "env_clear" | "stdin" | "stdout" | "stderr")
                        })
                }
                "open" => chain.iter().any(|e| e.path.contains("OpenOptions") || matches!(e.name.as_str(), "read" | "write" | "append" | "create" | "create_new" | "truncate")),
                "read" | "write" => elem.args || self.is_declared(name),
                _ => IO_METHODS.contains(&name) || self.is_declared(name),
            };
        }
        let path = elem.path.as_str();
        // A call of a parameter of the function it is in, whose type gives an io::Result (`connect(false)` of `connect: impl Fn(bool) -> io::Result<Session>`).
        if path.is_empty() && self.is_closure_param(name, elem.at) {
            return true;
        }
        if path == "fs::" || path.ends_with("::fs::") {
            return true;
        }
        if IO_TYPES.iter().any(|t| path == format!("{t}::") || path.ends_with(&format!("::{t}::"))) && matches!(name, "open" | "create" | "create_new" | "bind" | "connect" | "connect_timeout" | "pair") {
            return true;
        }
        if (path == "env::" || path.ends_with("::env::")) && matches!(name, "current_dir" | "current_exe" | "set_current_dir") {
            return true;
        }
        if path == "io::" || path.ends_with("::io::") {
            return matches!(name, "copy" | "read_to_string");
        }
        // A function of a type that the program declares (`Line::open`), by the type that stands before it.
        if let Some(owner) = path.strip_suffix("::").and_then(|path| path.rsplit("::").next())
            && !owner.is_empty()
            && self.declared.assoc.contains(&format!("{owner}::{name}"))
        {
            return true;
        }
        // A function of another module, by the module that stands before it (os_fs::canonical, crate::os_fs::canonical): the file of that module declares it
        // with an io::Result.
        if let Some(module) = path.strip_suffix("::").and_then(|path| path.rsplit("::").next())
            && !matches!(module, "" | "super" | "self" | "crate")
        {
            let (flat, nested) = (format!("/{module}.rs"), format!("/{module}/mod.rs"));
            let files: Vec<&BTreeSet<String>> =
                self.declared.in_file.iter().filter(|(file, _)| file.ends_with(&flat) || file.ends_with(&nested)).map(|(_, names)| names).collect();
            if !files.is_empty() && files.iter().all(|names| names.contains(name)) {
                return true;
            }
        }
        self.is_declared(name)
    }
}

/// Whether the place `at` is in the arguments of a call of one of `READS_THE_TEXT`: the innermost bracket that is open there is the one that follows its name.
fn is_read_by_a_function(code: &[u8], at: usize) -> bool {
    let mut depth = 0usize;
    for i in (0..at.min(code.len())).rev() {
        match code[i] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth == 0 => {
                return code[i] == b'(' && READS_THE_TEXT.iter().any(|name| word_ending_at(code, skip_blank_back(code, i)) == name.as_bytes());
            }
            b'(' | b'[' | b'{' => depth -= 1,
            b';' if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

/// Whether a pattern, and not an expression, ends at `at`: what follows it, past the brackets that close the tuple it is in, is `=>`, `|`, a
/// guard or the `=` of a `let`.
fn pattern_ends_at(code: &[u8], at: usize) -> bool {
    let mut i = at;
    while code.get(i).is_some_and(|b| b.is_ascii_whitespace() || matches!(b, b')' | b']' | b',')) {
        i += 1;
    }
    let rest = &code[i.min(code.len())..];
    rest.starts_with(b"=>") || rest.starts_with(b"if ") || (rest.starts_with(b"|") && !rest.starts_with(b"||")) || (rest.starts_with(b"=") && !rest.starts_with(b"=="))
}

/// A binding with a type: `io::Error` (also `&io::Error`, `std::io::Error`) is what is wanted, any other type is not.
fn typed(code: &[u8], colon: usize) -> Bound {
    let stop = (colon + 1..code.len()).find(|i| matches!(code[*i], b',' | b')' | b'|' | b'{' | b'=' | b';')).unwrap_or(code.len());
    if contains(&code[colon + 1..stop], b"io::Error") { Bound::Io } else { Bound::Other }
}

/// Where what an `if let` or `while let` is over ends: at its block.
fn scrutinee_end(code: &[u8], from: usize) -> usize {
    let mut depth = 0usize;
    for (i, b) in code.iter().enumerate().skip(from) {
        match b {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b'{' | b';' if depth == 0 => return skip_blank_back(code, i),
            // `if let Err(error) = call() && other`
            b'&' if depth == 0 && code.get(i + 1) == Some(&b'&') => return skip_blank_back(code, i),
            _ => {}
        }
    }
    code.len()
}

/// The holes of a format string: what each names, or nothing for `{}`.
#[derive(Debug, PartialEq)]
enum Hole {
    Next,
    At(usize),
    Name(String),
}

fn holes(format: &str) -> Vec<Hole> {
    let chars: Vec<char> = format.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' if chars.get(i + 1) == Some(&'{') => i += 2,
            '}' if chars.get(i + 1) == Some(&'}') => i += 2,
            '{' => {
                let end = chars[i..].iter().position(|c| *c == '}').map_or(chars.len(), |p| i + p);
                let inner: String = chars[i + 1..end].iter().collect();
                let name = inner.split(':').next().unwrap_or("").trim();
                out.push(if name.is_empty() {
                    Hole::Next
                } else if let Ok(at) = name.parse() {
                    Hole::At(at)
                } else {
                    Hole::Name(name.to_string())
                });
                i = end + 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// The arguments of the call whose brackets are at `open` and `close`, each as the range of its code with the blanks cut off.
fn arguments(code: &[u8], open: usize, close: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = open + 1;
    for (i, &byte) in code.iter().enumerate().take(close).skip(open + 1) {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push((start, i));
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push((start, close));
    out.into_iter()
        .map(|(a, b)| {
            let a = skip_blank_forward(code, a).min(b);
            (a, skip_blank_back(code, b).max(a))
        })
        .filter(|(a, b)| a < b)
        .collect()
}

/// An argument written `name = value`: the name and the value.
fn named(argument: &str) -> Option<(&str, &str)> {
    let (name, value) = argument.split_once('=')?;
    let name = name.trim();
    let is_name = !name.is_empty() && name.bytes().all(Walk::is_word_byte) && !name.as_bytes()[0].is_ascii_digit();
    (is_name && !value.starts_with('=') && !value.starts_with('>')).then_some((name, value.trim()))
}

/// What an argument is when it is a name and nothing else (`error`, `&error`, `*error`).
fn bare_name(expression: &str) -> Option<&str> {
    let t = expression.trim().trim_start_matches(['&', '*']).trim_start();
    let t = t.strip_prefix("mut ").unwrap_or(t).trim();
    let is_name = !t.is_empty() && t.bytes().all(Walk::is_word_byte) && !t.as_bytes()[0].is_ascii_digit();
    (is_name && !matches!(t, "self" | "true" | "false" | "None")).then_some(t)
}

/// The places of one source (its code, with the test items taken out) that put an `io::Error` into a line bare.
pub(super) fn sites_in(path: &str, source: &str, declared: &Declared) -> Vec<Site> {
    if !source.contains('!') && !source.contains(".to_string()") {
        return Vec::new();
    }
    let masked = mask(source);
    let code = masked.code.as_bytes();
    let mut starts = vec![0usize];
    starts.extend(source.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
    let scan = Scan { code, declared, file: declared.in_file.get(path), variants: declared.variants.get(path) };
    let mut out: Vec<Site> = Vec::new();
    for (bang, _) in masked.code.match_indices('!') {
        let open = skip_blank_forward(code, bang + 1);
        if !matches!(code.get(open), Some(b'(' | b'[' | b'{')) {
            continue;
        }
        let name = word_ending_at(code, bang);
        let Some(&(_, skip)) = LINE_MACROS.iter().find(|(macro_name, _)| macro_name.as_bytes() == name) else { continue };
        let Some(close) = matching(code, open) else { continue };
        let args = arguments(code, open, close);
        let Some(&(first, _)) = args.get(skip) else { continue };
        let Some(format) = masked.strings.get(&first) else { continue };
        let mut positional = Vec::new();
        let mut by_name = BTreeMap::new();
        for (a, b) in &args[skip + 1..] {
            let argument = String::from_utf8_lossy(&code[*a..*b]).into_owned();
            match named(&argument) {
                Some((key, value)) => {
                    by_name.insert(key.to_string(), value.to_string());
                }
                None => positional.push(argument),
            }
        }
        let at = bang - name.len();
        let mut next = 0;
        for hole in holes(format) {
            let expression = match hole {
                Hole::Next => {
                    next += 1;
                    positional.get(next - 1).cloned()
                }
                Hole::At(k) => positional.get(k).cloned(),
                Hole::Name(key) => Some(by_name.get(&key).cloned().unwrap_or(key)),
            };
            let Some(expression) = expression else { continue };
            let Some(variable) = bare_name(&expression) else { continue };
            let line = starts.partition_point(|s| *s <= at);
            if out.iter().any(|site| site.line == line && site.name == variable) {
                continue;
            }
            if scan.is_io_error(variable, at) {
                let row = &source[starts[line - 1]..starts.get(line).copied().unwrap_or(source.len())];
                out.push(Site { line, name: variable.to_string(), text: row.trim().to_string() });
            }
        }
    }
    // The words of the system made into a String (error.to_string()), which is passed on and said as it is.
    for (dot, _) in masked.code.match_indices(".to_string()") {
        let name = word_ending_at(code, dot);
        let start = dot - name.len();
        if name.is_empty() || name[0].is_ascii_digit() || (start > 0 && matches!(code[start - 1], b'.' | b':')) {
            continue;
        }
        let variable = text(name);
        let line = starts.partition_point(|s| *s <= start);
        if out.iter().any(|site| site.line == line && site.name == variable) || is_read_by_a_function(code, start) {
            continue;
        }
        if scan.is_io_error(&variable, start) {
            let row = &source[starts[line - 1]..starts.get(line).copied().unwrap_or(source.len())];
            out.push(Site { line, name: variable, text: row.trim().to_string() });
        }
    }
    out
}

/// The attributes of the tests that only a kind of PC or a build of the window compiles, which `without_test_items` does not take out
/// (it takes out `#[cfg(test)]` and the tests of the offscreen build).
const TESTS_OF_ONE_KIND_OF_PC: &[&str] = &[
    "#[cfg(all(test, windows))]",
    "#[cfg(all(test, unix))]",
    "#[cfg(all(test, target_os = \"macos\"))]",
    "#[cfg(all(test, feature = \"gui\"))]",
    "#[cfg(all(test, feature = \"offscreen\", unix))]",
    "#[cfg(all(test, feature = \"offscreen\", not(windows)))]",
    "#[cfg(all(test, feature = \"offscreen\", windows))]",
    "#[cfg(all(test, feature = \"offscreen\", target_os = \"macos\"))]",
    "#[cfg(all(test, windows, feature = \"offscreen\"))]",
];

/// The code of a source with its tests blanked, of whatever kind of PC they are for.
fn without_tests(source: &str) -> String {
    TESTS_OF_ONE_KIND_OF_PC.iter().fold(without_test_items(source), |code, mark| blank_items_marked(&code, mark))
}

/// The sources the rule reads: the code of the program, with the test items blanked.
fn program() -> Vec<(&'static str, String)> {
    crate::testkit::sources::by_path()
        .iter()
        .filter(|(path, _)| !is_test_file(path) && !path.starts_with("src/testkit/"))
        .map(|(path, source)| (*path, without_tests(source)))
        .collect()
}

/// Every place of the program that puts an `io::Error` into a line bare, by file.
pub(super) fn found() -> BTreeMap<String, Vec<Site>> {
    let sources = program();
    let declared = declared(&sources);
    let mut out = BTreeMap::new();
    for (path, source) in &sources {
        let sites = sites_in(path, source, &declared);
        if !sites.is_empty() {
            out.insert(path.to_string(), sites);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names_in(source: &str) -> Vec<String> {
        let sources = [("src/x.rs", source.to_string())];
        let declared = declared(&sources);
        sites_in("src/x.rs", source, &declared).into_iter().map(|site| site.name).collect()
    }

    #[test]
    fn the_table_of_places_that_put_an_io_error_into_a_line_bare_is_what_the_scanner_finds_and_only_goes_down() {
        let found = found();
        let kept: BTreeMap<&str, usize> = NOT_YET_MENDED.iter().copied().collect();
        let mut faults = Vec::new();
        for (path, sites) in &found {
            let allowed = kept.get(path.as_str()).copied().unwrap_or(0);
            if sites.len() > allowed {
                let shown: Vec<String> = sites.iter().map(|site| format!("    {}:{}: {}", path, site.line, site.text)).collect();
                faults.push(format!(
                    "{path}: {} place(s) put an `io::Error` into a line bare, {allowed} in the table: say it with `io_words::why(&error)` (or `why_at(path, &error)`):\n{}",
                    sites.len(),
                    shown.join("\n")
                ));
            } else if sites.len() < allowed {
                faults.push(format!("{path}: {} place(s) found and {allowed} in the table of `NOT_YET_MENDED`: lower the number (the table only goes down)", sites.len()));
            }
        }
        for (path, allowed) in &kept {
            if !found.contains_key(*path) {
                faults.push(format!("{path}: none found and {allowed} in the table of `NOT_YET_MENDED`: take the file out"));
            }
        }
        assert!(faults.is_empty(), "\n{}", faults.join("\n"));
    }

    #[test]
    fn the_table_has_no_file_twice_and_each_file_is_a_source() {
        let mut seen = BTreeSet::new();
        for (path, count) in NOT_YET_MENDED {
            assert!(seen.insert(*path), "{path} is in the table twice");
            assert!(*count > 0, "{path} has no place left: take it out");
            assert!(crate::testkit::sources::rust_files().contains_key(*path), "{path} is not a source of the program");
        }
    }

    #[test]
    fn an_error_of_a_call_of_the_file_system_is_found_in_a_match_an_if_let_and_a_map_err() {
        let source = r#"
fn a(path: &Path) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) => Err(format!("cannot read it: {error}")),
    }
}
fn b(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        println!("not removed: {}", error);
    }
}
fn c(path: &Path) -> Result<(), String> {
    File::open(path).map_err(|error| format!("cannot open it: {error:?}"))?;
    Ok(())
}
"#;
        assert_eq!(names_in(source), ["error", "error", "error"]);
    }

    #[test]
    fn an_error_of_a_program_that_is_run_or_of_a_write_is_found_and_the_same_names_of_other_things_are_not() {
        let source = r#"
fn a() -> String {
    match Command::new("git").arg("status").output() {
        Ok(_) => String::new(),
        Err(error) => format!("git did not run: {error}"),
    }
}
fn b(out: &mut Out, bytes: &[u8]) -> String {
    if let Err(error) = lock(&out).write_all(bytes) {
        return format!("not written: {error}");
    }
    String::new()
}
fn c(lines: &Lines) -> String {
    match lines.output() {
        Ok(_) => String::new(),
        Err(error) => format!("the lines: {error}"),
    }
}
fn d(guard: &RwLock<u8>) -> String {
    match guard.read() {
        Ok(_) => String::new(),
        Err(error) => format!("poisoned: {error}"),
    }
}
"#;
        assert_eq!(names_in(source), ["error", "error"], "the `output` of lines and the `read` with no argument are not those of a program and a file");
    }

    #[test]
    fn a_function_of_the_program_that_returns_an_io_result_is_known_by_its_name_in_its_file() {
        let source = r#"
fn load(path: &Path) -> io::Result<String> { std::fs::read_to_string(path) }
fn parse(text: &str) -> Result<u8, String> { Ok(1) }
fn a(path: &Path) -> String {
    match load(path) {
        Ok(text) => text,
        Err(error) => format!("no: {error}"),
    }
}
fn b(text: &str) -> String {
    match parse(text) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
"#;
        assert_eq!(names_in(source), ["error"]);
    }

    #[test]
    fn an_error_that_is_asked_its_io_kind_or_given_as_an_io_result_is_found_where_the_call_is_not_in_sight() {
        let source = r#"
fn a(copied: Wrote) -> String {
    match copied {
        Ok(()) => String::new(),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => String::new(),
        Err(error) => format!("broke: {error}"),
    }
}
fn b(printed: io::Result<Printed>) -> Result<Done, String> {
    let printed = printed.map_err(|error| format!("cannot wait: {error}"))?;
    Ok(printed)
}
fn c(printed: Result<Printed, String>) -> Result<Done, String> {
    let printed = printed.map_err(|error| format!("cannot wait: {error}"))?;
    Ok(printed)
}
fn d(path: &Path, other: bool) {
    if let Err(error) = std::fs::remove_file(path)
        && other
    {
        println!("not removed: {error}");
    }
}
"#;
        assert_eq!(names_in(source), ["error", "error", "error"], "the kind that is asked, the `io::Result` that is given, and a `let` chain; not a `Result` of a text");
    }

    #[test]
    fn a_name_given_as_an_io_error_or_a_variant_that_holds_one_is_found_and_another_type_is_not() {
        let source = r#"
fn a(error: &io::Error) -> String { format!("failed: {error}") }
fn b(error: &serde_json::Error) -> String { format!("failed: {error}") }
enum Failure { Io(std::io::Error), Text(String) }
fn c(failure: &Failure) -> String {
    match failure {
        Failure::Io(error) => format!("io: {error}"),
        Failure::Text(error) => format!("text: {error}"),
    }
}
"#;
        assert_eq!(names_in(source), ["error", "error"]);
    }

    #[test]
    fn a_variant_of_the_same_name_that_holds_something_else_is_not_an_io_error_and_the_arm_before_it_is_not_looked_into() {
        let declaring = r#"
enum Said { Refused(std::io::Error) }
fn a(said: &Said) -> String {
    match said {
        Said::Refused(why) => format!("refused: {why}"),
    }
}
"#;
        let using = r#"
fn b(other: &Other) -> String {
    match other {
        Other::Refused(text) => format!("refused: {text}"),
        Other::Made(text) => format!("made: {text}"),
    }
}
"#;
        let sources = [("src/a.rs", declaring.to_string()), ("src/b.rs", using.to_string())];
        let declared = declared(&sources);
        assert_eq!(sites_in("src/a.rs", declaring, &declared).len(), 1, "the file that declares the variant");
        assert!(sites_in("src/b.rs", using, &declared).is_empty(), "the same name in another file, and the pattern of `Made` that binds `text` to what it holds");
    }

    #[test]
    fn the_words_of_a_person_a_text_and_a_comment_are_not_found() {
        let source = r#"
fn a(path: &Path) -> String {
    // format!("{error}") in a comment
    let text = "format!(\"{error}\")";
    match std::fs::read(path) {
        Ok(_) => text.to_string(),
        Err(error) => format!("cannot read it: {}", crate::io_words::why(&error)),
    }
}
fn b(path: &Path) -> String {
    match std::fs::read(path) {
        Ok(_) => String::new(),
        Err(error) => format!("{}", error.kind() as u8),
    }
}
fn c(path: &Path) -> String {
    let error = String::from("a text");
    match std::fs::read(path) {
        Ok(_) => String::new(),
        Err(_) => format!("a text: {error}"),
    }
}
"#;
        assert_eq!(names_in(source), Vec::<String>::new());
    }

    #[test]
    fn a_name_that_is_bound_again_is_what_it_is_bound_to_last() {
        let source = r#"
fn a(path: &Path) -> String {
    match std::fs::read(path) {
        Ok(_) => String::new(),
        Err(error) => {
            let error = String::from("a text");
            format!("not an io error any more: {error}")
        }
    }
}
fn b(path: &Path) -> String {
    match std::fs::read(path) {
        Ok(_) => String::new(),
        Err(error) => {
            let shown = format!("{error}");
            shown
        }
    }
}
"#;
        assert_eq!(names_in(source), ["error"]);
    }

    #[test]
    fn a_hole_is_a_name_by_position_by_number_and_by_the_name_that_a_call_gives() {
        assert_eq!(holes("a {} b {0} c {error:?} d {{x}} e {n:>3}"), [Hole::Next, Hole::At(0), Hole::Name("error".into()), Hole::Name("n".into())]);
        let source = r#"
fn a(path: &Path) -> String {
    match std::fs::read(path) {
        Ok(_) => String::new(),
        Err(why) => tr_f!("Could not read it: {reason}", reason = why),
    }
}
fn b(path: &Path, out: &mut dyn Write) {
    if let Err(error) = std::fs::remove_file(path) {
        let _ = writeln!(out, "{path:?}: {}", error);
    }
}
"#;
        assert_eq!(names_in(source), ["why", "error"]);
    }

    #[test]
    fn a_function_of_a_type_a_program_that_starts_a_made_variable_and_an_error_made_in_the_chain_are_found() {
        let source = r#"
struct Line;
impl Line {
    pub fn open(start: bool) -> io::Result<Line> { Ok(Line) }
    pub fn name(&self) -> Result<String, String> { Ok(String::new()) }
}
fn a() -> Result<(), String> {
    let line = crate::server::Line::open(false).map_err(|error| format!("cannot connect: {error}"))?;
    Ok(())
}
fn b(command: &mut Command) -> Result<(), String> {
    let child = command.spawn().map_err(|error| format!("cannot start: {error}"))?;
    Ok(())
}
fn c(from: &str) -> Result<String, String> {
    let read = if from == "-" { std::io::read_to_string(std::io::stdin()) } else { std::fs::read_to_string(from) };
    read.map_err(|error| format!("cannot read {from}: {error}"))
}
fn d(waited: Result<io::Result<Out>, Box<dyn Any>>) -> Result<Out, String> {
    let printed = waited.unwrap_or_else(|_| Err(io::Error::other("the wait failed")));
    printed.map_err(|error| format!("cannot wait: {error}"))
}
fn e(other: &Other) -> Result<(), String> {
    other.name().map_err(|error| format!("not io: {error}"))?;
    Thing::name().map_err(|error| format!("not io either: {error}"))?;
    Thread::spawn(|| 1).map_err(|error| format!("a thread: {error}"))?;
    Ok(())
}
fn f(parsed: Result<u8, String>) -> String {
    let wrapped = parsed.map_err(|error| io::Error::other(format!("a garbled answer: {error}")));
    let shown = wrapped.map_err(|error| format!("not read: {error}"));
    format!("{shown:?}")
}
"#;
        assert_eq!(names_in(source), ["error", "error", "error", "error", "error"], "the four of the file are the first four, and the last is what `io::Error::other` made of a text");
    }

    #[test]
    fn the_type_of_the_block_that_a_function_is_in_is_found_for_an_impl_and_a_trait_impl_and_not_for_a_trait_or_a_free_function() {
        let code = "impl Line {\n fn a() {}\n}\nimpl<T: Clone> Drop for Wrapper<T> where T: Send {\n fn b() {}\n}\ntrait Run {\n fn c();\n}\nfn d() {}\n";
        let at = |name: &str| code.find(&format!("fn {name}")).unwrap();
        assert_eq!(impl_type_of(code.as_bytes(), at("a")).as_deref(), Some("Line"));
        assert_eq!(impl_type_of(code.as_bytes(), at("b")).as_deref(), Some("Wrapper"));
        assert_eq!(impl_type_of(code.as_bytes(), at("c")), None);
        assert_eq!(impl_type_of(code.as_bytes(), at("d")), None);
    }

    #[test]
    fn a_test_of_one_kind_of_pc_is_not_the_code_of_the_program_and_the_lines_keep_their_numbers() {
        let source = "#[cfg(all(test, unix))]\nmod tests {\n    fn a(path: &Path) {\n        if let Err(error) = std::fs::write(path, \"x\") {\n            println!(\"{error}\");\n        }\n    }\n}\nfn b(path: &Path) {\n    if let Err(error) = std::fs::write(path, \"x\") {\n        println!(\"{error}\");\n    }\n}\n";
        let code = without_tests(source);
        assert_eq!(code.lines().count(), source.lines().count());
        let sources = [("src/x.rs", code.clone())];
        let declared = declared(&sources);
        let lines: Vec<usize> = sites_in("src/x.rs", &code, &declared).into_iter().map(|site| site.line).collect();
        assert_eq!(lines, [11], "the test is left out and the function after it is not");
    }

    #[test]
    fn a_name_that_a_block_or_an_arm_binds_is_that_only_as_far_as_the_block_or_the_arm_goes() {
        let source = r#"
fn a(path: &Path) {
    if let Err(error) = std::fs::write(path, "x") {
        eprintln!("not written: {error}");
    }
    match render() {
        Ok((Err(error), _)) => eprintln!("not rendered: {error}"),
        Err(error) => eprintln!("not rendered: {error}"),
        Ok((Ok(_), _)) => {}
    }
}
fn b(path: &Path, error: String) -> String {
    let wrote = match std::fs::write(path, "x") {
        Ok(()) => String::new(),
        Err(error) => format!("not written: {error}"),
    };
    format!("{wrote} {error}")
}
"#;
        assert_eq!(names_in(source), ["error", "error"], "the block of the `if let` and the arm of the write are an `io::Error`, and what comes after them is not");
    }

    #[test]
    fn an_io_error_made_a_string_by_to_string_is_found_and_the_string_of_another_error_or_of_why_is_not() {
        let source = r#"
fn a(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| error.to_string())
}
fn b(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}
fn c(path: &Path) -> String {
    match std::fs::read(path) {
        Ok(_) => String::new(),
        Err(error) => error.to_string(),
    }
}
fn d(error: &Other) -> String {
    error.to_string()
}
fn e(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| crate::io_words::why(&error))
}
fn f(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| error.kind().to_string())
}
fn g(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| error.path.to_string())
}
fn h(host: &str) -> io::Error {
    match std::fs::File::open(host) {
        Ok(_) => io::Error::other("up"),
        Err(error) => io::Error::other(explain(&error.to_string(), host)),
    }
}
fn i(host: &str) -> io::Error {
    match std::fs::File::open(host) {
        Ok(_) => io::Error::other("up"),
        Err(error) => io::Error::other(shown(&error.to_string(), host)),
    }
}
"#;
        assert_eq!(names_in(source), ["error", "error", "error"], "{:?}", names_in(source));
    }

    #[test]
    fn a_function_of_another_module_is_known_by_the_file_of_that_module_and_not_by_a_name_that_two_modules_share() {
        let sources = [
            ("src/os_thing.rs", "pub fn canon(path: &Path) -> io::Result<PathBuf> { Ok(path.to_path_buf()) }\npub fn other() -> Result<u8, String> { Ok(1) }\n".to_string()),
            ("src/plain.rs", "fn canon(text: &str) -> String { text.to_string() }\n".to_string()),
            (
                "src/user.rs",
                r#"
fn a(path: &Path) -> String {
    match crate::os_thing::canon(path) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
fn b() -> String {
    match os_thing::other() {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
fn c(path: &Path) -> String {
    match crate::elsewhere::canon(path) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
fn d(path: &Path) -> String {
    match os_thing::canon(path) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
"#
                .to_string(),
            ),
        ];
        let declared = declared(&sources);
        let found: Vec<usize> = sites_in("src/user.rs", &sources[2].1, &declared).into_iter().map(|site| site.line).collect();
        assert_eq!(found, [5, 23], "a call by the path of its module is found, and one by a module that has no such function is not: {found:?}");
    }

    #[test]
    fn a_function_that_a_parameter_holds_is_one_that_gives_an_io_error_where_its_type_says_so() {
        let source = r#"
fn a(path: &Path, open: impl Fn(&Path) -> io::Result<File>) -> String {
    match open(path) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
fn b(path: &Path, open: impl Fn(&Path) -> Result<File, String>) -> String {
    match open(path) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
fn c(path: &Path, read: &mut dyn FnMut(&Path) -> std::io::Result<String>) -> String {
    read(path).unwrap_or_else(|error| format!("no: {error}"))
}
fn d(path: &Path) -> String {
    match open(path) {
        Ok(_) => String::new(),
        Err(error) => format!("no: {error}"),
    }
}
"#;
        let sources = [("src/x.rs", source.to_string())];
        let declared = declared(&sources);
        let found: Vec<usize> = sites_in("src/x.rs", source, &declared).into_iter().map(|site| site.line).collect();
        assert_eq!(found, [5, 15], "a parameter whose type gives an io::Result is found, and one that gives another kind of error, or a name that is no parameter, is not: {found:?}");
    }
}
