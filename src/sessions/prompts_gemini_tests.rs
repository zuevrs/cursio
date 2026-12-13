//! What a new Thread of Gemini CLI's arrow up can bring back from the project's earlier chats (`prompts::gemini_prompts`): what the person typed, read from the chat files that the program keeps, newest first,
//! each once, and nothing that the program or Cursio put in the place of words. The files are made by the test in a home of its own, in the shape that a real 0.68.0 was SEEN to write (`vendors::gemini_sessions`:
//! a header, the program's own context as the first record of the user's, a record for each message); every word in them is made up. No agent runs and nothing of the person's own home is read.

use super::prompts::{MOST_CHARS, gemini_prompts};
use crate::testkit::scratch::Scratch;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const C: &str = "cccccccc-0000-4000-8000-000000000003";

/// A project folder and the folder of Gemini CLI that has a row for it, under one folder that goes away with the test.
struct Scene {
    _scratch: Scratch,
    root: PathBuf,
    home: PathBuf,
}

fn scene(name: &str) -> Scene {
    let scratch = Scratch::new(name);
    let base = crate::os_fs::canonical(scratch.create()).unwrap();
    let (root, home) = (base.join("proj"), base.join("gemini"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(home.join("tmp/proj/chats")).unwrap();
    std::fs::write(home.join("projects.json"), json!({"projects": {root.to_string_lossy(): "proj"}}).to_string()).unwrap();
    std::fs::write(home.join("tmp/proj/.project_root"), root.to_string_lossy().as_bytes()).unwrap();
    Scene { _scratch: scratch, root, home }
}

/// The time `secs` seconds ago.
fn ago(secs: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(secs)
}

/// The time that an ISO text says.
fn at(text: &str) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(crate::limits::rfc3339(text).unwrap()).unwrap())
}

fn header(id: &str, kind: &str) -> Value {
    json!({"sessionId": id, "projectHash": "0".repeat(64), "startTime": "2026-12-01T10:00:00.000Z", "lastUpdated": "2026-12-01T10:00:00.000Z", "kind": kind})
}

/// A message of the user's whose `content` is these parts.
fn parts(at: &str, texts: &[&str]) -> Value {
    json!({"id": "u1", "timestamp": at, "type": "user", "content": texts.iter().map(|text| json!({"text": text})).collect::<Vec<_>>()})
}

fn typed(at: &str, text: &str) -> Value {
    parts(at, &[text])
}

/// What opens every chat file: the program's own context, which nobody typed.
const CONTEXT: &str = "<session_context>\nToday is a made-up day.\nThe folder holds three made-up files.\n</session_context>";

/// The context as a record of the user's of its own.
fn context(at: &str) -> Value {
    typed(at, CONTEXT)
}

fn reply(at: &str) -> Value {
    json!({"id": "g1", "timestamp": at, "type": "gemini", "model": "gemini-3-flash-preview", "thoughts": [], "tokens": {"input": 1}, "content": "a made-up answer that says the user typed fix the build"})
}

/// A chat file of the project that was last written at `modified`, named as the program names one: the time and the first eight of the id.
fn chat(scene: &Scene, id: &str, lines: &[Value], modified: SystemTime) -> PathBuf {
    let file = scene.home.join("tmp/proj/chats").join(format!("session-2026-12-01T10-00-{}.jsonl", &id[..8]));
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(modified).unwrap();
    file
}

fn texts(found: &[super::Prompt]) -> Vec<&str> {
    found.iter().map(|prompt| prompt.text.as_str()).collect()
}

fn found(scene: &Scene, most: usize) -> Vec<super::Prompt> {
    gemini_prompts(&scene.home, &scene.root, most)
}

#[test]
fn the_prompts_of_the_earlier_chats_come_newest_first_each_once_and_only_the_persons_words() {
    let scene = scene("gemini-earlier-order");
    let paste = "x ".repeat(MOST_CHARS);
    let older = [
        header(A, "main"),
        context("2026-12-01T10:00:01.000Z"),
        typed("2026-12-01T10:00:05.000Z", "fix the build"),
        reply("2026-12-01T10:00:20.000Z"),
        typed("2026-12-01T10:02:00.000Z", "export GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
        typed("2026-12-01T10:03:00.000Z", &paste),
        // What an `@` named is the text of the file in the parts after the words: only the words come back.
        parts(
            "2026-12-01T10:04:00.000Z",
            &["explain @src/main.rs", "\n--- Content from referenced files ---", "\nContent from @src/main.rs:\n", "fn main() {}", "\n--- End of content ---"],
        ),
        json!({"id": "u2", "timestamp": "2026-12-01T10:04:30.000Z", "type": "user", "content": "a content that is one string"}),
        typed("2026-12-01T10:05:00.000Z", "add a retry flag"),
    ];
    let newer = [
        header(B, "main"),
        // The context may also be the first part of the first message, with the words in the part after it.
        parts("2026-12-02T09:00:05.000Z", &[CONTEXT, "fix the build"]),
        typed("2026-12-02T09:05:00.000Z", "write the docs"),
    ];
    chat(&scene, A, &older, ago(7_200));
    chat(&scene, B, &newer, ago(3_600));
    let all = found(&scene, 40);
    assert_eq!(
        texts(&all),
        ["write the docs", "fix the build", "add a retry flag", "a content that is one string", "explain @src/main.rs"],
        "newest first; the build once, at its newest; no secret, no paste, no context of the program, no text of a file"
    );
    assert!(all.windows(2).all(|pair| pair[0].at >= pair[1].at), "by the time of each prompt");
    assert_eq!(texts(&found(&scene, 2)), ["write the docs", "fix the build"], "no more than asked for, the newest");
}

#[test]
fn the_note_of_cursio_the_chat_of_a_helper_and_what_the_program_told_again_are_not_the_persons_words() {
    let scene = scene("gemini-earlier-notes");
    let note = crate::acp::first_turn_note_with(Some("You run in Cursio. You can read the panes beside you."), "Answer in French.");
    let together = format!("{note}\n\n{}", "plan the release");
    let mine = [
        header(A, "main"),
        context("2026-12-01T10:00:01.000Z"),
        // The note as a part of its own, then the words: the note is no prompt, and the words are.
        parts("2026-12-01T10:00:05.000Z", &[note.as_str(), "start with the changelog"]),
        typed("2026-12-01T10:01:00.000Z", &together),
        // The note alone, and what the program says of a tool's answer, are nobody's.
        typed("2026-12-01T10:02:00.000Z", &note),
        typed("2026-12-01T10:03:00.000Z", "[Function Response: read_file]"),
        typed("2026-12-01T10:04:00.000Z", "   "),
        typed("2026-12-01T10:05:00.000Z", "a real question that mentions <session_context> in passing"),
    ];
    let helper = [header(B, "subagent"), typed("2026-12-01T11:00:00.000Z", "what a helper was asked")];
    chat(&scene, A, &mine, ago(7_200));
    chat(&scene, B, &helper, ago(3_600));
    assert_eq!(texts(&found(&scene, 40)), ["a real question that mentions <session_context> in passing", "plan the release", "start with the changelog"]);
}

#[test]
fn only_the_asked_project_is_read_and_a_damaged_file_is_no_trouble() {
    let scene = scene("gemini-earlier-apart");
    chat(&scene, A, &[header(A, "main"), context("2026-12-01T10:00:01.000Z"), typed("2026-12-01T10:00:05.000Z", "this project's words")], ago(7_200));
    // A file that was torn at its end, a line that is no JSON, a line that is too long to be words, a folder that is named like a chat file.
    let chats = scene.home.join("tmp/proj/chats");
    let long = format!("{{\"type\":\"user\",\"content\":\"{}\"}}", "a".repeat(2 << 20));
    let torn = format!(
        "{}\nnot json at all \"user\"\n{}\n{long}\n{{\"id\":\"u9\",\"type\":\"user\",\"content\":[{{\"text\":\"cut off",
        header(B, "main"),
        typed("2026-12-01T12:00:05.000Z", "words before the damage"),
    );
    std::fs::write(chats.join("session-2026-12-01T12-00-bbbbbbbb.jsonl"), torn).unwrap();
    std::fs::create_dir_all(chats.join("session-2026-12-01T13-00-folder.jsonl")).unwrap();
    assert_eq!(texts(&found(&scene, 40)), ["words before the damage", "this project's words"]);

    // The folder of another project of the program, and a folder that the program has no row for, have nothing here.
    let elsewhere = scene.root.parent().unwrap().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    assert!(gemini_prompts(&scene.home, &elsewhere, 40).is_empty(), "no row in `projects.json`");
    std::fs::write(scene.home.join("tmp/proj/.project_root"), elsewhere.to_string_lossy().as_bytes()).unwrap();
    assert!(found(&scene, 40).is_empty(), "the folder of chats says that it is another folder's");
    assert!(gemini_prompts(Path::new("/no/such/folder/of/gemini"), &scene.root, 40).is_empty(), "no folder of the program at all");
}

#[test]
fn the_files_are_read_newest_first_and_only_as_far_as_they_can_change_the_list() {
    let scene = scene("gemini-earlier-reach");
    let new = [header(C, "main"), typed("2026-12-02T09:00:00.000Z", "fix the build"), typed("2026-12-02T09:05:00.000Z", "write the docs")];
    // A record cannot be newer than the last write of its file; this one says it is, and shows by being listed whether its file was read.
    let odd = [header(A, "main"), typed("2099-01-01T00:00:00.000Z", "words from the future")];
    chat(&scene, C, &new, at("2026-12-02T09:10:00Z"));
    chat(&scene, A, &odd, at("2026-12-01T10:00:00Z"));
    assert_eq!(texts(&found(&scene, 2)), ["write the docs", "fix the build"], "two are found in the newest file, and nothing in the next can be newer");
    assert_eq!(texts(&found(&scene, 3)), ["words from the future", "write the docs", "fix the build"], "asked for more than the newest holds, the next is read");
}
