//! The plugin that `cursio plugin new` writes has to be built by the compiler that builds the SDK it carries (F19 of 2026-10-29: the scaffold
//! wrote `edition = "2021"` beside an SDK whose `serve` loop holds a let chain, so no scaffolded plugin ever built, and the stand-in builder of
//! the old e2e script never said so). The SDK is a file of Cursio's own crate, compiled by its tests in the crate's edition (2024), which is
//! why nothing in the unit tests saw it: these tests tie what the scaffold writes to that edition, and to the first compiler that has the
//! let chain. The real proof, a build with a real `cargo`, is `plugin_scaffold_builds.sh` on the Mac mini.

use super::*;

/// The source with its comments, strings and character literals cut out (a space stands for each), so that a word in one of them is not read as code.
fn code_only(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    while at < chars.len() {
        let here = chars[at];
        let next = chars.get(at + 1).copied();
        let after_word = at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_') && chars[at - 1] != 'b';
        if here == '/' && next == Some('/') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if here == '/' && next == Some('*') {
            at += 2;
            while at + 1 < chars.len() && !(chars[at] == '*' && chars[at + 1] == '/') {
                at += 1;
            }
            at += 2;
            out.push(' ');
        } else if here == 'r' && !after_word && matches!(next, Some('"') | Some('#')) {
            // A raw string: `r"..."`, `r#"..."#`.
            let mut hashes = 0;
            let mut end = at + 1;
            while chars.get(end) == Some(&'#') {
                hashes += 1;
                end += 1;
            }
            if chars.get(end) != Some(&'"') {
                out.push(here);
                at += 1;
                continue;
            }
            end += 1;
            while end < chars.len() && !(chars[end] == '"' && (0..hashes).all(|k| chars.get(end + 1 + k) == Some(&'#'))) {
                end += 1;
            }
            at = end + 1 + hashes;
            out.push(' ');
        } else if here == '"' {
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                if chars[at] == '\\' {
                    at += 1;
                }
                at += 1;
            }
            at += 1;
            out.push(' ');
        } else if here == '\'' {
            // A character literal (`'x'`, `'\n'`, `'\u{1f}'`) is cut out; a lifetime (`'a`) stays.
            if next == Some('\\') {
                // The quote, the backslash and the letter it escapes (so that `'\''` is one literal), then up to the closing quote.
                at += 3;
                while at < chars.len() && chars[at] != '\'' {
                    at += 1;
                }
                at += 1;
                out.push(' ');
            } else if chars.get(at + 2) == Some(&'\'') {
                at += 3;
                out.push(' ');
            } else {
                out.push(here);
                at += 1;
            }
        } else {
            out.push(here);
            at += 1;
        }
    }
    out
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Whether `word` stands at `at` as a whole word.
fn word_at(code: &[char], at: usize, word: &str) -> bool {
    let letters: Vec<char> = word.chars().collect();
    code.get(at..at + letters.len()) == Some(letters.as_slice())
        && (at == 0 || !is_word_char(code[at - 1]))
        && code.get(at + letters.len()).is_none_or(|next| !is_word_char(*next))
}

/// What a condition says at its own top level, from just after its `if` or `while` to the `{` that opens the body: what stands in brackets of
/// any kind is cut out (a closure or a call inside the condition is not the condition), and it ends at a `;` or at a bracket that closes what
/// the condition stood in (a guard of `matches!`).
fn condition_after(code: &[char], from: usize) -> String {
    let mut depth = 0usize;
    let mut top = String::new();
    for &ch in &code[from..] {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                top.push(' ');
            }
            '{' if depth == 0 => break,
            ';' if depth == 0 => break,
            _ if depth == 0 => top.push(ch),
            _ => {}
        }
    }
    top
}

/// Whether a Rust source holds a let chain: an `if` or a `while` whose condition has, at its top level, a `let` and an `&&` (`if let A = b
/// && let C = d`, `if let A = b && c`, `if a && let B = c`). Edition 2021 refuses it. A generic argument that holds `&&` (`::<&&str>`) at
/// the top of a condition would be read as one: the SDK has none, and the table below says what is and is not read.
fn has_let_chain(source: &str) -> bool {
    let code: Vec<char> = code_only(source).chars().collect();
    (0..code.len()).any(|at| {
        ["if", "while"].iter().any(|word| {
            if !word_at(&code, at, word) {
                return false;
            }
            let condition: Vec<char> = condition_after(&code, at + word.len()).chars().collect();
            condition.iter().collect::<String>().contains("&&") && (0..condition.len()).any(|i| word_at(&condition, i, "let"))
        })
    })
}

/// `1.88` or `1.88.0` as (1, 88).
fn version_of(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// The first compiler that has let chains (Rust 1.88, edition 2024 only).
const LET_CHAINS_FROM: (u32, u32) = (1, 88);

/// What is wrong with a scaffold that is written in `edition` and asks for `rust_version`, for an SDK whose source is `sdk`, if anything.
fn scaffold_fault(sdk: &str, edition: &str, rust_version: &str) -> Option<String> {
    if !has_let_chain(sdk) {
        return None;
    }
    if edition.trim().parse::<u32>().is_ok_and(|year| year >= 2024) {
        let floor = version_of(rust_version).unwrap_or((0, 0));
        if floor < LET_CHAINS_FROM {
            return Some(format!(
                "the SDK holds a let chain, which needs Rust {}.{}: the scaffold says rust-version {rust_version}",
                LET_CHAINS_FROM.0, LET_CHAINS_FROM.1
            ));
        }
        return None;
    }
    Some(format!("the SDK holds a let chain, which edition {edition} refuses: the scaffold has to write edition 2024"))
}

#[test]
fn the_scaffold_that_is_written_holds_the_edition_and_the_compiler_that_the_sdk_needs() {
    assert!(has_let_chain(RAW_SDK_RS), "the SDK holds a let chain (serve's `event` arm), or this test no longer tests anything: has_let_chain missed it");
    assert_eq!(scaffold_fault(RAW_SDK_RS, SCAFFOLD_EDITION, SCAFFOLD_RUST_VERSION), None);
    let written: toml::Value = toml::from_str(&render_cargo_toml("demo")).expect("the scaffold's Cargo.toml is TOML");
    assert_eq!(written["package"]["edition"].as_str(), Some(SCAFFOLD_EDITION));
    assert_eq!(written["package"]["rust-version"].as_str(), Some(SCAFFOLD_RUST_VERSION));
    assert_eq!(scaffold_fault(RAW_SDK_RS, written["package"]["edition"].as_str().unwrap(), written["package"]["rust-version"].as_str().unwrap()), None);
}

#[test]
fn the_old_scaffold_is_what_the_check_refuses() {
    // What the scaffold wrote until 2026-10-29 (red before the mend): edition 2021, and no compiler named at all.
    let said = scaffold_fault(RAW_SDK_RS, "2021", "1.85").expect("an SDK with a let chain in edition 2021 is refused");
    assert!(said.contains("let chain") && said.contains("edition 2021"), "{said}");
    let said = scaffold_fault(RAW_SDK_RS, "2018", "1.31").expect("so is an older edition");
    assert!(said.contains("edition 2018"), "{said}");
    // Edition 2024 with the compiler that edition alone asks for (1.85) is not enough: the let chain is 1.88.
    let said = scaffold_fault(RAW_SDK_RS, "2024", "1.85").expect("2024 with 1.85 is refused");
    assert!(said.contains("Rust 1.88") && said.contains("1.85"), "{said}");
    assert!(scaffold_fault(RAW_SDK_RS, "2024", "1.88.0").is_none() && scaffold_fault(RAW_SDK_RS, "2024", "1.95").is_none());
    // An SDK with no let chain is free of the rule.
    assert_eq!(scaffold_fault("fn main() { if a && b { } }", "2021", "1.70"), None);
}

#[test]
fn the_scaffold_is_in_the_edition_of_the_crate_that_carries_the_sdk() {
    let own: toml::Value = toml::from_str(crate::testkit::tree::read("Cargo.toml")).expect("Cursio's own Cargo.toml is TOML");
    assert_eq!(
        own["package"]["edition"].as_str(),
        Some(SCAFFOLD_EDITION),
        "the SDK is a file of this crate and is built here in this edition: a plugin that carries it has to be built in the same"
    );
    // The scaffold asks for no newer a compiler than the one that Cursio is built and tested with (a plugin that Cursio's own compiler could not
    // build would be a fault), and the SDK is compiled by that one in the tests.
    let own_version = version_of(own["package"]["rust-version"].as_str().expect("Cursio names its compiler")).expect("a version");
    let asked = version_of(SCAFFOLD_RUST_VERSION).expect("a version");
    assert!(asked <= own_version, "the scaffold asks for Rust {SCAFFOLD_RUST_VERSION}, newer than the {own_version:?} that Cursio is built with");
    assert!(asked >= (1, 85), "edition 2024 is Rust 1.85 at least: {SCAFFOLD_RUST_VERSION}");
}

#[test]
fn the_guide_that_plugin_skill_prints_names_the_compiler_and_the_edition_that_the_scaffold_asks_for() {
    let guide = plugin_authoring_guide_md();
    assert!(guide.contains(&format!("rust-version = \"{SCAFFOLD_RUST_VERSION}\"")), "the guide names another compiler than the scaffold's");
    assert!(guide.contains(&format!("Rust {SCAFFOLD_RUST_VERSION} or newer")), "{guide}");
    assert!(guide.contains(&format!("edition {SCAFFOLD_EDITION}")), "the guide names another edition than the scaffold's");
}

#[test]
fn the_check_for_a_let_chain_reads_what_a_compiler_would_and_not_what_only_looks_like_one() {
    for chain in [
        "fn f() { if let Some(a) = x && a > 0 { } }",
        "if let Ok(event) = parse(params)\n    && let Err(payload) = std::panic::catch_unwind(AssertUnwindSafe(|| {\n        run(event);\n    }))\n{\n}",
        "while let Some(x) = it.next() && x < 3 { }",
        "if ready && let Some(x) = y { }",
        "} else if a && let Some(b) = c {",
    ] {
        assert!(has_let_chain(chain), "{chain}");
    }
    for plain in [
        "if a && b { }",
        "if let Some(x) = y { let ok = a && b; }",
        "let ok = a && b;",
        "if let Some(x) = f(a && b) { }",
        "if let Some(&&x) = it.next() { }",
        "// if let Some(x) = y && z {\nfn f() {}",
        "/* if let Some(x) = y && z { */ fn f() {}",
        "let s = \"if let a = b && let c = d {\";",
        "let s = r#\"while let a = b && c {\"#;",
        "let c = '&'; if let Some(x) = c.checked() { }",
        "if let Some(x) = y { } else if a && b { }",
        "match v { Some(x) if x > 0 && y => {} _ => {} }",
        "let hunk_if = 1; let a = b && let_it_be;",
        "fn f<'a>(x: &'a str) -> bool { x.is_empty() && true }",
    ] {
        assert!(!has_let_chain(plain), "{plain}");
    }
}
