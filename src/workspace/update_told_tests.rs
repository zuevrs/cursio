//! What the window tells the Updates page about the update from the window (`update_told.rs`): every phase of the card is one stage of the page, the page is told which version the stage is of and
//! whether a start by itself waits to be held back, and a press on the page does what the buttons of the card do. The windows are GPUI's test platform on folders of the test's own (as
//! `update_auto_window_tests.rs` has them): the update that is begun stops at once and says why, so nothing is fetched, opened or started and no pane is ended.

use super::update_auto_window_tests::{NEWEST, open, phase, settle};
use super::update_told::{Act, Stage, Told};
use super::update_window::Phase;
use crate::win_install::says::Language;
use gpui_kit::TestAppContext;

fn another() -> Phase {
    Phase::Ready(Language::Another { theirs: 99 })
}

#[test]
fn every_phase_of_the_card_is_one_stage_of_the_page() {
    let cases = [
        (Phase::File, Stage::Downloading),
        (Phase::Open, Stage::Installing),
        (Phase::Check, Stage::Installing),
        (Phase::Ready(Language::Same), Stage::Ready),
        (another(), Stage::Asks),
        (Phase::Leaving, Stage::Starting),
        (Phase::Failed("it stopped".to_string()), Stage::Stopped("it stopped".to_string())),
    ];
    for (phase, stage) in cases {
        assert_eq!(Stage::of(&phase), stage, "{phase:?}");
    }
}

#[gpui_kit::test]
fn the_page_is_told_the_stage_and_the_version_of_the_update_and_whether_a_start_by_itself_waits(cx: &mut TestAppContext) {
    // One window holds the window lock at a time: each is let go of before the next one is opened.
    let (guard, _handle, view) = open(cx, "told-none", "install_updates = true\n", None, false);
    // MENDED to the new fact: the page is also told whether the card waits for a yes about a program of the quick terminal (`held`); none of these asks.
    assert_eq!(cx.update(|cx| view.read(cx).update_told()), Told { stage: None, by_itself: true, held: false }, "nothing was begun, and the switch is on");
    drop(guard);
    let (guard, _handle, view) = open(cx, "told-ready", "install_updates = true\n", Some(Phase::Ready(Language::Same)), true);
    assert_eq!(cx.update(|cx| view.read(cx).update_told()), Told { stage: Some((NEWEST.to_string(), Stage::Ready)), by_itself: true, held: false });
    drop(guard);
    let (_guard, _handle, view) = open(cx, "told-off", "install_updates = false\n", Some(another()), true);
    assert_eq!(
        cx.update(|cx| view.read(cx).update_told()),
        Told { stage: Some((NEWEST.to_string(), Stage::Asks)), by_itself: false, held: false },
        "a switch that is off starts nothing by itself, so there is nothing for Later to hold back"
    );
}

/// `Later` on the page holds the start by itself back for this launch, as the card's does, and it does so with the card put away, which is where the page's button is wanted: a card that was
/// put away some time ago speaks of nothing, and `update_later` of such a card holds nothing back.
#[gpui_kit::test]
fn a_later_from_the_page_holds_the_start_by_itself_back_whether_the_card_is_up_or_not(cx: &mut TestAppContext) {
    let ready = || Some(Phase::Ready(Language::Same));
    let (_guard, handle, view) = open(cx, "later-page", "install_updates = true\n", ready(), true);
    cx.update(|cx| view.update(cx, |ws, _| ws.update.card.clear()));
    assert!(cx.update(|cx| view.read(cx).update_told().by_itself), "the switch is on and nothing held it back");
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_from_settings(Act::Later, window, cx))).expect("the window is open");
    assert!(!cx.update(|cx| view.read(cx).update_goes_by_itself()), "Later held the start back");
    assert!(!cx.update(|cx| view.read(cx).update_told().by_itself), "and the page is told so");
    // Out of sight, asked again and again, the new build waits where it is.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(false, cx)));
    for _ in 0..3 {
        cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
        settle(cx, handle);
    }
    assert_eq!(phase(cx, &view), ready(), "the new build is not started by itself after Later");
}

/// `Restart` on the page is the card's `Restart to update`: where the panes can stay the new build is made current at once; where they would end, nothing is ended and the card comes back to ask.
#[gpui_kit::test]
fn a_restart_from_the_page_starts_the_new_build_or_brings_the_card_back_where_it_asks(cx: &mut TestAppContext) {
    let (guard, handle, view) = open(cx, "restart-same", "install_updates = false\n", Some(Phase::Ready(Language::Same)), true);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_from_settings(Act::Restart, window, cx))).expect("the window is open");
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the new build is being made current");
    // The folders of the test hold no build and no small program: the step stops and says why, nothing is started, and no pane is ended.
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)), "the panes are not ended");
    // One window holds the window lock at a time: this one is let go of before the next one is opened.
    drop(guard);

    let (_guard, handle, view) = open(cx, "restart-asks", "install_updates = false\n", Some(another()), true);
    cx.update(|cx| view.update(cx, |ws, _| ws.update.card.clear()));
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_from_settings(Act::Restart, window, cx))).expect("the window is open");
    assert_eq!(phase(cx, &view), Some(another()), "a build of another language is never started without the card's question");
    assert!(!cx.update(|cx| view.read(cx).update.card.is_empty()), "the card is back, which is where the question is asked");
}
