//! What the Thread says of the files that an omp `edit` changed. In omp's default mode the call is one text of a patch (`[PATH#TAG]`, `PUT 2.=2:`, `+line`), which names no file in a form that the
//! Thread reads, so the change is told from the result: its `details` hold the text of each file before and after the edit, as omp's own `edit` makes them (`aggregateDetails`): `oldText` and
//! `newText` for one file, and `perFileResults`, a list of the same with a path, for several. The frames are made by the test from that shape; no recorded wire holds an omp edit.

use super::*;
use crate::acp::Detail;
use crate::acp::omp_rpc::{OmpRpcBridge, message_updates};
use crate::acp::wire::Message;

/// A Thread of omp that is in a turn.
fn in_a_turn() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The call as omp's default mode gives it: one text of a patch, with the files in the headers of its sections.
fn patch_of(files: &[&str]) -> Value {
    let sections: String = files.iter().map(|file| format!("[{file}#1a2b]\nPUT 1.=1:\n+changed\n")).collect();
    json!({"input": format!("*** Begin Patch\n{sections}*** End Patch")})
}

/// What omp says of an edit that went well: its words, and the `details` that it makes of the files.
fn result_of(details: Value) -> Value {
    json!({"content": [{"type": "text", "text": "Updated."}], "details": details})
}

/// The details of the end of the call, as the Thread was told them.
fn ended_with(talk: &mut Talk) -> Vec<Detail> {
    talk.heard()
        .into_iter()
        .find_map(|event| if let chat::Event::ToolEnded { details, .. } = event { Some(details) } else { None })
        .expect("the call ended")
}

/// The files that a change names, the lines put in and the lines taken out, in the order they are told.
fn change_of(details: &[Detail]) -> (Vec<&str>, Vec<&str>, Vec<&str>) {
    let pick = |wanted: fn(&Detail) -> Option<&str>| details.iter().filter_map(wanted).collect::<Vec<&str>>();
    (
        pick(|detail| if let Detail::File(path) = detail { Some(path.as_str()) } else { None }),
        pick(|detail| if let Detail::Added(line) = detail { Some(line.as_str()) } else { None }),
        pick(|detail| if let Detail::Removed(line) = detail { Some(line.as_str()) } else { None }),
    )
}

/// The change that the row of an edit has after omp ran it and said `result`.
fn row_after(input: &Value, result: &Value) -> Vec<Detail> {
    let (mut talk, mut bridge) = (in_a_turn(), OmpRpcBridge::new());
    let frames = [
        json!({"type": "tool_execution_start", "toolCallId": "e1", "toolName": "edit", "args": input}),
        json!({"type": "tool_execution_end", "toolCallId": "e1", "toolName": "edit", "result": result, "isError": false}),
    ];
    for frame in frames {
        for message in bridge.from_rpc(&frame.to_string()).1 {
            let Message::Notice { params, .. } = message else { continue };
            talk.update(params["update"].clone());
        }
    }
    ended_with(&mut talk)
}

/// The change that the row of an edit has when the Thread goes back to the session and omp's own messages tell the call again: the call, and its result as omp stored it.
fn row_told_again(input: &Value, result: &Value) -> Vec<Detail> {
    let mut talk = in_a_turn();
    let call = json!({"role": "assistant", "content": [{"type": "toolCall", "id": "e1", "name": "edit", "arguments": input}]});
    let mut ended = json!({"role": "toolResult", "toolCallId": "e1", "toolName": "edit", "isError": false, "content": result["content"].clone()});
    ended["details"] = result["details"].clone();
    for message in [call, ended] {
        for update in message_updates(&message) {
            talk.update(update);
        }
    }
    ended_with(&mut talk)
}

fn one_file() -> Value {
    result_of(json!({
        "path": "src/a.rs", "diff": "-2 two\n+2 2", "firstChangedLine": 2, "op": "update",
        "oldText": "one\ntwo\n", "newText": "one\n2\n",
    }))
}

fn two_files() -> Value {
    result_of(json!({
        "diff": "-2 two\n+2 2\n-1 x\n+1 y",
        "firstChangedLine": 2,
        "perFileResults": [
            {"path": "src/a.rs", "diff": "-2 two\n+2 2", "firstChangedLine": 2, "op": "update", "oldText": "one\ntwo\n", "newText": "one\n2\n"},
            {"path": "src/b.rs", "diff": "-1 x\n+1 y", "firstChangedLine": 1, "op": "update", "oldText": "x\n", "newText": "y\n"},
        ],
    }))
}

#[test]
fn an_edit_of_one_file_is_told_by_the_text_of_the_file_before_and_after_it() {
    let details = row_after(&patch_of(&["src/a.rs"]), &one_file());
    assert_eq!(change_of(&details), (vec!["src/a.rs"], vec!["2"], vec!["two"]), "{details:?}");
}

#[test]
fn an_edit_of_several_files_is_told_by_one_change_for_each() {
    let details = row_after(&patch_of(&["src/a.rs", "src/b.rs"]), &two_files());
    assert_eq!(change_of(&details), (vec!["src/a.rs", "src/b.rs"], vec!["2", "y"], vec!["two", "x"]), "{details:?}");
}

#[test]
fn an_edit_that_is_told_again_from_the_session_has_the_change_that_it_had_where_it_ran() {
    for (input, result) in [(patch_of(&["src/a.rs"]), one_file()), (patch_of(&["src/a.rs", "src/b.rs"]), two_files())] {
        let ran = row_after(&input, &result);
        assert!(!change_of(&ran).0.is_empty(), "the call that ran has a change to tell: {ran:?}");
        let again = row_told_again(&input, &result);
        assert_eq!(change_of(&again), change_of(&ran), "{input}: {again:?}");
    }
}

#[test]
fn details_that_say_no_change_are_not_told_again_beside_the_words_of_a_result() {
    // A diff that numbers its lines names no file and holds none of their text; half of a pair is no change; a list with nothing in it has none.
    for details in [json!({"diff": "-1 a\n+1 b"}), json!({"oldText": "a\n"}), json!({"perFileResults": []}), json!({"truncated": false})] {
        let told = message_updates(&json!({"role": "toolResult", "toolCallId": "e1", "toolName": "edit", "isError": false, "content": "ok", "details": details}));
        assert!(told[0].get("rawOutput").is_none(), "{details}: {:?}", told[0]);
    }
}
