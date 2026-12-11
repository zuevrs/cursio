//! The program's own text, for the tests that read the sources.
//!
//! `programs()` hands over every file of `src/` that is not a test's, with the unit tests inside it taken out, so that a reader counts what the code says and not what its tests say. Two
//! readers use it besides the one here: the table of frame asks (`widgets::frame_asks_tests`) and the check that one function paints an agent's mark (`mark::painter_tests`).
//!
//! The lint tables of the look (the ladder of icon sizes, the corners, the edges of cards, the colour of words, the capsules, the frames, the things that move) are gone: a table that counts
//! how something is drawn goes red whenever the look is changed on purpose, and says nothing about what a person can do. What stays is `baseline_tests.rs`, which keeps two sizes of words from
//! being set on one baseline, a crooked line that was seen in a window.

#[path = "look_rules/baseline_tests.rs"]
mod baseline_tests;
#[path = "look_rules/counted_tests.rs"]
mod counted_tests;

/// A file of the program that is read: not this one, not the tests (`tests.rs`, `window_tests.rs`, `testkit/`, `words_test.rs`).
fn counted(path: &str) -> bool {
    !(path == "src/look_rules.rs" || path == "src/accent_rules.rs" || path == "src/dead_rules.rs" || is_a_test_path(path))
}

/// Whether a file or a folder on the way to it is named for tests, by its whole name: `tests`, `testkit`, `window_tests`, `words_test`, `test_home`. A name that has the letters in the middle
/// of a word (`latest.rs`, `contest`) is the program's, and is read like any other.
fn is_a_test_path(path: &str) -> bool {
    path.split('/').any(|part| {
        let name = part.strip_suffix(".rs").unwrap_or(part);
        matches!(name, "test" | "tests" | "testkit") || name.ends_with("_test") || name.ends_with("_tests") || name.starts_with("test_")
    })
}

/// The part of a file that is the program: what is left when each item that begins with `#[cfg(test)]` at the left edge is taken out,
/// a module of tests (it ends at the first `}` that stands alone at the left edge) or a function that is for tests only. Some files
/// have their tests in the middle and program after them, so this does not stop at the first `mod tests`.
fn program(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let opens = |line: &str| line.matches('{').count() > line.matches('}').count();
    let (mut kept, mut at) = (Vec::new(), 0);
    while at < lines.len() {
        if !lines[at].starts_with("#[cfg(test)]") {
            kept.push(lines[at]);
            at += 1;
            continue;
        }
        // The attribute, the others that follow it, and the line the item begins on.
        at += 1;
        while at < lines.len() && lines[at].starts_with("#[") {
            at += 1;
        }
        let begins = lines.get(at).copied().unwrap_or("");
        at += 1;
        if opens(begins) {
            while at < lines.len() && lines[at] != "}" {
                at += 1;
            }
            at += 1;
        }
    }
    kept.join("\n")
}

/// The program text of each counted file, with the file's name as `src/...`.
pub(crate) fn programs() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (name, text) in crate::testkit::sources::by_path() {
        if counted(name) {
            found.push((name.to_string(), program(text)));
        }
    }
    found
}

#[test]
fn the_unit_tests_of_a_file_are_not_its_program_wherever_they_stand() {
    let file = "fn draw() { glyph(a, 14.0, c); }\n#[cfg(test)]\nfn only_for_tests() { glyph(a, 9.0, c); }\nfn after() { glyph(a, 13.0, c); }\n\
                #[cfg(test)]\nmod tests {\n    fn t() { glyph(a, 7.0, c); }\n}\nfn later() {\n    glyph(a, 11.0, c);\n}\n\
                #[cfg(test)]\n#[allow(dead_code)]\nfn long_for_tests() {\n    glyph(a, 5.0, c);\n}\nfn last() { glyph(a, 15.0, c); }\n";
    let sizes: Vec<String> = program(file)
        .lines()
        .filter_map(|line| line.split_once("glyph(a, "))
        .map(|(_, rest)| rest.split(',').next().unwrap_or("").to_string())
        .collect();
    assert_eq!(sizes, ["14.0", "13.0", "11.0", "15.0"], "a module of tests is taken out where it stands, and what comes after it is read");
    assert!(counted("src/chat_ui.rs") && counted("src/workspace/card/ship_view.rs"));
    for path in ["src/look_rules.rs", "src/acp/tests.rs", "src/testkit/git.rs", "src/words_test.rs", "src/chat_ui/window_tests.rs"] {
        assert!(!counted(path), "{path}");
    }
}
