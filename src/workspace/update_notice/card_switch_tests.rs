//! What the card of the update from the window says before any step is begun, and the switch that it follows (`install_updates`, on unless the file says `false`). Where the window starts the new build by itself the
//! card says when, with the conditions that `update_window::may_go` and `Busy` hold that start to; where it does not, the card says that nothing restarts until the person says so. A card that promised a start by
//! itself where the switch is off, or said nothing of it where it is on, would say one thing and do another. The window is GPUI's test platform on folders of the test's own: nothing is fetched, opened or started.

use super::{Action, Newer};
use crate::workspace::update_auto_window_tests::open;
use gpui_kit::TestAppContext;

/// A row of Cursio's own with the given action.
fn row(action: Action) -> Newer {
    Newer { name: "Cursio".to_string(), installed: "0.1.0-alpha.1".to_string(), newest: "0.1.0-alpha.2".to_string(), action }
}

/// What the card of a window with the settings `config` says under its name, before a press.
fn said(cx: &mut TestAppContext, name: &str, config: &str) -> String {
    let (_guard, _handle, view) = open(cx, name, config, None, false);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.update.card.len(), 1, "{name}: the card of the one newer build is up");
        ws.update_card_detail(&ws.update.card)
    })
}

#[test]
fn the_card_promises_a_start_by_itself_only_where_the_switch_is_on_and_says_when() {
    let window = row(Action::InWindow);
    let (on, off) = (window.detail_when(true), window.detail_when(false));
    // What holds the start of the new build back, as `may_go` and `Busy` have it: something runs or waits for the person, the person was at the keys a moment ago. DELETED the pin of the words
    // `cannot be seen`: a word of the card, which now says `when you are away` for the window that cannot be seen and the person who has been away a few minutes.
    for part in ["by itself", "nothing is running", "waiting for you", "away"] {
        assert!(on.contains(part), "with the switch on the card says `{part}`: {on}");
    }
    // The sentence with the switch off is the row's own, and its words have moved before (it said `Nothing restarts until you say so.`), so its letters are not pinned: that nothing is promised is
    // the missing `by itself` and a sentence that is not the one of the switch on, and that it is the row's own is the comparison with `detail` below.
    assert!(!off.contains("by itself") && off != on, "with it off nothing is promised and the person decides: {off}");
    assert_eq!(off, window.detail(), "with the switch off the card says what `detail` says of the row");
}

#[test]
fn a_row_that_is_not_the_update_from_the_window_says_the_same_whatever_the_switch_is() {
    for action in [
        Action::OpenPage("https://example.com/latest".to_string()),
        Action::RunLine { key: "claude", line: "claude update" },
        Action::Told { key: "claude" },
        Action::TypeLine { key: "opencode", line: "opencode upgrade", words: "bring it to the newest line" },
    ] {
        let other = row(action);
        assert_eq!(other.detail_when(true), other.detail(), "{:?}: the switch is for the update from the window", other.action);
        assert_eq!(other.detail_when(false), other.detail(), "{:?}", other.action);
    }
}

#[gpui_kit::test]
fn the_card_that_is_up_follows_the_switch_of_the_settings_and_a_file_that_never_said_has_it_on(cx: &mut TestAppContext) {
    let (default, on, off) = (said(cx, "default", ""), said(cx, "on", "install_updates = true\n"), said(cx, "off", "install_updates = false\n"));
    assert_eq!(default, on, "a file that never said has the switch on, and its card says what the switch on says");
    assert!(on.contains("by itself"), "the card of a window that starts the new build by itself says so: {on}");
    // As above, the words of the sentence with the switch off are not pinned: it promises no start by itself and it is not the sentence of the switch on.
    assert!(!off.contains("by itself") && off != on, "the card of a person who turned it off says that they decide: {off}");
}

/// A press of `Later` on the card of the update from the window holds the start that the switch makes by itself back for this launch: the new build that is ready and beside this one is not
/// started where the window is out of sight and nothing runs, which it is without the press. What `Later` did before: it put the card away and the install went on all the same.
#[gpui_kit::test]
fn a_later_on_the_card_of_the_update_from_the_window_holds_the_start_by_itself_back_until_the_next_launch(cx: &mut TestAppContext) {
    use crate::workspace::update_auto_window_tests::{phase, settle};
    use crate::win_install::says::Language;
    use crate::workspace::update_window::Phase;
    let ready = || Some(Phase::Ready(Language::Same));
    // Without the press the new build is started at once where the window cannot be seen (the case of `a_new_build_that_is_ready_is_started_when_the_window_cannot_be_seen_and_not_before`).
    {
        let (_guard, handle, view) = open(cx, "later-without", "install_updates = true\n", ready(), true);
        cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(false, cx)));
        assert_eq!(phase(cx, &view), Some(Phase::Leaving), "without a press of Later the start goes");
        settle(cx, handle);
    }
    // With it the card goes, the mark stays, and the start does not come: out of sight, asked again and again, the new build waits where it is.
    let (_guard, handle, view) = open(cx, "later-with", "install_updates = true\n", ready(), true);
    assert!(cx.update(|cx| view.read(cx).update_goes_by_itself()), "the switch is on and nothing held it back");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_later(cx)));
    assert!(cx.update(|cx| view.read(cx).update.card.is_empty() && !view.read(cx).update.rows.is_empty()), "the card is put away and the mark stays");
    assert!(!cx.update(|cx| view.read(cx).update_goes_by_itself()), "Later held the start back");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(false, cx)));
    for _ in 0..3 {
        cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
        settle(cx, handle);
    }
    assert_eq!(phase(cx, &view), ready(), "the new build is not started by itself after Later, out of sight or not");
    // What the card would say now is what is true: nothing restarts until the person says so.
    let (said, row) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.update_card_detail(&ws.update.rows), ws.update.rows[0].clone())
    });
    // The card of a build that is already Ready speaks of the download, and never of a start by itself; the sentence of an update that is only offered follows what Later held back.
    let by_itself = cx.update(|cx| view.read(cx).update_goes_by_itself());
    assert!(!said.contains("by itself"), "after Later the card promises no start by itself: {said}");
    assert_eq!(row.detail_when(by_itself), row.detail_when(false), "the sentence of an offered update follows what Later held back");
    // The person's own word is not held: `Install update when idle` asks for the start whatever Later said.
    cx.update(|cx| view.update(cx, |ws, cx| ws.install_update_when_idle(cx)));
    settle(cx, handle);
    assert_ne!(phase(cx, &view), ready(), "a start that the person asked for goes on after Later: {:?}", phase(cx, &view));
}

/// `Later` on a card that has no row of Cursio's own update from the window (an agent's update, or the page of the download) holds nothing: the start by itself is of Cursio's own build only.
#[gpui_kit::test]
fn a_later_on_a_card_that_is_not_about_the_update_from_the_window_holds_nothing_back(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "later-agents", "install_updates = true\n", None, false);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.update.card = vec![row(Action::Told { key: "claude" }), row(Action::RunLine { key: "codex", line: "codex update" })];
            ws.update_later(cx);
        })
    });
    assert!(cx.update(|cx| view.read(cx).update_goes_by_itself()), "an agent's Later is not Cursio's start");
}
