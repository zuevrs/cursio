//! The count of an agent's earlier sessions on its page: the sessions of its own in the project, whatever the other agents have there. The list that the page reads is cut to its
//! newest `MOST_SESSIONS` with a place kept for each agent (`sessions::earlier_listed`), and what an agent has left after that cut is not how many it has. A home that a test made:
//! no file of the person who runs the test is read.

use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use std::path::Path;
use std::time::Duration;

/// A session of Claude Code in `project`, last written to `ago` seconds before now.
fn claude_session(home: &Path, project: &Path, id: &str, ago: u64) {
    let text = project.to_string_lossy().into_owned();
    let slug: String = text.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let dir = home.join(".claude").join("projects").join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let line = serde_json::json!({"type": "user", "cwd": text, "message": {"role": "user", "content": "Fix the loader"}});
    std::fs::write(&path, format!("{line}\n")).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
}

/// A session of Codex in `project`, last written to `ago` seconds before now: filed by date as Codex files it, with the folder it was in on its first line.
fn codex_session(home: &Path, project: &Path, id: &str, ago: u64) {
    let place = project.display().to_string();
    let dir = home.join(".codex").join("sessions").join("2026").join("10").join("12");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("rollout-2026-10-12T10-00-00-{id}.jsonl"));
    let meta = serde_json::json!({"type": "session_meta", "payload": {"id": id, "cwd": place}});
    let asked = serde_json::json!({"type": "event_msg", "payload": {"type": "user_message", "message": "Fix the loader"}});
    std::fs::write(&path, format!("{meta}\n{asked}\n")).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
}

#[test]
fn the_count_of_an_agents_earlier_sessions_is_its_own_whatever_the_others_have_in_the_project() {
    let home = TestHome::new("agent-page-share");
    let project = home.project();
    // Claude Code has 120 sessions of the project and Codex 30, all older than any of Claude's: the list of the project is cut to its newest 100 (each agent keeps its newest 25 first),
    // and what was left of Codex after that cut, 25, was given as how many it has, with nothing to say that more are there.
    for number in 0..120 {
        claude_session(home.home(), &project, &format!("claude-{number}"), 60 + number);
    }
    for number in 0..30 {
        codex_session(home.home(), &project, &format!("codex-{number}"), 86_400 + number);
    }
    let source = Source::under(home.home(), &project);

    let codex = earlier(VendorId::Codex, &source);
    assert_eq!(codex.count, 30, "all of Codex's own, and not what the list of the project left of them: {codex:?}");
    assert!(codex.newest.is_some_and(|secs| (86_400..86_460).contains(&secs)), "the newest of Codex's own: {codex:?}");
    let claude = earlier(VendorId::Claude, &source);
    assert_eq!(claude.count, MOST_SESSIONS, "more than the page counts: it is at the most, which the page says as `{MOST_SESSIONS}+`: {claude:?}");
}