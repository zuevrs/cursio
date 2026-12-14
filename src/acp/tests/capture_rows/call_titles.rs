//! What a row is called, from what an agent really sent (`../captures/`), where the agent words a call in a way of its own and its card says the call in the words of the window (`VendorAcpQuirks::reword_call`).
//! The recordings are run live; the shapes that only look like the real ones are told to the card by hand and must be left as they came.

use super::*;
use crate::vendors::CallWords;
use crate::vendors::reword::HelperFrame;
use serde_json::{Value, json};

/// The Thread of a recording, run live.
fn live(name: &str, vendor: VendorId) -> Rig {
    let mut rig = Rig::new(vendor, None);
    rig.run(&steps_of(&read(name)));
    rig
}

/// The Thread of a recording, told again as a session that is loaded.
fn loaded(name: &str, vendor: VendorId) -> Rig {
    let steps = steps_of(&read(name));
    let mut rig = Rig::new(vendor, Some(main_session(&steps)));
    rig.run(&as_history(&steps));
    rig
}

/// What a row is called.
fn title_of(rig: &Rig, id: &str) -> String {
    let rows = rows_of(&rig.log);
    row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}")).title.clone()
}

/// What the card of `vendor` says of a call that was told with this kind and title, where it says something.
fn card_says(vendor: VendorId, kind: &str, title: &str) -> Option<String> {
    vendor.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input: None, places: None }).map(|said| said.title)
}

#[test]
fn the_topic_that_gemini_tells_is_the_words_of_its_row_and_not_the_name_of_its_tool_round_them() {
    // The first call of each turn of the two real runs is `Update topic to: "..."`, kind `think`.
    let edit = live("gemini-2026-12-11-edit", VendorId::Gemini);
    assert_eq!(title_of(&edit, "T1"), "Creating and editing big.txt");
    assert_eq!(title_of(&edit, "T6"), "big.txt created and edited");
    assert_eq!(title_of(&live("gemini-2026-12-11-plan", VendorId::Gemini), "T1"), "Plan: Survey Workspace");
}

#[test]
fn a_title_that_only_looks_like_the_topic_of_gemini_is_left_as_it_came() {
    for (kind, title) in [
        // The words of another kind of call.
        ("other", "Update topic to: \"A\""),
        ("execute", "Update topic to: \"A\""),
        // Not in quotes, cut, empty or blank, or with a line break in it.
        ("think", "Update topic to: A"),
        ("think", "Update topic to: \"A"),
        ("think", "Update topic to: \"\""),
        ("think", "Update topic to:   \"  \"  "),
        ("think", "Update topic to: \"A\nB\""),
        // Another tool, and words that only hold the sentence.
        ("think", "Update topic: \"A\""),
        ("think", "Then update topic to: \"A\""),
    ] {
        assert_eq!(card_says(VendorId::Gemini, kind, title), None, "{kind}: {title}");
    }
    // The quotes inside a topic are the topic's own; the space round its words is not.
    assert_eq!(card_says(VendorId::Gemini, "think", "Update topic to:  \" Say \"hi\" \" ").as_deref(), Some("Say \"hi\""));
}

/// What the row of a call says as the Thread draws it: its verb and what it was done to.
#[cfg(feature = "gui")]
fn row_says(rig: &Rig, id: &str) -> (String, String) {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
    let said = crate::chat_tools::said(row, row.state);
    (said.verb, said.object)
}

#[test]
fn a_command_of_devin_is_called_by_the_command_it_ran_and_not_by_the_names_of_its_programs() {
    // `rm /tmp/work/a.txt`, which Devin titled `Ran rm`.
    assert_eq!(title_of(&live("devin-2026-12-11-edit", VendorId::Devin), "T3"), "rm /tmp/work/a.txt");
    // A line of three commands that it titled `Ran ls, test, echo`, and one that it titled `Ran ls` where the line began with `cat`.
    let plan = live("devin-2026-12-11-plan-mode-approve", VendorId::Devin);
    assert_eq!(title_of(&plan, "T1"), "ls -la /tmp/work && test -e /tmp/work/PLAN_CHECK.txt && echo \"PLAN_CHECK.txt EXISTS\" || echo \"PLAN_CHECK.txt does not exist\"");
    assert_eq!(title_of(&plan, "T5"), "cat /tmp/work/PLAN_CHECK.txt && ls -la /tmp/work");
    // A session that is loaded again tells the call the same way, and the row is the same.
    assert_eq!(title_of(&loaded("devin-2026-12-11-history", VendorId::Devin), "T1"), "echo done");
}

#[cfg(feature = "gui")]
#[test]
fn the_row_of_a_devin_command_says_ran_and_the_command_with_its_argument() {
    assert_eq!(row_says(&live("devin-2026-12-11-edit", VendorId::Devin), "T3"), ("Ran".to_string(), "rm /tmp/work/a.txt".to_string()));
}

/// The first frame of a call that runs Python as Hermes Agent sends it: kind `execute`, a title, and words that hold the code in a fence.
fn python_frame(title: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": "T1", "title": title, "kind": "execute", "locations": [],
        "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// The title that the card of Hermes Agent gives a frame, where it reads the frame at all.
fn hermes_reads(frame: &Value) -> Option<String> {
    match VendorId::Hermes.spec().acp_quirks.helper_frame(frame, None)? {
        HelperFrame::Said { update, .. } => update["title"].as_str().map(str::to_string),
        other => panic!("a call that runs Python is no helper's frame: {other:?}"),
    }
}

#[test]
fn a_call_of_hermes_that_runs_python_is_called_by_the_first_line_of_its_code_and_not_by_the_name_of_its_tool() {
    // `execute_code: import os, subprocess cwd = "/tmp/work" print("cwd:", ...` and `execute_code: lines = open('big.txt').read().splitlines() print('total lines:', len(lines))...`
    // are the agent's own titles of two real calls; the code of each is in the text of its first frame.
    assert_eq!(title_of(&live("hermes-0.23.2-execute-code-and-read", VendorId::Hermes), "T1"), "import os, subprocess");
    assert_eq!(title_of(&live("hermes-1.0.0-edit", VendorId::Hermes), "T8"), "lines = open('big.txt').read().splitlines()");
}

#[test]
fn the_first_line_of_the_code_is_the_first_of_its_fence_that_has_anything_in_it() {
    let words = "Running Python helper script:\n\n```python\n\n  import os, subprocess  \n\ncwd = \"/tmp/work\"\n```";
    assert_eq!(hermes_reads(&python_frame("execute_code: import os, subprocess cwd = ...", words)).as_deref(), Some("import os, subprocess"));
    // A fence that is never closed is read to its end.
    assert_eq!(hermes_reads(&python_frame("execute_code: x = 1 ...", "```python\nx = 1\ny = 2")).as_deref(), Some("x = 1"));
    // Where the frame has no fence, or a fence with nothing in it, the title is the agent's own without the name of its tool.
    assert_eq!(hermes_reads(&python_frame("execute_code: print(1)", "Running Python helper script:")).as_deref(), Some("print(1)"));
    assert_eq!(hermes_reads(&python_frame("execute_code:   print(1)  ", "```python\n\n   \n```")).as_deref(), Some("print(1)"));
}

#[test]
fn a_frame_that_only_looks_like_a_call_that_runs_python_is_left_as_it_came() {
    let words = "```python\nprint(1)\n```";
    // Another kind of call, and a later frame of the call.
    let mut other_kind = python_frame("execute_code: print(1)", words);
    other_kind["kind"] = json!("read");
    let mut later = python_frame("execute_code: print(1)", words);
    later["sessionUpdate"] = json!("tool_call_update");
    // Nothing after the name of the tool, a line break in what follows it, and names that are not the tool's.
    let frames = [
        other_kind,
        later,
        python_frame("execute_code:", words),
        python_frame("execute_code:   ", words),
        python_frame("execute_code: a\nb", words),
        python_frame("run_code: print(1)", words),
        python_frame("Execute_code: print(1)", words),
    ];
    for frame in frames {
        assert_eq!(hermes_reads(&frame), None, "{frame}");
    }
}

/// The lines that a row printed.
fn printed(rig: &Rig, id: &str) -> Vec<String> {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
    row.details.iter().chain(row.whole.iter()).filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect()
}

#[test]
fn a_search_of_hermes_that_found_nothing_prints_no_json_and_one_that_failed_prints_its_message() {
    let rig = live("hermes-0.23.2-search-run-read-write", VendorId::Hermes);
    // `{"total_count": 0}`: nothing was found, which the row says itself (`No results`).
    let found_none = printed(&rig, "T2");
    assert!(found_none.iter().all(|line| !line.contains("total_count")), "{found_none:?}");
    // `{"total_count": 0, "error": "Search failed: rg: regex parse error: ..."}`: the message of the error, and none of the JSON round it.
    let failed = printed(&rig, "T1");
    assert!(failed.iter().any(|line| line.starts_with("Search failed: rg: regex parse error")), "{failed:?}");
    assert!(failed.iter().all(|line| !line.contains("total_count")), "{failed:?}");
}

/// The update that ends a search of files, as Hermes Agent sends it: the kind `search`, a status, and one text.
fn search_update(status: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "kind": "search", "status": status, "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// What the card says the words of an update are, where it says anything: the text of its first block.
fn hermes_unmarked(update: &Value) -> Option<String> {
    let said = VendorId::Hermes.spec().acp_quirks.result_without_marks(update)?;
    said["content"].as_array()?.first().map(|block| block["content"]["text"].as_str().unwrap_or_default().to_string())
}

#[test]
fn an_answer_of_a_search_of_files_is_cut_only_where_it_is_the_one_that_says_nothing_or_the_error() {
    // Nothing found: no block is left.
    let none = VendorId::Hermes.spec().acp_quirks.result_without_marks(&search_update("completed", "{\"total_count\": 0}"));
    assert_eq!(none.map(|said| said["content"].clone()), Some(json!([])));
    // The error is the message and not the JSON that holds it.
    let failed = search_update("failed", "{\"total_count\": 0, \"error\": \"Search failed: rg: bad\"}");
    assert_eq!(hermes_unmarked(&failed).as_deref(), Some("Search failed: rg: bad"));
    // Hits, which no real run has shown, and shapes that only look like the answer stay as they came.
    for words in [
        "{\"total_count\": 2, \"matches\": []}",
        "{\"total_count\": 0, \"matches\": []}",
        "{\"total_count\": 0, \"error\": \"  \"}",
        "{\"total_count\": 0, \"error\": 3}",
        "{\"total_count\": \"0\"}",
        "{\"count\": 0}",
        "[0]",
        "total_count 0",
    ] {
        assert_eq!(VendorId::Hermes.spec().acp_quirks.result_without_marks(&search_update("completed", words)), None, "{words}");
    }
    // The same words from a call of another kind are that call's own.
    let mut other = search_update("completed", "{\"total_count\": 0}");
    other["kind"] = json!("other");
    assert_eq!(VendorId::Hermes.spec().acp_quirks.result_without_marks(&other), None);
}
