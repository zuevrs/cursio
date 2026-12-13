//! The prompts a person typed in omp's sessions, newest first: what the history window (`ctrl+r` in a Thread of omp, `build72_omp_windows_2` q2) searches.
//! They are read from the files that the Sessions panel lists (`vendors::omp`), in every folder of omp's home, and only from the newest of them: a
//! long life of sessions is never read whole. The files are omp's own: they are read and never written.
//!
//! The same is read for one project from the files of Claude Code, of Codex and of Gemini CLI (`earlier_prompts`): what the arrow up of a new Thread brings back, as the
//! agent's own screen brings back what was typed in the project's earlier sessions.
//!
//! What is left out: what the agents put in the place of words (`title_of`: a reminder, a caveat, a paste of AGENTS.md), anything that the shell's
//! secret rule (`typeahead::looks_secret`) would not offer, and a prompt that is a paste of more than `MOST_CHARS` characters, which is nobody's
//! words to put in a field again. A prompt that was typed more than once is listed once, at its newest.

use super::{Homes, Product, Reach, SessionFormat, open_regular, project_roots, title_of, wall_now};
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
    newest_once(found, most, key)
}

/// `found`, which holds each file's prompts newest first, as one list: newest first, each text once at its newest, and no more than `most`.
fn newest_once<K: Hash + Eq>(mut found: Vec<Prompt>, most: usize, key: impl Fn(&str) -> K) -> Vec<Prompt> {
    // A file that was touched later may still hold older words: the order is by the time of each prompt, and equal times keep the order they were found in.
    found.sort_by_key(|prompt| std::cmp::Reverse(prompt.at));
    // Each text once, at its newest: a look in a set for each, and not a look through all the texts before it (a file of 50,000 different prompts
    // was 1,250,000,000 comparisons of text).
    let mut seen: std::collections::HashSet<K> = std::collections::HashSet::new();
    found.retain(|prompt| seen.insert(key(&prompt.text)));
    found.truncate(most);
    found
}

/// The newest `most` prompts typed in the earlier sessions of the project at `root` that `product` kept in files under `homes`, newest first, each once. It is what
/// the arrow up of a new Thread brings back below what was said in that Thread: Claude Code's own screen brings back what was typed in the project's earlier sessions
/// (per working directory), Codex's keeps a history of drafts, and Gemini CLI's brings back what was typed in the project's earlier chats. Only the files of those three are read
/// here (omp's are `omp_prompts`): for any other agent it is empty. The files are the agent's own: read, never written, the newest `MOST_FILES` of them, and with the filters of
/// `omp_prompts` (what a program put in the place of words, what looks like a secret and a paste are left out).
pub fn earlier_prompts(product: Product, root: &Path, homes: &Homes, most: usize) -> Vec<Prompt> {
    // Gemini CLI keeps its chats in a folder of its own, which `homes` has no place for.
    if product == Product::Gemini {
        return crate::vendors::gemini_sessions::home().map(|home| gemini_prompts(&home, root, most)).unwrap_or_default();
    }
    let spec = product.spec();
    let (Some(store), Some(format)) = (spec.sessions, spec.session.format) else { return Vec::new() };
    let shape = match format {
        SessionFormat::Claude => Shape::Claude,
        SessionFormat::Codex => Shape::Codex,
        _ => return Vec::new(),
    };
    // The sessions that are going on are the project's too: the agent's own screen brings back what a session beside it was just asked.
    let reach = Reach { files: MOST_FILES, since: None, only: None };
    let listed = store.sessions(&project_roots(root), store.home_in(homes), wall_now(), true, reach);
    let mut files: Vec<(SystemTime, PathBuf)> = listed.into_iter().filter_map(|past| Some((past.at, past.file?))).collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    files.truncate(MOST_FILES);
    let mut found: Vec<Prompt> = Vec::new();
    for (modified, file) in files {
        // Nothing was typed after the file was last written: once the list is full of words newer than that, no file after this one (the files are newest first) can
        // change it, and the long life of a big project is not read each time a Thread opens.
        if found.len() >= most && found.last().is_some_and(|oldest| oldest.at >= modified) {
            break;
        }
        let mut in_file = session_prompts(shape, &file, modified);
        in_file.reverse();
        found.extend(in_file);
        found = newest_once(found, most, str::to_owned);
    }
    found
}

/// `earlier_prompts` for Gemini CLI, which keeps one chat file for each session in a folder of its own (`vendors::gemini_sessions`): the same list, with the same filters and the same stop
/// where no older file can change it. `home` is the program's folder.
pub(super) fn gemini_prompts(home: &Path, root: &Path, most: usize) -> Vec<Prompt> {
    let mut found: Vec<Prompt> = Vec::new();
    for (modified, file) in crate::vendors::gemini_sessions::chats_of(home, root).into_iter().take(MOST_FILES) {
        if found.len() >= most && found.last().is_some_and(|oldest| oldest.at >= modified) {
            break;
        }
        let mut in_file: Vec<Prompt> = crate::vendors::gemini_sessions::typed_in(&file)
            .into_iter()
            .filter_map(|(words, at)| Some(Prompt { text: keep_words(&words)?, at: at.unwrap_or(modified) }))
            .collect();
        in_file.reverse();
        found.extend(in_file);
        found = newest_once(found, most, str::to_owned);
    }
    found
}

/// What was typed in the session whose newest file is `file`, in the order of the session. A thread of Codex that went on in a second file after a rewind is its
/// first file up to where the rewind was and then the second (`codex::pieces`), and a rollout that Codex packed is read as what it unpacks to.
fn session_prompts(shape: Shape, file: &Path, modified: SystemTime) -> Vec<Prompt> {
    if shape != Shape::Codex {
        return open_regular(file).map(|opened| prompts_from(opened, modified, shape)).unwrap_or_default();
    }
    let mut found = Vec::new();
    for piece in super::codex::pieces(file) {
        let most = piece.limit.map_or(MOST_PER_FILE, |limit| limit.min(MOST_PER_FILE));
        if let Some(opened) = super::codex::open_rollout_within(&piece.path, most) {
            found.extend(prompts_from(opened, modified, shape));
        }
    }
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

/// How an agent's lines say what the person typed: each has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Omp,
    Claude,
    Codex,
}

/// What was typed in one file of omp, in the order of the file. A prompt that says no time of its own has the time that the file was last written.
fn prompts_of(file: &Path, modified: SystemTime) -> Vec<Prompt> {
    let Some(opened) = open_regular(file) else { return Vec::new() };
    prompts_from(opened, modified, Shape::Omp)
}

/// What was typed in the lines of `source`, in the order they come, as the agent of `shape` writes them.
fn prompts_from(source: impl Read, modified: SystemTime, shape: Shape) -> Vec<Prompt> {
    let mut reader = BufReader::new(source.take(MOST_PER_FILE));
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
        // Most of a file is what the tools said: only a record that names the person's role is read as one (and Claude Code's note of what was typed while a turn was at
        // work, which names the kind of it instead).
        if !text.contains("\"user\"") && !(shape == Shape::Claude && text.contains("\"queued_command\"")) {
            continue;
        }
        if let Some(prompt) = prompt_of(shape, text, modified) {
            found.push(prompt);
        }
    }
    found
}

/// The prompt that a line of a session file is, where it is one that is listed.
fn prompt_of(shape: Shape, line: &str, modified: SystemTime) -> Option<Prompt> {
    let record: Value = serde_json::from_str(line).ok()?;
    if shape != Shape::Omp {
        return typed_in(shape, &record, modified);
    }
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
    keep_words(&whole)
}

/// `whole` as a prompt that is listed: with nothing in it that no key of the field could have typed, and none for what the agents put in the place of words, for a
/// secret and for a paste that is too long.
pub(super) fn keep_words(whole: &str) -> Option<String> {
    // A message that the app or the editor extension of Codex put its context before is brought back as what was typed after the context.
    let whole = super::typed_request::typed_request(whole).unwrap_or(whole);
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

/// The prompt that a record of a session of Claude Code or of Codex is, where it is one that is listed: a message of the person, and none of what a helper said, what
/// a tool answered, what a program added in front of the words (a wrapper in angle brackets, the instructions of a folder) or what stands where the session was
/// compacted (`handoff::is_unsaid`, `handoff::is_added`, the same rule that a brief of the session is made by). Its time is the one the record says, else the file's.
fn typed_in(shape: Shape, record: &Value, modified: SystemTime) -> Option<Prompt> {
    let said = match shape {
        Shape::Claude => {
            if crate::handoff::is_unsaid(record) {
                return None;
            }
            match record.get("type").and_then(Value::as_str)? {
                "user" => crate::handoff::words_of(record.pointer("/message/content")?),
                // What was typed in the middle of a turn is no `user` record of its own.
                "attachment" => crate::vendors::claude::queued_prompt(record)?,
                _ => return None,
            }
        }
        Shape::Codex => {
            if record.get("type").and_then(Value::as_str)? != "response_item" {
                return None;
            }
            let payload = record.get("payload")?;
            if payload.get("type").and_then(Value::as_str)? != "message" || payload.get("role").and_then(Value::as_str)? != "user" {
                return None;
            }
            crate::handoff::words_of(payload.get("content")?)
        }
        Shape::Omp => return None,
    };
    if crate::handoff::is_added(&said) {
        return None;
    }
    let text = keep_words(&said)?;
    let at = record
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(crate::limits::rfc3339)
        .and_then(|secs| u64::try_from(secs).ok())
        .and_then(|secs| crate::asked::time_of_millis(secs.checked_mul(1000)?))
        .unwrap_or(modified);
    Some(Prompt { text, at })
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
