//! Tests only: the small helpers that the tests of many parts each wrote again for themselves, the same text in each place: a chat log that has been told its events, a name
//! that is no text, the places of a JSON value, a git that runs as a test's own, the status of an agent in a pane, and the settings file of a folder read the way the window reads it.

use crate::atomic_file::kit;
use crate::chat;
use crate::config::{Config, TEMPLATE};
use crate::disk;
use crate::wire::{AgentState, PaneStatus};
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// A chat log that has been told the events, in order.
pub fn log_of(told: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log
}

/// A name that is no text: not valid UTF-8 on a Unix, and on Windows an unpaired half of a pair.
pub fn not_text() -> std::ffi::OsString {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        std::ffi::OsString::from_wide(&[0x68, 0xD800, 0x69])
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        std::ffi::OsString::from_vec(b"h\xff\xfei".to_vec())
    }
}

/// Every place in a JSON value, as the keys and indexes that lead to it (the value itself first, as an empty way).
pub fn places(value: &Value, here: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    out.push(here.clone());
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                here.push(key.clone());
                places(inner, here, out);
                here.pop();
            }
        }
        Value::Array(items) => {
            for (index, inner) in items.iter().enumerate() {
                here.push(index.to_string());
                places(inner, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

/// Puts `new` at the place that `way` leads to in `value`, when there is one.
pub fn put_at(value: &mut Value, way: &[String], new: Value) {
    let Some((first, rest)) = way.split_first() else {
        *value = new;
        return;
    };
    let inner = match value {
        Value::Object(map) => map.get_mut(first),
        Value::Array(items) => first.parse::<usize>().ok().and_then(|index| items.get_mut(index)),
        _ => None,
    };
    if let Some(inner) = inner {
        put_at(inner, rest, new);
    }
}

/// The template's own line for the key with its `# ` taken off, as a person uncomments it: it must be one line.
pub fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

/// `text` as the config file of a folder of its own, read the way the window reads it.
pub fn load_config(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is not touched by being read");
    let _ = std::fs::remove_dir_all(&dir);
    read
}

/// Runs git in `dir` as a test's own: its name and e-mail, and none of the settings of whoever runs the test.
pub fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap()
}

/// What git said on its standard output, trimmed; a run that failed is a test that failed.
pub fn git_ok(dir: &Path, args: &[&str]) -> String {
    let said = git_of(dir, args);
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// The status of an agent in a pane that is `state`, with nothing said and no task.
pub fn status(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The status of an agent that waits for an answer to `May I run the tests?`.
pub fn asks() -> PaneStatus {
    PaneStatus {
        state: AgentState::Waiting,
        message: Some("May I run the tests?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The status of an agent that is running tests for a task.
pub fn working() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The status of an agent at work, with nothing said and no task.
pub fn at_work() -> PaneStatus {
    status(AgentState::Working)
}

/// A number of milliseconds as a time.
pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A list of words as owned strings.
pub fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The event of a person's words, sent.
pub fn user(text: &str) -> chat::Event {
    chat::Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// The event of an agent's words, as they arrive.
pub fn said_event(text: &str) -> chat::Event {
    chat::Event::Said { text: text.into(), fresh: true }
}

/// The permission bits of a file (the last nine).
#[cfg(unix)]
pub fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// How many lines of `text` begin with `key`, white space before it not counted.
pub fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

/// `millis` after `start`.
pub fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}
