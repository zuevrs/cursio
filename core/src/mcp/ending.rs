//! What an agent may end through `pane_close` and `tab_close`. A pane that the agent started is its own to end. A pane that it did not start, with a program running in it or an agent at work, may be
//! the person's, and what ending it cuts short cannot be taken back: the tool refuses and says what goes on there, so that the agent asks the person and does not end it in a hurry. A pane with nothing
//! going on in it (a shell at its prompt, an agent that is done) ends as it always did. Only what `ps --json` says is read, so every case is a list in a test.

use serde_json::Value;

/// What goes on in a pane that closing it would cut short.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Going {
    /// A program that is no shell and no agent's: its name.
    Program(String),
    /// An agent is at work in it.
    Working,
    /// An agent has stopped for the person: a question, a permission.
    Waiting,
}

/// Whether `tool` is one that this holds back.
pub(super) fn guards(tool: &str) -> bool {
    matches!(tool, "pane_close" | "tab_close")
}

/// What goes on in the pane that one row of `ps --json` describes: nothing for a pane whose program has ended, a shell at its prompt, a Thread with no turn going and an agent that is done or has failed.
pub(super) fn going_in(row: &Value) -> Option<Going> {
    if row.get("exited").is_some_and(|code| !code.is_null()) {
        return None;
    }
    match row.get("state").and_then(Value::as_str) {
        Some("working") => return Some(Going::Working),
        Some("waiting") => return Some(Going::Waiting),
        Some(_) => return None,
        None => {}
    }
    let program = row.get("program").and_then(Value::as_str)?.trim();
    let plain = !program.is_empty() && !crate::procinfo::is_shell(program) && !crate::remote_update::is_cursio_program(program);
    plain.then(|| Going::Program(program.to_string()))
}

/// The row of `ps --json` for the pane `id`.
fn row_of(rows: &[Value], id: u64) -> Option<&Value> {
    rows.iter().find(|row| row.get("pane").and_then(Value::as_u64) == Some(id))
}

/// Whether the pane `id` was started by the pane `by`, or by one that `by` started, and so on up (`parent`). A list that goes round in a circle ends the walk, as one that ends does.
fn started_by(rows: &[Value], id: u64, by: u64) -> bool {
    let mut at = id;
    for _ in 0..rows.len() {
        let Some(parent) = row_of(rows, at).and_then(|row| row.get("parent")).and_then(Value::as_u64) else {
            return false;
        };
        if parent == by {
            return true;
        }
        at = parent;
    }
    false
}

/// The panes that closing `wanted` ends: those, and with `subtree` every pane that they started, and the ones those started.
fn ended_with(rows: &[Value], wanted: &[u64], subtree: bool) -> Vec<u64> {
    let mut all = wanted.to_vec();
    let mut next = 0;
    while subtree && next < all.len() {
        let children: Vec<u64> = row_of(rows, all[next]).and_then(|row| row.get("children")).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).collect();
        for child in children {
            if !all.contains(&child) {
                all.push(child);
            }
        }
        next += 1;
    }
    all
}

/// The words that refuse closing the panes in `wanted` (and with `subtree` those they started), and none where nothing goes on in a pane that the caller did not start. `own` is the pane that the caller
/// runs in: the panes that it started are its own to end, and the ones those started; with none, every pane is a stranger's.
pub(super) fn refusal(panes: &Value, wanted: &[u64], subtree: bool, own: Option<u64>) -> Option<String> {
    let rows = panes.as_array()?;
    ended_with(rows, wanted, subtree).into_iter().find_map(|id| {
        if own.is_some_and(|own| id == own || started_by(rows, id, own)) {
            return None;
        }
        let row = row_of(rows, id)?;
        going_in(row).map(|going| words(id, row, &going))
    })
}

/// The line that says what goes on in the pane, that it is not one the caller started, and who ends it.
fn words(id: u64, row: &Value, going: &Going) -> String {
    let name = row.get("name").and_then(Value::as_str).map(str::trim).filter(|name| !name.is_empty());
    let pane = match name {
        Some(name) => format!("pane {id} ({name})"),
        None => format!("pane {id}"),
    };
    let (what, way) = match going {
        Going::Program(program) => (
            format!("{pane} runs {program}"),
            "Ask the person first. If they said to end it, interrupt it (`pane_keys` with `ctrl-c`) and close the pane once it has ended.",
        ),
        Going::Working => (format!("an agent is at work in {pane}"), "It is for the person to stop: ask them."),
        Going::Waiting => (format!("an agent in {pane} waits for the person"), "It is for the person to answer or stop: ask them."),
    };
    format!("{what}, and you did not start it, so it may be the person's: closing it ends that. {way}")
}
