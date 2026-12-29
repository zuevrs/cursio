//! What a new Thread's arrow up can bring back from the project's earlier sessions (`prompts::earlier_prompts`): the person's own words, read from the files of Claude Code
//! and of Codex, newest first, each once, and nothing that a tool, a helper or a program put in the place of words. Typed files in a folder of this run's: no agent runs and
//! no folder of the person's own is read.

use super::prompts::{MOST_CHARS, earlier_prompts};
use super::{Homes, Product};
use crate::testkit::scratch::Scratch;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What an agent pastes as a first message for the rules file of a folder, written from two pieces so that the name of the file is not on a line of this tree outside the places that say it.
const RULES_PASTE: &str = concat!("# AGENTS", ".md instructions for /w\n\n<INSTRUCTIONS>be kind</INSTRUCTIONS>");

/// A project folder, and the folders of the agents, under one folder that goes away with the test.
struct Scene {
    _scratch: Scratch,
    root: PathBuf,
    homes: Homes,
}

fn scene(name: &str) -> Scene {
    let scratch = Scratch::new(name);
    let base = crate::os_fs::canonical(scratch.create()).unwrap();
    let root = base.join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
    Scene { _scratch: scratch, root, homes }
}

/// The time `secs` seconds ago.
fn ago(secs: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(secs)
}

/// The time that an ISO text says.
fn at(text: &str) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(crate::limits::rfc3339(text).unwrap()).unwrap())
}

/// A file of JSON lines that was last written at `modified`.
fn put(path: &Path, lines: &[Value], modified: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(path, text).unwrap();
    std::fs::File::options().write(true).open(path).unwrap().set_modified(modified).unwrap();
}

fn claude_file(scene: &Scene, folder: &Path, id: &str, lines: &[Value], modified: SystemTime) {
    put(&scene.homes.claude.join("projects").join(crate::vendors::claude::project_folder(folder)).join(format!("{id}.jsonl")), lines, modified);
}

fn claude_user(scene: &Scene, text: &str, at: &str) -> Value {
    json!({"type": "user", "cwd": scene.root, "timestamp": at, "message": {"role": "user", "content": text}})
}

fn claude_flagged(scene: &Scene, flag: &str, text: &str) -> Value {
    json!({"type": "user", "cwd": scene.root, flag: true, "timestamp": "2026-12-01T10:01:00.000Z", "message": {"role": "user", "content": text}})
}

fn claude_typed_in_a_turn(scene: &Scene, prompt: &str, origin: &str, at: &str) -> Value {
    json!({"type": "attachment", "cwd": scene.root, "timestamp": at,
        "attachment": {"type": "queued_command", "commandMode": "prompt", "prompt": prompt, "origin": {"kind": origin}}})
}

fn rollout(scene: &Scene, day: &str, id: &str, lines: &[Value], modified: SystemTime) {
    put(&scene.homes.codex.join(format!("sessions/2026/12/{day}/rollout-2026-12-{day}T09-00-00-{id}.jsonl")), lines, modified);
}

fn codex_meta(scene: &Scene, id: &str) -> Value {
    json!({"timestamp": "2026-12-01T09:00:00.000Z", "type": "session_meta", "payload": {"id": id, "cwd": scene.root, "originator": "codex_cli_rs", "cli_version": "0.50.0"}})
}

fn codex_said(role: &str, text: &str, at: &str) -> Value {
    let kind = if role == "assistant" { "output_text" } else { "input_text" };
    json!({"timestamp": at, "type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": kind, "text": text}]}})
}

fn texts(found: &[super::Prompt]) -> Vec<&str> {
    found.iter().map(|prompt| prompt.text.as_str()).collect()
}

#[test]
fn the_prompts_of_claude_codes_earlier_sessions_come_newest_first_each_once_and_only_the_persons_words() {
    let scene = scene("earlier-claude");
    let paste = "x ".repeat(MOST_CHARS);
    let first = [
        claude_user(&scene, "fix the build", "2026-12-01T10:00:00.000Z"),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "on it"}]}}),
        json!({"type": "user", "cwd": scene.root, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "Compiling proj"}]}}),
        claude_user(&scene, RULES_PASTE, "2026-12-01T10:01:00.000Z"),
        claude_user(&scene, "<system-reminder>the files changed</system-reminder>", "2026-12-01T10:01:30.000Z"),
        claude_user(&scene, "export GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789", "2026-12-01T10:02:00.000Z"),
        claude_flagged(&scene, "isMeta", "a note that is meant for the agent"),
        claude_flagged(&scene, "isSidechain", "what a helper was asked"),
        claude_flagged(&scene, "isCompactSummary", "the summary of a compaction"),
        claude_user(&scene, &paste, "2026-12-01T10:03:00.000Z"),
        claude_user(&scene, "[Request interrupted by user]", "2026-12-01T10:04:00.000Z"),
        claude_user(&scene, "add a retry flag", "2026-12-01T10:05:00.000Z"),
        claude_typed_in_a_turn(&scene, "and then the tests", "human", "2026-12-01T10:06:00.000Z"),
        claude_typed_in_a_turn(&scene, "a task has ended", "task-notification", "2026-12-01T10:07:00.000Z"),
    ];
    let second = [claude_user(&scene, "fix the build", "2026-12-02T09:00:00.000Z"), claude_user(&scene, "write the docs", "2026-12-02T09:05:00.000Z")];
    claude_file(&scene, &scene.root, "older", &first, ago(7_200));
    claude_file(&scene, &scene.root, "newer", &second, ago(3_600));
    let found = earlier_prompts(Product::Claude, &scene.root, &scene.homes, 40);
    assert_eq!(texts(&found), ["write the docs", "fix the build", "and then the tests", "add a retry flag"], "newest first; the build once, at its newest");
    assert!(found.windows(2).all(|pair| pair[0].at >= pair[1].at), "by the time of each prompt");
    assert_eq!(texts(&earlier_prompts(Product::Claude, &scene.root, &scene.homes, 2)), ["write the docs", "fix the build"], "no more than asked for, the newest");
}

#[test]
fn the_prompts_of_codexs_earlier_sessions_are_the_persons_messages_and_none_of_what_the_program_put_before_them() {
    let scene = scene("earlier-codex");
    let paste = "x ".repeat(MOST_CHARS);
    let lines = [
        codex_meta(&scene, "c1"),
        codex_said("developer", "<permissions instructions>sandbox</permissions instructions>", "2026-12-01T09:00:01.000Z"),
        codex_said("user", "<environment_context>\n  <cwd>/w</cwd>\n</environment_context>", "2026-12-01T09:00:02.000Z"),
        codex_said("user", RULES_PASTE, "2026-12-01T09:00:03.000Z"),
        codex_said("user", "refactor the parser", "2026-12-01T09:01:00.000Z"),
        json!({"timestamp": "2026-12-01T09:01:00.100Z", "type": "event_msg", "payload": {"type": "user_message", "message": "refactor the parser"}}),
        codex_said("assistant", "done", "2026-12-01T09:02:00.000Z"),
        codex_said("user", "export OPENAI_API_KEY=sk-abcdefghijklmnopqrstuvwxyz0123456789", "2026-12-01T09:10:00.000Z"),
        codex_said("user", &paste, "2026-12-01T09:20:00.000Z"),
        codex_said("user", "cap the retry delay", "2026-12-01T09:30:00.000Z"),
        codex_said("user", "refactor the parser", "2026-12-01T09:45:00.000Z"),
    ];
    rollout(&scene, "01", "c1", &lines, ago(7_200));
    let found = earlier_prompts(Product::Codex, &scene.root, &scene.homes, 40);
    assert_eq!(texts(&found), ["refactor the parser", "cap the retry delay"], "the parser once, at its newest");
    assert!(found[0].at > found[1].at);
}

#[test]
fn only_the_asked_agent_and_only_the_asked_project_are_read() {
    let scene = scene("earlier-apart");
    claude_file(&scene, &scene.root, "mine", &[claude_user(&scene, "this project's words", "2026-12-01T10:00:00.000Z")], ago(7_200));
    let elsewhere = scene.root.parent().unwrap().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let other = json!({"type": "user", "cwd": elsewhere, "timestamp": "2026-12-01T11:00:00.000Z", "message": {"role": "user", "content": "another project's words"}});
    claude_file(&scene, &elsewhere, "theirs", &[other], ago(3_600));
    rollout(&scene, "01", "c1", &[codex_meta(&scene, "c1"), codex_said("user", "words said to codex", "2026-12-01T09:01:00.000Z")], ago(7_200));
    assert_eq!(texts(&earlier_prompts(Product::Claude, &scene.root, &scene.homes, 40)), ["this project's words"], "the other project's file is not read");
    assert_eq!(texts(&earlier_prompts(Product::Codex, &scene.root, &scene.homes, 40)), ["words said to codex"], "Claude's words are not Codex's");
    assert!(earlier_prompts(Product::Cursor, &scene.root, &scene.homes, 40).is_empty(), "an agent whose files are not read here has none");
    assert!(earlier_prompts(Product::Omp, &scene.root, &scene.homes, 40).is_empty(), "omp's are read by its own reader");
    assert!(earlier_prompts(Product::Claude, &elsewhere.join("nowhere"), &scene.homes, 40).is_empty(), "a folder with no session has none");
}

#[test]
fn a_file_that_is_damaged_or_has_no_prompt_in_it_is_no_trouble_and_the_file_beside_it_is_read() {
    let scene = scene("earlier-damaged");
    let dir = scene.homes.claude.join("projects").join(crate::vendors::claude::project_folder(&scene.root));
    std::fs::create_dir_all(&dir).unwrap();
    let broken = format!("{{\"type\":\"user\",\"cwd\":\"x\"\nnot json at all \"user\"\n{}\n", "a".repeat(2 << 20));
    std::fs::write(dir.join("broken.jsonl"), broken).unwrap();
    std::fs::create_dir_all(dir.join("folder.jsonl")).unwrap();
    claude_file(&scene, &scene.root, "good", &[claude_user(&scene, "still here", "2026-12-01T10:00:00.000Z")], ago(7_200));
    assert_eq!(texts(&earlier_prompts(Product::Claude, &scene.root, &scene.homes, 40)), ["still here"]);
}

#[test]
fn the_files_are_read_newest_first_and_only_as_far_as_they_can_change_the_list() {
    let scene = scene("earlier-reach");
    let new = [claude_user(&scene, "fix the build", "2026-12-02T09:00:00.000Z"), claude_user(&scene, "write the docs", "2026-12-02T09:05:00.000Z")];
    // A record cannot be newer than the last write of its file; this one says it is, and shows by being listed whether its file was read.
    let odd = [claude_user(&scene, "words from the future", "2099-01-01T00:00:00.000Z")];
    claude_file(&scene, &scene.root, "new", &new, at("2026-12-02T09:10:00Z"));
    claude_file(&scene, &scene.root, "old", &odd, at("2026-12-01T10:00:00Z"));
    assert_eq!(texts(&earlier_prompts(Product::Claude, &scene.root, &scene.homes, 2)), ["write the docs", "fix the build"], "two are found in the newest file, and nothing in the next can be newer");
    assert_eq!(texts(&earlier_prompts(Product::Claude, &scene.root, &scene.homes, 3)), ["words from the future", "write the docs", "fix the build"], "asked for more than the newest holds, the next is read");
}
