//! The way in to the updates stays whole while the state around it moves: a pass that is out, a look that fails and a later one that mends it, the list of tabs put away and brought back, the Projects chip
//! turned, and an open list that loses its last row. What these read is what the window holds (the rows, the count that the mark stands for, the home that `chrome_buttons::plan` gives it, whether the list is
//! open) and the names that the last frame drew; nothing here presses an `Update`, so no line is run and no agent, account or network is touched. Records are made by hand with the answer functions of
//! `update_check` (`learn`) and the windows are GPUI's test platform with a file of the test's own. What a person SEES of the mark and the list is not read here beyond which names are drawn: no size,
//! colour or word is pinned.

use super::{Newer, Notice};
use crate::chrome_buttons::{self, Facts, Home};
use crate::config::TabsLayout;
use crate::update_check::agents::{self, Look};
use crate::update_check::{self, Answer, Record};
use crate::vendors::VendorId;
use crate::workspace::Workspace;
use crate::workspace::popover_kit::click;
use crate::workspace::strip_scope::Target;
use crate::workspace::strip_scope_tests::{Places, open_knowing, pick, settle, with};
use crate::workspace::update_rows_tests::{boxes, drawn, look, open, record, three};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use std::path::PathBuf;

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";
const NEWEST: &str = "0.1.0-alpha.2";
/// Any moment: the functions that are given one never read the clock.
const NOW: u64 = 1_800_000_000;

fn notice() -> Notice {
    Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), ..Notice::default() }
}

/// A row as the list says it: the name and the two versions.
fn row_says(row: &Newer) -> String {
    format!("{} {} -> {}", row.name, row.installed, row.newest)
}

fn said(notice: &Notice) -> Vec<String> {
    notice.rows.iter().map(row_says).collect()
}

fn silent(installed: &str) -> Look {
    Look::Silent { installed: installed.to_string() }
}

fn told(installed: &str, newest: &str) -> Look {
    Look::Told { installed: installed.to_string(), newest: newest.to_string() }
}

/// While a pass is out its rows stand and the mark counts them: only the card waits for the pass, which then speaks once of all that it found (`Notice::waiting`, `update_release`).
#[test]
fn while_a_pass_is_out_the_rows_stand_and_only_the_card_waits_for_it() {
    let mut notice = notice();
    notice.waiting = true;
    notice.learn(record(NEWEST, three()));
    assert_eq!(notice.rows.len(), 4, "what an earlier start found is there to be counted and opened while the pass goes on");
    assert!(notice.card.is_empty(), "and the card waits for the pass");
    // The pass ends: the card is made from what is known now.
    notice.waiting = false;
    let known = notice.record.clone();
    notice.learn(known);
    assert_eq!(notice.card.len(), 4, "one card for all that the pass found, none of which had its card before");
}

/// A refresh that fails is not an answer: the rows that were pending stay as they were, with their cards counted as had, the day's failures are counted so that the window looks again by itself and stops
/// at the second, and the next answer that is read mends it, naming only what is new. The app's half and the agents' half each have their own record of it.
#[test]
fn a_failed_refresh_leaves_the_pending_rows_and_their_cards_as_they_were_and_the_next_answer_mends_them() {
    let earlier = NOW - 2 * update_check::DAY;
    let mut notice = notice();
    notice.learn(Record { answered: earlier, newest: NEWEST.to_string(), agents_answered: earlier, agents: three(), ..Record::default() });
    let pending = ["Cursio 0.1.0-alpha.1 -> 0.1.0-alpha.2", "Claude Code 2.1.2 -> 2.1.9", "Codex 0.162.0 -> 0.164.0", "Gemini CLI 0.63.1 -> 0.65.0"];
    assert_eq!(said(&notice), pending);
    // Their card was drawn and put away, as the window keeps it.
    notice.card.clear();
    notice.record.shown = NEWEST.to_string();
    notice.record.agents_shown = ["claude 2.1.9", "codex 0.164.0", "gemini 0.65.0"].map(String::from).to_vec();

    // The app's ask fails: counted for the day, and what was found before is still what the window knows.
    let failed = update_check::learn(notice.record.clone(), &Answer::Nothing, NOW, true);
    assert_eq!((failed.newest.as_str(), failed.answered, failed.failed.clone()), (NEWEST, earlier, vec![NOW]));
    assert!(update_check::failed_lately(&failed, NOW) && update_check::due(&failed, NOW + 60), "the window looks again by itself: one failure does not close the day");
    notice.learn(failed.clone());
    assert_eq!(said(&notice), pending, "a failed refresh takes no row away");
    assert!(notice.card.is_empty(), "and brings no card: what had its card has had it");
    // The day's second failure closes the app's asks until tomorrow, and the rows are still there.
    let twice = update_check::learn(failed, &Answer::Nothing, NOW + 600, true);
    assert!(!update_check::due(&twice, NOW + 1200), "two failed asks close the day");
    notice.learn(twice.clone());
    assert_eq!(said(&notice), pending);

    // The next day's answer names a newer Cursio: the failures are forgotten and the app's row says the new version, with its own card once; the agents' rows are as they were.
    let tomorrow = NOW + update_check::DAY;
    let mended = update_check::learn(twice, &Answer::Newest("0.1.0-alpha.3".to_string()), tomorrow, true);
    assert!(mended.failed.is_empty() && !update_check::failed_lately(&mended, tomorrow + 1));
    notice.learn(mended);
    let after = said(&notice);
    assert_eq!(after.len(), 4);
    assert_eq!(after[0], "Cursio 0.1.0-alpha.1 -> 0.1.0-alpha.3");
    assert_eq!(&after[1..], &pending[1..]);
    assert_eq!(notice.card.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Cursio"], "the new version is announced and the three that had their card are not announced again");
    notice.card.clear();
    notice.record.shown = "0.1.0-alpha.3".to_string();

    // The agents' half: a look in which every feed said nothing is a failed one and keeps what the look before found of each agent that was read; a later look that is told mends it.
    let looked = tomorrow + 600;
    let held = agents::learn(notice.record.clone(), &[(VendorId::Claude, silent("2.1.2")), (VendorId::Codex, silent("0.162.0")), (VendorId::Gemini, silent("0.63.1"))], looked);
    assert_eq!((held.agents.len(), held.agents_failed.clone()), (3, vec![looked]), "counted as a failed look, the three agents' rows kept");
    notice.learn(held.clone());
    assert_eq!(said(&notice).len(), 4, "the app's row and the three agents' rows are all still there");
    assert!(notice.card.is_empty(), "a failed look brings no card");
    let healed = agents::learn(held, &[(VendorId::Claude, told("2.1.2", "2.1.10")), (VendorId::Codex, told("0.162.0", "0.164.0")), (VendorId::Gemini, told("0.63.1", "0.65.0"))], looked + 600);
    assert!(healed.agents_failed.is_empty());
    notice.learn(healed);
    assert_eq!(said(&notice)[1], "Claude Code 2.1.2 -> 2.1.10");
    assert_eq!(notice.card.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Claude Code"], "only the agent with a new version is announced");
}

/// Asks the window to learn what a look found, as a pass that ended does.
fn learn(cx: &mut TestAppContext, workspace: &Entity<Workspace>, record: Record) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_learn(record, true, cx)));
}

fn list_is_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).update.list)
}

/// Whether the keyboard is on the list's own handle, which only a drawn list can have a use for.
fn the_list_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).update.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).expect("the window is open")
}

/// An open list that loses its last row to a look is over: it is not left "open" with nothing drawn, where no press and no key can reach it. Left so, it held the card back from every later version
/// and came up open and lit by itself when the next version was found.
#[gpui_kit::test]
fn a_list_that_is_open_when_a_look_takes_its_last_row_is_over_and_the_next_version_comes_by_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = open(cx, 1440.0, "last-row", record("", vec![look("claude", "2.1.2", "2.1.9")]), true);
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-list") && drawn(&all, "update-list-row-claude"), "the person has the list open on its one row: {:?}", all.keys().collect::<Vec<_>>());
    assert!(list_is_up(cx, &workspace));
    // A look finds Claude Code on the newest: the one row is gone.
    learn(cx, &workspace, record("", vec![look("claude", "2.1.9", "2.1.9")]));
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && !drawn(&all, "update-mark"), "nothing is newer: no list and no mark: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!list_is_up(cx, &workspace), "the list is over with its last row");
    assert!(!the_list_has_the_keyboard(cx, handle, &workspace), "and keeps no keyboard that no key can reach");
    // The next version comes by its card, as any new version does, and the list does not open by itself.
    learn(cx, &workspace, record("", vec![look("claude", "2.1.9", "2.1.10")]));
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card") && drawn(&all, "update-mark"), "the card of the new version and the mark that counts it: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-list") && !list_is_up(cx, &workspace), "the list stays shut until the mark is pressed");
}

/// The control of the one above: a look that leaves some rows leaves the list open on them, and only the rows that are gone go from it.
#[gpui_kit::test]
fn a_list_that_is_open_when_a_look_takes_some_rows_stays_open_on_the_rest(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = open(cx, 1440.0, "some-left", record(NEWEST, three()), true);
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    for key in ["app", "claude", "codex", "gemini"] {
        assert!(drawn(&all, &format!("update-list-row-{key}")), "{key} is in the list: {:?}", all.keys().collect::<Vec<_>>());
    }
    learn(cx, &workspace, record(NEWEST, vec![look("claude", "2.1.9", "2.1.9"), look("codex", "0.162.0", "0.164.0"), look("gemini", "0.65.0", "0.65.0")]));
    let all = boxes(cx, handle);
    assert!(list_is_up(cx, &workspace) && drawn(&all, "update-list"), "two things are still newer: the list stays open on them");
    assert!(drawn(&all, "update-list-row-app") && drawn(&all, "update-list-row-codex"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-list-row-claude") && !drawn(&all, "update-list-row-gemini"), "and the two that are on the newest are not in it");
}

/// What the window holds of the way in at one moment: the rows, the home that the plan gives the mark, whether the list is open, and what the last frame drew of the mark.
#[derive(Debug, PartialEq)]
struct Entry {
    rows: Vec<String>,
    home: Option<Home>,
    list: bool,
    /// The mark of the foot or the bar, or the dot on the first head's door where the window is one row.
    drawn: bool,
}

fn entry(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, width: f32) -> Entry {
    let seen = boxes(cx, handle);
    let (rows, home, list) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let waits = ws.board_alerts(&ws.agents(cx), cx).total() > 0;
        let plan = chrome_buttons::plan(Facts { column: ws.door_column(width), hidden: &ws.config.bar_buttons(), update: ws.update_mark_count() > 0, waits });
        (ws.update_rows().iter().map(row_says).collect::<Vec<_>>(), plan.update, ws.update.list)
    });
    Entry { rows, home, list, drawn: seen.contains_key("update-mark") || seen.contains_key("update-mark-dot") }
}

/// The four things that `three` and the app's own newest make newer, as the window says them.
const FOUR: [&str; 4] = ["Cursio 0.1.0-alpha.1 -> 0.1.0-alpha.2", "Claude Code 2.1.2 -> 2.1.9", "Codex 0.162.0 -> 0.164.0", "Gemini CLI 0.63.1 -> 0.65.0"];
const FOUR_KEYS: [&str; 4] = ["app", "claude", "codex", "gemini"];

/// The way in as it stands with the four things newer: the mark at `home`, the list of updates open or not, and the mark drawn.
fn four_at(home: Home, list: bool) -> Entry {
    Entry { rows: FOUR.map(String::from).to_vec(), home: Some(home), list, drawn: true }
}

/// The window of the scene holds what a pass that found the four left it with, and has shown their cards already (so that no card stands over what is read). The file of the record is the test's own.
fn four_are_newer(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, file: PathBuf) {
    with(cx, handle, workspace, move |ws, _, cx| {
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = file;
        let mut found = record(NEWEST, three());
        found.shown = found.newest.clone();
        found.agents_shown = found.agents.iter().map(|one| format!("{} {}", one.key, one.newest)).collect();
        ws.update.learn(found);
        cx.notify();
    });
    settle(cx);
}

fn list_rows_are_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &[&str]) {
    let all = boxes(cx, handle);
    for key in keys {
        assert!(drawn(&all, &format!("update-list-row-{key}")), "{key} is in the list: {:?}", all.keys().collect::<Vec<_>>());
    }
}

/// Four things are newer. The way in to them is there, with the same four, at every step of putting the list of tabs away and bringing it back, of turning the Projects chip, and of both with the list
/// of updates open: in the foot while the list of tabs is in the layout and elsewhere (the bar, or the first head's door) while it is not. Nothing is pressed that would run an update.
#[gpui_kit::test]
fn four_pending_updates_stay_reachable_and_the_same_through_putting_the_list_away_changing_projects_and_back(cx: &mut TestAppContext) {
    const WIDTH: f32 = 1000.0;
    let places = Places::new("update-entry");
    let (_guard, handle, workspace) = open_knowing(cx, WIDTH, TabsLayout::Vertical, &places, &[places.alpha.clone(), places.beta.clone()]);
    four_are_newer(cx, handle, &workspace, places.base.join("update.json"));

    // The list of tabs is in the layout: the mark is in its foot.
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false));
    // The mark opens the list of updates, and the list shows the four.
    click(cx, handle, "", "update-mark");
    list_rows_are_drawn(cx, handle, &FOUR_KEYS);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, true));
    // The list of tabs is put away with the list of updates open: the four are still counted, the way in is in another place, and the list of updates has not moved or shut.
    with(cx, handle, &workspace, |ws, _, cx| ws.put_the_list_away(cx));
    settle(cx);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Bar, true));
    assert!(drawn(&boxes(cx, handle), "update-list"));
    // And brought back: the foot has the mark again.
    assert!(with(cx, handle, &workspace, |ws, _, cx| ws.bring_back_the_list(cx)));
    settle(cx);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, true));
    assert!(drawn(&boxes(cx, handle), "update-list"));

    // The list of updates is shut, and the Projects chip is turned to one project, to another and to all of them.
    with(cx, handle, &workspace, |ws, window, cx| ws.close_update_list(window, cx));
    settle(cx);
    for target in [Target::Project(places.alpha.clone()), Target::Project(places.beta.clone()), Target::All] {
        let what = format!("{target:?}");
        pick(cx, handle, &workspace, target);
        assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false), "{what}");
    }
    // Both at once: the list of tabs put away, a project picked, the list of tabs brought back.
    with(cx, handle, &workspace, |ws, _, cx| ws.put_the_list_away(cx));
    settle(cx);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Bar, false));
    pick(cx, handle, &workspace, Target::Project(places.beta.clone()));
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Bar, false));
    assert!(with(cx, handle, &workspace, |ws, _, cx| ws.bring_back_the_list(cx)));
    settle(cx);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false));
}

fn record_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Record {
    cx.update(|cx| workspace.read(cx).update.record.clone())
}

/// A refresh that fails, put through the way a pass hands what it found to the window, while the list of tabs is in the layout and four things are newer: an ask for Cursio's own newest that got no answer, and a
/// look at the agents in which every feed said nothing. The mark stays in the foot with the same four, no card comes for what had its card, and the list of updates still opens on all four; the look that is told
/// afterwards changes only the one agent whose newest moved, and that one has its card. Nothing is pressed that would run an update.
#[gpui_kit::test]
fn a_failed_refresh_leaves_the_mark_in_the_foot_with_its_four_and_the_next_answer_mends_it(cx: &mut TestAppContext) {
    const WIDTH: f32 = 1000.0;
    let places = Places::new("update-refresh");
    let (_guard, handle, workspace) = open_knowing(cx, WIDTH, TabsLayout::Vertical, &places, &[places.alpha.clone(), places.beta.clone()]);
    four_are_newer(cx, handle, &workspace, places.base.join("update.json"));
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false));
    let now = update_check::now();

    // The ask for Cursio's own newest got no answer.
    let failed = update_check::learn(record_of(cx, &workspace), &Answer::Nothing, now, true);
    assert_eq!(failed.failed, [now], "the failure is counted, and what was found before it is kept");
    learn(cx, &workspace, failed);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false), "an ask that failed takes nothing away");
    // The look at the agents: every feed that was asked said nothing.
    let said_nothing = [(VendorId::Claude, silent("2.1.2")), (VendorId::Codex, silent("0.162.0")), (VendorId::Gemini, silent("0.63.1"))];
    let failed = agents::learn(record_of(cx, &workspace), &said_nothing, now + 1);
    assert_eq!(failed.agents_failed, [now + 1], "a look in which none told is counted as failed");
    learn(cx, &workspace, failed);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false), "a look that failed takes nothing away");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card") && cx.update(|cx| workspace.read(cx).update.card.is_empty()), "and brings no card for what had its card: {:?}", all.keys().collect::<Vec<_>>());
    // The list of updates still opens on the four, and shuts without any of them having been pressed.
    click(cx, handle, "", "update-mark");
    list_rows_are_drawn(cx, handle, &FOUR_KEYS);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, true));
    with(cx, handle, &workspace, |ws, window, cx| ws.close_update_list(window, cx));
    settle(cx);
    assert_eq!(entry(cx, handle, &workspace, WIDTH), four_at(Home::Foot, false));

    // The next look is told: the failures are forgotten, and one agent's newest moved.
    let told_again = [(VendorId::Claude, told("2.1.2", "2.1.10")), (VendorId::Codex, told("0.162.0", "0.164.0")), (VendorId::Gemini, told("0.63.1", "0.65.0"))];
    let mended = agents::learn(record_of(cx, &workspace), &told_again, now + 2);
    assert!(mended.agents_failed.is_empty());
    learn(cx, &workspace, mended);
    let mut moved = FOUR.map(String::from).to_vec();
    moved[1] = "Claude Code 2.1.2 -> 2.1.10".to_string();
    assert_eq!(entry(cx, handle, &workspace, WIDTH), Entry { rows: moved, home: Some(Home::Foot), list: false, drawn: true });
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card"), "the new version of the one agent has its card: {:?}", all.keys().collect::<Vec<_>>());
    let names = cx.update(|cx| workspace.read(cx).update.card.iter().map(|row| row.name.clone()).collect::<Vec<_>>());
    assert_eq!(names, ["Claude Code"], "and only that one");
}

#[gpui_kit::test]
fn a_refresh_between_render_and_press_cannot_redirect_an_offer(cx: &mut TestAppContext) {
    let mut offers = three();
    let (_guard, handle, workspace, _) = open(cx, 1200.0, "press-refresh", record("", offers.clone()), true);
    click(cx, handle, "", "update-mark");
    let expected = cx.update(|cx| workspace.read(cx).update_rows().last().unwrap().clone());
    let target = |cx: &mut TestAppContext| cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.update_target(&expected, super::Tail::Button, None)
    });
    let old = target(cx).unwrap();
    let key = expected.action.agent().unwrap();
    offers.retain(|look| look.key == key);
    learn(cx, &workspace, record("", offers.clone()));
    assert_ne!(target(cx).unwrap(), old);
    let [offer] = offers.as_mut_slice() else { unreachable!() };
    offer.newest = "8.3.5".into();
    learn(cx, &workspace, record("", offers));
    assert_eq!(target(cx), None);
}
