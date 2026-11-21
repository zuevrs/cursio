//! What the card of Gemini CLI says of itself since the pack that tuned it (`pack_agents_gemini_grok_tune_m`): the one fault of its own that a page names,
//! and where the card stops saying it. What its Thread does with that fault is `acp::tests::gemini_dialect`'s.

use super::first_hour::KnownBad;
use super::*;

/// Gemini CLI never runs its `SessionStart` and `Notification` hooks over ACP (`google-gemini/gemini-cli` issue 30129, main `203fbc528` of 2026-11-03, first seen in
/// 0.66.0). The card says it as a row of `known_bad` for the ONE version in which it was first seen: the issue gives no version that mends it, 0.66.1 to 0.67.x were never run
/// and nothing newer than 0.68.0 was, so a window that reached beyond 0.66.0 would be a guess for them. A real 0.68.0 (2026-11-21) HAS the fault too and is outside the window all
/// the same: a row for it is a choice of what a person who runs it is told, and none is made. A wider window goes into `known_bad.json` (the file that `known_bad_file` reads) when it is decided.
#[test]
fn gemini_says_that_its_hooks_do_not_run_over_acp_for_the_one_version_where_that_was_seen_and_for_no_other() {
    let rows = VendorId::Gemini.spec().known_bad;
    assert_eq!(rows.len(), 1, "one row: the fault of its hooks over ACP");
    let row: KnownBad = rows[0];
    assert_eq!((row.from, row.before), ("0.66.0", "0.66.1"), "the version where it was seen, and the next one is out of the window");
    for named in ["SessionStart", "Notification", "ACP", "github.com/google-gemini/gemini-cli/issues/30129"] {
        assert!(row.words.contains(named), "the words name {named}: {}", row.words);
    }
    // Mended to the new fact (b2827): the row has a line that mends it, and it is the card's own npm line, so that the Agents page has an Update under the headline `Needs an update`: a version that the
    // card says does not work, with the words and no button to do anything about it, was the worse of the two. The line gets the newest version of the package that the card's feed reads; that this
    // version runs the hooks over ACP is not seen (the words say "update it when a newer one is out"), and nothing is run here.
    let npm = VendorId::Gemini.spec().install.iter().find(|way| way.label == "npm").expect("the card has its npm line");
    assert_eq!(row.fix_line, npm.line, "the Update of the row types the line that gets Gemini CLI from the registry");
    assert!(matches!(VendorId::Gemini.spec().update_feed, super::update_feed::Feed::Npm(package) if row.fix_line.ends_with(package)), "the line is for the package that the feed reads");
    assert!(row.covers("0.66.0"));
    // Mended to the new fact (a real Gemini CLI 0.68.0, 2026-11-21): the fault IS there in 0.68.0 (over ACP no `SessionStart`, `BeforeTool`, `AfterTool` or `Notification` fired; the payloads are in
    // `gemini_real_hooks_tests`), and the window does not reach it all the same. A row for 0.68.0 is what a person who runs it would be told ("known not to work", with an Update that types the card's npm
    // line, which installs the newest), so it is a choice that this pin does not make; the other versions here were never run.
    for outside in ["0.65.9", "0.66.1", "0.67.0", "1.0.0"] {
        assert!(!row.covers(outside), "{outside} is out of the window: nothing says that the fault is there");
    }
    assert!(!row.covers("0.68.0"), "0.68.0 has the fault (seen on 2026-11-21) and is outside the window until a row for it is chosen");
}
