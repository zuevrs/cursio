//! What a Thread says of the files that pi edits and writes, from the records that pi really sent in a run (`src/acp/tests/captures/` holds the same run for the other agents; these are the shapes of pi's own, scrubbed). Its
//! `edit` result gives its change in two spellings, a diff that numbers its lines and a patch; its `write` result gives none, and the text of the file is in what the call was handed.

use super::stand_in::*;
use super::*;
use crate::acp::Detail;
use crate::chat;

/// The details that the end of the call `id` is told with, after the records of a run.
fn ended_with(records: &[Value], id: &str) -> Vec<Detail> {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.talk.heard();
    rig.play(records);
    rig.talk
        .heard()
        .iter()
        .find_map(|event| if let chat::Event::ToolEnded { id: ended, details, ok: true, .. } = event { (ended == id).then(|| details.clone()) } else { None })
        .expect("the call ended well")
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

#[test]
fn an_edit_of_pi_is_told_by_its_patch_and_not_by_the_diff_that_numbers_its_lines() {
    // A file with CRLF line ends: pi's arguments, its diff and its patch all say the lines without the carriage return, so the row says them so.
    let details = ended_with(
        &[
            agent_start(),
            tool_start("T2", "edit", json!({"path": "crlf.txt", "edits": [{"oldText": "line2", "newText": "MIDDLE"}]})),
            json!({"type": "tool_execution_end", "toolCallId": "T2", "toolName": "edit", "isError": false, "durationMs": 5, "result": {
                "content": [{"type": "text", "text": "Successfully replaced 1 block(s) in crlf.txt."}],
                "details": {
                    "diff": " 1 line1\n-2 line2\n+2 MIDDLE\n 3 line3",
                    "patch": "--- crlf.txt\n+++ crlf.txt\n@@ -1,3 +1,3 @@\n line1\n-line2\n+MIDDLE\n line3\n",
                    "firstChangedLine": 2,
                },
            }}),
        ],
        "T2",
    );
    assert_eq!(change_of(&details), (vec!["crlf.txt"], vec!["MIDDLE"], vec!["line2"]), "{details:?}");
}

#[test]
fn an_edit_of_a_file_that_has_no_line_end_at_its_end_is_told_without_the_words_that_say_so() {
    let details = ended_with(
        &[
            agent_start(),
            tool_start("T2", "edit", json!({"edits": [{"oldText": "ok", "newText": "done"}], "path": "notes.txt"})),
            json!({"type": "tool_execution_end", "toolCallId": "T2", "toolName": "edit", "isError": false, "durationMs": 4, "result": {
                "content": [{"type": "text", "text": "Successfully replaced 1 block(s) in notes.txt."}],
                "details": {
                    "diff": "-1 ok\n+1 done",
                    "patch": "--- notes.txt\n+++ notes.txt\n@@ -1,1 +1,1 @@\n-ok\n\\ No newline at end of file\n+done\n\\ No newline at end of file\n",
                    "firstChangedLine": 1,
                },
            }}),
        ],
        "T2",
    );
    assert_eq!(change_of(&details), (vec!["notes.txt"], vec!["done"], vec!["ok"]), "{details:?}");
}

#[test]
fn a_file_that_pi_writes_whole_is_told_by_the_text_it_was_given() {
    // The result of `write` is one line of words, with no `details`: the lines of the file are in the arguments of the call.
    let details = ended_with(
        &[
            agent_start(),
            tool_start("T1", "write", json!({"path": "notes.txt", "content": "ok"})),
            json!({"type": "tool_execution_end", "toolCallId": "T1", "toolName": "write", "isError": false, "durationMs": 3, "result": {
                "content": [{"type": "text", "text": "Successfully wrote to notes.txt"}],
            }}),
        ],
        "T1",
    );
    assert_eq!(change_of(&details), (vec!["notes.txt"], vec!["ok"], Vec::new()), "{details:?}");
}
