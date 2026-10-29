//! The guard of the recorded wires (`fix128_recorded_wires`, w1): nothing of a person is committed in a wire.
//!
//! Every file under `src/acp/tests/wires/` is read. A wire (`*.jsonl`) is one JSON object a line, `{"t", "d", "line"}`, and holds no home
//! folder of a person, no e-mail address, no key and no token; and it is its own scrub: `tools/wires/scrub.py --check` says that nothing in it
//! would still be changed (an id that was not renamed, a folder of work, the name of an account). What the scrub puts in place of such a thing,
//! `/Users/user`, `user@example.com` and `REDACTED`, is let through. The guard reads a text itself (`leaks`), so a leak is found even where
//! there is no `python3`; the scrub is plain Python 3, and where there is none the two checks that run it say so and pass.
//!
//! A new wire goes through the same way as the ones that are here: record it (`tools/wires/tap.py`), scrub it (`tools/wires/scrub.py`),
//! put it into `src/acp/tests/wires/`, and this test says whether the scrub missed something.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The folder where the recorded wires are.
pub(super) fn wires_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/acp/tests/wires")
}

fn scrub_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/wires/scrub.py")
}

/// How many wires are kept (`fix128_recorded_wires`, w2): the guard fails when fewer than these are in the folder, so that a folder that was
/// emptied or moved is not taken for a clean one. Whoever records another raises the number with the file.
const WIRES_KEPT: usize = 8;

/// The files of the folder, every one (the README as well), by name.
pub(super) fn wire_files() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(wires_folder()) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.filter_map(|entry| entry.ok()).map(|entry| entry.path()).filter(|path| path.is_file()).collect();
    files.sort();
    files
}

fn mail_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-')
}

/// Where the name of a folder ends: a separator, a quote, a bracket or a space.
fn name_ends(c: char) -> bool {
    c.is_whitespace() || matches!(c, '/' | '\\' | '"' | '\'' | '`' | '<' | '>' | ':' | ';' | ',' | '(' | ')' | '[' | ']' | '{' | '}' | '|')
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn before_is(text: &str, at: usize, class: impl Fn(char) -> bool) -> bool {
    text[..at].chars().next_back().is_some_and(class)
}

fn homes(text: &str, found: &mut Vec<String>) {
    for marker in ["/Users/", "/home/"] {
        for (at, _) in text.match_indices(marker) {
            if before_is(text, at, |c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-')) {
                continue;
            }
            let name: String = text[at + marker.len()..].chars().take_while(|c| !name_ends(*c)).collect();
            if !name.is_empty() && name != "user" {
                found.push(format!("the home folder of a person ({marker}{name})"));
            }
        }
    }
    // The folder as a Windows path, with one backslash or the two of a JSON in a JSON.
    for (at, _) in text.match_indices("Users") {
        let before = text[..at].trim_end_matches('\\');
        let after = text[at + "Users".len()..].trim_start_matches('\\');
        let (slashes_before, slashes_after) = (text[..at].len() - before.len(), text[at + "Users".len()..].len() - after.len());
        let drive = before.strip_suffix(':').and_then(|rest| rest.chars().next_back());
        if slashes_before == 0 || slashes_after == 0 || !drive.is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let name: String = after.chars().take_while(|c| !name_ends(*c)).collect();
        if !name.is_empty() && name != "user" {
            found.push(format!("the home folder of a person (C:\\Users\\{name})"));
        }
    }
    // The folder as an agent names a directory after it (`-Users-me-proj`).
    for marker in ["-Users-", "-home-"] {
        for (at, _) in text.match_indices(marker) {
            if before_is(text, at, |c| word_char(c) || c == '-') {
                continue;
            }
            let name: String = text[at + marker.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.')).collect();
            if !name.is_empty() && name != "user" {
                found.push(format!("the home folder of a person, as a directory's name ({marker}{name})"));
            }
        }
    }
}

/// `label(.label)+` at the start of `text`, the last label of letters only and at least two of them (`example.com`, not `1.2.3`).
fn domain_at(text: &str) -> Option<String> {
    let mut domain = String::new();
    let mut rest = text;
    let mut labels = 0;
    loop {
        let label: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '-').collect();
        if label.is_empty() {
            break;
        }
        domain.push_str(&label);
        labels += 1;
        rest = &rest[label.len()..];
        match rest.strip_prefix('.') {
            Some(more) if more.chars().next().is_some_and(char::is_alphanumeric) => {
                domain.push('.');
                rest = more;
            }
            _ => {
                let last_is_letters = label.chars().all(char::is_alphabetic) && label.chars().count() >= 2;
                return (labels >= 2 && last_is_letters).then_some(domain);
            }
        }
    }
    None
}

fn emails(text: &str, found: &mut Vec<String>) {
    for (at, _) in text.match_indices('@') {
        let local: String = text[..at].chars().rev().take_while(|c| mail_char(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        if local.is_empty() {
            continue;
        }
        let Some(domain) = domain_at(&text[at + 1..]) else { continue };
        if local == "REDACTED" || (local == "user" && domain == "example.com") {
            continue;
        }
        found.push(format!("an e-mail address ({local}@{domain})"));
    }
}

/// Keys and tokens by their shape: what begins the token, how many characters of it follow, and which besides the letters and digits.
const TOKENS: [(&str, usize, &str, &str); 13] = [
    ("sk-", 8, "_-", "a key that begins sk-"),
    ("ghp_", 16, "", "a token of GitHub (ghp_)"),
    ("gho_", 16, "", "a token of GitHub (gho_)"),
    ("ghu_", 16, "", "a token of GitHub (ghu_)"),
    ("ghs_", 16, "", "a token of GitHub (ghs_)"),
    ("ghr_", 16, "", "a token of GitHub (ghr_)"),
    ("github_pat_", 20, "_", "a token of GitHub (github_pat_)"),
    ("xoxb-", 10, "-", "a token of Slack"),
    ("xoxp-", 10, "-", "a token of Slack"),
    ("xoxa-", 10, "-", "a token of Slack"),
    ("xoxr-", 10, "-", "a token of Slack"),
    ("xoxs-", 10, "-", "a token of Slack"),
    ("AIza", 35, "_-", "a key of Google"),
];

fn tokens(text: &str, found: &mut Vec<String>) {
    for (marker, more, extra, what) in TOKENS {
        for (at, _) in text.match_indices(marker) {
            if before_is(text, at, word_char) {
                continue;
            }
            let run = text[at + marker.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || extra.contains(*c)).count();
            if run >= more {
                found.push(format!("{what}: {}", &text[at..at + marker.len() + run.min(12)]));
            }
        }
    }
    for (at, _) in text.match_indices("AKIA") {
        let run = text[at + 4..].chars().take_while(char::is_ascii_alphanumeric).count();
        let upper = text[at + 4..at + 4 + run].chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
        if run == 16 && upper && !before_is(text, at, |c| c.is_ascii_alphanumeric()) {
            found.push(format!("a key of AWS: {}", &text[at..at + 8]));
        }
    }
    for (at, _) in text.match_indices("eyJ") {
        let part = |s: &str| s.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')).count();
        let (a, rest) = (part(&text[at + 3..]), &text[at + 3..]);
        let rest = rest[a..].strip_prefix('.');
        let second = rest.map(part).unwrap_or(0);
        let third = rest.and_then(|rest| rest[second..].strip_prefix('.')).map(part).unwrap_or(0);
        if !before_is(text, at, word_char) && a >= 8 && second >= 8 && third >= 8 {
            found.push("a token of the kind JWT".to_string());
        }
    }
    let lower = text.to_ascii_lowercase();
    for (at, _) in lower.match_indices("bearer") {
        let rest = &text[at + "bearer".len()..];
        let value = rest.trim_start();
        let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '~' | '+' | '/' | '=' | '-');
        let token: String = value.chars().take_while(|c| word(*c)).collect();
        let lead: String = token.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>().to_ascii_lowercase();
        let plain = ["token", "tokens", "auth", "authentication", "authorization", "header", "scheme"].contains(&lead.as_str());
        if value.len() < rest.len() && token.len() >= 4 && !plain && !before_is(text, at, word_char) {
            found.push(format!("a Bearer header: {}", &text[at..at + "bearer ".len()]));
        }
    }
}

const SECRET_WORDS: [&str; 7] = ["key", "token", "secret", "authoriz", "password", "passwd", "credential"];

fn long_secret(value: &str) -> bool {
    let value = ["Bearer ", "Basic ", "Token "].iter().find_map(|prefix| value.strip_prefix(prefix)).unwrap_or(value);
    value.chars().count() >= 32 && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '.' | '~' | '-'))
}

/// `name=VALUE`, `"name":"VALUE"` in a text: the name says it is a secret and the value is as long as one.
fn keyed(text: &str, found: &mut Vec<String>) {
    for (at, sign) in text.match_indices([':', '=']) {
        let before = text[..at].trim_end().trim_end_matches(['"', '\'']);
        let key: String = before.chars().rev().take_while(|c| word_char(*c) || *c == '-').collect::<Vec<_>>().into_iter().rev().collect();
        let lower = key.to_ascii_lowercase();
        if !SECRET_WORDS.iter().any(|word| lower.contains(word)) {
            continue;
        }
        let value = text[at + sign.len()..].trim_start().trim_start_matches(['"', '\'']);
        let run: String = value.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '.' | '~' | '-')).collect();
        if run.chars().count() >= 32 {
            found.push(format!("a long value after the name `{key}`"));
        }
    }
}

/// What a text holds that is of a person or is a secret, said in words; none when it is clean.
pub(super) fn leaks(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    homes(text, &mut found);
    emails(text, &mut found);
    tokens(text, &mut found);
    keyed(text, &mut found);
    found
}

fn walk(value: &Value, key: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (name, inner) in map {
                found.extend(leaks(name));
                walk(inner, name, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|inner| walk(inner, key, found)),
        Value::String(text) => {
            found.extend(leaks(text));
            let lower = key.to_ascii_lowercase();
            if SECRET_WORDS.iter().any(|word| lower.contains(word)) && text != "REDACTED" && long_secret(text) {
                found.push(format!("a long value under the name `{key}`"));
            }
        }
        _ => {}
    }
}

/// What the line of a record holds: the text as it stands and, when it is a JSON, every key and every string in it as it reads when decoded.
pub(super) fn line_leaks(line: &str) -> Vec<String> {
    let mut found = leaks(line);
    if let Ok(value @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str::<Value>(line) {
        walk(&value, "", &mut found);
    }
    found.sort();
    found.dedup();
    found
}

/// What is wrong with a wire's text: a line that is no record of a wire, a time that is the clock of a day, and everything of a person.
pub(super) fn wire_problems(name: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut records = 0;
    for (number, raw) in text.lines().enumerate().filter(|(_, raw)| !raw.trim().is_empty()) {
        let at = format!("{name}, line {}", number + 1);
        let Ok(record) = serde_json::from_str::<Value>(raw) else {
            problems.push(format!("{at}: not JSON"));
            continue;
        };
        let (t, d, line) = (record.get("t").and_then(Value::as_f64), record.get("d").and_then(Value::as_str), record.get("line").and_then(Value::as_str));
        let (Some(t), Some(d), Some(line)) = (t, d, line) else {
            problems.push(format!("{at}: not a record of a wire ({{\"t\", \"d\", \"line\"}})"));
            continue;
        };
        records += 1;
        if !(0.0..1_000_000.0).contains(&t) {
            problems.push(format!("{at}: the time {t} is no count of seconds from the start"));
        }
        if !matches!(d, ">" | "<" | "!" | "x") {
            problems.push(format!("{at}: the direction {d:?} is none of > < ! x"));
        }
        let mut found = leaks(raw);
        found.extend(line_leaks(line));
        found.sort();
        found.dedup();
        problems.extend(found.into_iter().map(|what| format!("{at}: {what}")));
    }
    if records == 0 {
        problems.push(format!("{name}: no record at all"));
    }
    problems
}

/// Runs `python3 -B ARGS` in the folder of the crate: the output of both streams and whether it succeeded; none where there is no Python 3, or
/// where a place refuses it (the gate's sandbox says "Operation not permitted", a Mac with no developer tools says "xcode-select"): that is no
/// fault of the scrub, and the test says `SKIPPED` and passes.
pub(super) fn python(args: &[&str]) -> Option<(bool, String)> {
    let output = Command::new("python3")
        .arg("-B")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::null())
        .output();
    match output {
        Ok(output) => {
            let said = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            if !output.status.success() && (said.contains("Operation not permitted") || said.contains("xcode-select")) {
                println!("SKIPPED: python3 is refused here to run tools/wires/scrub.py ({})", said.trim());
                return None;
            }
            Some((output.status.success(), said))
        }
        Err(error) => {
            println!("SKIPPED: no python3 to run tools/wires/scrub.py here ({error})");
            None
        }
    }
}

#[test]
fn the_recorded_wires_hold_nothing_of_a_person() {
    let mut problems = Vec::new();
    let kept = wire_files().iter().filter(|path| path.extension().is_some_and(|ext| ext == "jsonl")).count();
    assert!(kept >= WIRES_KEPT, "{} holds {kept} wires and {WIRES_KEPT} were recorded: a folder that was emptied or moved is no clean folder", wires_folder().display());
    for path in wire_files() {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name} is not read: {error}"));
        if name.ends_with(".jsonl") {
            problems.extend(wire_problems(&name, &text));
        } else {
            problems.extend(leaks(&text).into_iter().map(|what| format!("{name}: {what}")));
        }
    }
    assert!(problems.is_empty(), "a recorded wire holds what is of a person; scrub it (tools/wires/scrub.py) before it is committed:\n{}", problems.join("\n"));
}

#[test]
fn the_recorded_wires_are_their_own_scrub() {
    let wires: Vec<String> =
        wire_files().iter().filter(|path| path.extension().is_some_and(|ext| ext == "jsonl")).map(|path| path.to_string_lossy().to_string()).collect();
    assert!(wires.len() >= WIRES_KEPT, "{} holds {} wires and {WIRES_KEPT} were recorded", wires_folder().display(), wires.len());
    let script = scrub_script().to_string_lossy().to_string();
    let mut args = vec![script.as_str(), "--check"];
    args.extend(wires.iter().map(String::as_str));
    if let Some((ok, said)) = python(&args) {
        assert!(ok, "a wire is not what its own scrub is (an id, a folder or a name that the scrub would still change):\n{said}");
    }
}

#[test]
fn the_scrub_passes_its_own_table_of_hostile_cases() {
    let script = scrub_script().to_string_lossy().to_string();
    if let Some((ok, said)) = python(&[&script, "--self-test"]) {
        assert!(ok && said.contains("20 of 20 hostile cases ok"), "the table of the scrub itself fails:\n{said}");
    }
}

#[test]
fn a_spoiled_wire_is_red_and_the_placeholders_are_not() {
    let clean = r#"{"t":0.5,"d":"<","line":"{\"cwd\":\"/tmp/work\",\"home\":\"/Users/user/.omp\",\"who\":\"user@example.com\"}"}"#;
    assert_eq!(wire_problems("clean", clean), Vec::<String>::new());
    let spoiled = clean.replace("/tmp/work", "/Users/jdoe/work");
    let problems = wire_problems("spoiled", &spoiled);
    assert!(problems.iter().any(|p| p.contains("/Users/jdoe") && p.contains("line 1")), "{problems:?}");
    assert!(!wire_problems("x", "this is no json").is_empty());
    assert!(!wire_problems("x", r#"{"t":1793229419,"d":"<","line":"{}"}"#).is_empty(), "the clock of a day is no count of seconds");
    assert!(!wire_problems("x", "").is_empty(), "a wire with no record is no wire");
}

/// Twenty things of a person or secrets in the shapes that a real recording holds them in: as a JSON, in a JSON that is in a JSON, escaped, in a
/// key, in the talk of standard error. The guard sees each of them, the scrub makes each of them clean, and what it makes is its own scrub.
const HOSTILE: [&str; 20] = [
    r#"{"path":"/Users/jdoe/Projects/ws/a.rs"}"#,
    r#"{"path":"/home/alice.smith/.ssh/id_rsa"}"#,
    r#"{"path":"C:\\Users\\Bobby\\Documents\\a.txt"}"#,
    r#"{"path":"\/Users\/carolyn\/x"}"#,
    r#"{"inner":"{\"path\":\"C:\\\\Users\\\\Dan\\\\x\"}"}"#,
    r#"{"/Users/dmitri/a.txt":true}"#,
    r#"{"dir":"/x/projects/-Users-fiona-Projects-ws/a.jsonl"}"#,
    r#"{"note":"write to jane.doe+work@corp.example.org now"}"#,
    r#"{"note":"mail: müller@bücher.de"}"#,
    "OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz0123456789 set",
    r#"{"t":"ghp_0123456789abcdefghijklmnopqrstuvwxyz"}"#,
    r#"{"b":"AKIAIOSFODNN7EXAMPLE"}"#,
    r#"{"h":"Authorization: BEARER abc.def-ghi_jkl123"}"#,
    r#"{"apiKey":"0123456789abcdef0123456789abcdef01234567"}"#,
    r#"{"raw":"{\"password\": \"0123456789abcdef0123456789abcdef\"}"}"#,
    "clone https://alice:hunter2@git.example.org/repo.git failed",
    "SLACK=xoxb-1234567890-abcdefghijklmnop",
    "jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THs",
    "GOOGLE=AIzaSyA-1234567890abcdefghijklmnopqrstu",
    r#"{"error":"ENOENT: /home/frank/.config/app token=0123456789abcdef0123456789abcdef"}"#,
];

#[test]
fn twenty_hostile_strings_are_seen_by_the_guard_and_made_clean_by_the_scrub() {
    for text in HOSTILE {
        assert!(!line_leaks(text).is_empty(), "the guard does not see what is of a person in: {text}");
    }
    let dir = std::env::temp_dir().join(format!("cursio-wires-hostile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (raw, clean) = (dir.join("raw.jsonl"), dir.join("clean.jsonl"));
    let records: Vec<String> =
        HOSTILE.iter().enumerate().map(|(n, line)| serde_json::json!({"t": n as f64 * 0.25, "d": "<", "line": line}).to_string()).collect();
    std::fs::write(&raw, records.join("\n") + "\n").unwrap();
    let script = scrub_script().to_string_lossy().to_string();
    let (raw_path, clean_path) = (raw.to_string_lossy().to_string(), clean.to_string_lossy().to_string());
    let Some((ok, said)) = python(&[&script, &raw_path, "-o", &clean_path]) else {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    };
    assert!(ok, "the scrub fails on the hostile strings:\n{said}");
    let text = std::fs::read_to_string(&clean).unwrap();
    let problems = wire_problems("clean", &text);
    assert_eq!(text.lines().count(), HOSTILE.len());
    assert!(problems.is_empty(), "the scrub leaves what is of a person:\n{}", problems.join("\n"));
    let (ok, said) = python(&[&script, "--check", &clean_path]).expect("python3 was there a moment ago");
    assert!(ok, "what the scrub made is not its own scrub:\n{said}");
    let _ = std::fs::remove_dir_all(&dir);
}
