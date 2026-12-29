//! The program must not grow a new place where a bad value ends the session. A call that panics on a value it did not expect (`.unwrap()`, `.expect(..)`,
//! `panic!(..)`, `unreachable!(..)`, `todo!(..)`, `unimplemented!(..)`) is felt by a person as a crash and by an agent as a lost session, and the data
//! that reaches such a call is, more often than the author thought, from outside: a line of an agent's wire, a session file, a config, a paste, a path, a
//! clock. The sixth pass of the fresh review found about fifty of them by eye; this counts them by machine, so that a landing cannot add one unseen.
//!
//! This reads the sources of the program, NOT of the tests (a file that a `#[cfg(test)] mod` declares and what that declares in turn, a file named for
//! tests, a `tests` folder, a `#![cfg(test)]` file and the `#[cfg(test)]` blocks of the rest are left out), with the comments and the insides of strings
//! and character literals blanked, and counts the calls above. A macro that only has the word in its name (`dont_panic!(`), a method that begins with
//! it (`.unwrap_or(`, `.expect_err(`) and a function that is DEFINED as `expect` are no calls.
//!
//! A file may have as many such calls as `ALLOWED` says and no more; a file that is not in the table has none; and a number that is higher than the code
//! needs is lowered: the table only goes down, the failure names the new number and fails until the row is lowered (as `look_rules` and `clock_rules` do).
//! A row is a COUNT for a file (a line number would move with every edit). The first table is the count of the day it was made; a call that is an invariant of the
//! code itself (a literal, a length checked on the line above) is counted too: this is a grep that keeps the sum from growing, not a judge of which
//! call is safe. To mend a call is the better way to lower a row: `?`, `let Some(..) = .. else`, `.get(..)`, a default; to ADD a row is never the way.
//!
//! It stands on text, not on clippy (`clippy::unwrap_used` and the others need a build of every shape), so it runs headless on every system in a few seconds (the files without the words are not read byte by byte).
//! It is a table of logic: no size, colour or word of the look is pinned here.
//!
//! What it cannot see: a panic by an index or a slice (`v[i]`, `&s[a..b]`), by arithmetic, by a `RefCell` or by an `assert!` (the census of the pack
//! `pack_panic_surface_ratchet_1201` counted the first two with clippy), a method of our own that is called `expect` and does not panic (it is counted),
//! and a call that a macro builds out of pieces.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// The files that have calls that panic, how many, sorted by path. Each row is read by the first test below; a row is lowered when a call is mended and taken
/// out at nought, never raised, and a file that is not here has none.
const ALLOWED: &[(&str, usize)] = &[
    ("core/src/acp/cli.rs", 3),
    ("core/src/acp/warm.rs", 3),
    ("src/app.rs", 1),
    ("core/src/chat.rs", 1),
    ("src/chat_ui/find.rs", 2),
    ("src/chat_ui/glide.rs", 1),
    ("src/chat_ui/live_line.rs", 1),
    ("src/chat_ui/mermaid.rs", 1),
    ("src/chat_ui/model_menu/inside.rs", 1),
    ("src/chat_ui/model_menu/stand.rs", 1),
    ("src/chat_ui/newroom/slide.rs", 2),
    ("src/chat_ui/rows.rs", 1),
    ("src/chat_ui/scroller/hints.rs", 1),
    ("src/chat_ui/scroller/reflow.rs", 1),
    ("src/chat_ui/view_offers.rs", 1),
    ("src/chat_ui/visual/web_view.rs", 1),
    ("core/src/codex_bridge.rs", 1),
    ("src/compose.rs", 1),
    ("core/src/doctor.rs", 1),
    ("core/src/fuzzy.rs", 1),
    ("core/src/gitops.rs", 1),
    ("core/src/hotkey.rs", 1),
    ("core/src/mcp.rs", 2),
    ("src/notify.rs", 1),
    ("src/panel.rs", 2),
    ("core/src/plugin_build.rs", 2),
    ("core/src/plugin_host.rs", 4),
    ("core/src/server.rs", 4),
    ("src/session.rs", 1),
    ("src/settings_ui.rs", 1),
    ("src/settings_ui/schedules.rs", 1),
    ("src/shell.rs", 1),
    ("src/statusbar.rs", 4),
    ("src/terminal.rs", 1),
    ("src/theme.rs", 1),
    ("src/theme/names.rs", 1),
    ("src/view/overlay_shift.rs", 1),
    ("core/src/waiting.rs", 1),
    ("core/src/wake.rs", 1),
    ("src/widgets.rs", 1),
    ("src/widgets/quiet.rs", 1),
    ("src/widgets/tip_travel.rs", 1),
    ("core/src/wire.rs", 4),
    ("src/workspace/agent_window.rs", 1),
];

/// The macros that panic, by name; each is a call when it is followed by `!` and a bracket.
const MACROS: &[&str] = &["panic", "unreachable", "todo", "unimplemented"];

// ---- reading the sources ------------------------------------------------------------------------------------------------------------

/// `text` with the insides of comments, strings and character literals blanked (newlines and the length kept), so that a word in a comment or a
/// message is no code.
fn mask(text: &str) -> String {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut out = bytes.to_vec();
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for byte in &mut out[from..to.min(n)] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    let ident = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        let raw = if (c == b'r' || c == b'b') && (i == 0 || !ident(bytes[i - 1])) { raw_string(bytes, i) } else { None };
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let end = text[i..].find('\n').map_or(n, |at| i + at);
            blank(&mut out, i, end);
            i = end;
        } else if c == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let (mut depth, mut j) = (1, i + 2);
            while j < n && depth > 0 {
                if bytes[j] == b'/' && bytes.get(j + 1) == Some(&b'*') {
                    depth += 1;
                    j += 2;
                } else if bytes[j] == b'*' && bytes.get(j + 1) == Some(&b'/') {
                    depth -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            blank(&mut out, i, j);
            i = j;
        } else if let Some((inside, close)) = raw {
            let end = text[inside..].find(&close).map_or(n, |at| inside + at);
            blank(&mut out, inside, end);
            i = (end + close.len()).min(n);
        } else if c == b'"' {
            let mut j = i + 1;
            while j < n && bytes[j] != b'"' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            blank(&mut out, i + 1, j);
            i = j + 1;
        } else if c == b'\'' {
            if bytes.get(i + 1) == Some(&b'\\') {
                let end = text.get((i + 3).min(n)..).and_then(|rest| rest.find('\'')).map_or(n, |at| i + 3 + at);
                blank(&mut out, i + 1, end);
                i = end + 1;
            } else if let Some(letter) = text.get((i + 1).min(n)..).and_then(|rest| rest.chars().next()).filter(|letter| *letter != '\'') {
                let after = i + 1 + letter.len_utf8();
                if bytes.get(after) == Some(&b'\'') {
                    blank(&mut out, i + 1, after);
                    i = after + 1;
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|failed| String::from_utf8_lossy(failed.as_bytes()).into_owned())
}

/// Where a raw string that begins at `i` (`r"`, `r#"`, `br##"` ...) has its inside, and what closes it.
fn raw_string(bytes: &[u8], i: usize) -> Option<(usize, String)> {
    let mut j = i;
    if bytes[j] == b'b' {
        j += 1;
    }
    if bytes.get(j) != Some(&b'r') {
        return None;
    }
    j += 1;
    let hashes = bytes[j..].iter().take_while(|byte| **byte == b'#').count();
    j += hashes;
    (bytes.get(j) == Some(&b'"')).then(|| (j + 1, format!("\"{}", "#".repeat(hashes))))
}

/// The index of the bracket that closes the one at `at`.
fn closing(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (open, close) = match bytes.get(at)? {
        b'(' => (b'(', b')'),
        b'{' => (b'{', b'}'),
        b'[' => (b'[', b']'),
        _ => return None,
    };
    let mut depth = 0;
    for (k, byte) in bytes.iter().enumerate().skip(at) {
        if *byte == open {
            depth += 1;
        } else if *byte == close {
            depth -= 1;
            if depth == 0 {
                return Some(k);
            }
        }
    }
    None
}

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Where `word` stands as a whole word in `text` (not part of a longer name).
fn words<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let bytes = text.as_bytes();
    text.match_indices(word).map(|(at, _)| at).filter(move |at| {
        let before = *at == 0 || !is_ident(bytes[at - 1]);
        let after = bytes.get(at + word.len()).is_none_or(|byte| !is_ident(*byte));
        before && after
    })
}

/// The line, from 1, that holds byte `at`.
fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|byte| **byte == b'\n').count() + 1
}

/// The byte ranges of `#[cfg(test)]` modules and items in a file that is not itself test code (in the masked text).
fn cfg_test_blocks(masked: &str) -> Vec<(usize, usize)> {
    let mut blocks = Vec::new();
    for marker in ["#[cfg(test)]", "#[cfg(all(test"] {
        for (at, _) in masked.match_indices(marker) {
            let mut j = at + marker.len();
            // The rest of this attribute, and any that follow, are no part of the item.
            if marker.starts_with("#[cfg(all") {
                j = masked[j..].find(']').map_or(masked.len(), |k| j + k + 1);
            }
            loop {
                let rest = masked[j..].trim_start();
                let skipped = masked.len() - rest.len() - j;
                if rest.starts_with("#[") {
                    j = closing(masked, j + skipped + 1).map_or(masked.len(), |k| k + 1);
                } else {
                    j += skipped;
                    break;
                }
            }
            // A field of a struct, or its value in a struct's literal: the attribute is of that one line, and the next `{` is some other item's.
            if starts_like_a_field(&masked[j..]) {
                continue;
            }
            let Some(stop) = item_end_marker(masked, j) else { continue };
            if masked.as_bytes()[stop] == b'{'
                && let Some(end) = closing(masked, stop)
            {
                blocks.push((at, end));
            }
        }
    }
    blocks
}

/// The `{` that opens the item that begins at `from`, or the `;` that ends it, skipping the brackets of a signature (`[u8; 4]` holds a `;`).
fn item_end_marker(masked: &str, from: usize) -> Option<usize> {
    let bytes = masked.as_bytes();
    let mut k = from;
    while k < bytes.len() {
        match bytes[k] {
            b'{' | b';' => return Some(k),
            b'(' | b'[' => k = closing(masked, k)?,
            _ => {}
        }
        k += 1;
    }
    None
}

/// Whether the text begins like a field, `name:` or `pub name:` or `pub(crate) name:` (one colon: a path such as `a::b` is not a field).
fn starts_like_a_field(text: &str) -> bool {
    let mut rest = text.trim_start();
    if let Some(after) = rest.strip_prefix("pub") {
        rest = after.trim_start();
        if rest.starts_with('(') {
            rest = rest.find(')').map_or(rest, |k| rest[k + 1..].trim_start());
        }
    }
    let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if name.is_empty() {
        return false;
    }
    let after = rest[name.len()..].trim_start();
    after.starts_with(':') && !after.starts_with("::")
}

/// A file that is test code by where it stands or what it is called: of the tests (`*_tests.rs`, `tests.rs`, a folder `tests` or `window_tests`), or of the
/// kit that they share (`testkit`).
fn named_for_tests(path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let file = parts.pop().unwrap_or("").trim_end_matches(".rs");
    file.ends_with("tests") || file == "testkit" || parts.iter().any(|dir| dir.ends_with("tests") || *dir == "testkit")
}

/// The modules that the file `path` (its text `text`) declares as files of their own (`mod x;`, with a `#[path]` or without): for each, the file
/// that it is, and whether an attribute says it is for tests.
fn declared_modules(path: &str, text: &str, sources: &BTreeMap<String, String>) -> Vec<(String, bool)> {
    let masked = mask(text);
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.trim_end_matches(".rs");
    let sub = if matches!(stem, "main" | "lib" | "mod") { dir.to_string() } else { format!("{dir}/{stem}") };
    let mut found = Vec::new();
    for at in words(&masked, "mod") {
        let after = masked[at + 3..].trim_start();
        let declared: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if declared.is_empty() || !after[declared.len()..].trim_start().starts_with(';') {
            continue;
        }
        // The attributes before it, back to the end of the item before.
        let start = masked[..at].rfind([';', '}', '{']).map_or(0, |k| k + 1);
        let attrs = &masked[start..at];
        let is_test = attrs.match_indices("#[cfg(").any(|(k, _)| {
            let end = attrs[k..].find(']').map_or(attrs.len(), |e| k + e);
            words(&attrs[k..end], "test").next().is_some() && !attrs[k..end].contains("not(test")
        });
        let given = text[start..at].find("#[path").and_then(|k| {
            let quoted = &text[start + k..at];
            let open = quoted.find('"')?;
            let close = quoted[open + 1..].find('"')?;
            Some(quoted[open + 1..open + 1 + close].to_string())
        });
        let candidates = match given {
            Some(file) => vec![format!("{dir}/{file}")],
            None => vec![format!("{sub}/{declared}.rs"), format!("{sub}/{declared}/mod.rs")],
        };
        if let Some(next) = candidates.into_iter().find(|candidate| sources.contains_key(candidate)) {
            found.push((next, is_test));
        }
    }
    found
}

/// The files that only a test build has: every `#[cfg(test)] mod x;` and what it declares in turn, found from `src/main.rs`.
fn test_only_files(sources: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut stack = vec![("src/main.rs".to_string(), false)];
    while let Some((path, under_test)) = stack.pop() {
        if !seen.insert((path.clone(), under_test)) {
            continue;
        }
        if under_test {
            found.insert(path.clone());
        }
        let Some(text) = sources.get(&path) else { continue };
        for (next, is_test) in declared_modules(&path, text, sources) {
            stack.push((next, under_test || is_test));
        }
    }
    found
}

// ---- counting the calls -------------------------------------------------------------------------------------------------------------

/// The lines, from 1, of the calls in `text` that panic on a bad value, each with what it is, for a file that is program code (the `#[cfg(test)]` blocks,
/// the comments and the insides of strings are left out). A call of two lines (`.\n unwrap()`) is on the line of its name.
fn panics_in(text: &str) -> Vec<(usize, &'static str)> {
    // Most files have none of the words at all: they are not worth the reading of every byte.
    if !["unwrap", "expect"].iter().chain(MACROS).any(|word| text.contains(word)) {
        return Vec::new();
    }
    let mut masked = mask(text);
    if masked.contains("#![cfg(test)]") {
        return Vec::new();
    }
    let blocks = cfg_test_blocks(&masked);
    if !blocks.is_empty() {
        let mut bytes = masked.into_bytes();
        for (from, to) in blocks {
            for byte in &mut bytes[from..=to.min(text.len() - 1)] {
                if *byte != b'\n' {
                    *byte = b' ';
                }
            }
        }
        masked = String::from_utf8_lossy(&bytes).into_owned();
    }
    let bytes = masked.as_bytes();
    let next_non_space = |from: usize| bytes[from.min(bytes.len())..].iter().position(|byte| !byte.is_ascii_whitespace()).map(|k| from + k);
    let mut found = Vec::new();
    for (word, what) in [("unwrap", ".unwrap()"), ("expect", ".expect(")] {
        for at in words(&masked, word) {
            let dotted = masked[..at].trim_end().ends_with('.') && !masked[..at].trim_end().ends_with("..");
            let Some(open) = next_non_space(at + word.len()).filter(|k| bytes[*k] == b'(') else { continue };
            let empty = next_non_space(open + 1).is_some_and(|k| bytes[k] == b')');
            if dotted && (word == "expect" || empty) {
                found.push((line_of(&masked, at), what));
            }
        }
    }
    for name in MACROS {
        for at in words(&masked, name) {
            let Some(bang) = next_non_space(at + name.len()).filter(|k| bytes[*k] == b'!') else { continue };
            if next_non_space(bang + 1).is_some_and(|k| matches!(bytes[k], b'(' | b'[' | b'{')) {
                found.push((line_of(&masked, at), macro_call(name)));
            }
        }
    }
    found.sort();
    found
}

/// The call as it is written, for the report of a failure.
fn macro_call(name: &str) -> &'static str {
    match name {
        "panic" => "panic!(",
        "unreachable" => "unreachable!(",
        "todo" => "todo!(",
        _ => "unimplemented!(",
    }
}

/// What the tree of `sources` has: for each program file, the lines of its calls.
fn panics_in_tree(sources: &BTreeMap<String, String>) -> BTreeMap<String, Vec<(usize, &'static str)>> {
    let tests = test_only_files(sources);
    let mut found = BTreeMap::new();
    for (path, text) in sources {
        if tests.contains(path) || named_for_tests(path) {
            continue;
        }
        let lines = panics_in(text);
        if !lines.is_empty() {
            found.insert(path.clone(), lines);
        }
    }
    found
}

/// What `panics_in_tree` says of the program, scanned once for the tests that ask.
fn panics_in_the_program() -> &'static BTreeMap<String, Vec<(usize, &'static str)>> {
    static SCANNED: OnceLock<BTreeMap<String, Vec<(usize, &'static str)>>> = OnceLock::new();
    SCANNED.get_or_init(|| panics_in_tree(crate::testkit::sources::rust_files()))
}

#[test]
fn a_call_that_panics_on_a_bad_value_is_counted_and_the_table_only_goes_down() {
    let found = panics_in_the_program();
    let allowed: BTreeMap<&str, usize> = ALLOWED.iter().copied().collect();
    let mut wrong = Vec::new();
    for (file, lines) in found {
        let said = allowed.get(file.as_str()).copied().unwrap_or(0);
        if lines.len() > said {
            let shown: Vec<String> = lines.iter().map(|(line, what)| format!("{file}:{line} ({what})")).collect();
            wrong.push(format!(
                "{file} has {} calls that panic on a bad value and the table says {said}: mend the new one (`?`, `let Some(..) = .. else`, `.get(..)`, a default; a bad \
                 value from a wire, a file, a config, a paste, a path or a clock must end in an error or a default, never in a lost session). The calls: {}",
                lines.len(),
                shown.join(", ")
            ));
        } else if lines.len() < said {
            wrong.push(format!("{file} has {} such calls and the table says {said}: lower its row to {} (the table only goes down)", lines.len(), lines.len()));
        }
    }
    for (file, said) in &allowed {
        if !found.contains_key(*file) {
            wrong.push(format!("{file} has none of these calls now and the table says {said}: take its row out"));
        }
    }
    let fitting: Vec<String> = found.iter().map(|(file, lines)| format!("    (\"{file}\", {}),", lines.len())).collect();
    assert!(wrong.is_empty(), "the calls that panic are not what the table says:\n{}\n\nThe table as the code has it now:\n{}", wrong.join("\n"), fitting.join("\n"));
}

#[test]
fn the_table_is_in_order_and_each_row_is_a_program_file_with_a_count() {
    let sources = crate::testkit::sources::rust_files();
    let tests = test_only_files(sources);
    let mut last = "";
    for (file, count) in ALLOWED {
        assert!(*file > last, "{file} is out of order or twice (the table is sorted by path)");
        assert!(sources.contains_key(*file), "{file} is no file of the program");
        assert!(!tests.contains(*file) && !named_for_tests(file), "{file} is test code, which is not counted: take its row out");
        assert!(*count > 0, "{file}: a row with nought is taken out");
        last = file;
    }
}

#[test]
fn the_calls_are_found_and_a_word_in_a_string_a_comment_a_test_or_a_name_is_not_one() {
    let one = |text: &str| panics_in(text).len();
    // The calls.
    assert_eq!(one("fn f(x: Option<u8>) -> u8 { x.unwrap() }"), 1);
    assert_eq!(one("fn f(x: Option<u8>) -> u8 { x.expect(\"why\") }"), 1);
    assert_eq!(one("fn f() { panic!(\"no\") }"), 1);
    assert_eq!(one("fn f() { unreachable!() }"), 1);
    assert_eq!(one("fn f() { todo!() }"), 1);
    assert_eq!(one("fn f() { unimplemented!() }"), 1);
    assert_eq!(one("fn f() { std::panic!(\"no\") }"), 1);
    assert_eq!(one("fn f(x: Option<u8>) { x . unwrap ( ) ; }"), 1);
    assert_eq!(one("fn f(x: Option<u8>) {\n x\n .unwrap()\n }"), 1);
    assert_eq!(panics_in("fn f(x: Option<u8>) {\n x\n .\n unwrap()\n }")[0].0, 4, "a call is on the line of its name");
    assert_eq!(one("fn f(a: Option<u8>, b: Option<u8>) { a.unwrap(); b.expect(\"b\"); panic!(\"c\"); }"), 3);
    // Not calls: the word in a string, a raw string, a comment, a doc comment, a character, after a `//` on the line of a real call.
    assert_eq!(one("fn f() -> &'static str { \".unwrap() panic!(\" }"), 0);
    assert_eq!(one("fn f() -> &'static str { r#\"x.unwrap() and \"quoted\" panic!(\"# }"), 0);
    assert_eq!(one("// x.unwrap()\nfn f() {}"), 0);
    assert_eq!(one("/// ```\n/// x.expect(\"doc\");\n/// ```\nfn f() {}"), 0);
    assert_eq!(one("/* a /* nested */ x.unwrap() */ fn f() {}"), 0);
    assert_eq!(one("fn f() { let c = '\"'; let d = 1; } // x.unwrap()"), 0);
    assert_eq!(one("fn f(x: Option<u8>) { x.unwrap(); // and y.unwrap() and panic!(\"z\")\n }"), 1);
    assert_eq!(one("fn f<'a>(x: &'a str) -> &'a str { x } // .unwrap()"), 0);
    // Not calls: the word in a name.
    assert_eq!(one("fn f() { dont_panic!(\"x\"); my_unreachable!(); todo_list!(); }"), 0);
    assert_eq!(one("fn f(x: Option<u8>) { x.unwrap_or(1); x.unwrap_or_default(); x.unwrap_or_else(|| 2); x.expect_err(\"e\"); x.unwrap_err(); }"), 0);
    assert_eq!(one("fn expect(x: u8) -> u8 { x }\nfn f() { expect(1); let unwrap = 1; let _ = unwrap; }"), 0);
    assert_eq!(one("use std::panic;\nfn f() { let _ = panic::catch_unwind(|| ()); }"), 0);
    assert_eq!(one("fn f(x: Option<u8>) { x.unwrap(1); }"), 0, "an `unwrap` that is given something is a method of ours, not the panic of an Option");
    // Not counted: the `#[cfg(test)]` parts of a program file.
    assert_eq!(one("fn f() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { Some(1).unwrap(); panic!(\"x\"); }\n}\n"), 0);
    assert_eq!(one("#[cfg(test)]\nfn helper(a: [u8; 4]) -> u8 { Some(a[0]).unwrap() }\nfn f(x: Option<u8>) -> u8 { x.unwrap() }"), 1);
    assert_eq!(one("#[cfg(all(test, feature = \"gui\"))]\nmod t { fn t() { None::<u8>.unwrap(); } }\nfn f() { todo!() }"), 1);
    assert_eq!(one("#[cfg(test)]\n#[allow(dead_code)]\nmod t { fn t() { None::<u8>.unwrap(); } }"), 0);
    assert_eq!(one("struct S { #[cfg(test)] extra: u8, b: u8 }\nfn f(x: Option<u8>) -> u8 { x.unwrap() }"), 1, "an attribute on a field is of that field");
    assert_eq!(one("#![cfg(test)]\nfn t() { None::<u8>.unwrap(); }"), 0);
    assert_eq!(one("#[cfg(not(test))]\nfn f(x: Option<u8>) -> u8 { x.unwrap() }"), 1, "code that only a non-test build has is the program");
}

#[test]
fn a_file_is_test_code_by_a_declaration_by_its_name_or_by_its_folder() {
    for path in ["src/a_tests.rs", "src/tests.rs", "src/chat_ui/tests/asks.rs", "src/chat_ui/window_tests/mod.rs", "src/testkit/slack.rs", "src/testkit.rs"] {
        assert!(named_for_tests(path), "{path} is test code");
    }
    for path in ["src/latest.rs", "src/contest.rs", "src/protest_view.rs", "src/chat_ui/rows.rs", "core/src/acp/engine/session.rs"] {
        assert!(!named_for_tests(path), "{path} is program code");
    }
    let tree: BTreeMap<String, String> = [
        ("src/main.rs", "mod real;\n#[cfg(test)]\nmod shared;\n#[cfg(test)] #[path = \"odd/where.rs\"]\nmod placed;\n"),
        ("src/real.rs", "fn f() {}\n"),
        ("src/shared.rs", "mod inner;\n"),
        ("src/shared/inner.rs", "fn t() {}\n"),
        ("src/odd/where.rs", "fn t() {}\n"),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_string(), text.to_string()))
    .collect();
    let tests = test_only_files(&tree);
    assert_eq!(tests.into_iter().collect::<Vec<_>>(), ["src/odd/where.rs", "src/shared.rs", "src/shared/inner.rs"], "what a `#[cfg(test)] mod` declares is test code, in turn too");
}

#[test]
fn a_new_file_has_none_and_a_tree_is_counted_by_file() {
    let tree: BTreeMap<String, String> = [
        ("src/main.rs", "mod a;\nmod b;\n#[cfg(test)]\nmod c;\n"),
        ("src/a.rs", "fn f(x: Option<u8>) -> u8 { x.unwrap() + x.unwrap() }\n"),
        ("src/b.rs", "fn f() -> u8 { 1 }\n"),
        ("src/c.rs", "fn f(x: Option<u8>) -> u8 { x.unwrap() }\n"),
        ("src/a_tests.rs", "fn f(x: Option<u8>) -> u8 { x.unwrap() }\n"),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_string(), text.to_string()))
    .collect();
    let counted: Vec<(String, usize)> = panics_in_tree(&tree).into_iter().map(|(file, lines)| (file, lines.len())).collect();
    assert_eq!(counted, [("src/a.rs".to_string(), 2)], "only a program file that has the calls is in the count");
}

#[test]
fn the_reading_of_a_source_keeps_its_length_and_its_lines_and_never_stops_on_a_hostile_text() {
    for text in [
        "",
        "'",
        "'\\",
        "\"",
        "r#\"",
        "/*",
        "// é",
        "fn f() { let c = 'é'; let d = '\\u{1F600}'; x.unwrap() }",
        "fn f() { 'a: loop { break 'a; } } // .unwrap()\n\n\n",
        "#[cfg(test)]",
        "#[cfg(test)]\nmod t {",
        "#[cfg(all(test",
        "#[cfg(test)]\nfn f(a: [u8; 4",
        "x.\u{200b}unwrap()",
    ] {
        let masked = mask(text);
        assert_eq!(masked.len(), text.len(), "the length is kept for {text:?}");
        assert_eq!(masked.matches('\n').count(), text.matches('\n').count(), "the lines are kept for {text:?}");
        let _ = panics_in(text);
    }
}
