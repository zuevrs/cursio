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
    // What holds the start of the new build back, as `may_go` and `Busy` have it: the window can be seen, something runs or waits for the person, the person was at the keys a moment ago.
    for part in ["by itself", "cannot be seen", "nothing is running", "waiting for you", "away"] {
        assert!(on.contains(part), "with the switch on the card says `{part}`: {on}");
    }
    assert!(!off.contains("by itself") && off.contains("until you say so"), "with it off nothing is promised and the person decides: {off}");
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
    assert!(on.starts_with("You have 0.1.0-alpha.1.") && on.contains("by itself"), "the card of a window that starts the new build by itself says so: {on}");
    assert!(off.starts_with("You have 0.1.0-alpha.1.") && !off.contains("by itself") && off.contains("until you say so"), "the card of a person who turned it off says that they decide: {off}");
}
