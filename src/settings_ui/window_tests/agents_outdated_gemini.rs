//! Gemini CLI at the versions where its hooks were seen not to run over ACP (`pack_agents_gemini_grok_tune_m`, `vendors::gemini_tune_tests`: 0.66.0 through 0.72.1): the row says
//! `Needs an update` in its head and the words of the card under it, in the block `Version` of its page, and has an `Update` in the head, because the row has the line that mends it,
//! the card's own npm line, as the pi row has its own (b2827: it had no line and no button). A Gemini CLI at any other version stands as it did. The version is the one a stand-in
//! program says, read as the window reads a real one (`catalogue::known_bad_in`); nothing real is started.

#[cfg(unix)]
use super::agents_update::the_page;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::{scratch::Scratch, stage};
#[cfg(unix)]
use crate::vendors::VendorId;
#[cfg(unix)]
use std::path::Path;

/// Gives `catalogue::known_bad_in` the folder of the test's own while it lives and takes it away again, also when the test fails.
#[cfg(unix)]
struct Searching;

#[cfg(unix)]
impl Searching {
    fn in_folder(dir: &Path) -> Searching {
        crate::testkit::catalogue::search_in_tests(Some(vec![dir.to_path_buf()]));
        Searching
    }
}

#[cfg(unix)]
impl Drop for Searching {
    fn drop(&mut self) {
        crate::testkit::catalogue::search_in_tests(None);
    }
}

/// A `gemini` in `dir` that says `version` for `--version` and nothing else: the program that the look at the agent starts.
#[cfg(unix)]
fn gemini_that_says(dir: &Path, version: &str) {
    stage::executable(&dir.join("gemini"), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{version}'; exit 0; fi\nexit 1\n"));
}

/// The page told what the look at the stand-in found: the card's words for the version, or nothing where no row covers it.
#[cfg(unix)]
fn told_by_the_look(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    let found = crate::testkit::catalogue::known_bad_in(VendorId::Gemini.spec()).map(|words| ("gemini-cli".to_string(), words));
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_bad(found.into_iter().collect());
            cx.notify();
        })
    });
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_gemini_cli_at_a_version_where_its_hooks_did_not_run_over_acp_says_needs_an_update_with_the_cards_words_and_an_update_and_any_other_stands_as_it_did(cx: &mut TestAppContext) {
    let scratch = Scratch::new("outdated-gemini");
    let dir = scratch.create().to_path_buf();
    let _searching = Searching::in_folder(&dir);
    let (_guard, handle, view) = the_page(cx, "agents-outdated-gemini", &["Gemini CLI", "Codex"], Vec::new());
    // The page is the one of Gemini CLI (it is the first of the list only where nothing else is).
    super::agent_page::pick(cx, handle, "gemini");

    // 0.72.2 is the first version after the newest that was run (0.72.1, 2026-12-08) and nobody has seen the fault in it: its row stands as it always did and says nothing of an update. Mended to the new
    // fact: this was 0.68.0, until a real 0.68.0 and a real 0.72.1 both showed the fault and the window grew to reach them.
    gemini_that_says(&dir, "0.72.2");
    told_by_the_look(cx, &view);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand gemini-cli: Ready [no button]\n"), "{seen}");
    assert!(!seen.contains("Needs an update"), "{seen}");
    assert!(!boxes.has("agent-page-bad") && !boxes.has("agent-page-action-update") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // 0.66.0 is the version where it was first seen, and 0.68.0 and 0.72.1 are the two real runs that had it too: the headline says it, the card's words stay under the row, and the Update is drawn, for the row has
    // the line that mends it. Mended to the new fact (b2827): the row had no line, and the page said `Needs an update` with no button to do anything about it.
    for version in ["0.66.0", "0.68.0", "0.72.1"] {
        gemini_that_says(&dir, version);
        told_by_the_look(cx, &view);
        let boxes = drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains("  stand gemini-cli: Needs an update [Update]\n"), "{version}: {seen}");
        assert!(seen.contains(&format!("  bad gemini-cli: {}\n", VendorId::Gemini.spec().known_bad[0].words)), "{version}: the words under the headline: {seen}");
        assert!(boxes.has("agent-page-bad") && boxes.has("agent-page-action-update") && !boxes.has("agent-page-update"), "{version}: {:?}", boxes.0.keys().collect::<Vec<_>>());
        // Every other card is as it was: the page of Codex has no word of an update.
        assert!(seen.contains("  stand codex: Ready [no button]\n"), "{version}: {seen}");
    }
    assert!(!super::agent_page::pick(cx, handle, "codex").has("agent-page-bad"), "the page of another agent says nothing of it");
}
