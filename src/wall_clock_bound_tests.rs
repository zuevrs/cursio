//! A test that holds a measured time under a few milliseconds passes alone and fails on the machine that is busy or swaps: the gate ran one
//! at 150 ms that had cost 13 ms on the machine of its author and took 166 ms in the gate and 322 to 464 ms when alone on a Mac that was
//! swapping (the page faults of a swap are counted as the thread's own CPU time too), and two more that passed alone in the next round
//! (fix127, r6; `AGENTS.md`, Gotchas, "the causes that the hunts found most"). What a test may hold a measured time to is a MULTIPLE of a
//! reference that was run on the same thread right before it, a COUNT of what was done, a clock that the test steps (`advance_clock`), or a
//! DEADLINE that is long enough to be a hang and not a stall (seconds, never a few hundred milliseconds).
//!
//! This reads the sources and finds every assertion that says a measured time is `<` or `<=` than a bound of less than `SHORTEST_MS`:
//! `assert!(took < Duration::from_millis(100))`, `assert!(each.as_millis() < 30)`, in any of the macros of the assert family, on one line
//! or on several, with the comments and the insides of strings left out. A place that is not in `STAY` is a fault of the new test, and says
//! how to mend it. `STAY` is the places that are, each with how many and why they stay; a number that is higher than the code needs is
//! lowered, so the table only shrinks. It is a grep and cannot see a bound that is kept in a name (`const WITHIN: Duration = ...;
//! assert!(took < WITHIN)`), a lower bound (`>=` cannot fail on a slow machine) or a wait that is no assertion (`while elapsed < ...`: a
//! deadline loop is the cure, not the fault). Its rows are keyed by PATH, like those of `look_rules`: a file that is moved takes its row along.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A bound of fewer milliseconds than this is refused in a new assertion. A bound of 250 ms is where the places that were looked at and
/// kept begin (`library_import.rs`, `library_cmd.rs` and `paste_chip/tests.rs` hold exactly 250 on what blocks for ever when it is a fault).
const SHORTEST_MS: f64 = 250.0;

/// The places that hold a measured time under `SHORTEST_MS`, and stay: a file, how many assertions, why. Each is one of the best of several
/// runs (a stall has to hit every run), a bound on the thread's own CPU time with the work pinned too, or a mean over thousands of calls.
/// None of them is a wall-clock wait on one run. New rows are for a reason that a reader can check, and are not added to make a test pass.
const STAY: &[(&str, usize, &str)] = &[
    ("src/chat_ui/tests/history_rail.rs", 1, "thread CPU time of reading a 140 KB answer for its first words; 50 ms for work of about a millisecond, and the words are pinned as well"),
    ("src/atomic_file/disk_failure_tests.rs", 1, "the best of nine quick writes of 256 KiB (`min` of nine runs, r124 merge): a stall has to hit all nine"),
    ("src/hooks.rs", 1, "the best of five calls of a hook to a socket that nobody listens at: a refusal that comes at once, 100 ms is a stall of every one of five"),
    ("src/limits.rs", 1, "the best of eight runs of the status line when the person has none of their own: a stall has to hit all eight"),
    ("src/server_connect_tests.rs", 1, "the sum of the pauses that the wait asked for, counted in a closure and never slept: no clock is read, so no machine can make it long"),
    ("src/server_disk_failure_tests.rs", 1, "the best of five saves of a pane into a folder that refuses the write (`min` of five runs, r124 merge): a stall has to hit all five"),
    ("src/session_hostile_banner_tests.rs", 1, "the least of five runs of the longest call (`longest_call_least`): a long call that a loaded machine made is not a call that hangs, and one that hangs is long every time"),
    ("src/session_index/tests.rs", 1, "thread CPU time of one query on an index of ten thousand Threads, whose size is pinned in the same test; the name of the test says fifty"),
    ("src/theme.rs", 1, "the mean of 3,200 workings out of a scheme, 2 ms each for a few microseconds of work: one stall moves the mean by nothing"),
];

/// The places that hold a measured time under `SHORTEST_MS` and are NOT looked at and kept: the longest of many calls of the window's own thread
/// (`watch_calls`) or of the holds of the screen's lock, in the hostile-session tests of `night_computer_wire_hostile` (r122), which were written
/// on a base that had no such guard, so the merge of r124 met both. A maximum is the measure that a stall of the machine hits (three of them
/// failed in the crowd of the gate of r123 and passed alone). They are owed a mend (`b400`, the task `fix134`), each to the bound that proves
/// what its test is about: a call that waited for a connection or for a frame would be held for as long as the pause or the quiet of the line,
/// which is seconds in most of them and 800 ms in one. The table only shrinks, a file that is not here has none, and a row is never added: a
/// new test takes one of the ways that the doc above names.
const OWED: &[(&str, usize, &str)] = &[
    ("src/session_hostile_reconnect_tests.rs", 5, "owed to b400: the longest call of the window's own thread while a computer is looked for, mended in twelve rounds, asked in a tight loop, dead beside a live one, and never answered by one that listens"),
    ("src/session_hostile_stream_tests.rs", 8, "owed to b400: the longest call of the window's own thread while a frame is read or a connection is mended (six), and the longest hold of the screen's lock by one frame or one snapshot of many megabytes (two)"),
];

/// The text of a Rust file with its comments and the insides of its strings and characters blanked (newlines kept, so a line is the line
/// of the file): what is searched is code only, never a sentence of a comment or a sample in a string.
fn code_only(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    while at < chars.len() {
        let (c, next) = (chars[at], chars.get(at + 1).copied());
        let after_word = at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_');
        if c == '/' && next == Some('/') {
            while at < chars.len() && chars[at] != '\n' {
                out.push(' ');
                at += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while at < chars.len() {
                if chars[at] == '/' && chars.get(at + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    at += 2;
                } else if chars[at] == '*' && chars.get(at + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(blank(chars[at]));
                    at += 1;
                }
            }
        } else if c == 'r' && (!after_word || byte_string_start(&chars, at)) && matches!(next, Some('"' | '#')) && raw_string_hashes(&chars, at).is_some() {
            // r"..." and r#"..."#: the closing quote is followed by as many hashes as the opening had.
            let hashes = raw_string_hashes(&chars, at).unwrap_or(0);
            out.extend(std::iter::repeat_n(' ', hashes + 2));
            at += hashes + 2;
            while at < chars.len() {
                if chars[at] == '"' && (0..hashes).all(|n| chars.get(at + 1 + n) == Some(&'#')) {
                    out.extend(std::iter::repeat_n(' ', hashes + 1));
                    at += hashes + 1;
                    break;
                }
                out.push(blank(chars[at]));
                at += 1;
            }
        } else if c == '"' {
            out.push('"');
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                if chars[at] == '\\' && at + 1 < chars.len() {
                    out.push(' ');
                    at += 1;
                }
                out.push(blank(chars[at]));
                at += 1;
            }
            out.push('"');
            at += 1;
        } else if c == '\'' && next == Some('\\') {
            // A character with an escape: '\n', '\'', '\u{1f600}'.
            out.push('\'');
            at += 1;
            while at < chars.len() && chars[at] != '\'' {
                if chars[at] == '\\' && at + 1 < chars.len() {
                    out.push(' ');
                    at += 1;
                }
                out.push(blank(chars[at]));
                at += 1;
            }
            out.push('\'');
            at += 1;
        } else if c == '\'' && chars.get(at + 2) == Some(&'\'') {
            // A plain character: 'x', '"'. A lifetime has no closing quote two places on and is left as it is.
            out.push_str("' '");
            at += 3;
        } else {
            out.push(c);
            at += 1;
        }
    }
    out
}

/// Whether the `r` at `at` is the second letter of a `br` that begins a raw byte string.
fn byte_string_start(chars: &[char], at: usize) -> bool {
    at >= 1 && chars[at - 1] == 'b' && !(at >= 2 && (chars[at - 2].is_alphanumeric() || chars[at - 2] == '_'))
}

/// How many hashes a raw string that begins at `at` (an `r`) has, when it is one: `r"` has none, `r##"` two; `r#x` is not a raw string.
fn raw_string_hashes(chars: &[char], at: usize) -> Option<usize> {
    let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
    (chars.get(at + 1 + hashes) == Some(&'"')).then_some(hashes)
}

/// The assert macros: the text between the brackets of each call and the line it begins on.
fn assertions(code: &str) -> Vec<(usize, &str)> {
    const NAMES: &[&str] = &["assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne", "assert_matches"];
    let mut found = Vec::new();
    for name in NAMES {
        for (at, _) in code.match_indices(name) {
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &code[at + name.len()..];
            let Some(rest) = rest.strip_prefix('!').map(str::trim_start) else { continue };
            if !rest.starts_with(['(', '[', '{']) {
                continue;
            }
            let begins = code.len() - rest.len() + 1;
            let mut depth = 0;
            let mut end = None;
            for (offset, c) in rest.char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(end) = end {
                let line = code[..at].matches('\n').count() + 1;
                found.push((line, &code[begins..begins + end - 1]));
            }
        }
    }
    found.sort_by_key(|(line, _)| *line);
    found
}

/// How many milliseconds a duration written as `Duration::from_millis(30)`, `std::time::Duration::from_secs_f64(0.1)` and the like is, when
/// its argument is a number written out (a name is not known) and `right` begins with one.
fn duration_ms(right: &str) -> Option<f64> {
    let right = right.strip_prefix("std::time::").or_else(|| right.strip_prefix("time::")).unwrap_or(right);
    let right = right.strip_prefix("Duration::from_")?;
    let (unit, rest) = right.split_once('(')?;
    let number = rest.split_once(')')?.0;
    let per_ms = match unit {
        "millis" => 1.0,
        "micros" => 1_000.0,
        "nanos" => 1_000_000.0,
        "secs" | "secs_f64" | "secs_f32" => 0.001,
        _ => return None,
    };
    Some(leading_number(number)? / per_ms)
}

/// The number that a literal begins with, `10` of `10u64` and `0.1` of `0.1f64` (`_` between digits is allowed): none when it begins with a name.
fn leading_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '_' || c == '.')).unwrap_or(text.len());
    text[..end].replace('_', "").parse().ok()
}

/// How many milliseconds a bare number is, said of what `.as_millis()`, `.as_micros()` and the like give, when `left` ends with one.
fn number_ms(left: &str, right: &str) -> Option<f64> {
    let per_ms = [(".as_millis()", 1.0), (".as_micros()", 1_000.0), (".as_nanos()", 1_000_000.0), (".as_secs_f64()", 0.001), (".as_secs_f32()", 0.001), (".as_secs()", 0.001)]
        .iter()
        .find(|(call, _)| left.trim_end().ends_with(call))?
        .1;
    Some(leading_number(right)? / per_ms)
}

/// Whether what stands left of the operator is a constant (`MOTION`, `Motion::SLOW`): a pin of a number that is written in the code, no
/// measurement of anything.
fn is_a_constant(left: &str) -> bool {
    let word: String = left.trim_end().chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':').collect::<Vec<_>>().into_iter().rev().collect();
    let last = word.rsplit("::").next().unwrap_or("");
    last.chars().any(|c| c.is_ascii_uppercase()) && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// How many comparisons in the text of one assertion hold something that is measured under `SHORTEST_MS`.
fn short_bounds(statement: &str) -> usize {
    let mut found = 0;
    for (at, _) in statement.match_indices('<') {
        let before = &statement[..at];
        let after = &statement[at + 1..];
        // A shift and the angle of a generic (`::<`) are no comparison.
        if before.ends_with(['<', ':']) || after.starts_with('<') {
            continue;
        }
        let right = after.strip_prefix('=').unwrap_or(after).trim_start();
        let ms = duration_ms(right).or_else(|| number_ms(before, right));
        if ms.is_some_and(|ms| ms < SHORTEST_MS) && !is_a_constant(before) {
            found += 1;
        }
    }
    found
}

/// The lines of a file with an assertion that holds a measured time under `SHORTEST_MS`.
fn short_lines(text: &str) -> Vec<usize> {
    let code = code_only(text);
    assertions(&code).into_iter().flat_map(|(line, statement)| std::iter::repeat_n(line, short_bounds(statement))).collect()
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn a_test_holds_no_measured_time_under_250_ms_but_in_the_places_that_were_looked_at_and_the_table_only_shrinks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for file in &files {
        let name = file.strip_prefix(root).unwrap_or(file).to_string_lossy().to_string();
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        let lines = short_lines(&text);
        if !lines.is_empty() {
            found.insert(name, lines);
        }
    }
    let mut wrong = Vec::new();
    for (file, lines) in &found {
        let allowed = STAY.iter().chain(OWED).find(|(name, _, _)| name == file).map_or(0, |row| row.1);
        if lines.len() > allowed {
            wrong.push(format!(
                "{file}: {} assertion(s) hold a measured time under {SHORTEST_MS} ms (lines {lines:?}), the table allows {allowed}: a machine that is busy or swaps fails them \
                 and they pass alone. Hold it to a multiple of a reference run on the same thread right before it, a count of what was done, a clock \
                 the test steps, or a deadline of seconds",
                lines.len()
            ));
        }
    }
    for (file, allowed, why) in STAY.iter().chain(OWED) {
        let seen = found.get(*file).map_or(0, Vec::len);
        if seen < *allowed {
            wrong.push(format!("{file}: the table says {allowed} ({why}) and the code has {seen}: lower the number, the table only shrinks"));
        }
        assert!(why.split_whitespace().count() >= 5, "{file}: a row says why it stays, in words");
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn what_is_a_short_bound_in_an_assertion_and_what_is_not() {
    let lines = |code: &str| short_lines(code);
    // The spellings that were found in the code.
    assert_eq!(lines("fn t() {\n    assert!(best < Duration::from_millis(30), \"{best:?}\");\n}"), [2]);
    assert_eq!(lines("fn t() { assert!(best <= std::time::Duration::from_millis(249)); }"), [1]);
    assert_eq!(lines("fn t() { assert!(started.elapsed().as_millis() < 100, \"slow\"); }"), [1]);
    assert_eq!(lines("fn t() { assert!(each.as_micros() < 2_000); }"), [1]);
    assert_eq!(lines("fn t() { assert!(took.as_secs_f64() < 0.2); }"), [1]);
    assert_eq!(lines("fn t() { assert!(took < Duration::from_secs_f64(0.1)); }"), [1]);
    assert_eq!(lines("fn t() { debug_assert!(took < Duration::from_millis(5)); }"), [1]);
    // On several lines, and two in one.
    assert_eq!(lines("fn t() {\n    assert!(\n        a < Duration::from_millis(10) && b < Duration::from_millis(20),\n        \"{a:?}\"\n    );\n}"), [2, 2]);
    // What is no short bound: 250 and more, a lower bound, a name, a constant that is pinned, a wait that is no assertion.
    assert!(lines("fn t() { assert!(best < Duration::from_millis(250)); }").is_empty());
    assert!(lines("fn t() { assert!(took < Duration::from_secs(2)); }").is_empty());
    assert!(lines("fn t() { assert!(took >= Duration::from_millis(100)); }").is_empty());
    assert!(lines("fn t() { assert!(took.as_millis() > 10); }").is_empty());
    assert!(lines("fn t() { assert!(took < limit); }").is_empty());
    assert!(lines("fn t() { assert!(took < Duration::from_millis(n)); }").is_empty());
    assert!(lines("fn t() { assert!(MOTION <= Duration::from_millis(100)); }").is_empty());
    assert!(lines("fn t() { assert!(Motion::SLOW <= Duration::from_millis(100), \"a constant\"); }").is_empty());
    assert!(lines("fn t() { while waited < Duration::from_millis(100) { wait(); } }").is_empty());
    assert!(lines("fn t() { assert!(v.iter().map(f).collect::<Vec<_>>().len() < 10); }").is_empty());
    // What is in a comment or a string is not code.
    assert!(lines("fn t() {\n    // assert!(took < Duration::from_millis(5));\n    let s = \"assert!(took < Duration::from_millis(5))\";\n}").is_empty());
    assert!(lines("fn t() { let s = r#\"assert!(took < Duration::from_millis(5))\"#; let c = '\"'; assert!(took < Duration::from_secs(1)); }").is_empty());
    assert_eq!(lines("fn t() { let c = '\"'; let l: &'static str = \"\"; assert!(took < Duration::from_millis(5)); }"), [1]);
}
