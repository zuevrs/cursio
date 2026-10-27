//! Tests only (fix102 s3): the settings files of the agents, read with a hostile eye. They are written by other programs and by
//! hand, and an installer is the one place where Cursio edits what another program will run: a file of the wrong shape must never
//! make it panic, what it writes must be a valid file, a second install must find nothing to change, and taking Cursio's hooks out
//! must leave a valid file too.

use crate::testkit::mutate;
use serde_json::{Value, json};

type Added = Result<Option<(String, Vec<&'static str>)>, String>;
type Removed = Result<Option<(String, Vec<String>)>, String>;
type Add = fn(Option<&str>) -> Added;
type Remove = fn(Option<&str>) -> Removed;

/// Every installer that writes JSON, by the agent it is for.
fn installers() -> Vec<(&'static str, Add, Remove)> {
    vec![
        ("claude", crate::vendors::claude::claude_add, crate::vendors::claude::claude_remove),
        ("gemini", crate::vendors::gemini::gemini_add, crate::vendors::gemini::gemini_remove),
        ("cursor", crate::vendors::cursor::cursor_add, crate::vendors::cursor::cursor_remove),
        ("grok", crate::vendors::grok::grok_add, crate::vendors::grok::grok_remove),
        ("codex", crate::codex_hooks::add, crate::codex_hooks::remove),
    ]
}

/// What an installer says it would write for a new file, as a value.
fn own_file(add: Add) -> Value {
    let (text, _) = add(None).expect("a new file is made").expect("it has something in it");
    serde_json::from_str(&text).expect("what is written is JSON")
}

/// Files that are valid JSON and are not what an agent writes: the wrong kind of value in each place that an installer reads or
/// puts a value in, and the empty and the broken ones.
fn odd_files(events: &[String]) -> Vec<String> {
    let kinds: Vec<Value> = vec![
        json!("x"),
        json!(1),
        json!(null),
        json!(true),
        json!([]),
        json!({}),
        json!([1, "a", null, [], {}, [[]]]),
        json!([{ "hooks": 5 }, { "hooks": "x" }, { "hooks": null }]),
        json!([{ "hooks": [1, null, "c", [], { "command": 5 }, { "command": null }, { "command": { "a": 1 } }, { "command": ["a"] }] }]),
        json!([{ "command": 5 }, { "type": "command" }, { "type": 3, "command": "x" }]),
    ];
    let mut files: Vec<String> = vec![
        "".into(),
        "   \n".into(),
        "null".into(),
        "[]".into(),
        "\"text\"".into(),
        "1".into(),
        "{".into(),
        "{\"hooks\": {\"Stop\": [".into(),
        "{} {}".into(),
        "\u{feff}{}".into(),
        "{\"hooks\": {\"\": [], \"a\\nb\": [{\"hooks\": []}], \"\\u0000\": null}}".into(),
    ];
    for value in &kinds {
        files.push(json!({ "hooks": value }).to_string());
        files.push(json!({ "statusLine": value, "mcpServers": value, "notify": value, "version": value }).to_string());
        for event in events {
            files.push(json!({ "hooks": { event.as_str(): value } }).to_string());
        }
    }
    files
}

#[test]
fn a_settings_file_of_the_wrong_shape_never_makes_an_installer_panic_and_what_it_writes_is_a_valid_file_that_a_second_install_leaves_alone() {
    let mut tried = 0;
    let mut wrote = 0;
    for (agent, add, remove) in installers() {
        let events: Vec<String> = own_file(add)["hooks"].as_object().map(|hooks| hooks.keys().cloned().collect()).unwrap_or_default();
        assert!(!events.is_empty(), "{agent}: it hooks some events");
        for file in odd_files(&events) {
            tried += 1;
            let added = std::panic::catch_unwind(|| add(Some(&file))).unwrap_or_else(|_| panic!("{agent}: adding panicked on {file}"));
            if let Ok(Some((written, _))) = added {
                wrote += 1;
                let value: Value = serde_json::from_str(&written)
                    .unwrap_or_else(|error| panic!("{agent}: it wrote what is not JSON ({error}) from {file}:\n{written}"));
                assert!(value.is_object(), "{agent}: it wrote what is not an object from {file}:\n{written}");
                // Installing again finds Cursio's hooks and changes nothing.
                match add(Some(&written)) {
                    Ok(None) => {}
                    other => panic!("{agent}: a second install of\n{written}\nsaid {other:?} (first file {file})"),
                }
                // And taking them out leaves a valid file.
                let removed =
                    std::panic::catch_unwind(|| remove(Some(&written))).unwrap_or_else(|_| panic!("{agent}: removing panicked on {written}"));
                if let Ok(Some((left, _))) = removed {
                    let left: Value = serde_json::from_str(&left).unwrap_or_else(|error| panic!("{agent}: removing left what is not JSON ({error}) of {written}:\n{left}"));
                    assert!(left.is_object(), "{agent}: removing left what is not an object");
                }
            }
            let removed = std::panic::catch_unwind(|| remove(Some(&file))).unwrap_or_else(|_| panic!("{agent}: removing panicked on {file}"));
            if let Ok(Some((left, _))) = removed {
                assert!(serde_json::from_str::<Value>(&left).is_ok(), "{agent}: removing left what is not JSON from {file}:\n{left}");
            }
        }
    }
    assert!(tried >= 5 * 40, "{tried} files were tried");
    assert!(wrote >= 5 * 10, "only {wrote} of them were written into: the odd files are refused too often to say anything");
}

#[test]
fn the_installers_are_given_what_a_stranger_might_have_put_in_the_file_byte_by_byte() {
    let mut corpus: Vec<Vec<u8>> = Vec::new();
    for (_, add, _) in installers() {
        let (own, _) = add(None).unwrap().unwrap();
        // Cursio's own file, and the same among the settings of a person.
        let mut mine: Value = serde_json::from_str(&own).unwrap();
        mine["model"] = json!("opus");
        mine["env"] = json!({ "A": "b" });
        corpus.push(own.into_bytes());
        corpus.push(mine.to_string().into_bytes());
    }
    mutate::run("installers", &corpus, 6_000, 0x0125_7a11, |input| {
        let Ok(text) = std::str::from_utf8(input) else { return };
        for (agent, add, remove) in installers() {
            if let Ok(Some((written, _))) = add(Some(text)) {
                assert!(serde_json::from_str::<Value>(&written).is_ok(), "{agent}: it wrote what is not JSON:\n{written}");
            }
            if let Ok(Some((left, _))) = remove(Some(text)) {
                assert!(serde_json::from_str::<Value>(&left).is_ok(), "{agent}: removing left what is not JSON:\n{left}");
            }
        }
    });
}

#[test]
fn codexs_notify_line_is_cut_out_only_when_what_is_left_is_valid_and_is_the_same_file_less_the_line() {
    let ours = "notify = [\"sh\", \"-c\", \"[ -z \\\"$CURSIO_BIN\\\" ] || \\\"$CURSIO_BIN\\\" hook codex\"]";
    let corpus: Vec<Vec<u8>> =
        [format!("model = \"x\"\n{ours}\n[tui]\nstatus = true\n"), format!("{ours}\n"), "model = \"x\"\n".to_string(), format!("[a]\n{ours}\n")]
            .into_iter()
            .map(String::into_bytes)
            .collect();
    mutate::run("codex notify", &corpus, 4_000, 0x70_91, |input| {
        let Ok(text) = std::str::from_utf8(input) else { return };
        let Ok(Some(left)) = crate::vendors::codex::codex_remove(Some(text)) else { return };
        let before: toml::Table = toml::from_str(text).expect("it was read before it was cut");
        let after: toml::Table = toml::from_str(&left).unwrap_or_else(|error| panic!("what is left is not TOML ({error}):\n{left}"));
        let mut expected = before;
        expected.remove("notify");
        assert_eq!(after, expected, "the file less its `notify` and nothing else:\n{text}\n--- became ---\n{left}");
    });
}

#[test]
fn a_file_with_comments_in_it_is_read_without_a_panic_and_one_without_is_read_as_it_is() {
    let corpus: Vec<Vec<u8>> = [
        "{\n  // a comment\n  \"mcp\": {\"a\": {\"url\": \"http://x/y\", /* two */ \"n\": [1,2,],},},\n}\n",
        "{\"a\": \"// not a comment\", \"b\": \"/* nor this */\", \"c\": [1, 2, 3]}",
        "{ \"x\": 1 /* open",
        "// only a comment",
        "{\"s\": \"quote \\\" // inside\"}",
    ]
    .iter()
    .map(|text| text.as_bytes().to_vec())
    .collect();
    mutate::run("jsonc", &corpus, 8_000, 0x15_0c, |input| {
        let Ok(text) = std::str::from_utf8(input) else { return };
        let lenient = crate::mcp_setup::parse_lenient(text);
        // What is plain JSON is what it says, with no comment found in it: nothing of a string is taken for one.
        if let Ok(strict) = serde_json::from_str::<Value>(text) {
            match lenient {
                Ok((value, had_comments)) => assert!(value == strict && !had_comments, "{text:?} read as {value}, comments {had_comments}"),
                Err(error) => panic!("{text:?} is JSON and the lenient reading says {error}"),
            }
        }
    });
}
