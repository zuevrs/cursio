//! What the card of Gemini CLI says of itself since the pack that tuned it (`pack_agents_gemini_grok_tune_m`): the one fault of its own that a page names,
//! and where the card stops saying it. What its Thread does with that fault is `acp::tests::gemini_dialect`'s.

use super::first_hour::KnownBad;
use super::*;

/// Gemini CLI never runs its `SessionStart` and `Notification` hooks over ACP (`google-gemini/gemini-cli` issue 30129, main `203fbc528` of 2026-11-03, first seen in
/// 0.66.0). The card says it as a row of `known_bad` from the version in which it was first seen to the newest that was run: a real 0.68.0 (2026-11-21) and a real 0.72.1
/// (2026-12-08) BOTH have the fault (over ACP no `SessionStart`, `BeforeTool`, `AfterTool` or `Notification` fired; only `BeforeAgent`, `AfterAgent` and `SessionEnd` did), the issue
/// gives no version that mends it, and nothing newer than 0.72.1 was run, so the window ends there and a later version is out of it until someone runs it. A wider window goes into
/// `known_bad.json` (the file that `known_bad_file` reads) when it is decided.
#[test]
fn gemini_says_that_its_hooks_do_not_run_over_acp_from_the_version_where_that_was_seen_to_the_newest_that_was_run_and_for_no_other() {
    let rows = VendorId::Gemini.spec().known_bad;
    assert_eq!(rows.len(), 1, "one row: the fault of its hooks over ACP");
    let row: KnownBad = rows[0];
    // Mended to the new fact (a real Gemini CLI 0.72.1, 2026-12-08, with the seven probe hooks in the card's own shape: the same three events and no more): the window was the ONE version 0.66.0 and
    // now reaches up to and with 0.72.1, so 0.72.2 is the first version out of it.
    assert_eq!((row.from, row.before), ("0.66.0", "0.72.2"), "from the version where it was seen to the newest that was run, and the next one is out of the window");
    for named in ["SessionStart", "Notification", "ACP", "github.com/google-gemini/gemini-cli/issues/30129"] {
        assert!(row.words.contains(named), "the words name {named}: {}", row.words);
    }
    // Mended to the new fact (b2827): the row has a line that mends it, and it is the card's own npm line, so that the Agents page has an Update under the headline `Needs an update`: a version that the
    // card says does not work, with the words and no button to do anything about it, was the worse of the two. The line gets the newest version of the package that the card's feed reads; that this
    // version runs the hooks over ACP is not seen, which is why the page offers the line only while the newest version is outside the window (`catalogue::update_mends`), and nothing is run here.
    let npm = VendorId::Gemini.spec().install.iter().find(|way| way.label == "npm").expect("the card has its npm line");
    assert_eq!(row.fix_line, npm.line, "the Update of the row types the line that gets Gemini CLI from the registry");
    assert!(matches!(VendorId::Gemini.spec().update_feed, super::update_feed::Feed::Npm(package) if row.fix_line.ends_with(package)), "the line is for the package that the feed reads");
    // The two real runs are the two ends of what was seen with the fault (0.68.0 on 2026-11-21, 0.72.1 on 2026-12-08), and the issue's own 0.66.0 starts the window.
    for inside in ["0.66.0", "0.66.1", "0.67.0", "0.68.0", "0.70.0", "0.72.0", "0.72.1"] {
        assert!(row.covers(inside), "{inside} is in the window: it is between the first version with the fault and the newest that was run");
    }
    for outside in ["0.65.9", "0.72.2", "0.73.0", "1.0.0"] {
        assert!(!row.covers(outside), "{outside} is out of the window: nothing says that the fault is there");
    }
}
