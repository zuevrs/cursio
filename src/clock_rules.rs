//! A test that holds a time to a bound, or waits for something with a deadline of seconds, passes on a quiet Mac and fails on the runner: our own
//! runner is the Mac mini at nice 10 with thirteen thousand tests in a run and a load of ten to thirty beside it (fix152, b482; `testkit::slack`).
//! A red that is not the code's is read by nobody. So a bound that is a TIME goes through `crate::testkit::slack_for(Duration)`, which multiplies it
//! by the slack of the machine that runs the test (`CURSIO_TEST_SLACK`, 1 on a gate, 3 in CI), or the test waits for a STATE and the deadline
//! only ends a hang.
//!
//! This reads the sources, in test code only (a file that a `#[cfg(test)] mod` declares, a file named for tests, the `#[cfg(test)]` blocks of the rest),
//! with the comments and the insides of strings left out, and counts the LINES that hold one of these, each with a time under 60 seconds that does not
//! go through `slack_for(` (or `slack_below(`, for a bound that must stay under another time):
//! - an assertion that a measured time is under a bound (`assert!(began.elapsed() < Duration::from_secs(2))`, also through a `let took = ...elapsed();`
//!   and a name that is given a measure later, `best = best.min(began.elapsed());`; each clause of a condition joined by `&&` or `||` is read, and a bound that is
//!   kept in a name is the stretched one when the `let` of that name in the same function goes through the slack),
//!   on the wall clock (an assertion that names the thread's CPU time is the business of `wall_clock_bound_tests`);
//! - a deadline: `recv_timeout(`, `wait_timeout(`, `Instant::now() + Duration::from_secs(5)`, a loop on `elapsed() > Duration::from_secs(5)`;
//! - a call of a helper that waits, with a time (`within(Duration::from_secs(10), ..)`, `wait_for`, `heard_within` ...: `WAITERS`), unless EVERY helper of
//!   that name that takes a time stretches it itself (its body names `slack_for(` or `slack_below(`): then its callers are right as they stand, which is how one edit mends
//!   a hundred tests. A helper is judged by the definitions that the FILE can see (its own, else those of a module that it names, else every one of that
//!   name), so a `within` of a geometry test does not hide a bare `within` of another file. A name with one definition that does not stretch (a function
//!   of the program, whose bound is the program's own) counts every call;
//! - a poll that counts its turns: `for _ in 0..300 { if ready { return } sleep(10 ms) }` is a deadline of 300 times 10 ms, and a slow machine meets it
//!   (`0..300 * crate::testkit::slack()` is the stretched one). A loop that never leaves early (it asserts at each turn) repeats a scenario and is no wait.
//!
//! A call whose answer is asserted to be NOTHING (`assert!(rx.recv_timeout(..).is_err())`, `assert!(!within(..))`, `.is_none()`, `.is_empty()`) is a QUIET
//! WINDOW: a test that something does not happen for a while. That is a lower bound on the program's own pause, it cannot fail because the machine is slow
//! (a slow machine only sees less of the window), and stretching it would let a pause of the program's own fall inside it: it is never counted and
//! never wrapped.
//!
//! A file may have as many such lines as `ALLOWED` says and no more, a file that is not in the table has none, and a number that is higher than the code
//! needs is lowered: the budget only goes down. The table began with 127 lines in ten files and four are left, in two files (the lint was then taught to read a measure that a name is given later and each clause of a condition, and found thirteen more in ten files: twelve are mended and one is on purpose); a row is a COUNT for a file (a line number would move with every edit)
//! and carries the reason of its group (`OWED`: a bound that is to be mended, none is left; `PACE`: the program's own pace is what the calls wait out), and the failure
//! says what a new line is and how to mend it. A line that stays bare ON PURPOSE (the poll step of a loop whose deadline is stretched, a time that the
//! test gives the code, a quiet window, a bound that is told from a stand-in's own end) is not debt: it has a row of its own in `ON_PURPOSE`, found by
//! a piece of its text, with the reason, and it is not counted.
//!
//! What it cannot see: a bound kept in a name (`const WAIT: Duration`) that a call hands on, a bound read from a variable that is not a `let` of the same function, a time in seconds that is
//! a bare number (`within(5, ..)`), a deadline made of a `let` two lines above, and a wait that has no time at all (a loop that never ends is the
//! test's own hang). It is a grep, and the rule it keeps is the one in `testkit/slack.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// A time of this many milliseconds or more is a hang and not a stall: it is left alone.
const LONG_MS: f64 = 60_000.0;

/// The reason of a row that is debt: a bound that a quiet machine keeps and the runner does not, to be wrapped in `slack_for` when the test is next
/// touched. The table only goes down: a row is lowered when a line is mended and taken out at nought, and a row is never raised or added.
const OWED: &str = "owed: a bound that a quiet Mac keeps; wrap the Duration in `slack_for` (testkit/slack.rs), or wait for the state";

/// The reason of a row whose calls wait out the program's OWN pace (the quiet of a link, a heartbeat, a gap that coalesces): a wait that is stretched cannot be
/// told from the quiet that the test pins, so each is mended on its own, by scaling the pace itself or by the stepped clock.
const PACE: &str = "owed, and the program's own pace is what these calls wait out: mend each by scaling the pace by the slack or by the stepped clock, not by stretching the wait";

/// The helpers that wait with a time, by name. A call with a time under 60 s is a line of its own, unless every helper of the name that takes a time
/// stretches it (see above). A new helper of this kind is added here.
const WAITERS: &[&str] = &[
    "within", "within_limits", "wait_for", "wait_until", "wait_gone", "heard_within", "ended_within", "gone_within", "group_goes_within", "run_within",
    "talk_within", "read_until", "history_until", "elsewhere_heard", "writes_within", "wakes_within", "turn_within", "watch_calls", "let_go",
];

/// Calls of the standard library and of channels that wait with a time.
const TIMED_CALLS: &[&str] = &["recv_timeout", "wait_timeout", "wait_timeout_while", "join_timeout", "park_timeout"];

/// The words that a parameter of a helper that waits is named by when its time is a number and not a `Duration`.
const TIME_WORDS: &[&str] = &["seconds", "secs", "millis", "ms", "wait", "limit", "within", "timeout", "deadline", "most", "grace"];

/// The lines that stay bare ON PURPOSE, and why a stretched time would be wrong in each: the file, a piece of the line's own text (so that the row
/// holds when lines move) and the reason. They are not counted in `ALLOWED`. A row is read by the third test below, and goes when its line is mended.
const ON_PURPOSE: &[(&str, &str, &str)] = &[
    ("core/src/acp/tests/account_restart.rs", "self.rx.recv_timeout(Duration::from_millis(25))", "a step of a poll whose deadline goes through slack_for, not a bound of its own"),
    ("core/src/acp/tests/tool_ask.rs", "thread.events.recv_timeout(Duration::from_millis(100))", "a step of a poll whose deadline goes through slack_for, not a bound of its own"),
    ("core/src/browser/viewer.rs", "window.messages.recv_timeout(Duration::from_millis(", "a step of a poll whose deadline goes through slack_for, not a bound of its own (and one quiet window of 300 ms: no second frame before the first is let go of)"),
    ("core/src/browser/viewer/tests/annotate_tests.rs", "window.messages.recv_timeout(Duration::from_millis(200))", "a step of a poll whose deadline goes through slack_for (the line above), not a bound of its own"),
    ("core/src/browser/viewer/tests/chooser_tests.rs", "window.messages.recv_timeout(Duration::from_millis(100))", "a step of a poll whose deadline goes through slack_for, not a bound of its own"),
    ("core/src/browser/viewer/tests/passkey_tests.rs", "messages.recv_timeout(Duration::from_millis(50))", "a step of a loop that ends at the time its caller gives it (a quiet window where nothing must be told, or the one message the test waits for), not a bound of its own"),
    ("core/src/browser/viewer/tests/wire_doors_tests.rs", "window.messages.recv_timeout(Duration::from_millis(200))", "a step of a poll whose deadline goes through slack_for, not a bound of its own"),
    ("core/src/catalogue.rs", "talk_within(&launch(&chatty, &[]), Duration::from_millis(600))", "a program that never answers is given up on after the time it is given, which is the answer the test wants"),
    ("core/src/catalogue.rs", "talk_within(&launch(&dir.join(\"not-there\"), &[]), Duration::from_secs(2))", "a program that cannot be run or that fails ends the call at once, whatever time it was given"),
    ("core/src/catalogue.rs", "talk_within(&launch(&hangs, &[]), Duration::from_millis(300))", "a program that never answers is given up on after the time it is given, which is the answer the test wants"),
    ("core/src/catalogue_launcher_tests.rs", "talk_within(launch, Duration::from_millis(300))", "the limit of the program's own `talk_within`, told from a stand-in that hangs"),
    ("core/src/catalogue_versions_tests.rs", "SystemTime::now() + Duration::from_secs(5)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("src/chat_msgs.rs", "within(Duration::from_secs(5), move || plain_of(&text))", "the wall limit only ends the wait for a version that is quadratic; the pin is the CPU time of the thread, which this line does not touch"),
    ("src/chat_msgs/plain_scan_tests.rs", "within(Duration::from_secs(30), move ||", "the wall limit only ends the wait for a version that is quadratic; the pin is the CPU time of the thread, which this line does not touch"),
    ("src/chat_ui/window_tests/visual_html_live.rs", "let late = Instant::now() + crate::chat_ui::visual::html::HIDDEN_FOR + Duration::from_secs(5)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("src/chat_ui/window_tests/visual_html_live.rs", "let soon = Instant::now() + Duration::from_secs(5)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("src/chat_ui/window_tests/visual_html_live.rs", "let soon = Instant::now() + crate::chat_ui::visual::html::HIDDEN_FOR - Duration::from_secs(5)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("core/src/checkpoint/tests.rs", "assert!(", "what is pinned there is a RATIO of two times (the work against the second try's), and a bound stretched by the slack would loosen the ratio"),
    ("src/cli_contract_tests/server_words_tests.rs", "held.recv_timeout(Duration::from_secs(20))", "the stand-in's own hold of a silent connection, which the client must give up before"),
    ("core/src/codex_bridge.rs", "Instant::now() + Duration::from_millis(300)", "a quiet window: nothing answers the hold, and it is cut at the end of it"),
    ("core/src/codex_bridge.rs", "for _ in 0..8 {", "tries again to make a socket that refuses at once, a race with another test's fork and no wait for time"),
    ("src/computers_tests/login.rs", "assert!(started.elapsed() < ENDED_BY_THE_BOUND", "the bound is told from a stand-in that ends of itself at 20 s and from the 25 s that a connection is given, so there is no room to stretch into"),
    ("src/copy_flash.rs", "Instant::now() + Duration::from_secs(5)", "an instant of the future for a clock that stepped back, not a deadline"),
    ("core/src/firstrun.rs", "run_within(&dir.join(\"not-there\"), &[], Duration::from_secs(1))", "a program that cannot be run or that fails ends the call at once, whatever time it was given"),
    ("core/src/firstrun.rs", "run_within(&hangs, &[], Duration::from_millis(300))", "a program that never answers is given up on after the time it is given, which is the answer the test wants"),
    ("core/src/firstrun.rs", "run_within(&leaves, &[], Duration::from_secs(10))", "the ten seconds are shorter than the twelve that the program leaves running, and that gap is what the test pins"),
    // The tests of `antigravity_ask.rs` hold the same bound for the same reason as those of `codex_ask.rs` below.
    ("core/src/limits/antigravity_ask.rs", "assert!(began.elapsed() < Duration::from_secs(10)", "the bound is told from the stand-in's own `sleep 30` and from the 400 ms that the call is given: stretched toward thirty it would let a call that waited the sleep out pass"),
    // Three lines of the tests of `codex_ask.rs` (design39) that this table did not have.
    ("core/src/limits/codex_ask.rs", "Instant::now() + Duration::from_millis(30)", "a quiet window: nothing is said, and the call that is given this time is cut at the end of it, which is the answer the test wants"),
    ("core/src/limits/codex_ask.rs", "Instant::now() + Duration::from_secs(5)", "a deadline that only ends a hang: the lines that `talk` waits for are in the channel before it is called, so it never waits out the time"),
    ("core/src/limits/codex_ask.rs", "assert!(began.elapsed() < Duration::from_secs(10)", "the bound is told from the stand-in's own `sleep 30` and from the 400 ms that the call is given: stretched toward thirty it would let a call that waited the sleep out pass"),
    ("core/src/mcp_http/tests/cancel.rs", "began.elapsed() < Duration::from_secs(20)", "the run of the stand-in's own tool, which goes on until it is cancelled or its 20 s end: the pace of what the test cancels, not a wait of the test's"),
    ("core/src/mcp_http/tests/hostile.rs", "TcpStream::connect_timeout(&address, Duration::from_millis(200))", "the connect of a poll step: a closed port refuses at once"),
    ("core/src/mcp_http/tests/hostile.rs", "began.elapsed() < Duration::from_secs(20)", "the run of the stand-in's own tool, which goes on until it is cancelled or its 20 s end: the pace of what the test cancels, not a wait of the test's"),
    ("core/src/mcp_http/tests/kit.rs", "began.elapsed() < Duration::from_secs(20)", "the run of the stand-in's own tool, which goes on until it is cancelled or its 20 s end: the pace of what the test cancels, not a wait of the test's"),
    ("core/src/mcp_http/tests/kit.rs", "began.elapsed() < call.limit", "the stand-in's tool runs for the time that the call gave it: that limit is what the test hands to the code and is the code's"),
    ("core/src/mcp_http/tests/serve.rs", "TcpStream::connect_timeout(&address, Duration::from_millis(200))", "the connect of a poll step: a closed port refuses at once"),
    ("core/src/models_probe/turn_tests.rs", "Instant::now() + Duration::from_secs(7)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("src/pc_setup/probe.rs", "receive.recv_timeout(Duration::from_secs(3))", "the program's own wait, not a test's: how long `run` waits for what a program printed after it ended (a child that still holds the pipe makes it give up), and the file is read as test code only because its module is built for the window or for tests; a time stretched by the slack would change what the program does"),
    ("core/src/plugin_host/wait_tests.rs", "assert!(took < ms(1000)", "it pins that the host does not sleep through a request: the bound tells the host's own pause from its absence"),
    ("core/src/plugin_host/wait_tests.rs", "let now = Instant::now() + Duration::from_secs(10)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("core/src/plugin_scenes_kept_tests.rs", "SystemTime::now() + Duration::from_secs(30)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("core/src/pty.rs", "while began.elapsed() < Duration::from_millis(1500)", "the reader of a pseudo-terminal pane: its own pace, in a test that this pack does not run or change"),
    ("core/src/server_answer_guard_tests.rs", "heard.recv_timeout(Duration::from_millis(500))", "collects what arrives until a quiet of this length: the end of the collection is the quiet, not a wait for a state"),
    ("core/src/server_claim_tests.rs", "let until = Instant::now() + Duration::from_secs(2)", "a connection that is in the queue is accepted at once; for a path to another server the wait is the quiet that is pinned"),
    ("core/src/server_idle_tests.rs", "let now = Instant::now() + Duration::from_secs(1)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("core/src/server_light_tests.rs", "Instant::now() + AFTER + Duration::from_secs(5)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("core/src/server_remote_parent_tests.rs", "Instant::now() + Duration::from_secs(3)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("core/src/server_stop_presses_tests.rs", "assert!(returned < Duration::from_millis(400)", "the gap that an interrupt must not wait for is the program's own pause, and a bound stretched past it cannot tell waiting for it from not waiting"),
    ("src/session_hostile_kit.rs", "at.elapsed() >= Duration::from_millis(20)", "the far end's own pause between bursts: the pace of a stand-in"),
    ("src/session_hostile_reconnect_tests.rs", "assert!(ended_within(&seen, 2, Duration::from_secs(8))", "`ended_within` of this file waits through `within` of the kit, which stretches its time itself"),
    ("src/session_hostile_stream_tests.rs", "for _ in 0..300 {", "the drip of a far end, one byte every 100 ms for as long as it is wanted: the pace of a stand-in"),
    // r138: the test now reads `>= 8 s` (it returns an error that the loop tries again): the row follows the line's new text, with its reason.
    ("src/session_slow_snapshot_tests.rs", "began.elapsed() >= Duration::from_secs(8)", "mended elsewhere (it tries up to three times) and not edited by this pack"),
    ("src/session_slow_snapshot_tests.rs", "stopped.elapsed() < Duration::from_secs(3)", "mended elsewhere (it tries up to three times) and not edited by this pack"),
    ("core/src/sessions/codex.rs", "/no/such/program/anywhere\"), Duration::from_secs(20))", "a program that cannot be run or that fails ends the call at once, whatever time it was given"),
    ("core/src/sessions/codex.rs", "run_within(fails, Duration::from_secs(20))", "a program that cannot be run or that fails ends the call at once, whatever time it was given"),
    ("core/src/sessions/codex.rs", "run_within(flood, Duration::from_millis(500))", "a program that never answers is given up on after the time it is given, which is the answer the test wants"),
    ("core/src/sessions/codex.rs", "run_within(slow, Duration::from_millis(300))", "a program that never answers is given up on after the time it is given, which is the answer the test wants"),
    ("core/src/sessions/running_tests.rs", "assert!(began <= SystemTime::now() + Duration::from_secs(2)", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    ("src/shell/quick_terminal_quit_tests.rs", "says(cx, &o, Instant::now() + Duration::from_secs(1))", "a time that the test gives the code (an instant or a mtime to compare with, a limit of its own): the code's, never stretched"),
    // r138: b468 wrote the same reader again in `src/shellint/pane_env_tests.rs` and left the one in `src/shellint.rs` where it was: each file has its two rows.
    ("core/src/shellint.rs", "last_new.elapsed() > std::time::Duration::from_millis(300)", "the reader of a pseudo-terminal shell: its own pace, in a test that this pack does not run or change"),
    ("core/src/shellint.rs", "while began.elapsed() < std::time::Duration::from_secs(20)", "the reader of a pseudo-terminal shell: its own pace, in a test that this pack does not run or change"),
    ("core/src/shellint/pane_env_tests.rs", "last_new.elapsed() > std::time::Duration::from_millis(300)", "the reader of a pseudo-terminal shell: its own pace, in a test that this pack does not run or change"),
    ("core/src/shellint/pane_env_tests.rs", "while began.elapsed() < std::time::Duration::from_secs(20)", "the reader of a pseudo-terminal shell: its own pace, in a test that this pack does not run or change"),
    ("core/src/watch.rs", "let asked = Instant::now() + Duration::from_millis(500)", "a round of a retry that writes again and waits half a second for the system; the whole loop ends at its minute"),
    // r138: a test that came to main after this table was written; the bound tells the code's cut at 600 ms from a wait for the stand-in's slow read of 3 s.
    ("src/workspace/issue_chips.rs", "assert!(began.elapsed() < Duration::from_millis(2500)", "the bound tells the code's own cut at its 600 ms from a wait for the stand-in's slow read of 3 s: stretched past 3 s it could not tell them apart"),
    ("src/workspace/model_walk_tests.rs", "park_timeout(Duration::from_secs(2))", "the pace of the watchdog that watches the walk: its own, and no wait of the test's"),
    ("core/src/worktree.rs", "assert!(best < STOP_GRACE", "the bound is the program's own grace, and a call that waited the grace out is what the test tells from one that came back at once: a bound stretched past it cannot"),
    ("core/src/worktree.rs", "for _ in 0..2 {", "twice, each time waiting out the grace period that the test sets itself: the best of two is its own retry"),
    ("core/src/worktree/ended_tests.rs", "wait_gone(&[], Duration::from_secs(30))", "the limit of the program's own `wait_gone`, which has nothing to wait for here"),
];

/// The files that have lines of this kind that are not wrapped, how many, and why. Sorted by path. Each row is read by the first test below.
const ALLOWED: &[(&str, usize, &str)] = &[
    ("src/session_hostile_reconnect_tests.rs", 3, PACE),
    ("src/session_hostile_stream_tests.rs", 1, PACE),
];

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
                let end = text[(i + 3).min(n)..].find('\'').map_or(n, |at| i + 3 + at);
                blank(&mut out, i + 1, end);
                i = end + 1;
            } else if let Some(letter) = text[(i + 1).min(n)..].chars().next().filter(|letter| *letter != '\'') {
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

/// Where `word` stands as a whole word in `text` (not part of a longer name), from `from`.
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

/// The time of a `Duration::from_*(number)` in `text`, in milliseconds, for the first that there is.
fn literal_ms(text: &str) -> Option<f64> {
    let at = text.find("Duration::from_")?;
    let rest = &text[at + "Duration::from_".len()..];
    let (unit, rest) = rest.split_once('(')?;
    let number: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '_' || *c == '.').filter(|c| *c != '_').collect();
    let value: f64 = number.parse().ok()?;
    let per_ms = match unit {
        "millis" => 1.0,
        "secs" | "secs_f64" | "secs_f32" => 1000.0,
        "micros" => 0.001,
        "nanos" => 0.000_001,
        _ => return None,
    };
    Some(value * per_ms)
}

/// Whether `text` goes through the slack: `slack_for(` for a bound, `slack_below(` for a bound that must stay under another time.
fn through_the_slack(text: &str) -> bool {
    text.contains("slack_for(") || text.contains("slack_below(")
}

/// Whether every time in `text` that is spelled as a literal is under `LONG_MS`, and there is one, and nothing in it goes through the slack.
fn short_and_bare(text: &str) -> bool {
    !through_the_slack(text) && literal_ms(text).is_some_and(|ms| ms < LONG_MS)
}

/// The byte ranges of `#[cfg(test)]` modules and items in a file that is not itself test code.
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
            // A field of a struct, or its value in a struct's literal (`handed_on: Default::default(),`): the attribute is of that one line. The next `{`
            // is some other item's, and counting up to its end made the whole `impl` below the field test code (r150, 2026-11-02: two lines of the program's
            // own `Instant::now() + Duration::from_secs(4)` in `terminal.rs` were read as a test's deadline).
            if starts_like_a_field(&masked[j..]) {
                continue;
            }
            let Some(stop) = masked[j..].find(['{', ';']) else { continue };
            if masked.as_bytes()[j + stop] == b'{'
                && let Some(end) = closing(masked, j + stop)
            {
                blocks.push((at, end));
            }
        }
    }
    blocks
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

/// A file that is test code by its name: of the tests, or of the kit that they share.
fn named_for_tests(path: &str) -> bool {
    path.contains("test")
}

/// The modules that the file `path` (its text `text`) declares as files of their own (`mod x;`, with a `#[path]` or without): for each, the file
/// that it is, the name it is declared by, and whether an attribute says it is for tests.
fn declared_modules(path: &str, text: &str, sources: &BTreeMap<String, String>) -> Vec<(String, String, bool)> {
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
            found.push((next, declared, is_test));
        }
    }
    found
}

/// The files that only a test build has: every `#[cfg(test)] mod x;` and what it declares in turn, found from each crate root.
fn test_only_files(sources: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut stack = Vec::new();
    for path in sources.keys() {
        if path == "src/main.rs" || path == "core/src/lib.rs"
            || path.strip_prefix("crates/").and_then(|p| p.split_once('/')).is_some_and(|(_, rest)| rest == "src/lib.rs")
        {
            stack.push((path.clone(), false));
        }
    }
    while let Some((path, under_test)) = stack.pop() {
        if !seen.insert((path.clone(), under_test)) {
            continue;
        }
        if under_test {
            found.insert(path.clone());
        }
        let Some(text) = sources.get(&path) else { continue };
        for (next, _, is_test) in declared_modules(&path, text, sources) {
            stack.push((next, under_test || is_test));
        }
    }
    found
}

/// How the files are mounted on each other: the names that each is declared by, and the file that declares it.
#[derive(Default)]
struct Modules {
    names: BTreeMap<String, BTreeSet<String>>,
    parent: BTreeMap<String, String>,
}

fn modules_of(sources: &BTreeMap<String, String>) -> Modules {
    let mut modules = Modules::default();
    for (path, text) in sources {
        for (next, name, _) in declared_modules(path, text, sources) {
            modules.names.entry(next.clone()).or_default().insert(name);
            modules.parent.insert(next, path.clone());
        }
    }
    modules
}

// ---- what is found -------------------------------------------------------------------------------------------------------------------

/// The helpers of the list `WAITERS` that `text` defines with a time among their parameters, each with whether it stretches that time itself.
fn definitions_in(text: &str) -> Vec<(&'static str, bool)> {
    let masked = mask(text);
    let mut found = Vec::new();
    for at in words(&masked, "fn") {
        let rest = masked[at + 2..].trim_start();
        let name: String = rest.chars().take_while(|c| is_ident(*c as u8) && c.is_ascii()).collect();
        let Some(&listed) = WAITERS.iter().find(|waiter| **waiter == name) else { continue };
        let open = at + 2 + (masked[at + 2..].len() - rest.len()) + name.len();
        let Some(paren) = masked[open..].find('(').map(|k| open + k) else { continue };
        let Some(end) = closing(&masked, paren) else { continue };
        let params = &masked[paren..end];
        let numeric_time = TIME_WORDS.iter().any(|word| {
            params.match_indices(&format!("{word}:")).any(|(k, _)| {
                let tail = params[k + word.len() + 1..].trim_start();
                ["u64", "u32", "usize", "f64", "f32", "i64", "u128"].iter().any(|number| tail.starts_with(number))
            })
        });
        if !(params.contains("Duration") || numeric_time) {
            continue;
        }
        let Some(brace) = masked[end..].find(['{', ';']).map(|k| end + k) else { continue };
        let stretches = masked.as_bytes()[brace] == b'{' && closing(&masked, brace).is_some_and(|close| through_the_slack(&masked[brace..close]));
        found.push((listed, stretches));
    }
    found
}

/// The names that the code of `texts` defines as helpers of the list `WAITERS` that take a time, and of those, the ones that stretch it themselves
/// in EVERY definition: what the program as a whole says, for a file that cannot be told what it sees (see `stretching_in`).
fn stretching_helpers(texts: &[&str]) -> BTreeSet<String> {
    let mut takes_time: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for text in texts {
        for (name, stretches) in definitions_in(text) {
            let entry = takes_time.entry(name).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += usize::from(stretches);
        }
    }
    takes_time.into_iter().filter(|(_, (all, stretching))| all > &0 && all == stretching).map(|(name, _)| name.to_string()).collect()
}

/// Where each helper of the list `WAITERS` that takes a time is defined: the file, and whether that definition stretches the time itself.
fn helper_places(sources: &BTreeMap<String, String>) -> BTreeMap<&'static str, Vec<(String, bool)>> {
    let mut places: BTreeMap<&'static str, Vec<(String, bool)>> = BTreeMap::new();
    for (path, text) in sources.iter().filter(|(path, _)| path.as_str() != "src/clock_rules.rs") {
        for (name, stretches) in definitions_in(text) {
            places.entry(name).or_default().push((path.clone(), stretches));
        }
    }
    places
}

/// Whether the file `path` (read as `masked`) can see what `other` defines: it names a module that `other` is (by the name it is declared by or
/// by its file's name), or `other` is the file above it and the text says `super`.
fn sees(path: &str, masked: &str, other: &str, modules: &Modules) -> bool {
    let stem = other.rsplit('/').next().unwrap_or(other).trim_end_matches(".rs");
    let declared = modules.names.get(other).into_iter().flatten().map(String::as_str);
    if declared.chain([stem]).filter(|name| *name != "mod").any(|name| words(masked, name).next().is_some()) {
        return true;
    }
    modules.parent.get(path).is_some_and(|parent| parent == other) && masked.contains("super::")
}

/// The helpers whose calls in the file `path` need no bound of their own because the time is stretched inside them. A name is judged by the
/// definitions that the file can see: its own when it has one, else those of the modules that it names (a kit that its `use` brings in), else every
/// definition of that name in the program. Judging by the name alone made a `within` of the geometry or of a pace test hide a bare `within` of
/// another file, and a kit's stretched one free the calls of a file that never uses the kit.
fn stretching_in(path: &str, text: &str, places: &BTreeMap<&'static str, Vec<(String, bool)>>, modules: &Modules) -> BTreeSet<String> {
    let masked = mask(text);
    let mut free = BTreeSet::new();
    for (name, defined) in places {
        let own: Vec<bool> = defined.iter().filter(|(file, _)| file == path).map(|(_, stretches)| *stretches).collect();
        let seen: Vec<bool> = if own.is_empty() {
            let named: Vec<bool> = defined.iter().filter(|(file, _)| sees(path, &masked, file, modules)).map(|(_, stretches)| *stretches).collect();
            if named.is_empty() { defined.iter().map(|(_, stretches)| *stretches).collect() } else { named }
        } else {
            own
        };
        if !seen.is_empty() && seen.iter().all(|stretches| *stretches) {
            free.insert(name.to_string());
        }
    }
    free
}

/// Whether the call that begins at `at` and ends at `end` (its closing bracket) stands in an assertion that its answer is nothing: a quiet window.
fn is_quiet_window(masked: &str, assertions: &[(usize, usize)], at: usize, end: usize) -> bool {
    if !assertions.iter().any(|(from, to)| *from <= at && end <= *to) {
        return false;
    }
    let after = masked[end + 1..].trim_start();
    if [".is_none()", ".is_empty()", ".is_err()"].iter().any(|nothing| after.starts_with(nothing)) {
        return true;
    }
    // `!` before the call and whatever it is called on: `assert!(!window.within(..))`.
    let before = masked[..at].trim_end().trim_end_matches(|c: char| c == '.' || c == ':' || c.is_ascii_alphanumeric() || c == '_');
    before.trim_end().ends_with('!') && !before.trim_end().ends_with("!=")
}

/// The lines of `text` that hold a bare time bound or deadline, with what each is. `all_test` is whether the whole file is test code, and when it
/// is not, the `#[cfg(test)]` blocks of it are. `stretching` is what `stretching_helpers` said.
fn bare_lines(text: &str, all_test: bool, stretching: &BTreeSet<String>) -> BTreeMap<usize, &'static str> {
    let masked = mask(text);
    let blocks = if all_test { vec![(0, masked.len())] } else { cfg_test_blocks(&masked) };
    let mut found = BTreeMap::new();
    let in_test = |at: usize| blocks.iter().any(|(from, to)| *from <= at && at <= *to);
    let mut note = |at: usize, what: &'static str| {
        found.entry(line_of(&masked, at)).or_insert(what);
    };

    // An assertion that a measured time is under a bound.
    let mut assertions: Vec<(usize, usize)> = Vec::new();
    for name in ["assert", "debug_assert"] {
        for at in words(&masked, name) {
            if !in_test(at) {
                continue;
            }
            let rest = &masked[at + name.len()..];
            let Some(open) = rest.strip_prefix("!").map(|after| after.trim_start()).filter(|after| after.starts_with('(')) else { continue };
            let paren = masked.len() - open.len();
            let Some(end) = closing(&masked, paren) else { continue };
            assertions.push((paren, end));
            let inside = &masked[paren + 1..end];
            // The condition is the first argument; the rest is the message and what it prints.
            let mut depth = 0;
            let stop = inside
                .char_indices()
                .find(|(_, c)| {
                    match c {
                        '(' | '[' | '{' => depth += 1,
                        ')' | ']' | '}' => depth -= 1,
                        _ => {}
                    }
                    *c == ',' && depth == 0
                })
                .map_or(inside.len(), |(k, _)| k);
            let condition = &inside[..stop];
            if is_bare_assertion(&masked, at, condition) {
                note(at, "assert");
            }
        }
    }

    // A deadline: a timed call, a deadline made of now and a time, a loop on elapsed.
    for call in TIMED_CALLS {
        for at in words(&masked, call) {
            let paren = at + call.len();
            if in_test(at) && masked[paren..].trim_start().starts_with('(') && !masked[..at].trim_end().ends_with("fn") {
                let open = paren + (masked[paren..].len() - masked[paren..].trim_start().len());
                if closing(&masked, open).is_some_and(|end| short_and_bare(&masked[open..end]) && !is_quiet_window(&masked, &assertions, at, end)) {
                    note(at, "timed call");
                }
            }
        }
    }
    for clock in ["Instant::now()", "SystemTime::now()"] {
        for (at, _) in masked.match_indices(clock) {
            let after = masked[at + clock.len()..].trim_start();
            if in_test(at) && after.starts_with('+') && !after.starts_with("+=") {
                let tail = after.split(';').next().unwrap_or("");
                if short_and_bare(&tail[..tail.len().min(120)]) {
                    note(at, "deadline");
                }
            }
        }
    }
    for (at, _) in masked.match_indices(".elapsed()") {
        let after = masked[at + ".elapsed()".len()..].trim_start();
        let line_start = masked[..at].rfind('\n').map_or(0, |k| k + 1);
        let in_assertion = assertions.iter().any(|(from, to)| *from <= at && at <= *to);
        if in_test(at) && after.starts_with(['<', '>']) && !in_assertion && !masked[line_start..at].contains("assert") {
            let tail = after.split(';').next().unwrap_or("");
            if short_and_bare(&tail[..tail.len().min(120)]) {
                note(at, "elapsed");
            }
        }
    }

    // A call of a helper that waits, with a time, unless every helper of that name stretches it.
    for name in WAITERS {
        if stretching.contains(*name) {
            continue;
        }
        for at in words(&masked, name) {
            let paren = at + name.len();
            if !in_test(at) || !masked[paren..].starts_with('(') || masked[..at].trim_end().ends_with("fn") {
                continue;
            }
            if closing(&masked, paren).is_some_and(|end| short_and_bare(&masked[paren..end]) && !is_quiet_window(&masked, &assertions, at, end)) {
                note(at, "helper call");
            }
        }
    }

    // A poll that counts its turns: `for _ in 0..300 { if ready { return } sleep(10 ms) }` is a deadline of 300 times 10 ms, and a slow machine meets it.
    // A loop that never leaves early is a scenario that repeats, not a wait for something to happen, and is no deadline.
    for at in words(&masked, "for") {
        if !in_test(at) {
            continue;
        }
        let Some(open) = masked[at..].find('{').map(|k| at + k) else { continue };
        let Some((_, range)) = masked[at + 3..open].split_once(" in ") else { continue };
        let Some(turns) = range.trim().strip_prefix("0..").and_then(|n| n.trim().replace('_', "").parse::<u32>().ok()) else { continue };
        let Some(close) = closing(&masked, open) else { continue };
        let body = &masked[open..close];
        if !(words(body, "break").next().is_some() || words(body, "return").next().is_some()) {
            continue;
        }
        let pause = words(body, "sleep").find_map(|k| {
            let paren = k + "sleep".len();
            let end = closing(body, paren)?;
            literal_ms(&body[paren..end])
        });
        if pause.is_some_and(|ms| f64::from(turns) * ms < LONG_MS) {
            note(at, "poll loop");
        }
    }
    found
}

/// The parts of `condition` that are joined by `&&` and `||` outside any bracket: each is a comparison of its own.
fn clauses(condition: &str) -> Vec<&str> {
    let bytes = condition.as_bytes();
    let (mut parts, mut from, mut depth, mut k) = (Vec::new(), 0, 0, 0);
    while k < bytes.len() {
        match bytes[k] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'&' | b'|' if depth == 0 && bytes.get(k + 1) == Some(&bytes[k]) => {
                parts.push(&condition[from..k]);
                from = k + 2;
                k += 1;
            }
            _ => {}
        }
        k += 1;
    }
    parts.push(&condition[from..]);
    parts
}

/// Whether the first argument of an assertion, `condition`, says that a measured wall time is under a bound that is short and bare.
fn is_bare_assertion(masked: &str, at: usize, condition: &str) -> bool {
    if through_the_slack(condition) || condition.to_ascii_lowercase().contains("cpu") {
        return false;
    }
    // What the function has put into names before the assertion: a name that holds a measure (`let took = ...elapsed()`, and a later
    // `best = best.min(began.elapsed())` or `total += ...`), and what each name was given (`let bound = slack_for(..)` is a bound that is stretched).
    let function = masked[..at].rfind("fn ").unwrap_or(0);
    let (mut measured, mut given): (Vec<&str>, Vec<(&str, &str)>) = (Vec::new(), Vec::new());
    for statement in masked[function..at].split(';') {
        let Some((head, value)) = statement.split_once('=') else { continue };
        let head = head.trim_end_matches(['+', '-']).trim_end();
        let name = match head.rfind("let ") {
            Some(k) => head[k + 4..].trim().trim_start_matches("mut ").split(':').next().unwrap_or("").trim(),
            None => head.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or(""),
        };
        if name.is_empty() || !name.bytes().all(is_ident) {
            continue;
        }
        if value.contains(".elapsed(") || value.contains("duration_since(") {
            measured.push(name);
        }
        given.push((name, value));
    }
    clauses(condition).into_iter().any(|clause| {
        // What is measured: `.elapsed()` or a name that holds a measure.
        let mut measures: Vec<usize> = clause.match_indices(".elapsed(").map(|(k, _)| k).collect();
        for name in &measured {
            measures.extend(words(clause, name));
        }
        let Some(&measure) = measures.iter().min() else { return false };
        // Which way: the measure is the smaller side of the first comparison.
        let bytes = clause.as_bytes();
        let mut depth = 0;
        for (k, &byte) in bytes.iter().enumerate() {
            match byte {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b'<' | b'>' if depth == 0 => {
                    let (before, next) = (bytes.get(k.wrapping_sub(1)).copied().unwrap_or(b' '), bytes.get(k + 1).copied().unwrap_or(b' '));
                    let is_comparison = matches!(before, b' ' | b')' | b'\n' | b'\t') && matches!(next, b' ' | b'=' | b'(' | b'\n' | b'\t') && next != b'<';
                    if !is_comparison || (byte == b'>' && before == b'-') {
                        continue;
                    }
                    let upper = if byte == b'<' { measure < k } else { measure > k };
                    // The side of the bound, when it is a name that was given a time that goes through the slack.
                    let bound = if byte == b'<' { &clause[k + 1..] } else { &clause[..k] };
                    let stretched = bound
                        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .any(|word| !word.is_empty() && given.iter().any(|(name, value)| *name == word && through_the_slack(value)));
                    return upper && !stretched && literal_ms(clause).is_none_or(|ms| ms < LONG_MS);
                }
                _ => {}
            }
        }
        false
    })
}

/// Every source file of the program, by path from the crate's folder: the tree that the test program reads once for every lint that looks at it.
fn read_sources() -> &'static BTreeMap<String, String> {
    crate::testkit::sources::rust_files()
}

/// What the program has now, before the lines that stay on purpose are left out: for each file, the lines that are bare, each with what it is.
fn bare_in(sources: &BTreeMap<String, String>) -> BTreeMap<String, BTreeMap<usize, &'static str>> {
    let places = helper_places(sources);
    let modules = modules_of(sources);
    let tests = test_only_files(sources);
    let mut found = BTreeMap::new();
    for (path, text) in sources {
        // This file and the file that says the rule hold samples of what they refuse, and the self-tests of the limit helper pin exact times of its own.
        if path == "src/clock_rules.rs" || path == "src/testkit/slack.rs" || path == "src/testkit/mutate.rs" {
            continue;
        }
        let lines = bare_lines(text, tests.contains(path) || named_for_tests(path), &stretching_in(path, text, &places, &modules));
        if !lines.is_empty() {
            found.insert(path.clone(), lines);
        }
    }
    found
}

/// What `bare_in` says of the tree that `read_sources` gives: scanned once for the tests that ask, which are two and run in the one process.
fn bare_in_the_program() -> &'static BTreeMap<String, BTreeMap<usize, &'static str>> {
    static SCANNED: OnceLock<BTreeMap<String, BTreeMap<usize, &'static str>>> = OnceLock::new();
    SCANNED.get_or_init(|| bare_in(read_sources()))
}

/// Whether `line` of the file `path` is one of the lines that stay as they are on purpose (`ON_PURPOSE`).
fn stays_on_purpose(path: &str, line: &str) -> bool {
    ON_PURPOSE.iter().any(|(file, piece, _)| *file == path && line.contains(piece))
}

/// What the program has that is DEBT: the bare lines of `bare_in`, less the ones that stay on purpose.
fn found_in_the_program() -> BTreeMap<String, BTreeMap<usize, &'static str>> {
    let sources = read_sources();
    let mut found = BTreeMap::new();
    for (path, lines) in bare_in_the_program() {
        let text = &sources[path];
        let counted: BTreeMap<usize, &'static str> =
            lines.iter().filter(|(line, _)| !stays_on_purpose(path, text.lines().nth(*line - 1).unwrap_or(""))).map(|(line, what)| (*line, *what)).collect();
        if !counted.is_empty() {
            found.insert(path.clone(), counted);
        }
    }
    found
}

#[test]
fn a_time_that_a_test_bounds_goes_through_slack_for_and_the_table_only_goes_down() {
    let found = found_in_the_program();
    let allowed: BTreeMap<&str, usize> = ALLOWED.iter().map(|(file, count, _)| (*file, *count)).collect();
    let mut wrong = Vec::new();
    for (file, lines) in &found {
        let said = allowed.get(file.as_str()).copied().unwrap_or(0);
        if lines.len() > said {
            let shown: Vec<String> = lines.iter().map(|(line, what)| format!("{file}:{line} ({what})")).collect();
            wrong.push(format!(
                "{file} has {} lines with a bare time bound and the table says {said}: wrap the time in `crate::testkit::slack_for(..)` (testkit/slack.rs), or wait for the state \
                 with a deadline that only ends a hang. The lines: {}",
                lines.len(),
                shown.join(", ")
            ));
        } else if lines.len() < said {
            wrong.push(format!("{file} has {} such lines and the table says {said}: lower its row to {} (the budget only goes down)", lines.len(), lines.len()));
        }
    }
    for (file, said) in &allowed {
        if !found.contains_key(*file) {
            wrong.push(format!("{file} has none of these lines now and the table says {said}: take its row out"));
        }
    }
    let fitting: Vec<String> = found.iter().map(|(file, lines)| format!("    (\"{file}\", {}, OWED),", lines.len())).collect();
    assert!(
        wrong.is_empty(),
        "the bare time bounds of the tests are not what the table says:\n{}\n\nThe table as the code has it now (a row that is not debt gets a reason of its own):\n{}",
        wrong.join("\n"),
        fitting.join("\n")
    );
}

#[test]
fn the_table_is_in_order_and_each_row_says_what_and_why() {
    let sources = read_sources();
    let mut last = "";
    for (file, count, why) in ALLOWED {
        assert!(*file > last, "{file} is out of order or twice (the table is sorted by path)");
        assert!(sources.contains_key(*file), "{file} is no file of the program");
        assert!(*count > 0, "{file}: a row with nought is taken out");
        assert!(why.split_whitespace().count() >= 4, "{file}: say why in words");
        assert!(*why == OWED || *why == PACE, "{file}: the reason of a row is OWED or PACE");
        last = file;
    }
}

#[test]
fn every_line_that_stays_bare_on_purpose_is_still_one_that_would_be_counted() {
    let sources = read_sources();
    let all = bare_in_the_program();
    let mut last = ("", "");
    for (file, piece, why) in ON_PURPOSE {
        assert!((*file, *piece) > last, "{file}: {piece:?} is out of order or twice (the table is sorted by path, then by the piece)");
        assert!(why.split_whitespace().count() >= 5, "{file}: say why in words: {piece:?}");
        let counted = all.get(*file).map_or(0, |lines| lines.keys().filter(|line| sources[*file].lines().nth(**line - 1).unwrap_or("").contains(piece)).count());
        assert!(counted > 0, "{file}: no line with {piece:?} would be counted now (it was mended, or it was moved): take its row out");
        last = (file, piece);
    }
}

#[test]
fn the_helpers_that_wait_are_each_a_function_that_the_code_has() {
    let sources = read_sources();
    let all: String = sources.iter().filter(|(path, _)| path.as_str() != "src/clock_rules.rs").map(|(_, text)| mask(text)).collect::<Vec<_>>().join("\n");
    for name in WAITERS {
        assert!(words(&all, name).any(|at| all[..at].trim_end().ends_with("fn")), "no function {name} in the program: take it out of WAITERS");
    }
}

#[test]
fn a_bare_bound_a_wait_for_something_and_a_poll_that_counts_its_turns_are_found_and_the_rest_is_not() {
    let none = BTreeSet::new();
    let lines = |text: &str| bare_lines(text, true, &none).len();
    // The fault itself: an assertion over `elapsed()` with no slack, in all its forms.
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    assert!(began.elapsed() < Duration::from_secs(2), \"slow {:?}\", began.elapsed());\n}"), 1);
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    let took = began.elapsed();\n    assert!(took < Duration::from_millis(900));\n}"), 1);
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    assert!(\n        began.elapsed()\n            <= Duration::from_secs(20),\n        \"it took\"\n    );\n}"), 1);
    assert_eq!(lines("fn t() {\n    let took = Instant::now().elapsed();\n    assert!(Duration::from_secs(5) > took);\n}"), 1);
    // A name that is given its measure later (the better of two runs), a bound that is kept in a name, and a bound after a lower one.
    assert_eq!(lines("fn t() {\n    let mut best = Duration::MAX;\n    for _ in 0..5 {\n        let began = Instant::now();\n        work();\n        best = best.min(began.elapsed());\n    }\n    assert!(best < Duration::from_secs(1), \"{best:?}\");\n}"), 1);
    assert_eq!(lines("fn t() {\n    let mut total = Duration::ZERO;\n    total += Instant::now().elapsed();\n    assert!(total < Duration::from_secs(1));\n}"), 1);
    assert_eq!(lines("fn t() {\n    let bound = Duration::from_secs(2);\n    let mut took = Duration::MAX;\n    took = took.min(began.elapsed());\n    assert!(took < bound);\n}"), 1);
    assert_eq!(lines("fn t() {\n    let took = began.elapsed();\n    assert!(took >= Duration::from_secs(1) && took < Duration::from_secs(30), \"{took:?}\");\n}"), 1);
    assert_eq!(lines("fn t() {\n    let took = began.elapsed();\n    assert!(took >= Duration::from_secs(1) || took < Duration::from_secs(30));\n}"), 1);
    // Through the slack, or too long to be a stall, or no bound, or a lower bound, or the thread's CPU time: not.
    assert_eq!(lines("fn t() {\n    let bound = slack_for(Duration::from_secs(2));\n    let mut took = Duration::MAX;\n    took = took.min(began.elapsed());\n    assert!(took < bound);\n}"), 0);
    assert_eq!(lines("fn t() {\n    let bound = STOP + crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(25));\n    let took = began.elapsed();\n    assert!(took < bound);\n}"), 0);
    assert_eq!(lines("fn t() {\n    let took = began.elapsed();\n    assert!(took >= Duration::from_secs(1) && took < slack_below(Duration::from_secs(30), Duration::from_secs(60)));\n}"), 0);
    assert_eq!(lines("fn t() {\n    let took = began.elapsed();\n    assert!(took >= Duration::from_secs(1) && done);\n}"), 0);
    assert_eq!(lines("fn t() {\n    let ready = check();\n    let ok = a == b;\n    assert!(ready < 3);\n}"), 0);
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    assert!(began.elapsed() < slack_for(Duration::from_secs(2)));\n}"), 0);
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), \"{:?}\", began.elapsed());\n}"), 0);
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    assert!(began.elapsed() < Duration::from_secs(60));\n}"), 0);
    assert_eq!(lines("fn t() {\n    let began = Instant::now();\n    assert!(began.elapsed() >= Duration::from_millis(100), \"it waited\");\n}"), 0);
    assert_eq!(lines("fn t() {\n    let cpu = thread_cpu_time();\n    assert!(cpu.elapsed() < Duration::from_millis(100));\n}"), 0);
    assert_eq!(lines("fn t() {\n    assert!(ready(), \"after {:?}\", Instant::now().elapsed());\n}"), 0);
    // A deadline of seconds.
    assert_eq!(lines("fn t() {\n    let by = Instant::now() + Duration::from_secs(5);\n}"), 1);
    assert_eq!(lines("fn t() {\n    let by = Instant::now() + slack_for(Duration::from_secs(5));\n}"), 0);
    assert_eq!(lines("fn t() {\n    let by = Instant::now() + Duration::from_secs(120);\n}"), 0);
    assert_eq!(lines("fn t() {\n    let got = rx.recv_timeout(Duration::from_millis(1500));\n}"), 1);
    assert_eq!(lines("fn t() {\n    let got = rx.recv_timeout(slack_for(Duration::from_millis(1500)));\n}"), 0);
    assert_eq!(lines("fn t() {\n    while began.elapsed() < Duration::from_secs(5) {\n        std::thread::sleep(Duration::from_millis(10));\n    }\n}"), 1);
    // Words in a comment or a string are no code; a helper's own definition is no call.
    assert_eq!(lines("fn t() {\n    // assert!(began.elapsed() < Duration::from_secs(2));\n    let s = \"Instant::now() + Duration::from_secs(5)\";\n}"), 0);
    assert_eq!(lines("fn within(wait: Duration) -> bool {\n    true\n}"), 0);
    // Nothing is to come: the window is the program's pause that the test keeps its eyes on, and it is left alone.
    assert_eq!(lines("fn t() {\n    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());\n}"), 0);
    assert_eq!(lines("fn t() {\n    assert!(window.wait_for(Duration::from_millis(300), |r| pick(r)).is_none(), \"told\");\n}"), 0);
    assert_eq!(lines("fn t() {\n    assert!(heard_within(Duration::from_millis(200)).is_empty());\n}"), 0);
    assert_eq!(lines("fn t() {\n    assert!(!within(Duration::from_secs(1), || done()), \"it ended\");\n}"), 0);
    assert_eq!(lines("fn t() {\n    assert!(!server.ended_within(1, Duration::from_millis(600)));\n}"), 0);
    // Something is to come, and the same call counts: its answer is not asserted to be nothing, or it is not asserted at all.
    assert_eq!(lines("fn t() {\n    assert!(rx.recv_timeout(Duration::from_millis(300)).is_ok());\n}"), 1);
    assert_eq!(lines("fn t() {\n    let got = rx.recv_timeout(Duration::from_millis(300)).is_err();\n}"), 1);
    assert_eq!(lines("fn t() {\n    assert!(window.wait_for(Duration::from_secs(5), |r| pick(r)).is_some());\n}"), 1);
    assert_eq!(lines("fn t() {\n    assert!(within(Duration::from_secs(1), || done()), \"it did not end\");\n}"), 1);
    assert_eq!(lines("fn t() {\n    assert!(a != within(Duration::from_secs(1), || done()));\n}"), 1);
    // A poll that counts its turns has the count times its pause for a deadline.
    assert_eq!(lines("fn until() -> bool {\n    for _ in 0..300 {\n        if done() {\n            return true;\n        }\n        std::thread::sleep(Duration::from_millis(10));\n    }\n    false\n}"), 1);
    assert_eq!(lines("fn until() -> bool {\n    for _ in 0..300 * crate::testkit::slack() as usize {\n        if done() {\n            return true;\n        }\n        std::thread::sleep(Duration::from_millis(10));\n    }\n    false\n}"), 0);
    // A loop of frames that checks something at each of them has no way out early, and its length is what it pins.
    assert_eq!(lines("fn t() {\n    for frame in 0..30 {\n        draw();\n        std::thread::sleep(Duration::from_millis(16));\n        assert!(still(frame));\n    }\n}"), 0);
    // Four thousand turns of fifty milliseconds are over three minutes, which is long enough.
    assert_eq!(lines("fn until() {\n    for _ in 0..4000 {\n        if done() {\n            break;\n        }\n        std::thread::sleep(Duration::from_millis(50));\n    }\n}"), 0);
    // A pause that is not a number of the test's own says nothing of how long the poll is.
    assert_eq!(lines("fn until() {\n    for _ in 0..10 {\n        if done() {\n            break;\n        }\n        std::thread::sleep(pause);\n    }\n}"), 0);
}

#[test]
fn a_helper_that_stretches_its_bound_frees_its_callers_and_one_that_does_not_does_not() {
    let caller = "fn t() {\n    assert!(within(Duration::from_secs(10), || ready()));\n    assert!(heard_within(Duration::from_secs(3)));\n}";
    let kit = "fn within(wait: Duration, mut done: impl FnMut() -> bool) -> bool {\n    let by = Instant::now() + slack_for(wait);\n    done()\n}";
    let bare = "fn within(wait: Duration, mut done: impl FnMut() -> bool) -> bool {\n    let by = Instant::now() + wait;\n    done()\n}";
    let geometry = "fn within(inner: (f32, f32), outer: (f32, f32)) -> bool {\n    true\n}";
    let stretching = stretching_helpers(&[kit, geometry]);
    assert!(stretching.contains("within"), "a helper that takes a time and names slack_for stretches (a helper of boxes takes no time and counts for nothing): {stretching:?}");
    assert_eq!(bare_lines(caller, true, &stretching).len(), 1, "within is stretched and heard_within is not even defined: one line");
    let both = stretching_helpers(&[kit, bare]);
    assert!(!both.contains("within"), "one helper of the name that does not stretch means every caller counts");
    assert_eq!(bare_lines(caller, true, &both).len(), 2);
    let seconds = "fn within(seconds: u64, work: impl FnOnce()) {\n    let by = slack_for(Duration::from_secs(seconds));\n}";
    assert!(stretching_helpers(&[seconds]).contains("within"), "a time in a number of seconds is a time");
}

#[test]
fn a_helper_is_judged_by_what_the_file_that_calls_it_can_see() {
    let kit = "fn within(wait: Duration) -> bool {\n    let by = Instant::now() + slack_for(wait);\n    true\n}";
    let bare = "fn within(wait: Duration) -> bool {\n    let by = Instant::now() + wait;\n    true\n}";
    let sources: BTreeMap<String, String> = [
        ("src/main.rs", "#[cfg(test)]\nmod mounted;\n#[cfg(test)]\nmod other_kit;\n"),
        ("src/mounted.rs", "#[cfg(test)]\n#[path = \"mounted_kit.rs\"]\nmod kit;\n#[cfg(test)]\nmod below_tests;\n"),
        ("src/mounted_kit.rs", kit),
        ("src/mounted/below_tests.rs", "use super::kit::*;\nfn t() { within(Duration::from_secs(3)); }"),
        ("src/mounted/own_tests.rs", "fn within(wait: Duration) -> bool { let by = Instant::now() + wait; true }\nfn t() { within(Duration::from_secs(3)); }"),
        ("src/other_kit.rs", bare),
        ("src/other_kit/stranger_tests.rs", "fn t() { within(Duration::from_secs(3)); }"),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_string(), text.to_string()))
    .collect();
    let places = helper_places(&sources);
    let modules = modules_of(&sources);
    assert_eq!(modules.names.get("src/mounted_kit.rs").map(|names| names.iter().cloned().collect::<Vec<_>>()), Some(vec!["kit".to_string()]), "a #[path] module is known by the name it is declared by");
    let free = |path: &str| stretching_in(path, &sources[path], &places, &modules).contains("within");
    assert!(free("src/mounted_kit.rs"), "the file that defines a stretching helper and nothing else of that name has it free");
    assert!(!free("src/other_kit.rs"), "its own bare helper does not stretch");
    assert!(!free("src/mounted/own_tests.rs"), "a file with a bare helper of its own is judged by that one, whatever the kit next door does");
    assert!(free("src/mounted/below_tests.rs"), "a file that names the kit that stretches is judged by the kit: the bare helper of another file is not its helper");
    assert!(!free("src/other_kit/stranger_tests.rs"), "a file that names no module of the helper is judged by every definition of the name");
}

#[test]
fn only_test_code_is_read_and_a_field_that_only_a_test_has_does_not_start_it() {
    let none = BTreeSet::new();
    let text = "fn program() {\n    let by = Instant::now() + Duration::from_secs(5);\n}\n#[cfg(test)]\nmod tests {\n    fn t() {\n        let by = Instant::now() + Duration::from_secs(5);\n    }\n}\n";
    let found = bare_lines(text, false, &none);
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), vec![7], "the program's own pause is the program's, and the unit tests at the foot are read");
    assert_eq!(bare_lines(text, true, &none).len(), 2, "a file that is all test code is read from its first line");
    let sources: BTreeMap<String, String> = [
        ("src/main.rs", "#[cfg(test)]\nmod kit_for_all;\nmod program;\n#[cfg(test)]\n#[path = \"odd_name.rs\"]\nmod odd;\n"),
        ("src/kit_for_all.rs", "mod inside;\n"),
        ("src/kit_for_all/inside.rs", ""),
        ("src/program.rs", "#[cfg(test)]\nmod tests;\n"),
        ("src/program/tests.rs", ""),
        ("src/odd_name.rs", ""),
        ("core/src/lib.rs", "#[cfg(test)]\nmod helper;"),
        ("core/src/helper.rs", ""),
        ("crates/sample/src/lib.rs", "#[cfg(test)]\nmod helper;"),
        ("crates/sample/src/helper.rs", ""),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_string(), text.to_string()))
    .collect();
    let found = test_only_files(&sources);
    for path in ["core/src/helper.rs", "crates/sample/src/helper.rs", "src/kit_for_all.rs", "src/kit_for_all/inside.rs", "src/program/tests.rs", "src/odd_name.rs"] {
        assert!(found.contains(path), "{path} is test-only: {found:?}");
    }
    assert!(!found.contains("src/program.rs"), "a module that has its tests in a file of its own is no test file");
    let text = "struct Pane {\n    shown: u8,\n    #[cfg(test)]\n    handed_on: Vec<u8>,\n}\nimpl Pane {\n    fn new() -> Self {\n        Pane {\n            shown: 0,\n            #[cfg(test)]\n            handed_on: Default::default(),\n        }\n    }\n    fn mark(&mut self) {\n        self.until = Instant::now() + Duration::from_secs(4);\n    }\n}\n#[cfg(test)]\nmod tests {\n    fn t() {\n        let by = Instant::now() + Duration::from_secs(5);\n    }\n}\n";
    let found = bare_lines(text, false, &none);
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), vec![21], "the program's own pause under a field with #[cfg(test)] is the program's: only the unit test's deadline is read");
    assert!(starts_like_a_field("handed_on: Vec<u8>,") && starts_like_a_field("pub(crate) x: u8,") && starts_like_a_field("pub y : u8"));
    assert!(!starts_like_a_field("fn held_typing(&self) {") && !starts_like_a_field("mod tests {") && !starts_like_a_field("Foo::Bar => 1,") && !starts_like_a_field("const X: u8 = 1;"));
}

#[test]
fn the_reading_of_a_source_keeps_its_length_and_its_lines() {
    let text = "let a = \"don't // x\"; // after\nlet b = 'x'; let c = '\\n'; let d: &'static str = r#\"a \"quoted\" // word\"#; /* one /* two */ still */ let e = 1;\n";
    let masked = mask(text);
    assert_eq!(masked.len(), text.len());
    assert_eq!(masked.matches('\n').count(), text.matches('\n').count());
    assert!(!masked.contains("after") && !masked.contains("quoted") && !masked.contains("still") && !masked.contains("don"), "{masked}");
    assert!(masked.contains("let e = 1;") && masked.contains("'static"), "{masked}");
}
