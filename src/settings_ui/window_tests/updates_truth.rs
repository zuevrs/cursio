//! What the Updates page says of an agent's update at every step of the ways it can end, as the window tells it (`SettingsView::agent_updates` for the words, `agent_versions` for the versions
//! behind them): a line that took, and a line that ended well and changed nothing. The page read the file of the check once, when it was opened, so that after a press that took it said
//! `Update available` again with the same `Update` once its words were gone, and for a line that changed nothing the same press was there again. What each test reads is how the row stands (the
//! state, the one press it offers) and the numbers of the page; no word is pinned. The windows are GPUI's test platform: nothing is read from the data folder and nothing is run.

use super::*;
use crate::settings_ui::updates_page::{Press, Says};
use crate::update_check::Record;
use crate::update_check::agents::AgentLook;
use crate::update_check::follow::{Said, Status};
use crate::vendors::VendorId;

/// The record of the check with Claude Code on `installed` while `newest` is out, and with `tried` the update line ran to its end for that newest and left it where it was.
fn record(installed: &str, newest: &str, tried: bool) -> Record {
    let mut record = Record { agents: vec![AgentLook { key: "claude".into(), installed: installed.into(), newest: newest.into() }], ..Record::default() };
    if tried {
        record.stick("claude", newest);
    }
    record
}

/// The window tells the page what it knows: the words of the updates that it follows, and the versions behind them, as the shell hands them over.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, said: Vec<Said>, record: &Record) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.agent_updates(said, cx);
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

fn runnable(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> usize {
    cx.update(|cx| view.read(cx).updates_runnable())
}

fn going() -> Said {
    Said { key: "claude", words: crate::update_check::follow::UPDATING.to_string(), status: Status::Going }
}

#[gpui_kit::test]
fn an_update_that_took_leaves_nothing_to_press_when_the_words_that_said_so_are_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // The page was opened with the news of the file: Claude Code is behind, and the row offers its line.
    told(cx, &view, Vec::new(), &record("2.1.2", "2.1.9", false));
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Update)));
    assert_eq!(runnable(cx, &view), 1);
    // The line goes: the row says so and has no button.
    told(cx, &view, vec![going()], &record("2.1.2", "2.1.9", false));
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::Updating, None));
    // It took: the window holds the new version, and its words stand for a few moments.
    let took = record("2.1.9", "2.1.9", false);
    let words = Said { key: "claude", words: "Updated to 2.1.9".into(), status: Status::Took };
    told(cx, &view, vec![words], &took);
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::UpToDate, None));
    // The moments are over and the words are let go of: this is where the row went back to `Update available` with the same press, from the file that the page read when it was opened.
    told(cx, &view, Vec::new(), &took);
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::UpToDate, None), "an agent that is on the newest has nothing to press");
    assert_eq!((runnable(cx, &view), cx.update(|cx| view.read(cx).updates_wanted_agents())), (0, 0), "and nothing is counted");
    assert!(!drawn(cx, handle).has("updates-update-claude"), "the row has no button");
}

#[gpui_kit::test]
fn an_agent_that_update_all_has_not_come_to_waits_and_has_nothing_to_press(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let behind = record("2.1.2", "2.1.9", false);
    told(cx, &view, Vec::new(), &behind);
    // `Update all` has another agent at work and this one is next in the line: the window says what its list says of the row (`Waiting`), and the page, which offered `Update` for it, does not.
    let queued = Said { key: "claude", words: crate::update_check::follow::WAITS.to_string(), status: Status::Waits };
    told(cx, &view, vec![queued], &behind);
    let (says, press, hint) = row(cx, &view);
    assert_eq!((says, press), (Says::Waiting, None));
    // MENDED to the new fact: every name of the page has the versions under it, so the line of a row that waits would only say the word again; it keeps the two versions instead, and the rows keep one
    // height while the batch goes from one to the next.
    assert_eq!(hint, crate::settings_ui::updates_page::versions_said("2.1.2", "2.1.9"));
    assert!(!drawn(cx, handle).has("updates-update-claude"), "no button on a row that waits for its turn");
    assert_eq!(runnable(cx, &view), 0, "and it is not counted for a second `Update all`");
    // Its turn came and went: the batch says nothing of it, and the row has its press again.
    told(cx, &view, Vec::new(), &behind);
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Update)));
}

/// The keys of the agents' rows of the page, top to bottom.
fn keys(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update(|cx| view.update(cx, |view, cx| view.updates_agents(cx).iter().map(|thing| thing.key).collect()))
}

/// Where the page lists an agent: its place among the agents, in the order of the Agents page.
fn place_of(key: &str) -> usize {
    crate::welcome::Agent::all().iter().copied().map(VendorId::from).position(|vendor| vendor.spec().key == key).expect("an agent of the page")
}

#[gpui_kit::test]
fn a_row_keeps_its_place_among_the_others_when_its_line_changed_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let mut behind = record("2.1.2", "2.1.9", false);
    behind.agents.push(AgentLook { key: "codex".into(), installed: "0.30.0".into(), newest: "0.31.0".into() });
    told(cx, &view, Vec::new(), &behind);
    let before = keys(cx, &view);
    assert_eq!(before.len(), 2, "both agents are behind: {before:?}");
    let mut in_order = before.clone();
    in_order.sort_by_key(|key| place_of(key));
    assert_eq!(before, in_order, "the rows stand in the order of the Agents page");
    // The line of the agent that stands first ran to its end and changed nothing: it leaves the list of those with an `Update`, and its row has to stay where it was, not drop below the others.
    let newest = behind.agents.iter().find(|look| look.key == before[0]).expect("its look").newest.clone();
    behind.stick(before[0], &newest);
    told(cx, &view, Vec::new(), &behind);
    assert_eq!(keys(cx, &view), before);
}

#[test]
fn a_thing_with_something_to_say_is_not_folded_away_past_the_rows_of_the_card() {
    use crate::settings_ui::updates_page::stays_in_the_card;
    let many = crate::settings_ui::calm::ROWS_BEFORE_MORE + 3;
    assert!(stays_in_the_card(0, Says::UpToDate, false), "the first rows stay whatever they say");
    assert!(!stays_in_the_card(many, Says::UpToDate, false), "an agent on the newest with nothing to say is folded into the count");
    assert!(stays_in_the_card(many, Says::UpToDate, true), "one that took says so for the moments that the window holds the words");
    assert!(stays_in_the_card(many, Says::Available, false) && stays_in_the_card(many, Says::Failed, false));
}

#[gpui_kit::test]
fn an_update_that_took_only_part_of_the_way_offers_the_rest_from_the_version_it_reached(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    told(cx, &view, Vec::new(), &record("2.1.2", "2.1.9", false));
    told(cx, &view, Vec::new(), &record("2.1.5", "2.1.9", false));
    let (says, press, hint) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Update)), "the newest is still out: the press is the one that goes on");
    assert!(hint.contains("2.1.5") && !hint.contains("2.1.2"), "the row says the version that runs now: {hint}");
}

#[gpui_kit::test]
fn a_line_that_changed_nothing_is_not_offered_again_for_that_version_whether_its_words_are_held_or_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    told(cx, &view, Vec::new(), &record("2.1.2", "2.1.9", false));
    // The line ran to its end and the agent is where it was: the window keeps the pair at once and says what it is on, with the Terminal as the one way left.
    let tried = record("2.1.2", "2.1.9", true);
    let stayed = Said { key: "claude", words: crate::agent_update_run::still_on("2.1.2"), status: Status::NeedsYou };
    told(cx, &view, vec![stayed], &tried);
    let (says, press, hint) = row(cx, &view);
    assert_eq!((says, press), (Says::NeedsYou, Some(Press::Terminal)));
    assert!(hint.contains("2.1.2"), "the row says the version that it is still on: {hint}");
    assert_eq!(runnable(cx, &view), 0, "the count of the page, and `Update all`, ignore it");
    // The words are let go of (the list that showed them was shut, or the page was opened again and read the file): the row says the same and offers the same press. It is not `Up to date`
    // while a newer version is out, and it is not `Update available` with the press that did nothing.
    for _ in 0..2 {
        told(cx, &view, Vec::new(), &tried);
        let (says, press, hint_after) = row(cx, &view);
        assert_eq!((says, press), (Says::NeedsYou, Some(Press::Terminal)));
        assert_eq!(hint_after, hint, "the same words after the run was let go of as while it was held");
        assert_eq!(runnable(cx, &view), 0);
        assert!(drawn(cx, handle).has("updates-update-claude"), "the button of the row is the Terminal's");
    }
    // A newer version that comes later is offered again, with the press that runs the line.
    let mut later = record("2.1.2", "2.2.0", false);
    later.stick("claude", "2.1.9");
    told(cx, &view, Vec::new(), &later);
    let (says, press, _) = row(cx, &view);
    assert_eq!((says, press), (Says::Available, Some(Press::Update)));
    assert_eq!(runnable(cx, &view), 1);
}

#[gpui_kit::test]
fn update_all_counts_the_agents_that_can_go_and_never_the_one_whose_line_changed_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let look = |key: &str, installed: &str, newest: &str| AgentLook { key: key.into(), installed: installed.into(), newest: newest.into() };
    let mut record = Record { agents: vec![look("claude", "2.1.2", "2.1.9"), look("codex", "0.162.0", "0.164.0")], ..Record::default() };
    record.stick("claude", "2.1.9");
    told(cx, &view, Vec::new(), &record);
    assert_eq!(runnable(cx, &view), 1, "one agent can go: Claude Code was tried");
    assert!(!drawn(cx, handle).has("update-all"), "one agent to update is one button and no `Update all`");
    record.agents.push(look("droid", "1.31.0", "1.33.0"));
    told(cx, &view, Vec::new(), &record);
    assert_eq!(runnable(cx, &view), 2);
    assert!(drawn(cx, handle).has("update-all"), "two can go, and the one that was tried is not one of them");
}

#[gpui_kit::test]
fn the_page_lists_nothing_while_the_look_is_off_whatever_the_window_tells(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &off);
    told(cx, &view, Vec::new(), &record("2.1.2", "2.1.9", false));
    assert_eq!(cx.update(|cx| view.read(cx).updates_wanted_agents()), 0);
    assert!(cx.update(|cx| view.read(cx).about.agents.is_empty() && view.read(cx).about.stuck.is_empty()), "a look that is off lists nothing, as it does when the file is read");
}
