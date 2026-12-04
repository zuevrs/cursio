//! `structuredContent` of an answer is an object whenever the text of the answer is JSON (b5378). Gemini CLI 0.68.0 fills `structuredContent` in from any text that parses as
//! JSON, and its own schema wants an object there: `pane_list`, `tab_list`, `agent_list` and `machines` print a list with `--json`, so every call of them failed on its side with
//! `Invalid input: expected record, received array` (a real run, the server's own answer of that call was `{"content":[{"type":"text","text":"[]"}],"isError":false}`). The server gives
//! the list as an object beside its text, and the text stays as the program printed it.

use super::*;
use crate::mcp::spec_table::{self, faults};

/// What the program of a tool prints, and the key that its list is held under in the object that `structuredContent` is.
const LISTS: [(&str, &str); 5] = [("pane_list", "panes"), ("tab_list", "tabs"), ("agent_list", "agents"), ("machines", "machines"), ("worktree_list", "worktrees")];

#[test]
fn a_tool_whose_program_prints_a_list_answers_with_an_object_that_holds_it_and_the_text_as_it_was() {
    for (tool, key) in LISTS {
        for printed in ["[]", r#"[{"pane":1,"state":"working"},{"pane":2,"state":"done"}]"#] {
            let fake = Fake::saying(printed);
            let answer = call_tool(&server(&Options::default(), &fake), tool, json!({}));
            let result = &answer["result"];
            assert_eq!(text_of(&answer), printed, "{tool}: the text is what the program printed, left as it was");
            assert_eq!(result["isError"], false, "{tool}: {answer}");
            let held: Value = serde_json::from_str(printed).unwrap();
            assert_eq!(result["structuredContent"], json!({ key: held }), "{tool}: a list is held in an object, under `{key}`: {answer}");
            let found = faults(spec_table::RESULT, result);
            assert!(found.is_empty(), "{tool}: {found:?}");
        }
    }
}

#[test]
fn a_text_that_is_an_object_or_not_json_is_left_as_the_one_text_it_was() {
    let fake = Fake::saying(r#"{"pane":3,"agent":"codex"}"#);
    let answer = call_tool(&server(&Options::default(), &fake), "pane_whoami", json!({}));
    assert!(answer["result"].get("structuredContent").is_none(), "a client that parses an object gets an object, and the server adds nothing: {answer}");
    let fake = Fake::saying("pane 4 is working");
    let answer = call_tool(&server(&Options::default(), &fake), "pane_list", json!({}));
    assert!(answer["result"].get("structuredContent").is_none(), "words are no JSON: {answer}");
    assert_eq!(text_of(&answer), "pane 4 is working");
    // A program that failed says why in words, and a failure that is a list is still an object for a client that checks it.
    let fake = Fake::giving(|_| outcome(1, "", "[\"it broke\"]"));
    let answer = call_tool(&server(&Options::default(), &fake), "pane_list", json!({}));
    assert_eq!(answer["result"]["isError"], true, "{answer}");
    assert!(answer["result"]["structuredContent"].is_object(), "{answer}");
}

#[test]
fn a_tool_that_has_no_list_word_holds_a_value_that_is_no_object_under_result() {
    assert_eq!(held_as("pane_list"), "panes");
    assert_eq!(held_as("worktree_list"), "worktrees");
    assert_eq!(held_as("machines"), "machines");
    assert_eq!(held_as("_list"), "result", "no noun in front of the ending");
    assert_eq!(held_as("pane_read"), "result");
    assert_eq!(held_as(""), "result");
    let given = with_object_structured(said("42", false), "pane_count");
    assert_eq!(given["structuredContent"], json!({"result": 42}), "{given}");
    let given = with_object_structured(said("\"quoted\"", false), "pane_read");
    assert_eq!(given["structuredContent"], json!({"result": "quoted"}), "{given}");
    let given = with_object_structured(said("null", false), "pane_read");
    assert_eq!(given["structuredContent"], json!({"result": null}), "{given}");
    // One that has its own is not replaced, and a picture has no text to hold.
    let own = json!({"content": [{"type": "text", "text": "[1]"}], "isError": false, "structuredContent": {"mine": 1}});
    assert_eq!(with_object_structured(own.clone(), "pane_list"), own);
    let picture = json!({"content": [{"type": "image", "data": "AAAA", "mimeType": "image/png"}], "isError": false});
    assert_eq!(with_object_structured(picture.clone(), "screen_screenshot"), picture);
}

/// The arguments that make a call of `tool` whole: the ones it needs, from a seed of plausible values (a call that is wrong is answered in words, which is no JSON and holds nothing).
fn arguments_for(tool: &Tool) -> Value {
    let seed = json!({
        "pane": "2", "text": "ls", "keys": ["enter"], "command": "claude", "prompt": "hi", "tab": "1", "url": "https://example.com", "ref": 1, "choice": "ok",
        "key": "Enter", "to": "down", "javascript": "1+1", "action": "back", "name": "task", "path": "src/main.rs", "message": "fix", "paths": ["src/main.rs"],
        "title": "Fix", "window": 1, "x": 10, "y": 20, "from_x": 10, "from_y": 20, "to_x": 30, "to_y": 40, "lines": 5,
    });
    let mut given = serde_json::Map::new();
    for arg in tool.args.iter().filter(|arg| arg.need) {
        if let Some(value) = seed.get(arg.name) {
            given.insert(arg.name.to_string(), value.clone());
        }
    }
    Value::Object(given)
}

#[test]
fn whatever_a_tool_prints_a_text_that_is_json_has_an_object_in_structured_content_and_any_other_text_has_none() {
    let all = Options::parse(&words(&["--all"])).unwrap();
    let printed_kinds = ["[]", "[1,2,3]", r#"[{"a":1}]"#, r#"{"a":1}"#, "42", "true", "null", r#""quoted""#, "all good", "a line\nand another"];
    let mut object_kinds = 0;
    for printed in printed_kinds {
        let fake = Fake::saying(printed);
        let door = server(&all, &fake);
        for tool in all_tools(&all) {
            let answer = call_tool(&door, tool.name, arguments_for(&tool));
            let Some(result) = answer.get("result") else { continue };
            let found = faults(spec_table::RESULT, result);
            assert!(found.is_empty(), "{} after `{printed}`: {found:?}", tool.name);
            let text = result["content"][0]["text"].as_str().filter(|_| result["content"][0]["type"] == "text");
            match text.map(serde_json::from_str::<Value>) {
                // JSON that is not an object: an object has to hold it. JSON that is one: the client's own parse of it is an object, and the answer needs nothing.
                Some(Ok(parsed)) if !parsed.is_object() => {
                    assert!(result["structuredContent"].is_object(), "{} printed `{printed}` and its answer has none that is an object: {answer}", tool.name);
                    object_kinds += 1;
                }
                Some(Ok(_)) => assert!(result.get("structuredContent").is_none_or(Value::is_object), "{} after `{printed}`: {answer}", tool.name),
                _ => assert!(result.get("structuredContent").is_none(), "{} printed words and its answer holds a value: {answer}", tool.name),
            }
        }
    }
    assert!(object_kinds >= 10, "{object_kinds} answers were JSON that is no object: the pin looked at tools that answer it");
}
