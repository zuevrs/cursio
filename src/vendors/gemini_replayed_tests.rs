//! What a Gemini CLI session that is loaded again says of its calls, told from the chat file of the session (`gemini_replayed`), and which files are opened to say it.
//!
//! The frames are the ones that a real Gemini CLI 0.73.0 sent on 2026-12-12 (the ids, the display names, the kinds and the shape of each call; the live window's and the loaded window's, side by side), and the chat
//! file is made by the test in a home of its own in the shape that the same run was SEEN to write (a header, a record for each message, and for a message with calls the `toolCalls` listed again each time one of
//! them changes: first `scheduled`, then `success` with its `result`). The folder, the file names and the words are made up. The program is not run, and nothing of a person's own home is read.

use super::{printed_of, told_in};
use crate::vendors::gemini_sessions::opened_in_test;
use crate::vendors::session_picks_fixture::place;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const SESSION: &str = "60a7ae10-134c-4b7c-a801-3db4478030da";
const READ: &str = "read_file__read_file_1797044996809_0";
const SHELL: &str = "run_shell_command__run_shell_command_1797044996835_1";
const WRITE: &str = "write_file__write_file_1797044996837_2";

fn header(id: &str) -> String {
    json!({"sessionId": id, "projectHash": "0".repeat(64), "startTime": "2026-12-12T03:09:40.000Z", "lastUpdated": "2026-12-12T03:09:40.000Z", "kind": "main"}).to_string()
}

fn user(text: &str) -> String {
    json!({"id": "u1", "timestamp": "2026-12-12T03:09:41.000Z", "type": "user", "content": [{"text": text}]}).to_string()
}

/// The program's own record of a message of its answer, with the calls it lists.
fn answer(calls: Vec<Value>) -> String {
    json!({"id": "g1", "timestamp": "2026-12-12T03:09:56.000Z", "type": "gemini", "model": "gemini-3-flash-preview", "thoughts": [], "tokens": {"input": 1}, "content": "", "toolCalls": calls}).to_string()
}

/// A call as the program lists it when it is scheduled: the tool, what the model gave it, no result.
fn scheduled(id: &str, name: &str, display: &str, args: Value) -> Value {
    json!({"id": id, "name": name, "args": args, "description": "The tool's own long description.", "displayName": display, "renderOutputAsMarkdown": true, "status": "scheduled", "timestamp": "2026-12-12T03:09:56.856Z"})
}

/// The same call when it ended well: with the answer that the model was given.
fn done(id: &str, name: &str, display: &str, args: Value, output: &str) -> Value {
    json!({
        "id": id, "name": name, "args": args, "description": "short", "displayName": display, "renderOutputAsMarkdown": true, "status": "success", "timestamp": "2026-12-12T03:09:56.992Z",
        "result": [{"functionResponse": {"id": id, "name": name, "response": {"output": output}}}], "resultDisplay": ""
    })
}

fn shell_answer(printed: &str) -> String {
    format!("<untrusted_context>\nOutput: {printed}\nProcess Group PGID: 35743\n</untrusted_context>")
}

/// A home of the program with one project, `work`, and the files of its login that a reader of a chat has no business with.
struct Home {
    gemini: PathBuf,
    work: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let base = crate::os_fs::canonical(place(name)).expect("the scratch folder is there");
        let (work, gemini) = (base.join("projects/wo-gemini-call"), base.join("person/.gemini"));
        for folder in [&work, &gemini.join("tmp/wo-gemini-call/chats")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(gemini.join("projects.json"), json!({"projects": {work.to_string_lossy(): "wo-gemini-call"}}).to_string()).unwrap();
        std::fs::write(gemini.join("tmp/wo-gemini-call/.project_root"), work.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(gemini.join("oauth_creds.json"), r#"{"access_token":"made-up"}"#).unwrap();
        std::fs::write(gemini.join("google_accounts.json"), r#"{"active":"made-up@example.com"}"#).unwrap();
        std::fs::write(gemini.join("settings.json"), r#"{"security":{"auth":"made-up"}}"#).unwrap();
        Home { gemini, work }
    }

    /// A chat file of the session, named as the program names one: a time, and the first eight of the id at the end.
    fn chat(&self, hour: &str, id: &str, lines: &[String]) -> PathBuf {
        let file = self.gemini.join("tmp/wo-gemini-call/chats").join(format!("session-2026-12-12T{hour}-{}.jsonl", &id[..8]));
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    /// The three calls of the real run, as the chat file keeps them once they ended: a read of a file named by its whole path, a command, and a write of a file named by its name.
    fn three_calls(&self) -> Vec<String> {
        let hello = self.work.join("hello.txt").to_string_lossy().into_owned();
        let args = [json!({"file_path": hello}), json!({"command": "echo done", "description": "Echo the word done"}), json!({"content": "ok", "file_path": "out.txt"})];
        let names = [(READ, "read_file", "ReadFile"), (SHELL, "run_shell_command", "Shell"), (WRITE, "write_file", "WriteFile")];
        let output = [
            "hello from the scratch folder\n".to_string(),
            shell_answer("done"),
            format!("Successfully created and wrote to new file: {}. Here is the updated code:\nok\n", self.work.join("out.txt").display()),
        ];
        let now: Vec<Value> = names.iter().zip(&args).zip(&output).map(|(((id, name, display), args), out)| done(id, name, display, args.clone(), out)).collect();
        let before: Vec<Value> = names.iter().zip(&args).map(|((id, name, display), args)| scheduled(id, name, display, args.clone())).collect();
        vec![header(SESSION), user("<session_context>\nA made-up day.\n</session_context>"), user("Read hello.txt, run echo done, write out.txt."), answer(before), answer(now)]
    }

    fn told(&self, frame: &Value) -> Option<Value> {
        told_in(&self.gemini, &self.work, SESSION, frame)
    }
}

/// What `session/load` of a real 0.73.0 told for each of the three calls: the call, already ended, by its display name.
fn replay_of(id: &str) -> Value {
    let (title, kind, content) = match id {
        READ => ("ReadFile", "read", json!([])),
        SHELL => ("Shell", "execute", json!([])),
        _ => ("WriteFile", "edit", json!([{"type": "diff", "path": "out.txt", "oldText": "", "newText": "ok\n"}])),
    };
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "status": "completed", "title": title, "content": content, "kind": kind})
}

#[test]
fn a_loaded_read_a_command_and_a_write_are_told_as_the_live_window_told_them() {
    let home = Home::new("gemini-replayed-three");
    home.chat("03-09", SESSION, &home.three_calls());
    let hello = home.work.join("hello.txt").to_string_lossy().into_owned();
    let out = home.work.join("out.txt").to_string_lossy().into_owned();

    // Live: `title: hello.txt`, `locations: [{path: the whole path}]`, which the card says as `Read` and the path.
    let read = home.told(&replay_of(READ)).expect("the file keeps the call");
    assert_eq!((read["title"].as_str(), read["locations"][0]["path"].as_str(), read["kind"].as_str(), read["status"].as_str()), (Some("hello.txt"), Some(hello.as_str()), Some("read"), Some("completed")));
    assert_eq!(read["content"], json!([]), "the live read said no words either");

    // Live: `title: echo done` and the printed words, `done`, as the content of the end: the wrapper that the program gave its model is not part of it.
    let shell = home.told(&replay_of(SHELL)).expect("the file keeps the call");
    assert_eq!(shell["title"], "echo done");
    assert_eq!(shell["content"], json!([{"type": "content", "content": {"type": "text", "text": "done"}}]));

    // Live: `Writing to out.txt` and a diff with the whole path of the file; the replay said the name that the model gave.
    let write = home.told(&replay_of(WRITE)).expect("the file keeps the call");
    assert_eq!(write["title"], "Writing to out.txt");
    assert_eq!(write["content"], json!([{"type": "diff", "path": out, "oldText": "", "newText": "ok\n"}]));
    assert_eq!(write["locations"][0]["path"], out.as_str());
}

#[test]
fn a_file_that_the_model_named_by_its_whole_path_inside_the_folder_is_told_by_its_name_in_the_folder() {
    let home = Home::new("gemini-replayed-whole");
    let whole = home.work.join("src/lib.rs").to_string_lossy().into_owned();
    // A file outside the folder, by a whole path of this computer (on a PC the drive is in front of it: `/somewhere` alone is no whole path there and is taken for a name in the folder's drive).
    let elsewhere = crate::testkit::whole("/somewhere/else/notes.txt");
    let elsewhere = elsewhere.as_str();
    let mut lines = vec![header(SESSION)];
    lines.push(answer(vec![done(WRITE, "write_file", "WriteFile", json!({"content": "ok", "file_path": whole}), "ok")]));
    let other = "write_file__write_file_1797044996999_3";
    lines.push(answer(vec![done(other, "write_file", "WriteFile", json!({"content": "ok", "file_path": elsewhere}), "ok")]));
    home.chat("03-09", SESSION, &lines);
    let diff = |path: &str| json!({"sessionUpdate": "tool_call", "toolCallId": WRITE, "status": "completed", "title": "WriteFile", "kind": "edit", "content": [{"type": "diff", "path": path, "newText": "ok"}]});
    assert_eq!(home.told(&diff(&whole)).unwrap()["title"], "Writing to src/lib.rs");
    let mut outside = diff(elsewhere);
    outside["toolCallId"] = json!(other);
    let told = home.told(&outside).unwrap();
    assert_eq!(told["title"], format!("Writing to {elsewhere}"), "a file outside the folder is named by its whole path");
    assert_eq!(told["content"][0]["path"], elsewhere, "and a path that was whole is left as it was");
}

#[test]
fn the_words_that_a_command_printed_are_the_ones_between_the_wrapper_and_the_group_and_no_other_shape_says_any() {
    assert_eq!(printed_of(&shell_answer("done")), Some("done"));
    assert_eq!(printed_of(&shell_answer("one\ntwo\n\nthree  \n")), Some("one\ntwo\n\nthree"), "lines and blank lines as they were; the end is trimmed");
    assert_eq!(printed_of(&shell_answer("   ")), None, "a command that printed nothing says nothing");
    assert_eq!(printed_of(&shell_answer("")), None);
    assert_eq!(printed_of(&shell_answer("(empty)")), None, "the program's word for no output is no output");
    // A shape that was not seen: other fields between the output and the group, a group that is no number, a wrapper that is not closed, words with no wrapper.
    assert_eq!(printed_of(&shell_answer("boom\nError: it failed\nExit Code: 1")), None);
    assert_eq!(printed_of("<untrusted_context>\nOutput: done\nProcess Group PGID: none\n</untrusted_context>"), None);
    assert_eq!(printed_of("<untrusted_context>\nOutput: done\nProcess Group PGID: 12"), None);
    assert_eq!(printed_of("Output: done\nProcess Group PGID: 12"), None);
    assert_eq!(printed_of("<untrusted_context>\nOutput: done\n</untrusted_context>"), None);
    assert_eq!(printed_of("done"), None);
}

#[test]
fn no_file_a_folder_without_a_row_and_a_file_of_another_session_leave_every_call_as_the_agent_told_it() {
    let home = Home::new("gemini-replayed-none");
    // No chat file at all.
    for id in [READ, SHELL, WRITE] {
        assert_eq!(home.told(&replay_of(id)), None, "{id}: the folder of chats is empty");
    }
    // A file of another session whose name ends alike: its header names another id, and nothing of it is read as this session's.
    let other = "60a7ae10-0000-4000-8000-000000000009";
    home.chat("03-09", other, &home.three_calls().iter().enumerate().map(|(at, line)| if at == 0 { header(other) } else { line.clone() }).collect::<Vec<_>>());
    assert_eq!(home.told(&replay_of(SHELL)), None);
    // A folder that the program has no row for, and a home that is not there.
    let third = home.work.parent().unwrap().join("third");
    assert_eq!(told_in(&home.gemini, &third, SESSION, &replay_of(READ)), None);
    assert_eq!(told_in(&home.gemini.join("nowhere"), &home.work, SESSION, &replay_of(READ)), None);
    // An id that is no name of a file asks for nothing and opens nothing.
    let _ = opened_in_test();
    assert_eq!(told_in(&home.gemini, &home.work, "../tmp", &replay_of(READ)), None);
    assert_eq!(opened_in_test(), Vec::<PathBuf>::new());
}

#[test]
fn two_files_of_one_session_are_read_the_later_one_and_the_older_is_not_opened() {
    let home = Home::new("gemini-replayed-twins");
    let first = home.chat("03-09", SESSION, &home.three_calls());
    // The history that was gone back to is a second file with the same ending; its record of the command is another command.
    let mut again = home.three_calls();
    let args = json!({"command": "echo again"});
    again.push(answer(vec![done(SHELL, "run_shell_command", "Shell", args, &shell_answer("again"))]));
    let second = home.chat("03-12", SESSION, &again);
    crate::os_fs::set_modified(&first, SystemTime::now() - Duration::from_secs(3600)).unwrap();
    crate::os_fs::set_modified(&second, SystemTime::now()).unwrap();
    let _ = opened_in_test();
    let told = home.told(&replay_of(SHELL)).unwrap();
    assert_eq!((told["title"].as_str(), told["content"][0]["content"]["text"].as_str()), (Some("echo again"), Some("again")), "the later file");
    let opened = opened_in_test();
    assert!(opened.contains(&second) && !opened.contains(&first), "the later one is read and the older one is not: {opened:?}");
}

#[test]
fn a_newer_file_that_ends_alike_but_names_another_session_is_passed_over_for_the_older_one_that_names_this() {
    let home = Home::new("gemini-replayed-alike");
    let ours = home.chat("03-09", SESSION, &home.three_calls());
    let alike = "60a7ae10-0000-4000-8000-00000000000a";
    let theirs = home.chat("04-00", alike, &[header(alike), answer(vec![done(SHELL, "run_shell_command", "Shell", json!({"command": "echo wrong"}), &shell_answer("wrong"))])]);
    crate::os_fs::set_modified(&ours, SystemTime::now() - Duration::from_secs(3600)).unwrap();
    crate::os_fs::set_modified(&theirs, SystemTime::now()).unwrap();
    let told = home.told(&replay_of(SHELL)).unwrap();
    assert_eq!((told["title"].as_str(), told["content"][0]["content"]["text"].as_str()), (Some("echo done"), Some("done")), "the words of the other session are not this one's");
}

#[test]
fn a_call_whose_result_never_came_is_told_by_what_the_model_gave_it_and_says_no_words_of_a_result() {
    let home = Home::new("gemini-replayed-unended");
    // The program ended in the middle of the calls: the record lists them as scheduled, with no result, and its last line is torn.
    let calls = vec![
        scheduled(READ, "read_file", "ReadFile", json!({"file_path": "hello.txt"})),
        scheduled(SHELL, "run_shell_command", "Shell", json!({"command": "sleep 600"})),
        scheduled(WRITE, "write_file", "WriteFile", json!({"content": "ok", "file_path": "out.txt"})),
    ];
    let mut lines = vec![header(SESSION), answer(calls)];
    lines.push(r#"{"id":"g2","type":"gemini","toolCalls":[{"id":"read_file__read_file_17970"#.to_string());
    home.chat("03-09", SESSION, &lines);
    let shell = home.told(&replay_of(SHELL)).unwrap();
    assert_eq!(shell["title"], "sleep 600");
    assert_eq!(shell["content"], json!([]), "no words of what it printed: it never said");
    let read = home.told(&replay_of(READ)).unwrap();
    let hello = home.work.join("hello.txt").to_string_lossy().into_owned();
    assert_eq!(read["locations"][0]["path"].as_str(), Some(hello.as_str()), "a file named by its name is under the folder of the Thread");
    assert_eq!(home.told(&replay_of(WRITE)).unwrap()["title"], "Writing to out.txt");
}

#[test]
fn a_command_that_printed_five_megabytes_carries_the_most_that_a_row_keeps_and_a_file_beyond_the_most_is_not_read() {
    let home = Home::new("gemini-replayed-flood");
    let flood = "x".repeat(5 << 20);
    let mut lines = home.three_calls();
    lines.push(answer(vec![done(SHELL, "run_shell_command", "Shell", json!({"command": "yes"}), &shell_answer(&flood))]));
    home.chat("03-09", SESSION, &lines);
    let told = home.told(&replay_of(SHELL)).unwrap();
    let text = told["content"][0]["content"]["text"].as_str().unwrap();
    assert_eq!((text.len(), told["title"].as_str()), (64 << 10, Some("yes")), "the head of it, to what the Thread keeps of the words of a call");
    assert_eq!(home.told(&replay_of(READ)).unwrap()["title"], "hello.txt", "and the other calls of the file are read");
    // A file larger than the reader takes is not read (a sparse file: nothing is written for its size).
    let big = Home::new("gemini-replayed-too-large");
    let file = big.chat("03-09", SESSION, &big.three_calls());
    std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(33 << 20).unwrap();
    assert_eq!(big.told(&replay_of(READ)), None);
}

#[test]
fn a_line_that_is_no_json_and_a_record_of_another_shape_are_passed_over_and_the_calls_around_them_are_read() {
    let home = Home::new("gemini-replayed-noise");
    let mut lines = vec![header(SESSION), "this line is no JSON at all".to_string(), json!({"$set": {"lastUpdated": "2026-12-12T03:10:00.000Z"}}).to_string()];
    lines.push(r#"{"id":"g0","type":"gemini","toolCalls":"not a list"}"#.to_string());
    lines.push(json!({"id": "g3", "type": "gemini", "toolCalls": [7, "x", {"id": 5}, {"name": "read_file"}, {"id": "../x", "name": "read_file"}]}).to_string());
    lines.push(answer(vec![done(SHELL, "run_shell_command", "Shell", json!({"command": "echo done"}), &shell_answer("done"))]));
    lines.push("{\"toolCalls\": [".to_string());
    home.chat("03-09", SESSION, &lines);
    let told = home.told(&replay_of(SHELL)).unwrap();
    assert_eq!((told["title"].as_str(), told["content"][0]["content"]["text"].as_str()), (Some("echo done"), Some("done")));
    assert_eq!(home.told(&replay_of(READ)), None, "a call that the file lists with no name and no id is no call");
    // A file whose first line is no JSON but whose second is the header is the session's.
    let late = Home::new("gemini-replayed-late-header");
    late.chat("03-09", SESSION, &["{torn".to_string(), header(SESSION), answer(vec![done(SHELL, "run_shell_command", "Shell", json!({"command": "echo done"}), &shell_answer("done"))])]);
    assert!(late.told(&replay_of(SHELL)).is_some());
}

#[test]
fn only_the_files_of_the_session_are_opened_and_never_the_login_or_the_settings_of_the_program() {
    let home = Home::new("gemini-replayed-opened");
    let file = home.chat("03-09", SESSION, &home.three_calls());
    let _ = opened_in_test();
    for id in [READ, SHELL, WRITE] {
        assert!(home.told(&replay_of(id)).is_some());
    }
    let names: Vec<String> = opened_in_test().iter().map(|path| path.strip_prefix(&home.gemini).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
    assert!(names.iter().any(|name| name == "projects.json"), "{names:?}");
    assert!(names.iter().any(|name| name == &format!("tmp/wo-gemini-call/chats/{}", file.file_name().unwrap().to_string_lossy())), "{names:?}");
    for name in &names {
        assert!(name == "projects.json" || name.starts_with("tmp/wo-gemini-call/"), "{name} is none of the folder's own");
        assert!(!name.contains("oauth_creds") && !name.contains("google_accounts") && !name.contains("settings.json"), "{name} is the person's login or settings");
    }
    assert_eq!(names.iter().filter(|name| name.ends_with(".jsonl")).count(), 1, "the file is read once for the three calls, not once for each: {names:?}");
}

#[test]
fn a_frame_that_is_not_a_call_that_ended_by_its_display_name_is_left_as_it_is() {
    let home = Home::new("gemini-replayed-frames");
    home.chat("03-09", SESSION, &home.three_calls());
    let mut live = replay_of(SHELL);
    live["title"] = json!("echo done");
    assert_eq!(home.told(&live), None, "the live title is the agent's own words");
    for (key, value) in [("status", json!("in_progress")), ("status", json!("failed")), ("sessionUpdate", json!("tool_call_update")), ("toolCallId", json!("never_listed__never_listed_1_0")), ("toolCallId", json!("../x"))] {
        let mut frame = replay_of(SHELL);
        frame[key] = value.clone();
        assert_eq!(home.told(&frame), None, "{key} {value}");
    }
    // A read that already has its place and a command that already has words are what the agent said.
    let mut read = replay_of(READ);
    read["locations"] = json!([{"path": "/elsewhere/hello.txt"}]);
    assert_eq!(home.told(&read), None);
    let mut shell = replay_of(SHELL);
    shell["content"] = json!([{"type": "content", "content": {"type": "text", "text": "its own words"}}]);
    assert_eq!(home.told(&shell), None);
    let mut wrong = replay_of(READ);
    wrong["kind"] = json!("execute");
    assert_eq!(home.told(&wrong), None, "a kind that is not the tool's");
}

#[test]
fn a_tool_that_was_not_seen_told_is_left_as_the_agent_told_it() {
    let home = Home::new("gemini-replayed-unseen-tool");
    let id = "replace__replace_1797044996900_4";
    home.chat("03-09", SESSION, &[header(SESSION), answer(vec![done(id, "replace", "Edit", json!({"file_path": "out.txt", "old_string": "ok", "new_string": "OK"}), "ok")])]);
    let frame = json!({"sessionUpdate": "tool_call", "toolCallId": id, "status": "completed", "title": "Edit", "content": [{"type": "diff", "path": "out.txt", "oldText": "ok", "newText": "OK"}], "kind": "edit"});
    assert_eq!(home.told(&frame), None);
}
