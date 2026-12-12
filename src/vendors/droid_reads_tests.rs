//! What Droid's card leaves out of the first frame of a read that a loaded session tells (`droid_reads`). The frames are the real ones of Droid 1.25.0 (`droid-2026-12-10-history` and
//! `droid-2026-12-10-history-reopen`, the scratch folder written `/tmp/work`).

use super::*;
use serde_json::json;

/// The first frame of the read as a session that is told again says it: ended, with the path as its only words.
fn loaded() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "T1", "title": "Read hello.txt", "kind": "read",
        "locations": [{"path": "/tmp/work/hello.txt"}], "name": "Read", "status": "completed",
        "rawInput": {"file_path": "/tmp/work/hello.txt"},
        "content": [{"type": "content", "content": {"type": "text", "text": "/tmp/work/hello.txt"}}]
    })
}

/// The same frame as the live call says it: not ended yet.
fn live() -> Value {
    let mut frame = loaded();
    frame["status"] = json!("pending");
    frame
}

#[test]
fn the_first_frame_of_a_read_that_ended_loses_the_block_that_is_only_its_path() {
    let said = without_its_path(&loaded()).expect("the path is left out");
    assert_eq!(said["content"], json!([]));
    // Nothing else of the frame is touched.
    let mut like = loaded();
    like["content"] = json!([]);
    assert_eq!(said, like);
}

#[test]
fn a_read_that_is_still_pending_is_left_as_it_was_said() {
    assert_eq!(without_its_path(&live()), None);
}

#[test]
fn a_failed_read_that_names_only_the_path_loses_it_too() {
    let mut frame = loaded();
    frame["status"] = json!("failed");
    assert_eq!(without_its_path(&frame).expect("left out")["content"], json!([]));
}

#[test]
fn the_path_is_found_by_the_places_of_the_call_or_by_the_file_of_its_input() {
    let mut by_input = loaded();
    by_input.as_object_mut().expect("an object").remove("locations");
    assert_eq!(without_its_path(&by_input).expect("by the input")["content"], json!([]));
    let mut by_place = loaded();
    by_place["rawInput"] = json!({});
    assert_eq!(without_its_path(&by_place).expect("by the place")["content"], json!([]));
    let mut by_path_key = loaded();
    by_path_key.as_object_mut().expect("an object").remove("locations");
    by_path_key["rawInput"] = json!({"path": "/tmp/work/hello.txt"});
    assert_eq!(without_its_path(&by_path_key).expect("by the key `path`")["content"], json!([]));
    // The path with a line break after it is the same path.
    let mut spaced = loaded();
    spaced["content"][0]["content"]["text"] = json!("/tmp/work/hello.txt\n");
    assert_eq!(without_its_path(&spaced).expect("trimmed")["content"], json!([]));
}

#[test]
fn only_the_block_that_is_the_path_goes_and_every_other_block_stays() {
    let mut frame = loaded();
    frame["content"] = json!([
        {"type": "content", "content": {"type": "text", "text": "/tmp/work/hello.txt"}},
        {"type": "content", "content": {"type": "text", "text": "hello from the fixture\nsecond line"}},
        {"type": "diff", "path": "/tmp/work/hello.txt", "oldText": null, "newText": "x"}
    ]);
    let said = without_its_path(&frame).expect("the path goes");
    assert_eq!(said["content"], json!([frame["content"][1].clone(), frame["content"][2].clone()]));
}

#[test]
fn words_that_are_more_than_the_path_or_another_path_are_the_agents_own() {
    for text in ["/tmp/work/hello.txt:1", "File: /tmp/work/hello.txt", "/tmp/work/other.txt", "hello from the fixture", "", "  "] {
        let mut frame = loaded();
        frame["content"][0]["content"]["text"] = json!(text);
        assert_eq!(without_its_path(&frame), None, "{text:?}");
    }
}

#[test]
fn a_frame_that_is_not_the_beginning_of_a_read_is_left_alone() {
    // Another kind of call, with the same words.
    let mut edit = loaded();
    edit["kind"] = json!("edit");
    assert_eq!(without_its_path(&edit), None);
    // An update of the call, which is not its beginning.
    let mut update = loaded();
    update["sessionUpdate"] = json!("tool_call_update");
    assert_eq!(without_its_path(&update), None);
    // No kind, no status.
    let mut bare = loaded();
    bare.as_object_mut().expect("an object").remove("kind");
    assert_eq!(without_its_path(&bare), None);
    let mut open = loaded();
    open.as_object_mut().expect("an object").remove("status");
    assert_eq!(without_its_path(&open), None);
}

#[test]
fn a_frame_with_no_paths_or_a_content_that_is_not_a_list_of_blocks_is_left_alone() {
    let mut nowhere = loaded();
    nowhere.as_object_mut().expect("an object").remove("locations");
    nowhere.as_object_mut().expect("an object").remove("rawInput");
    assert_eq!(without_its_path(&nowhere), None);
    let mut empty_place = loaded();
    empty_place["locations"] = json!([{"path": ""}, {"path": 7}, {}]);
    empty_place["rawInput"] = json!({"file_path": "  ", "path": null});
    assert_eq!(without_its_path(&empty_place), None);
    for content in [json!(null), json!("/tmp/work/hello.txt"), json!({"type": "content"}), json!([null, 3, "x", {}])] {
        let mut odd = loaded();
        odd["content"] = content.clone();
        assert_eq!(without_its_path(&odd), None, "{content}");
    }
    let mut no_content = loaded();
    no_content.as_object_mut().expect("an object").remove("content");
    assert_eq!(without_its_path(&no_content), None);
    // A block of another type that holds the same words is not the path.
    let mut resource = loaded();
    resource["content"] = json!([{"type": "content", "content": {"type": "resource_link", "text": "/tmp/work/hello.txt"}}]);
    assert_eq!(without_its_path(&resource), None);
    assert_eq!(without_its_path(&Value::Null), None);
}
