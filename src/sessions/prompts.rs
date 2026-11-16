//! The prompts a person typed in omp's sessions, newest first: what the history window (`ctrl+r` in a Thread of omp, `build72_omp_windows_2` q2) searches.
//! They are read from the files that the Sessions panel lists (`vendors::omp`), in every folder of omp's home, and only from the newest of them: a
//! long life of sessions is never read whole. The files are omp's own: they are read and never written.
//!
//! What is left out: what the agents put in the place of words (`title_of`: a reminder, a caveat, a paste of AGENTS.md), anything that the shell's
//! secret rule (`typeahead::looks_secret`) would not offer, and a prompt that is a paste of more than `MOST_CHARS` characters, which is nobody's
//! words to put in a field again. A prompt that was typed more than once is listed once, at its newest.

use super::{open_regular, title_of};
use serde_json::Value;
use std::hash::Hash;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// One thing that was typed, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    /// The words as they were typed, lines and all.
    pub text: String,
    pub at: SystemTime,
}

/// How many prompts are listed at most: the newest. The rest of a long life is a search of the sessions away, as the list of sessions is.
pub const MOST_PROMPTS: usize = 500;
/// How many session files are read at most to find them, the newest first.
const MOST_FILES: usize = 150;
/// How much of one file is read: a session that is longer than this is read as far as this, from its beginning.
const MOST_PER_FILE: u64 = 64 << 20;
/// How long a line of a file may be and still be read as a record: the line of a tool that printed a book is not one of someone's words.
const MOST_LINE: usize = 1 << 20;
/// How long a prompt may be to be listed.
pub const MOST_CHARS: usize = 4000;

/// The newest `most` prompts of omp's sessions under `home`, newest first.
pub fn omp_prompts(home: &Path, most: usize) -> Vec<Prompt> {
    prompts_by(home, most, str::to_owned)
}

/// `omp_prompts`, with the key that a text is kept under in the set that tells the prompts typed twice. The key is the text itself for everyone; the tests keep it in one
/// that counts its hashes and its comparisons (`prompts_hostile_tests`), for a set looks at each text once and a list looks through all those before it, and what is counted
/// says which of the two the list is made by, where a clock says it only on a machine that has nothing else to do.
pub(super) fn prompts_by<K: Hash + Eq>(home: &Path, most: usize, key: impl Fn(&str) -> K) -> Vec<Prompt> {
    let mut found: Vec<Prompt> = Vec::new();
    for (modified, file) in newest_files(home) {
        let mut in_file = prompts_of(&file, modified);
        // A file is written down the page, so what was typed last is at its end: the newest goes first.
        in_file.reverse();
        found.extend(in_file);
    }
    // A file that was touched later may still hold older words: the order is by the time of each prompt, and equal times keep the order they were found in.
    found.sort_by_key(|prompt| std::cmp::Reverse(prompt.at));
    // Each text once, at its newest: a look in a set for each, and not a look through all the texts before it (a file of 50,000 different prompts
    // was 1,250,000,000 comparisons of text).
    let mut seen: std::collections::HashSet<K> = std::collections::HashSet::new();
    found.retain(|prompt| seen.insert(key(&prompt.text)));
    found.truncate(most);
    found
}

/// The session files under `home/sessions`, the newest first, at most `MOST_FILES` of them. A link, a pipe and a folder that is named like a file
/// are not one.
fn newest_files(home: &Path) -> Vec<(SystemTime, PathBuf)> {
    let Ok(folders) = std::fs::read_dir(home.join("sessions")) else { return Vec::new() };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for folder in folders.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
        let Ok(inside) = std::fs::read_dir(folder.path()) else { continue };
        files.extend(
            inside
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
                .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))),
        );
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    files.truncate(MOST_FILES);
    files
}

/// What was typed in one file, in the order of the file. A prompt that says no time of its own has the time that the file was last written.
fn prompts_of(file: &Path, modified: SystemTime) -> Vec<Prompt> {
    let Some(opened) = open_regular(file) else { return Vec::new() };
    let mut reader = BufReader::new(opened.take(MOST_PER_FILE));
    let mut found = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    let mut first = true;
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        // A file that a Windows program saved begins with a mark, and a line that begins with it is not JSON (`os_fs::drop_mark`).
        if std::mem::take(&mut first) {
            crate::os_fs::drop_mark(&mut line);
        }
        if line.len() > MOST_LINE {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&line) else { continue };
        // Most of a file is what the tools said: only a record that names the person's role is read as one.
        if !text.contains("\"user\"") {
            continue;
        }
        if let Some(prompt) = prompt_of(text, modified) {
            found.push(prompt);
        }
    }
    found
}

/// The prompt that a line of a session file is, where it is one that is listed.
fn prompt_of(line: &str, modified: SystemTime) -> Option<Prompt> {
    let record: Value = serde_json::from_str(line).ok()?;
    if record.get("type").and_then(Value::as_str) != Some("message") {
        return None;
    }
    let message = record.get("message")?;
    if message.get("role").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let text = typed_words(message.get("content")?)?;
    // A time that no clock holds is not the prompt's: the file's own is (`UNIX_EPOCH` plus a number of milliseconds that large panics on Windows).
    let at = message.get("timestamp").and_then(Value::as_u64).and_then(crate::asked::time_of_millis).unwrap_or(modified);
    Some(Prompt { text, at })
}

/// The words of a user message, where they are a person's: a text, or the parts of a list of them that are text, one under the other. None for
/// what the agents put there themselves, for a secret and for a paste that is too long.
fn typed_words(content: &Value) -> Option<String> {
    let whole = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    // What no key of the field could have typed is not kept (an escape in a prompt would be put into the field again).
    let clean: String = whole.chars().filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t')).collect();
    let clean = clean.trim().to_string();
    if clean.is_empty() || clean.chars().count() > MOST_CHARS || title_of(&clean).is_none() {
        return None;
    }
    if clean.lines().any(crate::typeahead::looks_secret) {
        return None;
    }
    Some(clean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::time::{Duration, UNIX_EPOCH};

    fn folder(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("cursio-prompts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("sessions")).unwrap();
        home
    }

    fn user(text: &str, at_millis: Option<u64>) -> String {
        let mut message = json!({"role": "user", "content": [{"type": "text", "text": text}]});
        if let Some(millis) = at_millis {
            message["timestamp"] = json!(millis);
        }
        json!({"type": "message", "id": "m", "parentId": null, "message": message}).to_string()
    }

    fn assistant(text: &str) -> String {
        json!({"type": "message", "id": "a", "parentId": "m", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}).to_string()
    }

    /// Writes a session file in a project folder and gives it the time `secs` after the epoch.
    fn session(home: &Path, project: &str, name: &str, lines: &[String], secs: u64) {
        let dir = home.join("sessions").join(project);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();
        fs::File::options().write(true).open(&path).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    }

    fn texts(found: &[Prompt]) -> Vec<&str> {
        found.iter().map(|prompt| prompt.text.as_str()).collect()
    }

    #[test]
    fn the_prompts_of_every_folder_come_newest_first_each_file_from_its_end() {
        let home = folder("order");
        session(&home, "--a--", "old_1.jsonl", &[user("first of the old", None), assistant("ok"), user("second of the old", None)], 1_000);
        session(&home, "--b--", "new_2.jsonl", &[user("first of the new", None), user("second of the new", None)], 2_000);
        let found = omp_prompts(&home, MOST_PROMPTS);
        assert_eq!(texts(&found), ["second of the new", "first of the new", "second of the old", "first of the old"]);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_prompt_with_a_time_of_its_own_is_put_where_that_time_says() {
        let home = folder("times");
        session(&home, "--a--", "a_1.jsonl", &[user("typed early", Some(5_000_000)), user("typed late", Some(9_000_000))], 100);
        session(&home, "--b--", "b_2.jsonl", &[user("typed between", Some(7_000_000))], 200);
        let found = omp_prompts(&home, MOST_PROMPTS);
        assert_eq!(texts(&found), ["typed late", "typed between", "typed early"], "by the time of each, not by the file");
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_time_that_no_clock_holds_is_the_time_of_the_file_and_not_a_panic() {
        // Microseconds that were counted as milliseconds, and the largest number there is: `UNIX_EPOCH` plus either is more than the clock of
        // Windows holds, and the sum panicked there while the history window was being filled. Where it does not panic it is a prompt that stands
        // above every other for ever, so it is the time of the file, as a prompt that says none is.
        let home = folder("far");
        let lines = [user("typed in the end of time", Some(u64::MAX)), user("typed in microseconds", Some(1_700_000_000_000_000)), user("typed in time", Some(1_700_000_000_000))];
        session(&home, "--a--", "a_1.jsonl", &lines, 100);
        let found = omp_prompts(&home, MOST_PROMPTS);
        assert_eq!(texts(&found), ["typed in time", "typed in microseconds", "typed in the end of time"]);
        assert_eq!(found[0].at, UNIX_EPOCH + Duration::from_millis(1_700_000_000_000));
        assert_eq!(found[1].at, UNIX_EPOCH + Duration::from_secs(100), "the file was written at second 100");
        assert_eq!(found[2].at, UNIX_EPOCH + Duration::from_secs(100));
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn what_the_agents_put_there_and_what_looks_like_a_secret_are_not_listed() {
        let home = folder("skips");
        let lines = [
            user("fix the build", None),
            user("<system-reminder>the files changed</system-reminder>", None),
            user("Caveat: the messages below were generated by the user", None),
            user("export GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789", None),
            user("call it with password=hunter2", None),
            user("two lines\nthe second with sk-abcdefghijklmnopqrstuvwxyz0123456789", None),
            user("   ", None),
            user("and then the tests", None),
        ];
        session(&home, "--a--", "s_1.jsonl", &lines, 100);
        let found = omp_prompts(&home, MOST_PROMPTS);
        assert_eq!(texts(&found), ["and then the tests", "fix the build"]);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_prompt_typed_again_is_listed_once_at_its_newest_and_a_paste_is_not_listed() {
        let home = folder("again");
        let paste = "x ".repeat(MOST_CHARS);
        session(&home, "--a--", "a_1.jsonl", &[user("continue", Some(1_000)), user("another thing", Some(2_000)), user("continue", Some(3_000)), user(&paste, Some(4_000))], 100);
        let found = omp_prompts(&home, MOST_PROMPTS);
        assert_eq!(texts(&found), ["continue", "another thing"]);
        assert_eq!(found[0].at, UNIX_EPOCH + Duration::from_millis(3_000), "the newest of the two");
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn at_most_the_number_asked_for_are_listed() {
        let home = folder("most");
        let lines: Vec<String> = (0..20).map(|n| user(&format!("prompt number {n}"), Some(1_000 + n))).collect();
        session(&home, "--a--", "a_1.jsonl", &lines, 100);
        let found = omp_prompts(&home, 3);
        assert_eq!(texts(&found), ["prompt number 19", "prompt number 18", "prompt number 17"]);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_broken_file_a_huge_line_and_a_folder_that_is_not_there_are_no_trouble() {
        let home = folder("hostile");
        let huge = format!("{{\"type\":\"message\",\"message\":{{\"role\":\"user\",\"content\":\"{}\"}}}}", "a".repeat(MOST_LINE + 10));
        let lines = [user("a good one", None), "{\"type\":\"message\",\"message\":{\"role\":\"user\"".to_string(), huge, "not json at all \"user\"".to_string()];
        session(&home, "--a--", "a_1.jsonl", &lines, 100);
        fs::write(home.join("sessions/--a--/notes.txt"), user("not a session file", None)).unwrap();
        fs::create_dir_all(home.join("sessions/--a--/dir.jsonl")).unwrap();
        assert_eq!(texts(&omp_prompts(&home, MOST_PROMPTS)), ["a good one"]);
        assert!(omp_prompts(&home.join("nowhere"), MOST_PROMPTS).is_empty());
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_message_of_words_is_read_as_well_as_a_list_of_parts_and_controls_are_not_kept() {
        let home = folder("shapes");
        let plain = json!({"type": "message", "message": {"role": "user", "content": "plain words\u{1b}[31m red"}}).to_string();
        let parts = json!({"type": "message", "message": {"role": "user", "content": [
            {"type": "text", "text": "above"}, {"type": "image", "data": "AAAA"}, {"type": "text", "text": "below"}]}})
        .to_string();
        session(&home, "--a--", "a_1.jsonl", &[plain, parts], 100);
        let found = omp_prompts(&home, MOST_PROMPTS);
        assert_eq!(texts(&found), ["above\nbelow", "plain words[31m red"]);
        let _ = fs::remove_dir_all(&home);
    }
}
