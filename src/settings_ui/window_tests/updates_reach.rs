//! What the Updates page offers for a copy of an agent that its card's lines cannot reach, and for one whose way has not got the newest version yet (`update_check::give`): the Terminal from the start
//! for the first, no button and no count for the second, with the words that say where it stands. What each test reads is how the row stands (the state, the one press it offers), the numbers of
//! the page and what the row says of the two versions; no sentence is pinned. The windows are GPUI's test platform: nothing is read from the data folder and nothing is run.

use super::*;
use crate::settings_ui::updates_page::{Press, Says};
use crate::update_check::Record;
use crate::update_check::agents::AgentLook;
use crate::vendors::VendorId;

/// The record of the check with Claude Code on `installed` while `newest` is out, and `ways` as the look kept how the copy came.
fn record(installed: &str, newest: &str, ways: &[&str]) -> Record {
    Record {
        agents: vec![AgentLook { key: "claude".into(), installed: installed.into(), newest: newest.into() }],
        agents_ways: ways.iter().map(|way| way.to_string()).collect(),
        ..Record::default()
    }
}

/// The window tells the page the versions that it holds.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, record: &Record) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.agent_updates(Vec::new(), cx);
            view.agent_versions(record, cx);
        })
    });
}

/// How the row of Claude Code stands: its state, the one press it offers, and the line under its name.
fn row(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Says, Option<Press>, String) {
    cx.update(|cx| {
        let view = view.read(cx);
        let newer = view.about.agents.iter().find(|one| one.vendor == VendorId::Claude);
        let row = view.agent_row(VendorId::Claude, newer);
        (row.says, row.press, row.hint)
    })
}

fn counted(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (usize, usize) {
    cx.update(|cx| (view.read(cx).updates_runnable(), view.read(cx).updates_wanted_agents()))
}

#[gpui_kit::test]
fn a_copy_that_no_line_of_its_card_reaches_has_the_terminal_from_the_start_and_is_never_run_in_place_or_with_update_all(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // A copy of Homebrew's, and the card names no Homebrew way: the row is the newer one's, and the one press that it offers is the Terminal's.
    told(cx, &view, &record("2.1.2", "2.1.9", &["claude brew"]));
    let (says, press, hint) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Terminal)));
    assert!(hint.contains("2.1.2") && hint.contains("2.1.9"), "the row says both versions: {hint}");
    assert_eq!(counted(cx, &view), (0, 1), "nothing is run in place for it, and it is counted as an update that is out");
    assert!(drawn(cx, handle).has("updates-update-claude"), "it has its button");
    // The same agent as the agent's own installer put it is as before.
    told(cx, &view, &record("2.1.2", "2.1.9", &[]));
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Update)));
    assert_eq!(counted(cx, &view), (1, 1));
}

#[gpui_kit::test]
fn a_copy_whose_way_has_not_got_the_newest_yet_says_where_it_stands_and_has_no_button_and_no_count(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // The agent is on what its channel has; the feed names a newer one that the channel does not bring yet.
    told(cx, &view, &record("2.1.332", "2.1.346", &["claude own 2.1.332"]));
    let (says, press, hint) = row(cx, &view);
    assert_eq!((says, press), (Says::Waiting, None));
    assert!(hint.contains("2.1.332") && hint.contains("2.1.346"), "the row says what the way has and what is out: {hint}");
    assert_eq!(counted(cx, &view), (0, 0), "nothing is counted");
    assert!(!drawn(cx, handle).has("updates-update-claude"), "and nothing is offered");
    // The channel goes on to a version that is newer than what runs and older than the feed's: the row offers that one, and names it.
    told(cx, &view, &record("2.1.300", "2.1.346", &["claude own 2.1.332"]));
    let (says, press, hint) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Update)));
    assert!(hint.contains("2.1.332") && !hint.contains("2.1.346"), "the row names what the press gives: {hint}");
    assert_eq!(counted(cx, &view), (1, 1));
}
