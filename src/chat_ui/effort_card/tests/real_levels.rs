//! The levels that each agent says today, kept as DATA for the golden scenes (`fix111_tests_and_scenes_tell_the_truth`, t3, b350).
//!
//! A scene gives its stand-in agent a list of levels in `FAKE_LEVEL_SET`. When that list is not the one the real agent says, the picture shows
//! a card that nobody gets: the five Codex scenes drew `Low, Medium, High, Extra High` for weeks after Codex said `Low` to `Ultra`, and a
//! card that Codex did not get was then the one that was approved. `real_levels.txt` is the one list; `scenelevels` (a script of the
//! orchestrator) reads it and fails a scene whose `FAKE_LEVEL_SET` is not the list of the agent that the scene names. This test keeps the file
//! equal to the fixtures that the table of the stops (`stops.rs`) is made of, so the file cannot go stale beside them: a new capture of an
//! agent's list goes into the fixtures and the table first, then into the file, and then the scenes that name the agent are redrawn.

use super::stops::rows;

/// The agents whose list is none and who have no row in the table, because nobody captured a fixture of them: Grok's card says it in its own
/// words (`src/vendors/grok.rs`: "Grok has no effort levels today: the row waits for the day it has").
const NONE_WITHOUT_A_ROW: [&str; 1] = ["Grok"];

/// The file as the fixtures say it: a line for each agent, in the order that the agents first stand in the table, `Who: value:Label,value:Label`
/// (a space in a label is a `_`, as `FAKE_LEVEL_SET` writes it). The words are those of the agent's NEWEST row that has a track (a later row of
/// the table is a newer list); `none` where no row of the agent has one.
fn expected() -> String {
    let table = rows();
    let mut who_in_order: Vec<&str> = Vec::new();
    for (row, _) in &table {
        if !who_in_order.contains(&row.who) {
            who_in_order.push(row.who);
        }
    }
    let mut lines: Vec<String> = who_in_order
        .iter()
        .map(|who| {
            let newest = table.iter().rev().find(|(row, _)| row.who == *who && row.why_not.is_none());
            let words = newest.map_or_else(
                || "none".to_string(),
                |(_, control)| control.levels.iter().map(|level| format!("{}:{}", level.value, level.label.replace(' ', "_"))).collect::<Vec<_>>().join(","),
            );
            format!("{who}: {words}")
        })
        .collect();
    lines.extend(NONE_WITHOUT_A_ROW.iter().map(|who| format!("{who}: none")));
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// The lines of the file that say something: its notes (a `#` line) and its empty lines are not.
fn file_lines() -> String {
    include_str!("real_levels.txt").lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_file_of_real_levels_is_what_the_fixtures_of_the_table_say() {
    assert_eq!(
        file_lines(),
        expected(),
        "`real_levels.txt` and the fixtures of `stops.rs` disagree: put the second text of this comparison into the file, under its notes, and redraw the scenes of the agent that changed"
    );
}

#[test]
fn every_line_of_the_file_is_one_agent_and_a_list_that_a_stand_in_can_be_given() {
    let mut who_seen: Vec<&str> = Vec::new();
    for line in include_str!("real_levels.txt").lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()) {
        let (who, words) = line.split_once(": ").unwrap_or_else(|| panic!("a line is `Who: words`: {line}"));
        assert!(!who_seen.contains(&who), "{who} is on two lines of the file");
        who_seen.push(who);
        if words == "none" {
            continue;
        }
        for word in words.split(',') {
            // A value may be empty (dsh's own default is a level with no value), a label may not.
            let (_, label) = word.split_once(':').unwrap_or_else(|| panic!("{who}: a level is `value:Label`, not `{word}`"));
            assert!(!label.is_empty() && !word.contains(' '), "{who}: `{word}` needs a label and no space (a space of a label is `_`)");
        }
    }
    assert!(who_seen.len() >= 9, "the nine agents of the cards stand in the file: {who_seen:?}");
}
