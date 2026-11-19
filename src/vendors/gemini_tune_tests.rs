//! What the card of Gemini CLI says of itself since the pack that tuned it (`pack_agents_gemini_grok_tune_m`): the one fault of its own that a page names,
//! and where the card stops saying it. What its Thread does with that fault is `acp::tests::gemini_dialect`'s.

use super::first_hour::KnownBad;
use super::*;

/// Gemini CLI never runs its `SessionStart` and `Notification` hooks over ACP (`google-gemini/gemini-cli` issue 30129, main `203fbc528` of 2026-11-03, seen in
/// 0.66.0). The card says it as a row of `known_bad` for the ONE version in which it was seen: the issue gives no version that mends it and nobody has run a
/// later one past `initialize`, so a window that reached beyond 0.66.0 would be a guess. A wider one goes into `known_bad.json` (the file that `known_bad_file`
/// reads) when a real run of a newer Gemini CLI says so.
#[test]
fn gemini_says_that_its_hooks_do_not_run_over_acp_for_the_one_version_where_that_was_seen_and_for_no_other() {
    let rows = VendorId::Gemini.spec().known_bad;
    assert_eq!(rows.len(), 1, "one row: the fault of its hooks over ACP");
    let row: KnownBad = rows[0];
    assert_eq!((row.from, row.before), ("0.66.0", "0.66.1"), "the version where it was seen, and the next one is out of the window");
    for named in ["SessionStart", "Notification", "ACP", "github.com/google-gemini/gemini-cli/issues/30129"] {
        assert!(row.words.contains(named), "the words name {named}: {}", row.words);
    }
    assert_eq!(row.fix_line, "", "no page names a line that mends it, and a line that is not known to mend is not typed for a person");
    assert!(row.covers("0.66.0"));
    for outside in ["0.65.9", "0.66.1", "0.67.0", "0.68.0", "1.0.0"] {
        assert!(!row.covers(outside), "{outside} is out of the window: nothing says that the fault is there");
    }
}
