//! The row of an automation wears the mark of the agent that it starts and a small chart of how its last runs went (b3714): the mark only where the agent's word names a
//! card, the dots the newest six runs with the oldest at the left, and a window too narrow for the words of the time keeps the word for the last run alone.

use super::welcome_settings::narrow;
use super::*;
use crate::runs::{Run, Status};

fn ran(id: u64, schedule: &str, status: Status) -> Run {
    Run { id, schedule: schedule.to_string(), started: 1, finished: Some(2), status, why: "manual".into(), seats: Vec::new(), note: None, read: false }
}

/// One rule that starts an agent, and one that runs a command.
fn two_rules() -> Config {
    Config::parse(concat!(
        "[[schedule]]\nname = \"ask\"\nwhen = \"every 1h\"\nagent = \"claude\"\nprompt = \"Look at it.\"\n",
        "[[schedule]]\nname = \"build\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n",
    ))
    .unwrap()
}

/// Eight runs of `ask`, the newest the highest number, and one of `build`.
fn history() -> Vec<Run> {
    let ended = [Status::Failed, Status::Done, Status::Skipped, Status::Done, Status::NeedsYou, Status::Done, Status::TimedOut, Status::Done];
    let mut runs: Vec<Run> = ended.into_iter().enumerate().map(|(n, status)| ran(n as u64 + 1, "ask", status)).collect();
    runs.push(ran(20, "build", Status::Done));
    runs
}

fn with_history(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, history: Vec<Run>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(history))).expect("the window is open");
}

#[gpui_kit::test]
fn a_row_has_the_mark_of_its_agent_and_the_chart_of_its_last_six_runs_and_a_command_has_no_mark(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &two_rules());
    with_history(cx, handle, &view, history());
    let shut = drawn(cx, handle);
    assert!(shut.has("schedule-avatar-1") && !shut.has("schedule-avatar-2"), "the rule that starts an agent has its mark, and the one that runs a command has none");
    let (row, avatar, text) = (shut.at("schedule-row-1"), shut.at("schedule-avatar-1"), shut.at("schedule-text-1"));
    assert!(avatar.x >= row.x && avatar.right() <= text.x + 1.0, "the mark is before the name: {avatar:?} {text:?}");
    assert!(avatar.y >= row.y - 1.0 && avatar.bottom() <= row.bottom() + 1.0, "and on the line of the row: {avatar:?} {row:?}");
    // The chart stands between what says when it runs and the word for the last run, in the room that every row keeps for it, so that the words after it line up.
    for n in 1..=2 {
        let (spark, result, row) = (shut.at(&format!("schedule-spark-{n}")), shut.at(&format!("schedule-result-{n}")), shut.at(&format!("schedule-row-{n}")));
        assert!(spark.x >= row.x && spark.right() <= result.x + 1.0, "rule {n}: the chart ends where the word for the last run begins: {spark:?} {result:?}");
        assert!(spark.y >= row.y - 1.0 && spark.bottom() <= row.bottom() + 1.0, "rule {n}: and is on the line of the row: {spark:?} {row:?}");
    }
    assert!(same(shut.at("schedule-spark-1").x, shut.at("schedule-spark-2").x), "the charts of the rows line up, whichever has how many runs");
    let told = said(cx, &view);
    assert!(told.contains("| runs skipped,done,needs you,done,timed out,done"), "the newest six of eight, the oldest first: {told}");
    assert!(told.contains("1: ask | on") && told.contains("| agent Claude Code"), "the mark is the card's own name for the agent: {told}");
    assert!(told.contains("2: build | on") && told.contains("| runs done") && told.matches("| agent ").count() == 1, "a command is no agent, and one run is one dot: {told}");
}

#[gpui_kit::test]
fn a_rule_that_has_not_run_has_no_dots_and_a_word_that_no_card_names_is_a_command_with_no_mark(cx: &mut TestAppContext) {
    let config = Config::parse("[[schedule]]\nname = \"odd\"\nwhen = \"every 1h\"\nagent = \"aider-ish\"\nprompt = \"Look at it.\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    with_history(cx, handle, &view, Vec::new());
    let shut = drawn(cx, handle);
    assert!(!shut.has("schedule-avatar-1"), "no card names the word, so there is no mark to put before the name");
    assert!(shut.has("schedule-spark-1"), "the room of the chart is kept in a row that has none, so that the rows line up");
    let told = said(cx, &view);
    assert!(!told.contains("| runs") && !told.contains("| agent"), "nothing is said of runs that were not made: {told}");
}

#[gpui_kit::test]
fn a_narrow_window_keeps_the_word_for_the_last_run_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &two_rules());
    with_history(cx, handle, &view, history());
    let boxes = narrow(cx, handle, 410.0, 836.0);
    assert!(boxes.has("schedule-result-1"), "the word for the last run stays");
    assert!(!boxes.has("schedule-spark-1") && !boxes.has("schedule-spark-2"), "the chart has no room in a narrow window");
}
