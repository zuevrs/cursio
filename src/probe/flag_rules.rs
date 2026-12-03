//! What a test may do to the process, read from the sources (b667). The check of what really happens is `probe::WindowGuard`'s `Drop` (`leak_tests`): the window test that leaves
//! a flag of the process turned fails by name when it lets go of the window lock. This is the cheap line before it, and the one for what that check does not read:
//! - a test file that TURNS the process's flag for motion (`set_reduce_motion(true)`, `set_reduce_motion(wanted)`, the helper `motion(cx, false)` that the window tests keep)
//!   has a way back in the same file (`set_reduce_motion(false)`, `motion(cx, true)`, or `forget_the_ask_for_less_in_test`, which a guard's `Drop` calls). It is a pair per
//!   FILE, so it does not see a test of a file that gives the flag back for the others and not for itself: r155's leak had a `motion(cx, true)` in the same file, and only the
//!   check at the window lock found it;
//! - a test that sets an environment variable of the process (`std::env::set_var`) gives it back (a `remove_var` in the file, or the same variable set to what it was), or says it
//!   runs in a process of its own (the comment `started for this one test` above it). The window lock does not read the environment, because a test that does not hold it sets
//!   `HOME` for a while and a change seen at the end of a window test is as likely its neighbour's.
//!
//! A test file is one `words_test::is_test_file` says; in any other file only the items that a `#[cfg(test)]` stands before are read (`test_text`). Comments and the insides of strings are left out, so
//! the fixtures of this file's own tests are no turn. There is no table of exceptions: a file that fails gives the flag back, as `workspace::sidebar_hide_tests::Held` does.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// A string of the same length as `text` with the comments and the insides of string and character literals made into spaces (newlines stay, so a line is the line it was).
fn blanked(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = chars.clone();
    let blank = |out: &mut Vec<char>, at: usize| {
        if out[at] != '\n' {
            out[at] = ' ';
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                blank(&mut out, i);
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                blank(&mut out, i);
                i += 1;
            }
            for at in [i, i + 1] {
                if at < chars.len() {
                    blank(&mut out, at);
                }
            }
            i += 2;
        } else if c == 'r' && matches!(next, Some('"') | Some('#')) && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) {
            // A raw string: r"..." or r#"..."# with any number of #.
            let mut hashes = 0;
            let mut at = i + 1;
            while chars.get(at) == Some(&'#') {
                hashes += 1;
                at += 1;
            }
            if chars.get(at) != Some(&'"') {
                i += 1;
                continue;
            }
            at += 1;
            let close: Vec<char> = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
            while at < chars.len() && chars[at..].iter().take(close.len()).ne(close.iter()) {
                blank(&mut out, at);
                at += 1;
            }
            i = at + close.len();
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    blank(&mut out, i);
                    i += 1;
                }
                if i < chars.len() {
                    blank(&mut out, i);
                }
                i += 1;
            }
            i += 1;
        } else if c == '\'' {
            // A character literal ('x', '\n', '\'', '"') and not a lifetime ('a): the closing quote comes within a few characters. Its inside is blanked too, so that a brace in one
            // (`'{'`) is no brace to whoever counts them (`item_end`, b4927).
            if next == Some('\\') {
                let mut at = i + 2;
                while at < chars.len() && chars[at] != '\'' && at < i + 12 {
                    at += 1;
                }
                for inside in i + 1..at.min(chars.len()) {
                    blank(&mut out, inside);
                }
                i = at + 1;
            } else if chars.get(i + 2) == Some(&'\'') {
                blank(&mut out, i + 1);
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out.into_iter().collect()
}

/// The words of what a file does with the process's flags: the lines (from 1) that turn motion off, whether a line gives it back, the lines that set an environment variable and
/// whether the file removes one or says its process is its own.
#[derive(Debug, Default, PartialEq, Eq)]
struct Reading {
    turns: Vec<usize>,
    gives_back: bool,
    sets_var: Vec<usize>,
}

/// The argument of the call that begins at `after` (the text after `name(`), up to its closing bracket.
fn argument(after: &str) -> &str {
    let mut depth = 0usize;
    for (at, c) in after.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return &after[..at],
            ')' => depth -= 1,
            _ => {}
        }
    }
    after
}

/// Whether `word` stands in `line` as a name of its own (not the end of a longer one: `set_reduce_motion(` has `motion(` in it).
fn names(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(at, _)| line[..at].chars().next_back().is_none_or(|before| !(before.is_alphanumeric() || before == '_')))
}

/// What the text of a test file (or the test part of another) says, with the comments and strings already blanked and `original` the text as it was (a marker is in a comment).
fn read(blank: &str, original: &str) -> Reading {
    let originals: Vec<&str> = original.lines().collect();
    let mut reading = Reading::default();
    let mut removes = false;
    let mut own_process = false;
    for (index, line) in blank.lines().enumerate() {
        let number = index + 1;
        for (at, _) in line.match_indices("set_reduce_motion(") {
            let asked = argument(&line[at + "set_reduce_motion(".len()..]).trim();
            if asked == "false" {
                reading.gives_back = true;
            } else {
                reading.turns.push(number);
            }
        }
        if names(line, "motion(cx, false)") {
            reading.turns.push(number);
        }
        if names(line, "motion(cx, true)") || line.contains("forget_the_ask_for_less_in_test(") {
            reading.gives_back = true;
        }
        if line.contains("remove_var(") {
            removes = true;
        }
        if line.contains("set_var(") {
            reading.sets_var.push(number);
            let from = index.saturating_sub(3);
            if originals[from..index].iter().any(|above| above.contains("started for this one test")) {
                own_process = true;
            }
        }
    }
    if removes || own_process {
        reading.sets_var.clear();
    }
    reading.turns.dedup();
    reading
}

/// The test code of a file, as a text of the length of the file with all the rest blanked (a line break stays, so a line is the line it was in the file): all of a test file, else the items that a
/// `#[cfg(test)]` or `#[cfg(all(test` marker stands before. A marker covers ONE item (`item_end`), and what follows it is the program's again: the rule had been that all that followed the first
/// marker was test code, so a `set_var` of the program that came after a `#[cfg(test)] use` early in a file was a fault of a test (b4927). A marker in a comment or a string is none. Empty where there
/// is no such item.
fn test_text(path: &str, text: &str) -> String {
    const MARKERS: [&str; 2] = ["#[cfg(test)]", "#[cfg(all(test"];
    if crate::words_test::is_test_file(path) {
        return text.to_string();
    }
    if !MARKERS.iter().any(|marker| text.contains(marker)) {
        return String::new();
    }
    let shown: Vec<char> = text.chars().collect();
    let code: Vec<char> = blanked(text).chars().collect();
    let markers: Vec<Vec<char>> = MARKERS.iter().map(|marker| marker.chars().collect()).collect();
    let mut kept = vec![false; shown.len()];
    let mut at = 0;
    while at < code.len() {
        if code[at] == '#' && markers.iter().any(|marker| code[at..].starts_with(marker)) {
            let end = item_end(&code, at);
            kept[at..end].fill(true);
            at = end.max(at + 1);
        } else {
            at += 1;
        }
    }
    shown.iter().zip(&kept).map(|(&c, &is_test)| if is_test || c == '\n' { c } else { ' ' }).collect()
}

/// Where the item that a marker at `from` stands before ends: the index past its last character. `code` is the text with the comments and strings blanked. The attributes after the marker are
/// part of the item; it ends at the `;` that is not inside brackets (a `use`, a `mod x;`, a `const`), or at the brace that closes its first block (a `fn`, a `mod x { .. }`, an `impl`), with a `;`
/// that follows that brace (`use a::{b, c};`, `static X: S = S { .. };`); a bracket that closes what began before the marker ends it before that bracket.
fn item_end(code: &[char], from: usize) -> usize {
    let mut depth = 0usize;
    let mut at = from;
    while at < code.len() {
        match code[at] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                if depth == 0 {
                    return at;
                }
                depth -= 1;
                if depth == 0 && code[at] == '}' {
                    return match code[at + 1..].iter().position(|c| !c.is_whitespace()) {
                        Some(gap) if code[at + 1 + gap] == ';' => at + gap + 2,
                        _ => at + 1,
                    };
                }
            }
            ';' if depth == 0 => return at + 1,
            _ => {}
        }
        at += 1;
    }
    code.len()
}

/// The faults of one file, each a line to read: what the file turns and does not give back, and the variables it sets and does not remove.
fn faults_in(path: &str, text: &str) -> Vec<String> {
    let part = test_text(path, text);
    if part.trim().is_empty() {
        return Vec::new();
    }
    let reading = read(&blanked(&part), &part);
    // The lines of `part` are the lines of the file.
    let line_of = |number: usize| number;
    let mut faults = Vec::new();
    if !reading.turns.is_empty() && !reading.gives_back {
        let lines: Vec<String> = reading.turns.iter().map(|n| line_of(*n).to_string()).collect();
        faults.push(format!(
            "{path}: turns the process's flag for motion (line {}) and gives it back nowhere in the file: put `widgets::forget_the_ask_for_less_in_test()` in the `Drop` of a guard that holds the window lock \
             (`workspace::sidebar_hide_tests::Held`), so that it runs when the test fails too",
            lines.join(", ")
        ));
    }
    if !reading.sets_var.is_empty() {
        let lines: Vec<String> = reading.sets_var.iter().map(|n| line_of(*n).to_string()).collect();
        faults.push(format!(
            "{path}: sets an environment variable of the process (line {}) and never removes one: put it back to what it was (`remove_var` when it was not there), or run the test in a \
             process of its own and say so above the call (`// SAFETY: this process was started for this one test`, as `gitops::unhappy_repos_tests`)",
            lines.join(", ")
        ));
    }
    faults
}

/// Every source file of the program, by path from the crate's folder.
fn read_sources() -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, String>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, root, into);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && let (Ok(text), Ok(relative)) = (fs::read_to_string(&path), path.strip_prefix(root))
            {
                into.insert(relative.to_string_lossy().replace('\\', "/"), text);
            }
        }
    }
    let root = crate::testkit::tree::root();
    let mut sources = BTreeMap::new();
    walk(&root.join("src"), root, &mut sources);
    sources
}

#[test]
fn a_test_gives_back_the_process_flag_and_the_variable_that_it_turned() {
    let sources = read_sources();
    // The scan must have read what it looks for: a folder that was not found, or a rule for the names of test files that stopped fitting, would pass with nothing to say. There are over
    // twenty files that turn motion off (and give it back) when this is written; ten is a floor that a clean-up of the tests does not reach.
    let turning = sources.iter().filter(|(path, text)| {
        let part = test_text(path, text);
        !part.trim().is_empty() && !read(&blanked(&part), &part).turns.is_empty()
    });
    assert!(turning.count() >= 10, "the scan found fewer than ten files that turn the flag for motion off: it is not reading the test files ({} sources read)", sources.len());
    let faults: Vec<String> = sources.iter().flat_map(|(path, text)| faults_in(path, text)).collect();
    assert!(faults.is_empty(), "a test leaves something of the process turned (b667):\n{}", faults.join("\n"));
}

#[test]
fn a_file_that_turns_motion_off_and_never_gives_it_back_is_found() {
    let leaker = "fn open(cx: &mut TestAppContext) {\n    cx.update(|cx| {\n        cx.set_reduce_motion(true);\n        follow_the_system(cx);\n    });\n}\n";
    let faults = faults_in("src/workspace/leaky_tests.rs", leaker);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("src/workspace/leaky_tests.rs: turns the process's flag for motion (line 3)"), "{faults:?}");
    // The helper that the window tests keep, `motion(cx, false)`, is the same turn.
    let helper = "fn open(cx: &mut TestAppContext) {\n    motion(cx, false);\n}\n";
    assert_eq!(faults_in("src/workspace/other_tests.rs", helper).len(), 1);
}

#[test]
fn a_way_back_in_the_file_is_a_pair() {
    let by_hand = "fn a(cx: &mut TestAppContext) {\n    cx.set_reduce_motion(true);\n    follow_the_system(cx);\n    cx.set_reduce_motion(false);\n}\n";
    assert!(faults_in("src/a_tests.rs", by_hand).is_empty());
    let helper = "fn motion(cx: &mut TestAppContext, wanted: bool) {\n    cx.set_reduce_motion(!wanted);\n}\nfn t(cx: &mut TestAppContext) {\n    motion(cx, false);\n    motion(cx, true);\n}\n";
    assert!(faults_in("src/b_tests.rs", helper).is_empty());
    let guard = "impl Drop for Held {\n    fn drop(&mut self) {\n        crate::widgets::forget_the_ask_for_less_in_test();\n    }\n}\nfn open(cx: &mut TestAppContext) {\n    cx.set_reduce_motion(true);\n}\n";
    assert!(faults_in("src/c_tests.rs", guard).is_empty());
}

#[test]
fn a_comment_or_a_string_is_no_turn_and_a_file_that_is_not_test_code_is_not_read() {
    let talk = "// cx.set_reduce_motion(true) is what a leaker does\nfn a() {\n    let said = \"cx.set_reduce_motion(true)\";\n    let raw = r#\"set_var(\"A\", 1)\"#;\n}\n";
    assert!(faults_in("src/d_tests.rs", talk).is_empty());
    let production = "pub fn follow(cx: &mut App) {\n    cx.set_reduce_motion(true);\n}\n";
    assert!(faults_in("src/widgets_like.rs", production).is_empty(), "the part before the first #[cfg(test)] is the program's");
    let both = "pub fn follow(cx: &mut App) {\n    cx.set_reduce_motion(true);\n}\n#[cfg(all(test, feature = \"offscreen\"))]\nmod tests {\n    fn t(cx: &mut App) {\n        cx.set_reduce_motion(true);\n    }\n}\n";
    let faults = faults_in("src/widgets_like.rs", both);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("line 7"), "the line is the file's, not the test part's: {faults:?}");
    let chars = "fn a() {\n    let quote = '\"';\n    let lifetime: &'static str = \"x\";\n    cx.set_reduce_motion(true);\n}\n";
    assert_eq!(faults_in("src/e_tests.rs", chars).len(), 1, "a quote in a character does not begin a string that hides what follows");
}

#[test]
fn a_variable_that_is_set_is_removed_or_belongs_to_a_process_of_its_own() {
    let bare = "fn t() {\n    unsafe { std::env::set_var(\"HOME\", \"/tmp/x\") };\n}\n";
    let faults = faults_in("src/f_tests.rs", bare);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("sets an environment variable of the process (line 2)"), "{faults:?}");
    let restored = "fn t(prev: Option<OsString>) {\n    unsafe { std::env::set_var(\"HOME\", \"/tmp/x\") };\n    match prev {\n        Some(v) => unsafe { std::env::set_var(\"HOME\", v) },\n        None => unsafe { std::env::remove_var(\"HOME\") },\n    }\n}\n";
    assert!(faults_in("src/g_tests.rs", restored).is_empty());
    let alone = "fn t() {\n    // SAFETY: this process was started for this one test and nothing else runs in it.\n    unsafe { std::env::set_var(\"GIT_CONFIG_GLOBAL\", \"/tmp/x\") };\n}\n";
    assert!(faults_in("src/h_tests.rs", alone).is_empty());
}

mod items_tests;
