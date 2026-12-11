//! What the page of an agent says of an update that the window follows (b918, b916): while there is a follow, its line to the Updates page says the words in place of the versions, the words of the
//! notice's list (`Stage::sentence`), and the row of the agent on the Updates page has its `Update` only where the list has one (`Stage::has_button`); the page of an agent that has no follow says
//! what it always did. What the window tells is set on the page as the About tests set theirs: nothing is run and nothing is read.

use super::agents_update::{back_to_the_agent, newer, open_updates, the_page};
use super::*;
use crate::update_check::follow::{Ending, Said, Stage};
use crate::vendors::VendorId;

/// The window tells the page what its follows say now (`SettingsView::agent_updates`).
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, follows: Vec<Said>) {
    cx.update(|cx| view.update(cx, |view, cx| view.agent_updates(follows, cx)));
}

#[gpui_kit::test]
fn the_line_says_the_words_of_each_stage_of_an_update_and_the_row_of_the_updates_page_has_the_button_only_where_the_list_has_one(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, view) = the_page(cx, "agents-update-said", &["Claude Code"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let stages = [
        (Stage::Running, "Updating\u{2026}"),
        (Stage::Reading, "Updating\u{2026}"),
        (Stage::Over(Ending::Took { now: "2.1.9".into() }), "Now on 2.1.9"),
        (Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }), "Still on 2.1.2: it did not take"),
        (Stage::Over(Ending::Unread { why: "no such file".into() }), "The version could not be read: no such file"),
        (Stage::Over(Ending::NotEnded), "Update did not end: look at the tab"),
        (Stage::Over(Ending::Closed), "The tab was closed"),
        (Stage::Over(Ending::NotRun), "The update line was not run"),
    ];
    for (stage, words) in stages {
        assert_eq!(stage.sentence().as_deref(), Some(words), "the words are the list's");
        told(cx, &view, Said::of("claude", &stage).into_iter().collect());
        let boxes = drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains(&format!("  said claude-code: {words} [Updates page]\n")), "{stage:?}: {seen}");
        assert!(!seen.contains("  newer claude-code:"), "{stage:?}: the words are in place of the versions: {seen}");
        assert!(boxes.has("agent-page-newer"), "{stage:?}: the word stands where the versions stood: {:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(boxes.has("agent-page-updates-open") && !boxes.has("agent-page-update"), "{stage:?}: the page has the way to the updates and no button of its own");
        // The row of the agent on the page of the updates has the button, and only where the list has one.
        let there = open_updates(cx, handle, &view);
        assert_eq!(there.has("updates-update-claude"), stage.has_button(), "{stage:?}: the button of the row of the updates");
        back_to_the_agent(cx, handle, &view);
    }
    // No follow any more (the list let it go): the line says what it always did, with its way to the updates.
    told(cx, &view, Vec::new());
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [Updates page]\n"), "{}", said(cx, &view));
    assert!(boxes.has("agent-page-newer") && boxes.has("agent-page-updates-open"));
}

#[gpui_kit::test]
fn the_words_stand_when_the_check_names_nothing_newer_any_more_and_the_row_of_another_agent_is_not_touched(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    // A line that took: the record says the agent is on the newest now, so the page, read again, lists nothing newer of it; its row still says what
    // the update did.
    let (_guard, handle, view) = the_page(cx, "agents-update-said-took", &["Claude Code", "Codex"], Vec::new());
    told(cx, &view, Said::of("claude", &Stage::Over(Ending::Took { now: "2.1.9".into() })).into_iter().collect());
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  said claude-code: Now on 2.1.9 [Updates page]\n"), "{seen}");
    assert!(boxes.has("agent-page-newer") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!seen.contains("  said codex:") && !super::agent_page::pick(cx, handle, "codex").has("agent-page-newer"), "the page of the other agent says nothing: {seen}");
}
