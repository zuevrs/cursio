//! What the Tools page says once a change of an agent's tools has ended: the words of the failure where the agent's own command said one, and otherwise what its list says when it is read again. A row never
//! says `Given` over a list with no tools of Cursio's on it, nor `Taken away` over one that still has them. What is read is whether the page calls it a failure and, for a failure of the command, its words
//! as they were said; no sentence of the page is pinned.

use super::tools_page::tools_verdict;
use super::*;
use mcp_setup::{Line, Standing};

const FAILED: &str = "Claude Code: the command failed";

fn said(text: &str) -> Line {
    Line { text: text.to_string(), bad: false }
}

fn elsewhere() -> Standing {
    Standing::Elsewhere { command: "/gone/cursio".to_string(), gone: true }
}

/// One way a change ends, as a line of the table below: what it is called, then the four things that the doc of the test names.
type Cell<'a> = (&'a str, bool, &'a [Line], Option<Standing>, bool);

/// Each way a change ends: whether it took the tools away, what the agent's own command said, how the list stands when it is read again, and whether the page calls it a failure.
#[test]
fn a_change_of_tools_is_a_failure_unless_the_list_read_again_shows_what_was_asked() {
    let well = vec![said("Claude Code: Cursio's tools are on its list")];
    let badly = vec![Line { text: FAILED.to_string(), bad: true }, said("a line after it")];
    let cells: Vec<Cell<'_>> = vec![
        ("give, the tools are on the list now", false, well.as_slice(), Some(Standing::Current(Vec::new())), false),
        ("give, none are on the list", false, well.as_slice(), Some(Standing::Absent), true),
        ("give, the list starts another Cursio", false, well.as_slice(), Some(elsewhere()), true),
        ("give, the list cannot be read", false, well.as_slice(), Some(Standing::Broken("not readable".to_string())), false),
        ("give, the agent is not among the rows", false, well.as_slice(), None, false),
        ("take away, none are on the list", true, well.as_slice(), Some(Standing::Absent), false),
        ("take away, the tools are still on the list", true, well.as_slice(), Some(Standing::Current(Vec::new())), true),
        ("take away, the list still starts a Cursio", true, well.as_slice(), Some(elsewhere()), true),
        ("take away, the list cannot be read", true, well.as_slice(), Some(Standing::Broken("not readable".to_string())), false),
        ("give, the command failed", false, badly.as_slice(), Some(Standing::Current(Vec::new())), true),
        ("take away, the command failed", true, badly.as_slice(), Some(Standing::Absent), true),
    ];
    for (what, remove, lines, after, failure) in cells {
        let (words, failed) = tools_verdict(remove, lines, after.as_ref());
        assert_eq!(failed, failure, "{what}: {words}");
        assert!(!words.is_empty(), "{what}: the page is never left with nothing to say");
        if lines.iter().any(|line| line.bad) {
            assert_eq!(words, FAILED, "{what}: the failure of the command is said as it was, whatever the list says");
        }
    }
}
