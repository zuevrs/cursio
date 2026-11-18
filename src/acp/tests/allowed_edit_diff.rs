//! b729: an edit that was ASKED about and ALLOWED ends with its diff on the finished row of the window. The diff was shown once, on the card of the
//! permission, and the card is gone when the person answers; the engine used to leave the diff out of the end of the call too (so that a printed screen
//! does not say it twice), and a window was told of an edit with no change in it: `Edited lib.rs`, no `+1 -1`, nothing to open. Now the screen of the pane
//! keeps what it printed, the window has the change on the row, and the fold line of a run of edits is the sum. The calls are in the shape that Claude
//! Code's adapter sends them (the real ask: `{file}`, `{removed}` and `{added}` are in the diff of the permission itself). No real agent runs here.

use super::*;
use crate::activity::{self, Tally};

const LIB: &str = "/work/project/src/lib.rs";
const MAIN: &str = "/work/project/src/main.rs";

/// The call as the adapter tells it before it asks: `pending`, with the diff, the file in `rawInput.file_path` and in `locations`.
fn pending_edit(id: &str, path: &str, old: &str, new: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": format!("Edit `{path}`"), "kind": "edit", "status": "pending",
        "rawInput": {"file_path": path, "old_string": old, "new_string": new},
        "content": [{"type": "diff", "path": path, "oldText": old, "newText": new}],
        "locations": [{"path": path}],
    })
}

/// The permission as the same adapter sends it: the call again, whole, and its three offers (the diff is on the request itself).
fn leave_to_edit(request: u64, id: &str, path: &str, old: &str, new: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": request, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": id, "title": format!("Edit `{path}`"), "kind": "edit", "status": "pending",
            "rawInput": {"file_path": path, "old_string": old, "new_string": new},
            "content": [{"type": "diff", "path": path, "oldText": old, "newText": new}],
            "locations": [{"path": path}],
        },
        "options": [
            {"optionId": "allow_always", "name": "Always Allow", "kind": "allow_always"},
            {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
            {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
        ],
    }})
}

fn completed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

fn failed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "failed"})
}

/// A Thread's window, which is told what the engine says.
fn window(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

fn row(log: &chat::ChatLog, id: &str) -> chat::Tool {
    log.items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == id => Some(tool.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a row for {id} in {:?}", log.items))
}

/// What the finished row of a call says of its change, as the window counts it: the lines that came and the lines that went.
fn counts(tool: &chat::Tool) -> (usize, usize) {
    let of = |wanted: fn(&Detail) -> bool| tool.details.iter().filter(|detail| wanted(detail)).count();
    (of(|detail| matches!(detail, Detail::Added(_))), of(|detail| matches!(detail, Detail::Removed(_))))
}

/// A conversation with a Thread, at the point where the agent asks leave to change `path`, and the card that the window was told of.
fn asked(path: &str, old: &str, new: &str) -> (Talk, chat::ChatLog, u64, Vec<String>) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    talk.update(pending_edit("e1", path, old, new));
    talk.hears(leave_to_edit(60, "e1", path, old, new));
    let told = talk.heard();
    let (ask, what, _, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    // The card itself carries the diff, as it did before: it is what the person decides by.
    let card = told.iter().find_map(|event| match event {
        chat::Event::Ask { details, .. } => Some(details.clone()),
        _ => None,
    });
    assert!(card.is_some_and(|details| details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)))), "{told:?}");
    for event in told {
        log.apply(event);
    }
    (talk, log, ask, offers)
}

fn answer(talk: &mut Talk, ask: u64, offers: &[String], name: &str) {
    let choice = offers.iter().position(|offer| offer == name).unwrap_or_else(|| panic!("{name} in {offers:?}"));
    talk.says(chat::Input::Answer { ask, choice: Some(choice) });
}

#[test]
fn an_edit_that_was_asked_about_and_allowed_ends_with_its_diff_on_the_row_of_the_window() {
    let (mut talk, mut log, ask, offers) = asked(LIB, "old line\n", "new line\n");
    answer(&mut talk, ask, &offers, "Allow");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "allow");
    talk.update(completed("e1"));
    window(&mut talk, &mut log);

    let tool = row(&log, "e1");
    assert_eq!(tool.state, chat::ToolState::Done);
    assert_eq!(tool.details, [Detail::File(LIB.into()), Detail::Removed("old line".into()), Detail::Added("new line".into())], "{tool:?}");
    assert_eq!(counts(&tool), (1, 1));
    // The fold line of a run, and the rail, count it as the change that it is.
    let mut tally = Tally::default();
    activity::count_tool(&mut tally, &tool);
    assert_eq!((tally.edited, tally.files, tally.added, tally.removed), (1, 1, 1, 1), "{tally:?}");
    // Mended to the new fact (b2488): the words of the turn are `Edited 1 file +1 -1`, the edit first and the size its stat, with no `in 1 file`.
    assert_eq!(tally.words(), "Edited 1 file +1 -1");
}

#[test]
fn the_screen_of_the_pane_has_the_change_once_with_the_question_and_not_again_at_the_end() {
    let (mut talk, mut log, ask, offers) = asked(LIB, "old line\n", "new line\n");
    assert_eq!(talk.plain().matches("+ new line").count(), 1, "printed with the question: {}", talk.plain());
    answer(&mut talk, ask, &offers, "Allow");
    talk.update(completed("e1"));
    window(&mut talk, &mut log);
    let after = strip_after_erase(&talk.screen);
    assert!(!after.contains("lib.rs") && !after.contains("+ new line") && !after.contains("- old line"), "the end of the call says it again: {after}");
    assert_eq!(talk.plain().matches("+ new line").count(), 1, "{}", talk.plain());
    // The screen is not what the row of the window was drawn from: the row has the change all the same.
    assert_eq!(counts(&row(&log, "e1")), (1, 1));
}

#[test]
fn the_end_of_an_asked_edit_is_told_with_the_change_for_the_window_and_without_it_for_the_screen() {
    let mut transcript = Transcript::default();
    transcript.update(&pending_edit("e1", LIB, "old line\n", "new line\n"));
    transcript.shown_diff_of("e1");
    let ended: Vec<Draw> = transcript.update(&completed("e1")).into_iter().filter(|draw| matches!(draw, Draw::Ended { .. })).collect();
    let [Draw::Ended { ok, details, printed, .. }] = &ended[..] else { panic!("one end: {ended:?}") };
    assert!(*ok);
    assert_eq!(details, &[Detail::File(LIB.into()), Detail::Removed("old line".into()), Detail::Added("new line".into())]);
    assert_eq!(printed.as_deref(), Some(&[][..]), "the screen is told no more than it was: nothing");
}

#[test]
fn an_edit_that_was_refused_leaves_no_change_on_its_row() {
    let (mut talk, mut log, ask, offers) = asked(LIB, "old line\n", "new line\n");
    answer(&mut talk, ask, &offers, "Reject");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "reject");
    talk.update(failed("e1"));
    window(&mut talk, &mut log);
    let tool = row(&log, "e1");
    assert_ne!(tool.state, chat::ToolState::Done);
    assert_eq!(counts(&tool), (0, 0), "a change that was not made is not on the row: {tool:?}");
    let mut tally = Tally::default();
    activity::count_tool(&mut tally, &tool);
    assert_eq!((tally.added, tally.removed), (0, 0), "{tally:?}");
}

#[test]
fn a_change_that_was_never_asked_about_is_on_the_row_and_on_the_screen_once() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    talk.update(pending_edit("e1", LIB, "old line\n", "new line\n"));
    talk.hears(permission_request(61, "e1", &ALLOW_OR_NOT));
    talk.update(completed("e1"));
    window(&mut talk, &mut log);
    assert_eq!(counts(&row(&log, "e1")), (1, 1));
    assert_eq!(talk.plain().matches("+ new line").count(), 1, "{}", talk.plain());
}

#[test]
fn a_run_of_allowed_edits_has_the_sum_of_their_changes_in_its_fold_line() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for (n, (path, old, new)) in [(LIB, "old a\n", "new a\nnew b\n"), (MAIN, "old c\n", "new c\n")].into_iter().enumerate() {
        let (id, request) = (format!("e{}", n + 1), 60 + n as u64);
        talk.update(pending_edit(&id, path, old, new));
        talk.hears(leave_to_edit(request, &id, path, old, new));
        let told = talk.heard();
        let (ask, _, _, offers) = ask_of(&told);
        for event in told {
            log.apply(event);
        }
        answer(&mut talk, ask, &offers, "Allow");
        talk.update(completed(&id));
        window(&mut talk, &mut log);
    }
    let mut tally = Tally::default();
    for id in ["e1", "e2"] {
        activity::count_tool(&mut tally, &row(&log, id));
    }
    assert_eq!((tally.edited, tally.files, tally.added, tally.removed), (2, 2, 3, 2), "{tally:?}");
    // Mended to the new fact (b2488): `Edited 2 files +3 -2`, the edit first and the size its stat.
    assert_eq!(tally.words(), "Edited 2 files +3 -2");
}

#[test]
fn a_change_too_long_for_a_row_is_cut_at_its_end_as_one_that_was_never_asked_about_is() {
    let old: String = (0..80).map(|n| format!("old {n}\n")).collect();
    let new: String = (0..80).map(|n| format!("new {n}\n")).collect();
    let (mut talk, mut log, ask, offers) = asked(LIB, &old, &new);
    answer(&mut talk, ask, &offers, "Allow");
    talk.update(completed("e1"));
    window(&mut talk, &mut log);
    let tool = row(&log, "e1");
    // Mended to the balanced cut: the lines taken away and the lines put in each keep their first lines and each
    // stretch says how many it leaves out (`Detail::Cut`), so a rewrite is not shown as lines taken away alone. The cut was at the end once, and said `More`.
    let left: usize = tool.details.iter().map(|detail| if let Detail::Cut { added, removed, .. } = detail { added + removed } else { 0 }).sum();
    let kept = tool.details.iter().filter(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_))).count();
    assert!(left > 0, "a diff that is too long says how much it leaves out: {:?}", tool.details);
    assert_eq!(kept + left, 160, "every line is kept or counted as left out: {:?}", tool.details);
    assert!(tool.details.iter().any(|detail| matches!(detail, Detail::Removed(_))), "{tool:?}");
    assert!(tool.details.iter().any(|detail| matches!(detail, Detail::Added(_))), "the lines that were put in are kept too: {tool:?}");
}
