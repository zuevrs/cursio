//! A test that holds a measured time under a few milliseconds passes alone and fails on the machine that is busy or swaps: the gate ran one
//! at 150 ms that had cost 13 ms on the machine of its author and took 166 ms in the gate and 322 to 464 ms when alone on a Mac that was
//! swapping (the page faults of a swap are counted as the thread's own CPU time too), and two more that passed alone in the next round
//! (fix127, r6: the causes that the hunts for flaky tests found most). What a test may hold a measured time to is a MULTIPLE of a
//! reference that was run on the same thread right before it, a COUNT of what was done, a clock that the test steps (`advance_clock`), or a
//! DEADLINE that is long enough to be a hang and not a stall (seconds, never a few hundred milliseconds).
//!
//! This reads the sources and finds every assertion that says a measured time is `<` or `<=` than a bound of less than `SHORTEST_MS`:
//! `assert!(took < Duration::from_millis(100))`, `assert!(each.as_millis() < 30)`, in any of the macros of the assert family, on one line
//! or on several, with the comments and the insides of strings left out. Since `fix139` (i4, b416) it sees the two ways that such a bound
//! was hidden from the first reading: a bound that is kept in a NAME that the same file gives a number or a duration (`const WITHIN:
//! Duration = ...; assert!(took < WITHIN)`, `const LIMIT: u64 = 40; assert!(took_ms < LIMIT)`, a `static`, a `let` before it, a path such as
//! `Self::LIMIT`), and a RATIO of two times that were read on the wall clock (`assert!(slow.as_secs_f64() / fast.as_secs_f64() < 3.0)`,
//! the same through a `let ratio = ...;`, or `assert!(slow < fast * 3)`): a stall of the machine in the run of the smaller one moves a ratio
//! as it moves a bound, so a ratio is held to the thread's CPU clock (`thread_cpu_time`) or to a count, which the four tests that were
//! mended so (r65) do. A place that is not in `STAY` is a fault of the new test, and says how to mend it. `STAY` is the places that are, each
//! with how many and why they stay; a number that is higher than the code needs is lowered, so the table only shrinks, and `SEEN` is the
//! places that the second reading found and that were not mended in that task, listed with their lines in its report, which only shrinks too.
//! What it still cannot see: a name that the same file does not define (a parameter, a constant of another file), a ratio of readings that a
//! helper of another file took, a lower bound (`>=` cannot fail on a slow machine) or a wait that is no assertion (`while elapsed < ...`:
//! a deadline loop is the cure, not the fault). The hostile-session tests keep their bound in a parameter of `never_held` on purpose: the
//! best of three runs of the whole scenario, held to a third of the wait that a held call would have waited for. Its rows are keyed by
//! PATH, like those of `look_rules`: a file that is moved takes its row along.

use std::collections::BTreeMap;

/// A bound of fewer milliseconds than this is refused in a new assertion. A bound of 250 ms is where the places that were looked at and
/// kept begin (`library_import.rs`, `library_cmd.rs` and `paste_chip/tests.rs` hold exactly 250 on what blocks for ever when it is a fault).
const SHORTEST_MS: f64 = 250.0;

/// The places that hold a measured time under `SHORTEST_MS`, and stay: a file, how many assertions, why. Each is one of the best of several
/// runs (a stall has to hit every run), a bound on the thread's own CPU time with the work pinned too, or the mean of thousands of calls on that clock.
/// None of them is a wall-clock wait on one run. New rows are for a reason that a reader can check, and are not added to make a test pass.
const STAY: &[(&str, usize, &str)] = &[
    ("src/chat_ui/tests/history_rail.rs", 1, "thread CPU time of reading a 140 KB answer for its first words; 50 ms for work of about a millisecond, and the words are pinned as well"),
    ("core/src/atomic_file/disk_failure_tests.rs", 1, "the best of nine quick writes of 256 KiB (`min` of nine runs, r124 merge): a stall has to hit all nine"),
    ("core/src/hooks.rs", 1, "the best of five calls of a hook to a socket that nobody listens at: a refusal that comes at once, 100 ms is a stall of every one of five"),
    ("core/src/limits.rs", 1, "the best of eight runs of the status line when the person has none of their own: a stall has to hit all eight"),
    ("core/src/server_connect_tests.rs", 1, "the sum of the pauses that the wait asked for, counted in a closure and never slept: no clock is read, so no machine can make it long"),
    ("core/src/server_disk_failure_tests.rs", 1, "the best of five saves of a pane into a folder that refuses the write (`min` of five runs, r124 merge): a stall has to hit all five"),
    ("src/session_hostile_banner_tests.rs", 1, "the least of five runs of the longest call (`longest_call_least`): a long call that a loaded machine made is not a call that hangs, and one that hangs is long every time"),
    ("core/src/session_index/tests.rs", 1, "thread CPU time of one query on an index of ten thousand Threads, whose size is pinned in the same test; the name of the test says fifty"),
    ("src/theme.rs", 1, "thread CPU time of the mean of thousands of workings out of a scheme, 2 ms each for about 0.17 ms of work: the wait for a core is not in it (the mean of the wall clock failed at a load of 105 to 130)"),
];

/// The places that hold a measured time under `SHORTEST_MS` and are NOT looked at and kept. It was thirteen assertions of the hostile-session
/// tests of `night_computer_wire_hostile` (r122), written on a base that had no such guard, so the merge of r124 met them: the longest of
/// many calls of the window's own thread (`watch_calls`) and the longest hold of the screen's lock, a maximum, which is the measure that a stall
/// of the machine hits (three of them failed in the crowd of the gate of r123 and passed alone). It is EMPTY since the task `fix134` (`t1`,
/// `b400`): eleven are read by `never_held` of `session_hostile_kit.rs` (the best of three runs of the whole scenario, held to a third of the
/// shortest wait that a call could be held for, or half of the quiet of its own line), and two are a COUNT of the times that the screen was
/// taken while a frame of 48 MiB was parsed. Nothing is owed, a row is never added, and a new test takes one of the ways that the doc above names.
const OWED: &[(&str, usize, &str)] = &[];

/// The places that the second reading found (`fix139`, i4, b416: a bound kept in a name, a ratio of two wall-clock times) and that were NOT
/// mended in that task, because a mend that holds the same fact to something else was more than a line or two: a file, how many, what and why.
/// It is EMPTY since the task `fix143` (`i4`, `b430`): the one place that was left, a hook's call to a server that listens, held to the hook's own
/// deadline `OUTSIDE_WITHIN`, is a count now (a call that gets through was inside the deadline, because `tell_within` says `TimedOut` when it was
/// not, and every call puts ONE word to the server). Nothing is owed, a row is never added, and a new test takes one of the ways that the doc names.
const SEEN: &[(&str, usize, &str)] = &[];

/// How many assertions `SEEN` allowed when it was made. The table only shrinks, so this only goes down, and it ended at none.
const SEEN_AT_MOST: usize = 0;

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

/// Where each line of a text begins, so that the line of a place is looked up (`line_of`) and not counted from the top of the file each time: a test
/// file of ten thousand lines holds thousands of assertions and as many names, and the count of every line above each of them was most of what this
/// test did (it was 16 s of CPU alone on a quiet laptop and ten times that on a busy one).
struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    fn of(code: &str) -> Lines {
        Lines { starts: std::iter::once(0).chain(code.match_indices('\n').map(|(at, _)| at + 1)).collect() }
    }

    /// The line, counted from 1, that the byte `at` is on: one more than the newlines before it.
    fn line_of(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at)
    }
}

/// The assert macros: the text between the brackets of each call and the line it begins on, in the order of the code. One look through the code finds
/// them all: each name of `NAMES` has `assert` in it, with `debug_` before it or `_eq`, `_ne` or `_matches` after it.
fn assertions<'a>(code: &'a str, lines: &Lines) -> Vec<(usize, &'a str)> {
    const NAMES: &[&str] = &["assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne", "assert_matches"];
    const WORD: &str = "assert";
    let mut found = Vec::new();
    for (at, _) in code.match_indices(WORD) {
        // The macro begins at the `debug_` that stands before the word, when one does.
        let start = if code[..at].ends_with("debug_") { at - "debug_".len() } else { at };
        if code[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let rest = &code[at + WORD.len()..];
        let suffix = ["_eq", "_ne", "_matches"].into_iter().find(|suffix| rest.starts_with(suffix)).unwrap_or("");
        if !NAMES.contains(&&code[start..at + WORD.len() + suffix.len()]) {
            continue;
        }
        let Some(rest) = rest[suffix.len()..].strip_prefix('!').map(str::trim_start) else { continue };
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
            found.push((lines.line_of(start), &code[begins..begins + end - 1]));
        }
    }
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

/// What a `Duration` is read into a number by, and what a test says to read a clock: the readings that a bound or a ratio is made of.
const TIME_CALLS: &[&str] = &[".as_millis()", ".as_micros()", ".as_nanos()", ".as_secs_f64()", ".as_secs_f32()", ".as_secs()", ".elapsed()"];

/// What reads the WALL clock: a stall of the machine in a run moves what it reads.
const WALL_CLOCKS: &[&str] = &["Instant::now", ".elapsed()", "SystemTime::now", ".duration_since("];

/// What reads the CPU clock of the thread: the time that the thread itself used, which another thread's turn on the core does not move.
const CPU_CLOCKS: &[&str] = &["thread_cpu_time", "cpu_time", "CLOCK_THREAD_CPUTIME_ID", "ThreadCpu"];

/// A name that a file gives a value: `const LIMIT: u64 = 40;`, a `static`, `let within = Duration::from_millis(30);`.
#[derive(Debug)]
struct Definition {
    /// The line of the name, and where in the code its keyword stands.
    line: usize,
    at: usize,
    name: String,
    /// What stands right of the `=`, up to the `;`.
    value: String,
}

/// What a name stands for when its value is only a number or only a duration.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    /// A bare number (`40`, `0.2`, `40_u64`): the unit is told by what it is held against (`took_ms`, `.as_millis()`).
    Number(f64),
    /// A duration, in milliseconds.
    Ms(f64),
}

/// The text up to the first `;` that is not inside a bracket, and where that `;` stands (the end of the text when there is none).
fn up_to_semicolon(text: &str) -> &str {
    let mut depth = 0i32;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth <= 0 => return &text[..at],
            _ => {}
        }
        if depth < 0 {
            return &text[..at];
        }
    }
    text
}

/// Every `let`, `const` and `static` of the code that gives a name a value, in the order of the file. A pattern (`let Some(x) = ...`,
/// `let (a, b) = ...`) is not a name that holds a value, and is left out.
fn definitions(code: &str, lines: &Lines) -> Vec<Definition> {
    let mut found = Vec::new();
    for keyword in ["let ", "const ", "static "] {
        for (at, _) in code.match_indices(keyword) {
            if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &code[at + keyword.len()..];
            let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let name = &rest[..end];
            if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let after = rest[end..].trim_start();
            if !(after.starts_with(':') || after.starts_with('=')) || after.starts_with("==") {
                continue;
            }
            // The type, if there is one, ends at the `=` that is not part of a longer sign.
            let Some(eq) = after.char_indices().find(|(i, c)| {
                *c == '=' && !after[..*i].ends_with(['=', '!', '<', '>']) && !after[i + 1..].starts_with(['=', '>'])
            }) else {
                continue;
            };
            let value = up_to_semicolon(&after[eq.0 + 1..]).trim();
            found.push(Definition { line: lines.line_of(at), at, name: name.to_string(), value: value.to_string() });
        }
    }
    found.sort_by_key(|definition| definition.at);
    found
}

/// How many `Duration` units there are in a millisecond, by the name of the constructor.
fn per_ms(unit: &str) -> Option<f64> {
    Some(match unit {
        "millis" => 1.0,
        "micros" => 1_000.0,
        "nanos" => 1_000_000.0,
        "secs" | "secs_f64" | "secs_f32" => 0.001,
        _ => return None,
    })
}

/// The value of a definition when it is a number, or a duration made of a number (`Duration::from_millis(40)` and nothing after it).
fn bound_of(value: &str) -> Option<Bound> {
    let value = value.trim();
    let plain = value.strip_prefix("std::time::").or_else(|| value.strip_prefix("time::")).unwrap_or(value);
    if let Some(call) = plain.strip_prefix("Duration::from_") {
        let (unit, rest) = call.split_once('(')?;
        let (argument, after) = rest.split_once(')')?;
        let Bound::Number(number) = bound_of(argument)? else { return None };
        let per = per_ms(unit)?;
        return after.trim().is_empty().then_some(Bound::Ms(number / per));
    }
    let number = leading_number(value)?;
    let end = value.find(|c: char| !(c.is_ascii_digit() || c == '_' || c == '.')).unwrap_or(value.len());
    let suffix = value[end..].trim().trim_start_matches('_');
    const SUFFIXES: &[&str] = &["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64"];
    (suffix.is_empty() || SUFFIXES.contains(&suffix)).then_some(Bound::Number(number))
}

/// The operand that ends where `before` ends: what follows the last `&&`, `||`, `,` or opening bracket that is still open.
fn left_operand(before: &str) -> &str {
    let bytes = before.as_bytes();
    let mut depth = 0;
    for at in (0..bytes.len()).rev() {
        match bytes[at] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth == 0 => return &before[at + 1..],
            b'(' | b'[' | b'{' => depth -= 1,
            b',' if depth == 0 => return &before[at + 1..],
            b'&' | b'|' if depth == 0 && at > 0 && bytes[at - 1] == bytes[at] => return &before[at + 1..],
            _ => {}
        }
    }
    before
}

/// The operand that begins where `after` begins: up to the next `&&`, `||`, `,` or closing bracket that closes nothing of its own.
fn right_operand(after: &str) -> &str {
    let bytes = after.as_bytes();
    let mut depth = 0;
    for at in 0..bytes.len() {
        match bytes[at] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => return &after[..at],
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => return &after[..at],
            b'&' | b'|' if depth == 0 && bytes.get(at + 1) == Some(&bytes[at]) => return &after[..at],
            _ => {}
        }
    }
    after
}

/// The name that makes up `right` alone, without the path before it (`Self::LIMIT` is `LIMIT`) and without a cast after it (`LIMIT as u128`):
/// none where it is a call, a macro, a method, a field, a sum or anything but a name.
fn bound_name(right: &str) -> Option<&str> {
    let right = right.trim_start();
    let end = right.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).unwrap_or(right.len());
    let name = right[..end].rsplit("::").next()?;
    if right[end..].trim_start().starts_with(['(', '!', '.', '[', '+', '-', '*', '/', '%']) {
        return None;
    }
    (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit())).then_some(name)
}

/// The nearest definition of `name` that stands above `line`, or the first one below it when none does.
fn definition_of<'a>(name: &str, line: usize, defs: &'a [Definition]) -> Option<&'a Definition> {
    let named = || defs.iter().filter(|definition| definition.name == name);
    named().rfind(|definition| definition.line <= line).or_else(|| named().next())
}

/// The words of a text, as the names that it holds.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|word| !word.is_empty())
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_') && !text.starts_with(|c: char| c.is_ascii_digit())
}

/// How many units of a bare number's own kind make a millisecond, when the word that ends `left` says what it counts: `took_ms` and `ms` are
/// milliseconds, `waited_secs` seconds. A word that only ends in the letters (`items`) says nothing.
fn unit_of_name(left: &str) -> Option<f64> {
    let left = left.trim_end();
    let start = left.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |at| at + 1);
    let word = &left[start..];
    let ends = |names: &[&str]| names.iter().any(|name| word == *name || word.ends_with(&format!("_{name}")));
    if ends(&["ms", "millis"]) {
        Some(1.0)
    } else if ends(&["us", "micros"]) {
        Some(1_000.0)
    } else if ends(&["secs", "seconds"]) {
        Some(0.001)
    } else {
        None
    }
}

/// Whether a text reads a clock: a time call on a reading, or one of the clocks themselves.
fn reads_a_clock(text: &str) -> bool {
    WALL_CLOCKS.iter().chain(CPU_CLOCKS).chain(TIME_CALLS).any(|clock| text.contains(clock))
}

/// Whether a text is made of a reading of a clock: it says so itself (`took.as_millis()`), or it holds a name whose `let` above did.
fn from_a_clock(text: &str, line: usize, defs: &[Definition]) -> bool {
    reads_a_clock(text) || words(text).any(|word| definition_of(word, line, defs).is_some_and(|definition| reads_a_clock(&definition.value)))
}

/// How many milliseconds the bound is that a NAME stands for on the right of a comparison, when the file gives the name a number or a
/// duration and the left of the comparison is a time. A duration is held against what a clock gave (a duration that the code worked out is
/// no measurement); a bare number is in the unit that the call or the name on the left says.
fn named_ms(before: &str, right: &str, line: usize, defs: &[Definition]) -> Option<f64> {
    let name = bound_name(right)?;
    let left = left_operand(before);
    match bound_of(&definition_of(name, line, defs)?.value)? {
        Bound::Ms(ms) => from_a_clock(left, line, defs).then_some(ms),
        Bound::Number(number) => number_ms(before, &number.to_string()).or_else(|| unit_of_name(left).map(|per| number / per)),
    }
}

/// How many comparisons in the text of one assertion hold something that is measured under `SHORTEST_MS`.
fn short_bounds(statement: &str, line: usize, defs: &[Definition]) -> usize {
    let mut found = 0;
    for (at, _) in statement.match_indices('<') {
        let before = &statement[..at];
        let after = &statement[at + 1..];
        // A shift and the angle of a generic (`::<`) are no comparison.
        if before.ends_with(['<', ':']) || after.starts_with('<') {
            continue;
        }
        let right = after.strip_prefix('=').unwrap_or(after).trim_start();
        let ms = duration_ms(right).or_else(|| number_ms(before, right)).or_else(|| named_ms(before, right, line, defs));
        if ms.is_some_and(|ms| ms < SHORTEST_MS) && !is_a_constant(before) {
            found += 1;
        }
    }
    found
}

/// The byte ranges of the bodies of the functions of the code: from the `{` that ends a signature to the `}` that closes it.
fn function_bodies(code: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (at, _) in code.match_indices("fn ") {
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        // The signature ends at the first `{` that is outside brackets, or at a `;` when the function has no body.
        let (mut depth, mut open) = (0i32, None);
        for (offset, c) in code[at..].char_indices() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                '{' if depth == 0 => {
                    open = Some(at + offset);
                    break;
                }
                ';' if depth == 0 => break,
                _ => {}
            }
        }
        let Some(open) = open else { continue };
        let mut braces = 0i32;
        for (offset, c) in code[open..].char_indices() {
            match c {
                '{' => braces += 1,
                '}' => {
                    braces -= 1;
                    if braces == 0 {
                        found.push((open, open + offset + 1));
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    found
}

/// `text` cut at the first `sign` that is outside brackets and has something before it: the two halves.
fn split_at_sign(text: &str, sign: char) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if c == sign && depth == 0 && !text[..at].trim().is_empty() => return Some((&text[..at], &text[at + 1..])),
            _ => {}
        }
    }
    None
}

/// `text` without one pair of brackets that holds all of it.
fn unbracketed(text: &str) -> &str {
    let Some(inner) = text.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) else { return text };
    let mut depth = 0i32;
    for c in inner.chars() {
        depth += i32::from(c == '(') - i32::from(c == ')');
        if depth < 0 {
            return text;
        }
    }
    inner.trim()
}

/// Whether a comparison holds one time to another: `slow.as_secs_f64() / fast.as_secs_f64()` on its left, a name that a `let` above gave such a
/// division, or a time on the left and a multiple of another time on the right (`slow < fast * 3`). Both times are readings of a clock.
fn ratio_of_times(left: &str, right: &str, line: usize, defs: &[Definition]) -> bool {
    let time = |text: &str| from_a_clock(text, line, defs);
    let left = unbracketed(left.trim());
    if let Some((numerator, denominator)) = split_at_sign(left, '/') {
        return time(numerator) && time(denominator);
    }
    if is_identifier(left)
        && let Some(definition) = definition_of(left, line, defs)
        && let Some((numerator, denominator)) = split_at_sign(unbracketed(definition.value.trim()), '/')
    {
        return time(numerator) && time(denominator);
    }
    split_at_sign(right.trim(), '*').is_some_and(|(first, second)| time(left) && (time(first) || time(second)))
}

/// The lines of the assertions that hold a RATIO of two times to an upper bound, in a function that reads the wall clock and reads no CPU clock
/// at all: the readings of such a function are what a stall of the machine moves, and a ratio of them moves with it. A function that reads
/// the thread's own clock, as the four that were mended (r65), is what the cure looks like and is let through.
fn ratio_lines(code: &str, asserted: &[(usize, &str)], defs: &[Definition], passes: &mut Passes) -> Vec<usize> {
    let mut bodies: Option<Vec<(usize, usize)>> = None;
    let mut found = Vec::new();
    for &(line, statement) in asserted {
        // The comparisons that hold a ratio of two times come first: they are few, and the function that an assertion stands in is looked for, and
        // searched for the clocks that it reads, only for those (it was for every assertion of the tree).
        let mut ratios = 0;
        for (at, _) in statement.match_indices('<') {
            let (before, after) = (&statement[..at], &statement[at + 1..]);
            if before.ends_with(['<', ':']) || after.starts_with('<') {
                continue;
            }
            let right = after.strip_prefix('=').unwrap_or(after);
            if ratio_of_times(left_operand(before), right_operand(right), line, defs) {
                ratios += 1;
            }
        }
        if ratios == 0 {
            continue;
        }
        let bodies = bodies.get_or_insert_with(|| {
            passes.bodies += 1;
            function_bodies(code)
        });
        let offset = statement.as_ptr() as usize - code.as_ptr() as usize;
        let Some((from, to)) = bodies.iter().copied().filter(|(from, to)| (*from..*to).contains(&offset)).min_by_key(|(from, to)| to - from) else {
            continue;
        };
        let body = &code[from..to];
        if !WALL_CLOCKS.iter().any(|clock| body.contains(clock)) || CPU_CLOCKS.iter().any(|clock| body.contains(clock)) {
            continue;
        }
        found.extend(std::iter::repeat_n(line, ratios));
    }
    found
}

/// How many looks through a file were made to read it, each counted once however many assertions the file holds: the test of
/// `a_file_is_looked_through_once_for_each_reading_and_only_when_it_can_hold_a_bound` pins them, since a clock cannot say that a cost does not grow.
#[derive(Debug, Default, PartialEq, Eq)]
struct Passes {
    /// The comments and strings blanked, the places of the lines found, and the assertions found: none of them for a file that has no `assert` in it.
    code: usize,
    lines: usize,
    assertions: usize,
    /// The names that the file gives a value: only for a file with an assertion that has a `<` in it.
    definitions: usize,
    /// The bodies of its functions: only for a file with an assertion that holds a ratio of two times.
    bodies: usize,
}

/// The lines of a file with an assertion that holds a measured time under `SHORTEST_MS`, or a ratio of two wall-clock times to a bound.
fn short_lines(text: &str) -> Vec<usize> {
    short_lines_counted(text).0
}

/// `short_lines`, and the looks through the file that it took.
fn short_lines_counted(text: &str) -> (Vec<usize>, Passes) {
    let mut passes = Passes::default();
    // A file with no `assert` in it holds no assertion, so none of the rest is done for it.
    if !text.contains("assert") {
        return (Vec::new(), passes);
    }
    let code = code_only(text);
    passes.code = 1;
    let places = Lines::of(&code);
    passes.lines = 1;
    let asserted = assertions(&code, &places);
    passes.assertions = 1;
    // Only an assertion with a `<` in it can hold a bound or a ratio: of a file that has none the names and the functions are not read.
    if !asserted.iter().any(|(_, statement)| statement.contains('<')) {
        return (Vec::new(), passes);
    }
    let defs = definitions(&code, &places);
    passes.definitions = 1;
    let mut found: Vec<usize> = asserted.iter().flat_map(|&(line, statement)| std::iter::repeat_n(line, short_bounds(statement, line, &defs))).collect();
    found.extend(ratio_lines(&code, &asserted, &defs, &mut passes));
    found.sort_unstable();
    (found, passes)
}

#[test]
fn a_test_holds_no_measured_time_under_250_ms_but_in_the_places_that_were_looked_at_and_the_table_only_shrinks() {
    assert!(OWED.is_empty(), "OWED ended empty in the task fix134 and a row is never added: a new test takes one of the ways that the doc names");
    let seen: usize = SEEN.iter().map(|row| row.1).sum();
    // The cap is 0 since the table ended empty (fix143 i4), so clippy reads `<=` as `==`. The rule of the table is "at most the cap, and the cap only
    // goes down", so the comparison keeps those words.
    #[allow(clippy::absurd_extreme_comparisons, reason = "the cap of the table is 0 now and the guard says `at most`, which is what it checks")]
    let within_the_cap = seen <= SEEN_AT_MOST;
    assert!(within_the_cap, "SEEN only shrinks: a row is never added to it, and SEEN_AT_MOST only goes down");
    // The tree is read once for the whole test program (`testkit::sources`), and each file is looked through once.
    let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (name, text) in crate::testkit::sources::rust_files() {
        let lines = short_lines(text);
        if !lines.is_empty() {
            found.insert(name.clone(), lines);
        }
    }
    // A file may stand in both tables (its old place that was kept, and a place that the second reading found).
    let allowed = |file: &str| STAY.iter().chain(SEEN).chain(OWED).filter(|row| row.0 == file).map(|row| row.1).sum::<usize>();
    let mut wrong = Vec::new();
    for (file, lines) in &found {
        if lines.len() > allowed(file) {
            wrong.push(format!(
                "{file}: {} assertion(s) hold a measured time under {SHORTEST_MS} ms, or a ratio of two wall-clock times (lines {lines:?}), the tables allow {}: a machine that is \
                 busy or swaps fails them and they pass alone. Hold it to a multiple of a reference run on the same thread right before it, a count of what was \
                 done, a clock the test steps, or a deadline of seconds; a ratio is of the thread's own CPU clock (`thread_cpu_time`)",
                lines.len(),
                allowed(file)
            ));
        }
    }
    let mut listed: Vec<&str> = STAY.iter().chain(SEEN).chain(OWED).map(|row| row.0).collect();
    listed.sort_unstable();
    listed.dedup();
    for file in listed {
        let seen = found.get(file).map_or(0, Vec::len);
        if seen < allowed(file) {
            wrong.push(format!("{file}: the tables say {} and the code has {seen}: lower the number, the tables only shrink", allowed(file)));
        }
    }
    for (file, _, why) in STAY.iter().chain(SEEN).chain(OWED) {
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

/// The ways that a bound was kept in a name (`fix139`, i4, b416), each written as a hostile test would hide it: the name, what gives it a
/// value, and what it is held against.
#[test]
fn a_bound_that_is_kept_in_a_name_is_found_as_the_bound_that_the_name_stands_for() {
    let lines = |code: &str| short_lines(code);
    // A constant of a duration, held against a reading of the clock that a `let` above took.
    let began = "let started = Instant::now();\n    work();\n    let took = started.elapsed();";
    assert_eq!(lines(&format!("const WITHIN: Duration = Duration::from_millis(40);\nfn t() {{\n    {began}\n    assert!(took < WITHIN, \"{{took:?}}\");\n}}")), [6]);
    assert_eq!(lines(&format!("pub const WITHIN: std::time::Duration = std::time::Duration::from_millis(40);\nfn t() {{\n    {began}\n    assert!(took <= WITHIN);\n}}")), [6]);
    assert_eq!(lines(&format!("static WITHIN: Duration = Duration::from_micros(2_000);\nfn t() {{\n    {began}\n    assert!(took < WITHIN);\n}}")), [6]);
    assert_eq!(lines(&format!("const WITHIN: Duration = Duration::from_secs_f64(0.1);\nfn t() {{\n    {began}\n    assert!(took < WITHIN);\n}}")), [6]);
    // A path to it, and a `let` in the function itself.
    assert_eq!(lines(&format!("impl X {{\n    const WITHIN: Duration = Duration::from_millis(40);\n}}\nfn t() {{\n    {began}\n    assert!(took < Self::WITHIN);\n}}")), [8]);
    assert_eq!(lines(&format!("fn t() {{\n    let within = Duration::from_millis(40);\n    {began}\n    assert!(took < within);\n}}")), [6]);
    assert_eq!(lines(&format!("fn t() {{\n    {began}\n    assert!(took < limits::WITHIN);\n}}\nconst WITHIN: Duration = Duration::from_millis(40);")), [5]);
    // On several lines, and with two in one.
    assert_eq!(lines(&format!("const WITHIN: Duration = Duration::from_millis(40);\nfn t() {{\n    {began}\n    assert!(\n        took < WITHIN && took < Duration::from_millis(80),\n        \"{{took:?}}\"\n    );\n}}")), [6, 6]);
    // A bare number, in the unit that the call or the name on its left says.
    assert_eq!(lines("const LIMIT: u64 = 40;\nfn t() {\n    assert!(ms < LIMIT);\n}"), [3]);
    assert_eq!(lines("const LIMIT: u64 = 40;\nfn t() {\n    assert!(took.as_millis() < LIMIT as u128);\n}"), [3]);
    assert_eq!(lines("static LIMIT_MS: u64 = 40_u64;\nfn t() {\n    assert!(elapsed_ms <= LIMIT_MS);\n}"), [3]);
    assert_eq!(lines("fn t() {\n    let limit = 40;\n    assert!(took.as_millis() < limit);\n}"), [3]);
    assert_eq!(lines("const LIMIT_SECS: f64 = 0.1;\nfn t() {\n    assert!(took_secs < LIMIT_SECS);\n}"), [3]);
    assert_eq!(lines("const LIMIT_US: u32 = 2_000;\nfn t() {\n    assert!(took_us < LIMIT_US);\n}"), [3]);
    assert_eq!(lines("const LIMIT: f64 = 0.1;\nfn t() {\n    assert!(took.as_secs_f64() < LIMIT);\n}"), [3]);
    // The nearest definition above the assertion is the one that holds.
    assert_eq!(lines("fn a() {\n    const LIMIT: u64 = 40;\n    assert!(ms < LIMIT);\n}\nfn b() {\n    const LIMIT: u64 = 4_000;\n    assert!(ms < LIMIT);\n}"), [3]);
}

/// What is no bound that a name hides: a name that the file does not define, a bound of 250 ms or more, a number that is no time, a
/// duration that the code worked out, a constant against a constant and a pattern that is no name at all.
#[test]
fn a_name_that_holds_no_short_time_is_no_short_bound() {
    let lines = |code: &str| short_lines(code);
    let began = "let started = Instant::now();\n    let took = started.elapsed();";
    // Not defined here (a parameter, a constant of another file), or defined as something that is not a number or a duration.
    assert!(lines(&format!("fn t(within: Duration) {{\n    {began}\n    assert!(took < within);\n}}")).is_empty());
    assert!(lines(&format!("fn t() {{\n    {began}\n    assert!(took < OTHER_FILE::WITHIN);\n}}")).is_empty());
    assert!(lines(&format!("const WITHIN: Duration = Duration::from_millis(40) * 3;\nfn t() {{\n    {began}\n    assert!(took < WITHIN);\n}}")).is_empty());
    assert!(lines(&format!("const WITHIN: Duration = Duration::from_millis(base);\nfn t() {{\n    {began}\n    assert!(took < WITHIN);\n}}")).is_empty());
    assert!(lines(&format!("fn t() {{\n    let within = Duration::from_millis(40).max(floor);\n    {began}\n    assert!(took < within);\n}}")).is_empty());
    // 250 ms and more; a bound that stays under a name that says nothing of time; a bound that is a sum or a product of the name.
    assert!(lines(&format!("const WITHIN: Duration = Duration::from_millis(250);\nfn t() {{\n    {began}\n    assert!(took < WITHIN);\n}}")).is_empty());
    assert!(lines("const LIMIT: u64 = 250;\nfn t() {\n    assert!(ms < LIMIT);\n}").is_empty());
    assert!(lines("const LIMIT: u64 = 40;\nfn t() {\n    assert!(items < LIMIT);\n}").is_empty());
    assert!(lines("const LIMIT: u64 = 40;\nfn t() {\n    assert!(rows.len() < LIMIT as usize);\n}").is_empty());
    assert!(lines("const LIMIT: u64 = 40;\nfn t() {\n    assert!(ms < LIMIT * 10);\n}").is_empty());
    assert!(lines("const LIMIT: u64 = 40;\nfn t() {\n    assert!(ms < LIMIT.pow(2));\n}").is_empty());
    // A duration that the code worked out (a wait that a function gives) is no measurement, though the bound is short.
    assert!(lines("const LOOK: Duration = Duration::from_millis(25);\nfn t() {\n    let wait = wait_for(now, &owed);\n    assert!(wait <= LOOK);\n}").is_empty());
    // A constant against a constant, a lower bound and a wait that is no assertion.
    assert!(lines("const LOW: Duration = Duration::from_millis(20);\nconst HIGH: Duration = Duration::from_millis(40);\nfn t() {\n    assert!(LOW < HIGH);\n}").is_empty());
    assert!(lines("const WITHIN: Duration = Duration::from_millis(40);\nfn t() {\n    let took = started.elapsed();\n    assert!(took >= WITHIN);\n}").is_empty());
    assert!(lines("const WITHIN: Duration = Duration::from_millis(40);\nfn t() {\n    while started.elapsed() < WITHIN { wait(); }\n}").is_empty());
    // A pattern, a let that holds no value and a name inside a string are no names.
    let code = code_only("fn t() {\n    let Some(x) = y else { return };\n    let (a, b) = (1, 2);\n    let s = \"let z = 3;\";\n}");
    assert!(definitions(&code, &Lines::of(&code)).iter().all(|d| d.name != "x" && d.name != "a" && d.name != "z"));
}

/// The ratios of two times that were read on the wall clock (`fix139`, i4, b416), each written as a hostile test would hide it, and what is let
/// through: the same ratio of the thread's own CPU clock, a ratio of counts, a ratio that no clock of the function made.
#[test]
fn a_ratio_of_two_wall_clock_times_is_found_whichever_way_it_is_written() {
    let lines = |code: &str| short_lines(code);
    let two = "let a = Instant::now();\n    work();\n    let slow = a.elapsed();\n    let b = Instant::now();\n    quick();\n    let fast = b.elapsed();";
    // In the assertion itself, with the units that a duration has.
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    assert!(slow.as_secs_f64() / fast.as_secs_f64() < 3.0, \"{{slow:?}} {{fast:?}}\");\n}}")), [8]);
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    assert!(slow.as_micros() / fast.as_micros().max(1) <= 3);\n}}")), [8]);
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    assert!((slow.as_secs_f64() / fast.as_secs_f64()) < 3.0);\n}}")), [8]);
    // Through a name that a `let` gave the division.
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    let ratio = slow.as_secs_f64() / fast.as_secs_f64();\n    assert!(ratio < 3.0, \"{{ratio}}\");\n}}")), [9]);
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    let slowdown = (slow.as_nanos() as f64) / (fast.as_nanos() as f64);\n    assert!(slowdown <= 3.0);\n}}")), [9]);
    // As a multiple: a time that must stay under another time times a number.
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    assert!(slow < fast * 3);\n}}")), [8]);
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    assert!(slow <= 3 * fast, \"{{slow:?}}\");\n}}")), [8]);
    // On several lines, in a test that holds a ratio beside something else.
    assert_eq!(lines(&format!("fn t() {{\n    {two}\n    assert!(\n        ok && slow.as_secs_f64() / fast.as_secs_f64() < 3.0,\n        \"slow\"\n    );\n}}")), [8]);
    // What is let through: the same ratio read on the thread's own CPU clock (a function that reads one is the cure, as the four of r65),
    // a ratio of counts, a ratio in a function that reads no clock at all (a helper took the readings: not seen), a lower bound.
    let cpu = "let a = thread_cpu_time();\n    work();\n    let slow = thread_cpu_time().saturating_sub(a);\n    let b = thread_cpu_time();\n    quick();\n    let fast = thread_cpu_time().saturating_sub(b);";
    assert!(lines(&format!("fn t() {{\n    {cpu}\n    assert!(slow.as_secs_f64() / fast.as_secs_f64() < 3.0);\n}}")).is_empty());
    assert!(lines(&format!("fn t() {{\n    let wall = Instant::now();\n    {cpu}\n    assert!(slow.as_secs_f64() / fast.as_secs_f64() < 3.0, \"{{:?}}\", wall.elapsed());\n}}")).is_empty());
    assert!(lines(&format!("fn t() {{\n    {two}\n    let (big, small) = (steps_of(&many), steps_of(&few));\n    assert!(big / small < 20);\n}}")).is_empty());
    assert!(lines("fn t() {\n    let (slow, fast) = timed_both();\n    assert!(slow.as_secs_f64() / fast.as_secs_f64() < 3.0);\n}").is_empty());
    assert!(lines(&format!("fn t() {{\n    {two}\n    assert!(slow.as_secs_f64() / fast.as_secs_f64() > 3.0);\n}}")).is_empty());
    assert!(lines(&format!("fn t() {{\n    {two}\n    assert!(slow.as_secs_f64() / 2.0 < 3.0 && count / 4 < 3);\n}}")).is_empty());
}

#[test]
fn the_bodies_of_functions_and_the_values_of_names_are_read_from_the_code() {
    let code = code_only("fn a(x: [u8; 3]) -> u32 {\n    let n = 1;\n    { n }\n}\ntrait T { fn b(&self); }\nfn c() where X: Y { let m = 2; }\n");
    let bodies: Vec<&str> = function_bodies(&code).into_iter().map(|(from, to)| code[from..to].trim()).collect();
    assert_eq!(bodies, ["{\n    let n = 1;\n    { n }\n}", "{ let m = 2; }"]);
    let text = code_only("const A: u64 = 4;\nlet mut b = Duration::from_millis(5);\nlet c: u32 = 7;\nstatic D: Duration = Duration::from_secs(1);");
    let defs = definitions(&text, &Lines::of(&text));
    let seen: Vec<(&str, usize, &str)> = defs.iter().map(|d| (d.name.as_str(), d.line, d.value.as_str())).collect();
    assert_eq!(seen, [("A", 1, "4"), ("b", 2, "Duration::from_millis(5)"), ("c", 3, "7"), ("D", 4, "Duration::from_secs(1)")]);
    assert_eq!(bound_of("4"), Some(Bound::Number(4.0)));
    assert_eq!(bound_of("40_u64"), Some(Bound::Number(40.0)));
    assert_eq!(bound_of("0.25f64"), Some(Bound::Number(0.25)));
    assert_eq!(bound_of("Duration::from_millis(5)"), Some(Bound::Ms(5.0)));
    assert_eq!(bound_of("std::time::Duration::from_secs(2)"), Some(Bound::Ms(2_000.0)));
    assert_eq!(bound_of("Duration::from_micros(500)"), Some(Bound::Ms(0.5)));
    assert_eq!(bound_of("Duration::from_millis(5) * 3"), None);
    assert_eq!(bound_of("Duration::from_millis(n)"), None);
    assert_eq!(bound_of("4 + n"), None);
    assert_eq!(bound_of("slow()"), None);
}

#[test]
fn the_line_of_a_place_is_one_more_than_the_newlines_above_it() {
    let code = "a\n\nbc\n   \nlast";
    let lines = Lines::of(code);
    for at in 0..=code.len() {
        assert_eq!(lines.line_of(at), code[..at].matches('\n').count() + 1, "the line of the byte {at}");
    }
}

#[test]
fn every_assert_macro_is_found_by_its_name_and_no_other_word_is() {
    let code = "debug_assert!(a);\nassert_eq!(b, c);\nxassert!(d);\nmy_assert_ne!(e);\ndebug_assert_matches!(f);\nassert_matches!(g, _);\ndebug_assert_ne!(h, i);\nassert_eq_x!(j);\nassert !(k);\nassert![l];\nassert_ne!{m}\n";
    assert_eq!(assertions(code, &Lines::of(code)), [(1, "a"), (2, "b, c"), (6, "g, _"), (7, "h, i"), (10, "l"), (11, "m")]);
}

/// What a clock cannot say, a count does. The cost of this test grew with the SQUARE of the assertions of a file (the lines above each were counted for
/// each, and the function that holds each was searched for the clocks that it reads), which a quiet laptop paid in 16 s and a busy one in ten times that.
/// A file is now looked through once for each of its readings, however many assertions it has, and not at all for the readings that it cannot need.
#[test]
fn a_file_is_looked_through_once_for_each_reading_and_only_when_it_can_hold_a_bound() {
    // No assertion in the file: nothing is read.
    let (found, passes) = short_lines_counted("fn a() { let x = 1; }\n");
    assert_eq!((found, passes), (Vec::new(), Passes::default()));
    // Assertions with no `<` in them: the code and its assertions are read, the names and the functions are not.
    let plain = "fn t() {\n".to_string() + &"    assert_eq!(a, b);\n".repeat(5_000) + "}\n";
    let (found, passes) = short_lines_counted(&plain);
    assert!(found.is_empty());
    assert_eq!(passes, Passes { code: 1, lines: 1, assertions: 1, definitions: 0, bodies: 0 });
    // Five thousand assertions that hold a short bound: one look of each kind, the functions are not read, and every line is the right one.
    let many = "fn t() {\n".to_string() + &"    assert!(took < Duration::from_millis(30));\n".repeat(5_000) + "}\n";
    let (found, passes) = short_lines_counted(&many);
    assert_eq!(found, (2..5_002).collect::<Vec<usize>>());
    assert_eq!(passes, Passes { code: 1, lines: 1, assertions: 1, definitions: 1, bodies: 0 });
    // Two thousand ratios of wall-clock times: the functions are read once, for all of them.
    let head = "fn t() {\n    let a = Instant::now();\n    let slow = a.elapsed();\n    let fast = a.elapsed();\n";
    let ratios = head.to_string() + &"    assert!(slow.as_secs_f64() / fast.as_secs_f64() < 3.0);\n".repeat(2_000) + "}\n";
    let (found, passes) = short_lines_counted(&ratios);
    assert_eq!(found, (5..2_005).collect::<Vec<usize>>());
    assert_eq!(passes, Passes { code: 1, lines: 1, assertions: 1, definitions: 1, bodies: 1 });
}
