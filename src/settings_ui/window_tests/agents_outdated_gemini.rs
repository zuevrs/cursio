//! Gemini CLI at the versions where its hooks were seen not to run over ACP (`pack_agents_gemini_grok_tune_m`, `vendors::gemini_tune_tests`: 0.66.0 through 0.72.1): the row says
//! `Needs an update` in its head and the words of the card under it, in the block `Version` of its page, and has an `Update` in the head, because the row has the line that mends it,
//! the card's own npm line, as the pi row has its own (b2827: it had no line and no button), unless the newest version that the check named has the fault too: then an update gives the same version
//! back, so the row stands as an agent that works, has no `Update` and says in one more line why (b5719). A Gemini CLI at any other version stands as it did. The version is the one a stand-in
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

/// The page told what the check named as the newest version of Gemini CLI, as `About::read` tells it from the check's file (`newest_bad_in`).
#[cfg(unix)]
fn told_newest(cx: &mut TestAppContext, view: &Entity<SettingsView>, newest: &str) {
    let look = crate::update_check::agents::AgentLook { key: VendorId::Gemini.spec().key.into(), installed: String::new(), newest: newest.into() };
    let record = crate::update_check::Record { agents: vec![look], ..crate::update_check::Record::default() };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newest_bad = about_page::AgentNewer::newest_bad_in(&record);
            cx.notify();
        })
    });
}

/// The agents whose newest version the card knows not to work are told, with that version, and no other: it is read from the look's own file, beside the agents that are behind.
#[cfg(unix)]
#[test]
fn the_check_tells_the_page_of_an_agent_whose_newest_version_is_inside_its_window_and_of_no_other() {
    let gemini = VendorId::Gemini.spec();
    let (inside, outside) = (gemini.known_bad[0].from, gemini.known_bad[0].before);
    let look = |key: &str, installed: &str, newest: &str| crate::update_check::agents::AgentLook { key: key.into(), installed: installed.into(), newest: newest.into() };
    let record = |looks| crate::update_check::Record { agents: looks, ..crate::update_check::Record::default() };
    assert_eq!(about_page::AgentNewer::newest_bad_in(&record(vec![look(gemini.key, inside, inside)])), [(VendorId::Gemini, inside.to_string())], "the one that runs is the newest, and has the fault");
    let nothing: Vec<(VendorId, String)> = Vec::new();
    assert_eq!(about_page::AgentNewer::newest_bad_in(&record(vec![look(gemini.key, inside, outside)])), nothing, "the newest is out of the window: an update mends it");
    assert_eq!(about_page::AgentNewer::newest_bad_in(&record(vec![look(gemini.key, inside, "")])), nothing, "a look that named no newest version says nothing");
    assert_eq!(about_page::AgentNewer::newest_bad_in(&record(vec![look(VendorId::Claude.spec().key, "2.1.2", inside)])), nothing, "another card has no window");
    assert_eq!(about_page::AgentNewer::newest_bad_in(&record(Vec::new())), nothing);
}

/// An agent that is behind is told as one that has a newer version to offer or as one whose newest version has the fault too, and never as both and never as neither: the line and the `Update` that the page
/// draws for a newer version follow `found_in`, the words that say an update does not help follow `newest_bad_in`, and both are made from the one record (`About::read`).
#[cfg(unix)]
#[test]
fn an_agent_that_is_behind_is_offered_an_update_or_told_that_the_newest_has_the_fault_too_and_never_both() {
    let gemini = VendorId::Gemini.spec();
    let (inside, outside) = (gemini.known_bad[0].from, gemini.known_bad[0].before);
    let record = |installed: &str, newest: &str| {
        let look = crate::update_check::agents::AgentLook { key: gemini.key.into(), installed: installed.into(), newest: newest.into() };
        crate::update_check::Record { agents: vec![look], ..crate::update_check::Record::default() }
    };
    let both = |record: &crate::update_check::Record| (about_page::AgentNewer::found_in(record).len(), about_page::AgentNewer::newest_bad_in(record).len());
    assert_eq!(both(&record(inside, "0.72.1")), (0, 1), "behind inside the window, and the newest has the fault too: no newer version to offer, and the line that says why");
    assert_eq!(both(&record("0.60.0", inside)), (0, 1), "behind below the window, and the newest is its first version");
    assert_eq!(both(&record(inside, outside)), (1, 0), "the newest is out of the window: an update mends it");
    assert_eq!(both(&record(outside, outside)), (0, 0), "the newest runs: nothing to say");
}

/// Where the newest Gemini CLI has the fault too, the row stands as an agent that works (a Thread does not need the hooks) with no `Update` and no `Needs an update`, the card's words stay under it and one more
/// line says that an update does not help; where the newest is out of the window, or is not known, the row is as the test above has it, with its `Update`.
#[cfg(unix)]
#[gpui_kit::test]
fn a_gemini_cli_whose_newest_version_has_the_fault_too_is_offered_no_update_and_one_whose_newest_is_outside_the_window_still_is(cx: &mut TestAppContext) {
    let scratch = Scratch::new("outdated-gemini-newest");
    let dir = scratch.create().to_path_buf();
    let _searching = Searching::in_folder(&dir);
    let (_guard, handle, view) = the_page(cx, "agents-outdated-gemini-newest", &["Gemini CLI", "Codex"], Vec::new());
    super::agent_page::pick(cx, handle, "gemini");
    let card = VendorId::Gemini.spec();
    let (inside, outside) = (card.known_bad[0].from, card.known_bad[0].before);
    let (ready, update) = (crate::welcome::stand::Stand::Ready.word(), crate::welcome::stand::Stand::Update.word());
    gemini_that_says(&dir, inside);
    told_by_the_look(cx, &view);

    // The newest is inside the window: no Update on the head or in the block, no `Needs an update`, and the line that says why is there.
    told_newest(cx, &view, inside);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  stand gemini-cli: {ready} [no button]\n")), "{seen}");
    assert!(!seen.contains(update), "{seen}");
    assert!(seen.contains(&format!("  bad gemini-cli: {}\n", card.known_bad[0].words)), "the card's words stay: {seen}");
    assert!(seen.contains(&format!("  bad newest gemini-cli: {inside}\n")), "{seen}");
    assert!(boxes.has("agent-page-bad") && boxes.has("agent-page-bad-newest"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agent-page-action-update") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // The newest is outside it: the row is the one that mends by an update.
    told_newest(cx, &view, outside);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  stand gemini-cli: {update} [Update]\n")), "{seen}");
    assert!(!seen.contains("bad newest"), "{seen}");
    assert!(boxes.has("agent-page-bad") && boxes.has("agent-page-action-update") && !boxes.has("agent-page-bad-newest"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // The check is turned off while the page is open: the newest is not known, and the update is offered as it was.
    told_newest(cx, &view, inside);
    cx.update(|cx| view.update(cx, |view, cx| {
        view.config.check_updates = Some(false);
        cx.notify();
    }));
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  stand gemini-cli: {update} [Update]\n")), "with the check off nothing is known of the newest version: {seen}");
}
