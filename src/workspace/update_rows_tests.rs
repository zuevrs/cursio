//! The rows that agents add to the notice (`update_notice.rs`, build34): which agents have a row and in which order, what the card says for
//! one thing and for several, what the mark says, and how the list draws a row with a button and one without. The windows are GPUI's test
//! platform; the notice is given a record by hand (`learn`) with a file of the test's own, so nothing here starts a program, presses an
//! `Update` (that opens a tab with a real shell: the script `update_agents_gui.sh` does it on a Mac mini) or touches the person's data folder.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::update_notice::{self, Action, Newer, Notice};
use super::*;
use crate::update_check::agents::AgentLook;
use crate::update_check::{self, Record};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::steps::{settle_clock as settle};

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";
const NEWEST: &str = "0.1.0-alpha.2";

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf);

pub(super) fn look(key: &str, installed: &str, newest: &str) -> AgentLook {
    AgentLook { key: key.to_string(), installed: installed.to_string(), newest: newest.to_string() }
}

/// What a pass found: Cursio's own newest (or none: `app` empty), and the looks at the agents.
pub(super) fn record(app: &str, looks: Vec<AgentLook>) -> Record {
    let now = update_check::now();
    Record { answered: if app.is_empty() { 0 } else { now }, newest: app.to_string(), agents_answered: now, agents: looks, ..Record::default() }
}

fn notice(repo: Option<&str>) -> Notice {
    Notice { installed: INSTALLED.to_string(), repo: repo.map(str::to_string), ..Notice::default() }
}

/// The three agents of the pictures of the research (Claude Code, Codex, Gemini CLI), in the order of the Agents page.
pub(super) fn three() -> Vec<AgentLook> {
    vec![look("claude", "2.1.2", "2.1.9"), look("codex", "0.162.0", "0.164.0"), look("gemini", "0.63.1", "0.65.0")]
}

fn names(notice: &Notice) -> Vec<String> {
    notice.rows.iter().map(|row| format!("{} {} -> {}", row.name, row.installed, row.newest)).collect()
}

#[test]
fn a_newer_agent_has_a_row_after_the_apps_in_the_order_of_the_agents_page_and_only_when_both_versions_are_known_and_say_newer() {
    let mut notice = notice(Some(REPO));
    // Given out of order on purpose: the order is the Agents page's, on which Cursor Agent stands after Gemini CLI (build285 gave it a feed: its newest is a
    // build named by its day, and eight days behind is a row); an agent that is not a card, one that is as new as its feed, one that is newer than its feed,
    // and an unread version have none.
    notice.learn(record(
        NEWEST,
        vec![
            look("gemini", "0.63.1", "0.65.0"),
            look("nonesuch", "1.0.0", "2.0.0"),
            look("codex", "0.162.0", "0.164.0"),
            look("cursor", "2026.11.05-86047df", "2026.11.13-eacade1"),
            look("pi", "1.0.0", "1.0.0"),
            look("omp", "3.0.0", "2.0.0"),
            look("opencode", "unreadable", "1.2.3"),
            look("claude", "2.1.2", "2.1.9"),
        ],
    ));
    assert_eq!(
        names(&notice),
        [
            "Cursio 0.1.0-alpha.1 -> 0.1.0-alpha.2",
            "Claude Code 2.1.2 -> 2.1.9",
            "Codex 0.162.0 -> 0.164.0",
            "Gemini CLI 0.63.1 -> 0.65.0",
            "Cursor Agent 2026.11.05-86047df -> 2026.11.13-eacade1"
        ]
    );
    let actions: Vec<Action> = notice.rows.iter().map(|row| row.action.clone()).collect();
    assert_eq!(
        actions,
        [
            Action::OpenPage("https://github.com/cursio-dev/cursio/releases/latest".to_string()),
            Action::RunLine { key: "claude", line: "claude update" },
            Action::RunLine { key: "codex", line: "codex update" },
            // Mended to the new fact: Gemini CLI's help names no command that updates it, so its button runs the card's own npm way of getting it (it was told, with no button, before).
            Action::RunLine { key: "gemini", line: "npm install -g @google/gemini-cli" },
            Action::RunLine { key: "cursor", line: "cursor-agent update" },
        ]
    );
    // The app's row is its own: when Cursio is not newer the agents' rows are there without it.
    notice.learn(record("", three()));
    assert_eq!(names(&notice), ["Claude Code 2.1.2 -> 2.1.9", "Codex 0.162.0 -> 0.164.0", "Gemini CLI 0.63.1 -> 0.65.0"]);
    // Gemini CLI stands before Pi and omp on the Agents page, and so it does here (the cards have omp and Pi first).
    notice.learn(record("", vec![look("omp", "3.0.0", "3.1.0"), look("pi", "1.0.0", "1.1.0"), look("gemini", "0.63.1", "0.65.0")]));
    assert_eq!(names(&notice), ["Gemini CLI 0.63.1 -> 0.65.0", "pi 1.0.0 -> 1.1.0", "omp 3.0.0 -> 3.1.0"]);
    // A window with no repository has no row of the app's, whatever the record says of it (that half is the repository's), and has the agents' rows,
    // whose half needs none. This line said that such a window "has no row" at all, which was the gate of both halves behind the repository; mended to the
    // new fact, that only the app's half is behind it.
    let mut none = self::notice(None);
    none.learn(record(NEWEST, three()));
    assert_eq!(names(&none), ["Claude Code 2.1.2 -> 2.1.9", "Codex 0.162.0 -> 0.164.0", "Gemini CLI 0.63.1 -> 0.65.0"]);
    assert_eq!(none.card, none.rows, "and the card is for them, once");
}

#[test]
fn the_card_and_the_marks_tooltip_say_one_thing_in_its_own_words_and_several_by_their_number() {
    let mut notice = notice(Some(REPO));
    notice.learn(record("", vec![look("claude", "2.1.2", "2.1.9")]));
    assert_eq!(update_notice::headline(&notice.rows), "Claude Code 2.1.9 is out");
    let detail = update_notice::detail(&notice.rows);
    assert!(detail.starts_with("You have 2.1.2.") && detail.contains("`claude update`"), "the card says what runs and the very line that Update runs: {detail}");
    // A newer agent whose card has only the npm way of getting it says that very line, which its Update runs.
    notice.learn(record("", vec![look("gemini", "0.63.1", "0.65.0")]));
    assert_eq!(update_notice::headline(&notice.rows), "Gemini CLI 0.65.0 is out");
    let detail = update_notice::detail(&notice.rows);
    assert!(detail.starts_with("You have 0.63.1.") && detail.contains("`npm install -g @google/gemini-cli`"), "the card says what runs and the very line that Update runs: {detail}");
    // Several, Cursio first and then the agents in the order of the Agents page.
    notice.learn(record(NEWEST, vec![look("claude", "2.1.2", "2.1.9")]));
    assert_eq!(update_notice::headline(&notice.rows), "2 updates are out");
    assert_eq!(update_notice::detail(&notice.rows), "Cursio 0.1.0-alpha.2, Claude Code 2.1.9");
    notice.learn(record("", three()));
    assert_eq!(update_notice::headline(&notice.rows), "3 updates are out");
    assert_eq!(update_notice::detail(&notice.rows), "Claude Code 2.1.9, Codex 0.164.0, Gemini CLI 0.65.0");
    // As the card draws them, a line breaks after a comma and never between a name and its version; one thing is drawn as it is said.
    assert_eq!(update_notice::detail_drawn(&notice.rows), "Claude\u{a0}Code\u{a0}2.1.9, Codex\u{a0}0.164.0, Gemini\u{a0}CLI\u{a0}0.65.0");
    notice.learn(record("", vec![look("claude", "2.1.2", "2.1.9")]));
    assert_eq!(update_notice::detail_drawn(&notice.rows), update_notice::detail(&notice.rows));
    notice.learn(record("", three()));
    // The old row of the app says what it said.
    let app = Newer {
        name: "Cursio".to_string(),
        installed: INSTALLED.to_string(),
        newest: NEWEST.to_string(),
        action: Action::OpenPage(update_check::latest_url(REPO)),
    };
    assert_eq!((app.headline().as_str(), app.detail().as_str()), ("Cursio 0.1.0-alpha.2 is out", "You have 0.1.0-alpha.1. Update opens the download page."));
    // The mark's word.
    assert_eq!((update_notice::mark_word(1).as_str(), update_notice::mark_word(3).as_str()), ("Update", "3 updates"));
}

#[test]
fn each_thing_has_its_card_once_for_a_version_and_a_new_agent_has_its_own() {
    let mut notice = notice(Some(REPO));
    let mut now = record(NEWEST, vec![look("claude", "2.1.2", "2.1.9")]);
    notice.learn(now.clone());
    assert_eq!(notice.card.len(), 2, "the app's and the agent's, both not shown yet: one card for both");
    // The card was drawn: what it spoke of is kept in the record, the agent's as `KEY VERSION`.
    let card = std::mem::take(&mut notice.card);
    notice.mark_shown(&card);
    assert_eq!((notice.record.shown.as_str(), notice.record.agents_shown.clone()), (NEWEST, vec!["claude 2.1.9".to_string()]));
    // The same answer again brings no card; a restart that reads the file does not either; the mark has its rows all the time.
    notice.learn(now.clone());
    assert!(notice.card.is_empty() && notice.rows.len() == 2);
    let mut restarted = self::notice(Some(REPO));
    restarted.learn(notice.record.clone());
    assert!(restarted.card.is_empty() && restarted.rows.len() == 2, "{:?}", restarted.record);
    // A newer Codex has its own card, and the card speaks of it alone (the others had theirs), while the mark counts all three.
    now = record(NEWEST, vec![look("claude", "2.1.2", "2.1.9"), look("codex", "0.162.0", "0.164.0")]);
    notice.learn(now.clone());
    assert_eq!(notice.card.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Codex"]);
    assert_eq!(notice.rows.len(), 3);
    // That card was drawn and is still up (not put away): a newer Claude Code has its card beside it, and the card says both.
    let up = notice.card.clone();
    notice.mark_shown(&up);
    now = record(NEWEST, vec![look("claude", "2.1.2", "2.1.10"), look("codex", "0.162.0", "0.164.0")]);
    notice.learn(now);
    assert_eq!(notice.card.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Claude Code", "Codex"], "the new Claude Code, and the Codex card still up");
    // A newer version of the same agent is a new thing and has a card again; the entry of the agent is replaced, not added to.
    let card = std::mem::take(&mut notice.card);
    notice.mark_shown(&card);
    assert_eq!(notice.record.agents_shown.iter().filter(|seen| seen.starts_with("claude ")).count(), 1);
    assert!(notice.record.agents_shown.contains(&"claude 2.1.10".to_string()));
}

#[test]
fn what_this_window_showed_is_its_own_and_an_answer_keeps_it() {
    let mut notice = notice(Some(REPO));
    notice.learn(record("", vec![look("claude", "2.1.2", "2.1.9")]));
    let card = std::mem::take(&mut notice.card);
    notice.mark_shown(&card);
    // The record of a look that was made while the person looked at the card has not heard of it.
    notice.learn(record("", vec![look("claude", "2.1.2", "2.1.9")]));
    assert!(notice.card.is_empty(), "{:?}", notice.record);
    assert_eq!(notice.record.agents_shown, ["claude 2.1.9"]);
}

#[test]
fn the_list_says_when_it_was_looked_by_the_last_look_of_either_part() {
    let mut notice = notice(Some(REPO));
    let mut said = record("", vec![look("claude", "2.1.2", "2.1.9")]);
    said.agents_answered = 700;
    notice.learn(said.clone());
    assert_eq!(notice.looked, Some(700), "a window whose repository is not open has only the agents' look");
    said.answered = 900;
    said.newest = NEWEST.to_string();
    notice.learn(said.clone());
    assert_eq!(notice.looked, Some(900));
    said.answered = 0;
    said.agents_answered = 0;
    notice.learn(said);
    assert_eq!(notice.looked, None);
}

/// A window `width` points wide with the rows of `record` given by hand; `quiet` says that every card of it was drawn before.
pub(super) fn open(cx: &mut TestAppContext, width: f32, name: &str, record: Record, quiet: bool) -> Scene {
    let guard = crate::probe::lock_window();
    let dir = std::env::temp_dir().join(format!("cursio-update-rows-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("update.json");
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let at = path.clone();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "agent", window, cx);
                ws.update.installed = INSTALLED.to_string();
                ws.update.repo = Some(REPO.to_string());
                ws.update.path = at;
                let mut record = record;
                if quiet {
                    record.shown = record.newest.clone();
                    record.agents_shown = record.agents.iter().map(|look| format!("{} {}", look.key, look.newest)).collect();
                }
                ws.update.learn(record);
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view, path);
    settle(cx);
    scene
}

pub(super) fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

pub(super) fn drawn(all: &BTreeMap<String, [f32; 4]>, name: &str) -> bool {
    all.contains_key(name)
}

fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

#[gpui_kit::test]
fn the_card_for_several_has_later_and_review_and_review_opens_the_list_and_puts_the_card_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = open(cx, 1440.0, "several", record(NEWEST, vec![look("claude", "2.1.2", "2.1.9")]), false);
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card") && drawn(&all, "update-card-later") && drawn(&all, "update-card-review"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-card-update"), "several things have no one button; Review is how they are looked at");
    assert!(inside(all["update-card-review"], all["update-card"]) && inside(all["update-card-later"], all["update-card"]), "{all:?}");
    assert!(all["update-card-later"][0] < all["update-card-review"][0], "Later, then Review");
    click(cx, handle, "", "update-card-review");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-list") && !drawn(&all, "update-card"), "the list is the answer to the card: {:?}", all.keys().collect::<Vec<_>>());
    assert!(drawn(&all, "update-list-row-app") && drawn(&all, "update-list-row-claude"));
    // The card is over for both of its things: kept as shown, so it does not come back.
    let (shown, agents_shown) = cx.update(|cx| {
        let record = workspace.read(cx).update.record.clone();
        (record.shown, record.agents_shown)
    });
    assert_eq!((shown.as_str(), agents_shown), (NEWEST, vec!["claude 2.1.9".to_string()]));
}

#[gpui_kit::test]
fn the_card_for_one_agent_has_its_own_button(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1440.0, "one-agent", record("", vec![look("claude", "2.1.2", "2.1.9")]), false);
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card-later") && drawn(&all, "update-card-update") && !drawn(&all, "update-card-review"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_card_for_an_agent_whose_line_is_its_npm_way_has_its_update_as_any_other_does(cx: &mut TestAppContext) {
    // Mended to the new fact: the card of Gemini CLI had only `Later` because its card had no line; it has the npm way of getting it now, and the button that runs it.
    let (_guard, handle, _, _) = open(cx, 1440.0, "gemini", record("", vec![look("gemini", "0.63.1", "0.65.0")]), false);
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card") && drawn(&all, "update-card-later") && drawn(&all, "update-card-update"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-card-review"), "one thing has no list to review: {:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_list_has_a_row_for_each_agent_and_a_button_in_each_row_that_has_a_line(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 1440.0, "list", record(NEWEST, three()), true);
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    let list = all["update-list"];
    let keys = ["app", "claude", "codex", "gemini"];
    for key in keys {
        let row = all[&format!("update-list-row-{key}")];
        assert!(inside(row, list), "{key}: {row:?} in {list:?}");
    }
    // In the order of the list, one under another.
    let tops: Vec<f32> = keys.iter().map(|key| all[&format!("update-list-row-{key}")][1]).collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    for key in ["app", "claude", "codex"] {
        let (row, press) = (all[&format!("update-list-row-{key}")], all[&format!("update-list-update-{key}")]);
        assert!(inside(press, row) && press[0] > row[0] + row[2] / 2.0, "{key}: the button is at the right end of its row: {press:?} {row:?}");
    }
    assert!(drawn(&all, "update-list-update-gemini"), "Gemini CLI has the npm way of getting it for its line: its row has the button that runs it");
    // An agent's row has the mark of its logo and so is taller than text alone; the app's row is the one that build33 drew.
    assert!(all["update-list-row-claude"][3] >= 28.0, "{:?}", all["update-list-row-claude"]);
    // The mark of the bar says how many.
    assert!(drawn(&all, "update-mark"));
}

#[gpui_kit::test]
fn at_360_points_the_card_and_the_list_with_several_rows_are_inside_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _, _) = open(cx, 384.0, "narrow", record(NEWEST, three()), false);
    let all = boxes(cx, handle);
    let window = [0.0, 0.0, 384.0, 700.0];
    assert!(inside(all["update-card"], window), "{:?}", all["update-card"]);
    assert!(inside(all["update-card-review"], all["update-card"]) && inside(all["update-card-later"], all["update-card"]), "{all:?}");
    click(cx, handle, "", "update-card-review");
    let all = boxes(cx, handle);
    assert!(inside(all["update-list"], window), "{:?}", all["update-list"]);
    for key in ["app", "claude", "codex", "gemini"] {
        assert!(inside(all[&format!("update-list-row-{key}")], all["update-list"]), "{key}");
    }
    for key in ["app", "claude", "codex"] {
        let (row, press) = (all[&format!("update-list-row-{key}")], all[&format!("update-list-update-{key}")]);
        assert!(inside(press, row), "{key}: the button stays in its row at 360 points: {press:?} {row:?}");
    }
}
