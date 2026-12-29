//! Which lines that an agent printed are its own log of what it is doing, and which say what went wrong (`is_chatter`): a line that begins with a date, or with the tag of a level that is no error,
//! is the first kind, unless it names an error level; everything else is the second, the frames of a trace and its last line included.

use super::*;

#[test]
fn a_line_of_the_agents_own_log_is_told_from_a_line_that_says_what_went_wrong() {
    let chatter = [
        "2026-11-22 10:00:01,100 [INFO] gateway: the ACP server is starting",
        "2026-11-22T10:00:01Z level=info msg=\"registered web provider\"",
        "2026/11/22 10:00:01 hermes DEBUG plugins: loaded 44 tools",
        "[2026-11-22 10:00:01] WARNING the disk is slow",
        "2026-11-22 10:00:01 - hermes - INFO - registered web provider",
        "[INFO] registered web provider `search`",
        "[debug] loaded 44 tools",
        "  [WARNING] the cache is cold  ",
    ];
    for line in chatter {
        assert!(is_chatter(line), "{line:?} is a line of the agent's own log");
    }
    let said = [
        "[ERROR] gateway: the plugin `search` could not start",
        "2026-11-22 10:00:02,200 [ERROR] gateway: the plugin could not start",
        "2026-11-22 10:00:02 - hermes - CRITICAL - out of memory",
        "2026-11-22T10:00:02Z level=error msg=\"could not start\"",
        "Traceback (most recent call last):",
        "  File \"gateway.py\", line 3, in start",
        "KeyError: 'provider'",
        "Error: no API key",
        "error: unknown option '--acp'",
        "npm WARN deprecated left-pad@1.3.0",
        "failed to read 2026-11-22.log",
        "",
        "   ",
    ];
    for line in said {
        assert!(!is_chatter(line), "{line:?} says what went wrong, or nothing");
    }
}

#[test]
fn a_line_that_is_cut_inside_a_letter_or_is_shorter_than_a_date_is_no_panic() {
    for line in ["2026-11-2", "[2026-11-2", "\u{44b}\u{44b}\u{44b}\u{44b}\u{44b}\u{44b}", "[INF", "[\u{44b}NFO]", "\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}"] {
        assert!(!is_chatter(line), "{line:?}");
    }
}
