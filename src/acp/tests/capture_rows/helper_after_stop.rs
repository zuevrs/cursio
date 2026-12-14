//! What the Thread shows of a shell that Codex's helper put in the background once its person had stopped the turn (`codex-2.13.0-helper-running-stop`, the last three lines): a word of the
//! call with only the adapter's note in it ("backgrounded"), for a call of the helper's own session that no turn of the Thread began, then the roster's word that the job is spawned and
//! its end. The note says how the call stands and nothing of what it is, so it makes no row (it was one called "tool call", which the window read as stopped while the job went on); the job
//! is the roster's row, named by its command, at work until the roster says it is over.

use super::*;
use crate::acp::plan::AgentStatus;
use serde_json::{Value, json};

const CASE: &str = "codex-2.13.0-helper-running-stop";

/// The place in `steps` of the word of the agent that is of the kind `kind` and names the call `T2`.
fn word_at(steps: &[Step], kind: &str) -> usize {
    steps
        .iter()
        .position(|step| matches!(step, Step::Agent(line) if line["method"] == "session/update" && line["params"]["update"]["sessionUpdate"] == kind && line["params"]["update"]["toolCallId"] == "T2"))
        .unwrap_or_else(|| panic!("{CASE}: the recording has no `{kind}` for T2"))
}

/// The rows of the Thread, as the id and the title of each, in order.
fn rows(rig: &Rig) -> Vec<(String, String)> {
    rows_of(&rig.log).iter().map(|row| (row.id.clone(), row.title.clone())).collect()
}

/// The job of the roster that the recording names `S2:T2`: its name and its state.
fn job(rig: &Rig) -> Option<(String, AgentStatus)> {
    rig.log.subagents.iter().find(|sub| sub.id == "S2:T2").map(|sub| (sub.description.clone(), sub.status))
}

#[test]
fn the_roster_is_the_one_row_of_a_shell_that_a_helper_put_in_the_background_after_a_stop() {
    let steps = steps_of(&read(CASE));
    let (word, spawned, ended) = (word_at(&steps, "tool_call_update"), word_at(&steps, "async_task_spawned"), word_at(&steps, "async_task_state_update"));
    assert!(word < spawned && spawned < ended, "the recording says the note, the job and its end in this order");
    let mut rig = Rig::new(VendorId::Codex, None);
    // The turns of the recording, the Stop and the two that came after it: the call that began the helper has its row, and the roster has not the job.
    for step in &steps[..word] {
        rig.play(step);
    }
    let before = rows(&rig);
    assert!(before.iter().any(|(id, _)| id == "T1"), "the call that began the helper has its row: {before:?}");
    assert_eq!(job(&rig), None);
    // The late word, with only the adapter's note in it: no call, no row.
    rig.play(&steps[word]);
    assert_eq!(rows(&rig), before, "the note of a call that no turn began makes no row");
    // The roster's word that the job is spawned: the job is the roster's row, by its name, at work; the Thread has no second row for it.
    for step in &steps[word + 1..=spawned] {
        rig.play(step);
    }
    assert_eq!(job(&rig), Some(("/bin/zsh -lc 'sleep 70'".to_string(), AgentStatus::Running)));
    assert_eq!(rows(&rig), before);
    // It goes on through the silence of the recording, and is over when the roster says so, and not before.
    for step in &steps[spawned + 1..ended] {
        rig.play(step);
    }
    assert_eq!(job(&rig).map(|(_, status)| status), Some(AgentStatus::Running), "the job goes on until the roster says its end");
    rig.play(&steps[ended]);
    assert_eq!(job(&rig).map(|(_, status)| status), Some(AgentStatus::Completed));
    assert_eq!(rows(&rig), before, "and the Thread still has no row for it");
    assert!(rows(&rig).iter().all(|(_, title)| title != "tool call"), "{:?}", rows(&rig));
}

#[test]
fn a_note_of_the_async_tasks_alone_makes_no_call_and_a_note_with_anything_else_in_it_does() {
    let tasks = json!({"jetbrains": {"air": {"asyncTasks": {"backgrounded": true}}}});
    let word = |fields: Value| {
        let mut update = json!({"sessionUpdate": "tool_call_update", "toolCallId": "X1"});
        for (key, value) in fields.as_object().into_iter().flatten() {
            update[key.as_str()] = value.clone();
        }
        update
    };
    // (what the word says besides the call it names, whether the Thread makes a call of it)
    let table = [
        (json!({"_meta": tasks}), false),
        (json!({"_meta": tasks, "status": "in_progress"}), false),
        (json!({"_meta": tasks, "content": []}), false),
        // Another note beside it, or more in it than the note of the tasks, is the call's words.
        (json!({"_meta": {"jetbrains": {"air": {"asyncTasks": {"backgrounded": true}}}, "claudeCode": {"toolName": "Bash"}}}), true),
        (json!({"_meta": {"jetbrains": {"air": {"asyncTasks": {"backgrounded": true}, "version": 1}}}}), true),
        (json!({"_meta": {"jetbrains": {"version": 1}}}), true),
        (json!({"_meta": {"claudeCode": {"toolName": "Bash"}}}), true),
        // Anything that says what the call is makes it, with the note beside it or not.
        (json!({"_meta": tasks, "title": "Run sleep 5"}), true),
        (json!({"_meta": tasks, "kind": "execute"}), true),
        (json!({"_meta": tasks, "rawInput": {"command": "sleep 5"}}), true),
    ];
    for (fields, makes) in table {
        let update = word(fields);
        let draws = crate::acp::transcript::Transcript::default().update(&update);
        assert_eq!(draws.iter().any(|draw| matches!(draw, crate::acp::transcript::Draw::Began { .. })), makes, "{update}: {draws:?}");
    }
}
