//! What the Updates page keeps where it was while a thing on it goes from one state to the next. A press of `Check now` is a look that is out and then an answer, and the row of an agent goes from
//! `Update available` to `Updating` and to `Up to date` or a failure: words, buttons and lines come and go in each of those, and none of them may carry off what the person just pressed, or the
//! rows that stand under it. What is read is where each control was drawn, by its name; no size, colour, word or gap is pinned. The windows are GPUI's test platform: nothing is read from the
//! data folder and nothing is asked of a network.

use super::*;
use crate::update_check::agents::AgentLook;
use crate::update_check::follow::{self, Said};
use crate::update_check::{Record, now};

/// How far a control may be from where it was and still be where it was: the layout rounds to half a point and the probe to a whole one.
const NEAR: f32 = 1.5;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= NEAR
}

/// Whether two boxes are the same box: the same left and top edge, the same width and height.
fn same_box(a: Spot, b: Spot) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h)
}

fn said(spot: Spot) -> String {
    format!("[{:.0}, {:.0}, {:.0}, {:.0}]", spot.x, spot.y, spot.w, spot.h)
}

/// What the page knows of the look: when its last answer came (seconds since 1970, 0 for never), the sentence the last press came to, and whether a press is out.
fn knows(cx: &mut TestAppContext, view: &Entity<SettingsView>, answered: u64, checked: Option<&str>, checking: bool) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.answered = answered;
            view.about.checked = checked.map(str::to_string);
            view.about.checking = checking;
            cx.notify();
        })
    });
}

fn minutes_ago(minutes: u64) -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0) - minutes * 60
}

#[gpui_kit::test]
fn check_now_is_in_the_same_box_before_the_press_while_the_look_is_out_and_after_each_answer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // The ways a look can be: none was made, it is out, and it answered with nothing to add, with a line of its own, and with no network.
    let states: [(&str, u64, Option<&str>, bool); 5] = [
        ("no look yet", 0, None, false),
        ("the look is out", 0, None, true),
        ("answered with nothing to add", minutes_ago(5), None, false),
        ("answered with a line of its own", minutes_ago(5), Some(now::WORKING), false),
        ("answered with no network", minutes_ago(5), Some(now::NO_NETWORK), false),
    ];
    let mut seen: Vec<(&str, Spot)> = Vec::new();
    for (name, answered, checked, checking) in states {
        knows(cx, &view, answered, checked, checking);
        seen.push((name, drawn(cx, handle).at("general-check-now")));
    }
    let (_, rest) = seen[0];
    let moved: Vec<String> = seen.iter().skip(1).filter(|(_, spot)| !same_box(*spot, rest)).map(|(name, spot)| format!("{name}: {} (it was {})", said(*spot), said(rest))).collect();
    assert!(moved.is_empty(), "the button of `Check now` stays in its box through every state of the look; it moved in:\n{}", moved.join("\n"));
}

/// The record of the look with Claude Code on `installed` while `newest` is out.
fn record(installed: &str, newest: &str) -> Record {
    Record { agents: vec![AgentLook { key: "claude".into(), installed: installed.into(), newest: newest.into() }], ..Record::default() }
}

/// The window tells the page what it knows of the updates of agents: the words that it follows, and the versions behind them.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, said: Vec<Said>, record: &Record) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.agent_updates(said, cx);
            view.agent_versions(record, cx);
        })
    });
}

fn claude_says(words: &str, button: bool, terminal: bool) -> Vec<Said> {
    vec![Said { key: "claude", words: words.to_string(), button, terminal }]
}

/// Where the word of every row of the page stands, by the name of its row.
fn words_of(all: &Drawn) -> BTreeMap<String, Spot> {
    all.0.iter().filter(|(name, _)| name.starts_with("updates-state-")).map(|(name, spot)| (name.clone(), *spot)).collect()
}

/// Where the line of the fold that stands under the rows of the page is: it is under every row of a thing, so it is where the rows over it have left it.
fn under_the_list(all: &Drawn) -> Option<f32> {
    all.0.get("settings-advanced-updates-more").map(|spot| spot.y)
}

/// What the page drew of its own rows and the line under them, by name, for the one who reads a failure.
fn rows_drawn(all: &Drawn) -> String {
    let own = |name: &str| name.starts_with("updates-") || name.starts_with("settings-advanced") || name == "general-check-now";
    all.0.iter().filter(|(name, _)| own(name)).map(|(name, spot)| format!("{name} {}", said(*spot))).collect::<Vec<_>>().join(", ")
}

#[gpui_kit::test]
fn the_rows_over_the_row_of_an_agent_and_the_rows_under_it_keep_their_places_while_its_press_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let behind = record("2.1.2", "2.1.9");
    let took = record("2.1.9", "2.1.9");
    // The look found nothing yet, then the agent is behind and the row offers its press, and the press goes and ends: the states of the row from the offer to the end that went well.
    let states: Vec<(&str, Vec<Said>, Record)> = vec![
        ("the look has found no agent", Vec::new(), Record::default()),
        ("an update is offered", Vec::new(), behind.clone()),
        ("the update goes", claude_says(follow::UPDATING, false, false), behind.clone()),
        ("the update waits", claude_says(follow::WAITS, false, false), behind.clone()),
        ("the update took", claude_says("Updated to 2.1.9", false, false), took.clone()),
    ];
    let mut seen: Vec<(&str, BTreeMap<String, Spot>, Option<f32>, String)> = Vec::new();
    for (name, follows, record) in &states {
        told(cx, &view, follows.clone(), record);
        let all = drawn(cx, handle);
        seen.push((name, words_of(&all), under_the_list(&all), rows_drawn(&all)));
    }
    let mut moved = Vec::new();
    // The rows over the one that changes are where they were in every state, whether the agents are found yet or not.
    let (_, first, _, _) = &seen[0];
    for (name, words, _, _) in seen.iter().skip(1) {
        for (row, spot) in words.iter().filter(|(row, _)| row.as_str() != "updates-state-claude") {
            if let Some(was) = first.get(row) {
                if !near(spot.y, was.y) {
                    moved.push(format!("{name}: the word of {row} is at {:.0} (it was at {:.0})", spot.y, was.y));
                }
            }
        }
    }
    // What stands under the list moves once, when the row of the agent comes, and not again while the press goes and ends: it is where it was from the moment the row was offered.
    let (_, _, offered, offered_boxes) = &seen[1];
    for (name, _, under, boxes) in seen.iter().skip(2) {
        match (under, offered) {
            (Some(now), Some(was)) if !near(*now, *was) => moved.push(format!("{name}: what is under the rows is at {now:.0} (it was at {was:.0} while the update was offered); drawn: {boxes}; offered: {offered_boxes}")),
            (None, _) | (_, None) => moved.push(format!("{name}: the line under the list of things is not drawn; drawn: {boxes}")),
            _ => {}
        }
    }
    assert!(moved.is_empty(), "the rows of the page stay where they were while a row changes its state; these moved:\n{}", moved.join("\n"));
}

#[gpui_kit::test]
fn the_button_of_an_agents_update_does_not_leave_its_place_while_the_press_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let behind = record("2.1.2", "2.1.9");
    told(cx, &view, Vec::new(), &behind);
    let offered = drawn(cx, handle);
    let button = offered.at("updates-update-claude");
    let word = offered.at("updates-state-claude");
    // The press goes: the button that was pressed stays in its box, and the word that says what goes on stays where it was, so that the hand that pressed is on what it pressed.
    told(cx, &view, claude_says(follow::UPDATING, false, false), &behind);
    let going = drawn(cx, handle);
    let mut broken = Vec::new();
    match going.0.get("updates-going-claude") {
        Some(still) if !same_box(*still, button) => broken.push(format!("the button is drawn at {} and was at {}", said(*still), said(button))),
        None => broken.push("the button that was pressed is not drawn while the press goes".to_string()),
        _ => {}
    }
    let word_going = going.at("updates-state-claude");
    if !near(word_going.right(), word.right()) {
        broken.push(format!("the word that says what goes on ends at {:.0}, where the word of the offer ended at {:.0}", word_going.right(), word.right()));
    }
    // It cannot be pressed again while it goes: the name of a press that does something is not on it.
    if going.has("updates-update-claude") {
        broken.push("the press is offered again while it goes".to_string());
    }
    assert!(broken.is_empty(), "what the person pressed does not move while the press goes:\n{}", broken.join("\n"));
}

#[gpui_kit::test]
fn update_all_stays_in_its_box_while_the_agents_it_runs_go_one_after_the_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let mut behind = record("2.1.2", "2.1.9");
    behind.agents.push(AgentLook { key: "codex".into(), installed: "0.30.0".into(), newest: "0.31.0".into() });
    told(cx, &view, Vec::new(), &behind);
    let offered = drawn(cx, handle);
    let (all, when, check) = (offered.at("update-all"), offered.at("updates-checked"), offered.at("general-check-now"));
    // The run begins: Claude Code is at work and Codex waits for its turn.
    let run = vec![
        Said { key: "claude", words: follow::UPDATING.to_string(), button: false, terminal: false },
        Said { key: "codex", words: follow::WAITS.to_string(), button: false, terminal: false },
    ];
    told(cx, &view, run, &behind);
    let going = drawn(cx, handle);
    let mut broken = Vec::new();
    // The button that was pressed stays in its box, and the words and the button that stand beside it stay where they were.
    for (name, was) in [("updates-going-all", all), ("updates-checked", when), ("general-check-now", check)] {
        match going.0.get(name) {
            Some(now) if !same_box(*now, was) => broken.push(format!("{name} is drawn at {} and was at {}", said(*now), said(was))),
            None => broken.push(format!("{name} is not drawn while the run goes")),
            _ => {}
        }
    }
    if going.has("update-all") {
        broken.push("`Update all` is offered again while the run goes".to_string());
    }
    assert!(broken.is_empty(), "what the person pressed does not move while the run goes:\n{}", broken.join("\n"));
}
