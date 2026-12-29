//! What the window shows of a call that its agent never ends (`Case::at_work`) once the turn that made it is over, card by card. The agent says nothing of how such a call came to an end, so the Thread
//! must not leave it a wheel that turns for good: in the window's reading (`Tree::state`) it is over (stopped, or done where the card closes it with its helper's), unless something that the Thread knows of
//! says that it goes on, the card that hands work to a helper and keeps the call for the helper's word (`ChatLog::going_on`), or a row of the roster that is at work and names the call. `DECISIONS` is the
//! choice for each call of the table, so that a card that changes what it does with such a call is seen here and not in a window; a call that is left turning is named there as a known fault, and a new one
//! is not let through.

use super::*;

/// What the Thread does with a call that its agent never ended, when the turn is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    /// The call is over in the window with its turn: it reads as stopped (a late word of the agent still ends it), or as done where the card closes it together with its helper's.
    Over,
    /// The call is kept at work by something that the Thread knows of (the card's helper, or a job of the roster that is at work and names it), and is ended by that.
    Held,
    /// The window reads it as at work with nothing to say that it is: a wheel that turns for good. A known fault, filed.
    Wheel,
    /// The Thread has no row for the call, and the job of the roster that names it is the call's one row (the tray's): the agent's only word of the call says nothing of what it is, and a card
    /// made of it would be called "tool call". The roster ends the job, and its word is where the call's story ends.
    Roster,
}

/// The decision for each call that a recording leaves at work: the recording, the call, and what the Thread does with it.
const DECISIONS: [(&str, &str, Reading); 7] = [
    // Antigravity ends its turns while a command or a schedule that it put apart goes on, and says the end later; the Thread does not wait for a word that may never come.
    ("antigravity-1.5.14-command-permission-second-prompt", "T1", Reading::Over),
    ("antigravity-1.5.14-run-and-schedule", "T2", Reading::Over),
    // Codex says a helper's end in its roster, not on the call: the call that the Stop cut is over. A shell that its helper put in the background is told by a word with only the adapter's note in it and by the
    // roster (`async_task_spawned`, `async_task_state_update`): the roster's job is its one row and ends by the roster's word. Mended to the new fact: the note made a row called "tool call" (it was
    // `Reading::Over` once the roster's end had ended that row), and it makes none now (`transcript::is_task_note`), so the Thread has no row of the call to read.
    ("codex-2.13.0-helper-running-stop", "T1", Reading::Over),
    ("codex-2.13.0-helper-running-stop", "T2", Reading::Roster),
    ("codex-2.13.0-helper-spawn-wait-close", "T1", Reading::Over),
    // Devin leaves a command running after its turn and after a Stop, and its roster keeps the job: the call's row is over with its turn. A step of its helper that is never ended is closed with the helper's card.
    ("devin-3000.14-background-command-cancel", "T1", Reading::Over),
    ("devin-3000.14-helper-read", "T3", Reading::Over),
];

/// The steps of a recording with the agent's good end put in for every prompt whose answer the recording does not hold: a recording is cut to the calls it is about, and some end before the
/// answer to the last prompt (the agent's answer is the end of the turn, which is what the window is asked about).
fn with_the_turns_ended(steps: Vec<Step>) -> Vec<Step> {
    let answered: Vec<usize> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Reply { method, nth, .. } if method == "session/prompt" => Some(*nth),
            _ => None,
        })
        .collect();
    let prompts = steps.iter().filter(|step| matches!(step, Step::Say(_))).count();
    let mut steps = steps;
    for nth in (0..prompts).filter(|nth| !answered.contains(nth)) {
        steps.push(Step::Reply { method: "session/prompt".to_string(), nth, body: json!({"jsonrpc": "2.0", "id": 0, "result": {"stopReason": "end_turn"}}) });
    }
    steps
}

/// Whether the Thread holds the call `id` at work by something that it knows of: the card that went on with a helper (`going_on`), or a job of the roster that is at work and names the call (or is the call).
fn is_held(log: &chat::ChatLog, id: &str) -> bool {
    log.going_on.iter().any(|call| call == id)
        || log.subagents.iter().any(|sub| {
            (sub.parent_call.as_deref() == Some(id) || sub.id == id)
                && matches!(sub.status, crate::acp::plan::AgentStatus::Pending | crate::acp::plan::AgentStatus::Running)
        })
}

/// The jobs of the roster that name the call `id`, as words, so that a call that is left turning says what the Thread knew of it.
fn roster_of(log: &chat::ChatLog, id: &str) -> String {
    let named: Vec<String> = log
        .subagents
        .iter()
        .filter(|sub| sub.parent_call.as_deref() == Some(id) || sub.id == id || sub.id.ends_with(&format!(":{id}")))
        .map(|sub| format!("{} {:?}", sub.id, sub.status))
        .collect();
    if named.is_empty() { "none".to_string() } else { named.join(", ") }
}

/// What the Thread does with each call that a case says its agent never ends, after the whole recording and the end of its last turn: the case, the call, the reading, and a line that says what
/// the window was shown.
fn readings() -> Vec<(&'static str, &'static str, Reading, String)> {
    let mut out = Vec::new();
    for case in CASES.iter().filter(|case| !case.at_work.is_empty()) {
        let steps = with_the_turns_ended(steps_of(&read(case.name)));
        let mut rig = Rig::new(case.vendor, None);
        rig.run(&steps);
        let log = &rig.log;
        let tree = log.tree();
        for (id, _) in case.at_work {
            let nested = format!(":{id}");
            let found = log.items.iter().position(|item| matches!(item, chat::Item::Tool(row) if row.id == *id || row.id.ends_with(&nested)));
            let Some(at) = found else {
                // A call with no row of the Thread that a job of the roster names has the roster's row for its own.
                if log.subagents.iter().any(|sub| sub.parent_call.as_deref() == Some(*id)) {
                    let line = format!("{} {id}: the Thread has no row for it; the roster names it: {}", case.name, roster_of(log, id));
                    out.push((case.name, *id, Reading::Roster, line));
                    continue;
                }
                panic!("{} {id}: the table says the agent never ends this call and the Thread has no row for it at all", case.name);
            };
            let chat::Item::Tool(row) = &log.items[at] else { continue };
            let state = tree.state(&log.items, at);
            let held = is_held(log, &row.id);
            let footer_after = log.items[at..].iter().any(|item| matches!(item, chat::Item::Footer { .. }));
            let reading = match (state == chat::ToolState::Running, held) {
                (true, false) => Reading::Wheel,
                (_, true) => Reading::Held,
                (false, false) => Reading::Over,
            };
            let line = format!(
                "{} {id}: the row says {:?}, the window reads {state:?}; held {held}, a footer after it {footer_after}, the roster names it: {}",
                case.name,
                row.state,
                roster_of(log, &row.id)
            );
            out.push((case.name, *id, reading, line));
        }
    }
    out
}

#[test]
fn a_call_that_the_agent_never_ends_is_no_wheel_for_good_once_its_turn_is_over_but_the_ones_that_are_named() {
    let read = readings();
    assert!(!read.is_empty(), "the table names calls that the agent never ends, and none was read");
    let all = read.iter().map(|(.., line)| line.as_str()).collect::<Vec<_>>().join("\n");
    let named: Vec<(&str, &str)> = DECISIONS.iter().filter(|(.., reading)| *reading == Reading::Wheel).map(|(case, id, _)| (*case, *id)).collect();
    let wheels: Vec<&str> = read
        .iter()
        .filter(|(case, id, reading, _)| *reading == Reading::Wheel && !named.contains(&(*case, *id)))
        .map(|(.., line)| line.as_str())
        .collect();
    assert!(wheels.is_empty(), "{} calls are left turning for good that no decision names as a fault:\n{}\nall that were read:\n{all}", wheels.len(), wheels.join("\n"));
}

#[test]
fn each_card_does_with_a_call_that_its_agent_never_ends_what_the_table_of_decisions_says() {
    let read = readings();
    let all = read.iter().map(|(.., line)| line.as_str()).collect::<Vec<_>>().join("\n");
    for (case, id, decided) in DECISIONS {
        let found = read.iter().find(|(name, call, ..)| *name == case && *call == id);
        let Some((_, _, reading, line)) = found else {
            panic!("{case} {id}: the decision names a call that no case leaves at work any more; what was read:\n{all}");
        };
        assert_eq!(*reading, decided, "{line}\nall that were read:\n{all}");
    }
    assert_eq!(read.len(), DECISIONS.len(), "every call that a case leaves at work has its decision, and no decision is for a call that is gone:\n{all}");
}

#[test]
fn the_end_of_a_job_of_the_roster_ends_its_call_only_where_the_card_says_so() {
    // The roster's word is what the engine reads (`Engine::updated`), and only a card that says that its jobs' ends are the ends of their calls lets it close one: the table above is what
    // the card that says so does, and no other card is asked to do it.
    let says_so: Vec<VendorId> = crate::vendors::all().iter().copied().filter(|id| id.spec().acp_quirks.task_end_ends_its_call()).collect();
    assert_eq!(says_so, [VendorId::Codex], "one card says that the end of a job of the roster is the end of its call");
}
