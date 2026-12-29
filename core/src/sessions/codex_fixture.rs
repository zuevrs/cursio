//! A Codex home that is made up, for tests: the files that Codex Desktop writes, in the shapes that were seen of them (the kinds of
//! line and their order, the keys, the rough sizes), with words that no person
//! wrote. Nothing here is, or was taken from, anyone's session.
//!
//! The home has eight sessions in `sessions/`, one put away in `archived_sessions/`, `session_index.jsonl`, and (where `sqlite3`
//! is there to make it) `state_5.sqlite` with ten threads: seven of the eight, the one put away, and two whose files are gone.

use super::*;
use std::io::Write;
use serde_json::json;

/// The folders that the sessions were in, as whole paths of the system that runs the test: the same on a Unix, and under a drive on Windows, where a path with
/// no drive is no whole path and a session whose folder is not whole is left out of a listing.
#[cfg(unix)]
pub mod at {
    pub const W: &str = "/w";
    pub const APP: &str = "/w/app";
    pub const APP_CRATE: &str = "/w/app/crate";
    pub const OTHER: &str = "/w/other";
    pub const NEW_CHAT: &str = "/w/new-chat";
    pub const PROJ: &str = "/w/proj";
}
#[cfg(windows)]
pub mod at {
    pub const W: &str = r"C:\w";
    pub const APP: &str = r"C:\w\app";
    pub const APP_CRATE: &str = r"C:\w\app\crate";
    pub const OTHER: &str = r"C:\w\other";
    pub const NEW_CHAT: &str = r"C:\w\new-chat";
    pub const PROJ: &str = r"C:\w\proj";
}

/// The project that the sessions are asked for, in most tests.
pub const PROJECT: &str = at::APP;

/// How a session is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Codex as it is now: `ordinal` on each line, the keys of a record in alphabetical order (so that `role` and `type` of a
    /// message come after its content).
    New,
    /// The same, with a first message that is one line of 2 MB: its words, then two pictures.
    Pictures,
    /// Codex as it was: no `ordinal`, `timestamp` and `type` before the payload, and the keys of a record as it names them.
    Old,
}

/// A session of the fixture, and what is said of it in the places that say anything.
#[derive(Clone, Copy, Debug)]
pub struct Sess {
    pub id: &'static str,
    /// The folder its file says it was in (none: the `session_meta` has no `cwd`).
    pub cwd: Option<&'static str>,
    /// What was asked first.
    pub asked: &'static str,
    /// The name `session_index.jsonl` has for it.
    pub index: Option<&'static str>,
    /// The title and the folder that the database has for the thread (none: it has no row for it).
    pub row: Option<(&'static str, &'static str)>,
    pub shape: Shape,
    pub days_ago: u64,
}

/// The eight sessions of `sessions/`: five are in the project (one in a folder inside it), three are not.
pub const SESSIONS: [Sess; 8] = [
    // The index names it, and the database has a title that is what was asked: the index's is the name.
    Sess { id: "a1", cwd: Some(at::APP), asked: "rename the widget", index: Some("Widget rename"), row: Some(("rename the widget", at::APP)), shape: Shape::New, days_ago: 2 },
    // The database has a title, the index has none.
    Sess { id: "a2", cwd: Some(at::APP_CRATE), asked: "why does the kettle whistle", index: None, row: Some(("Kettle whistle", at::APP_CRATE)), shape: Shape::New, days_ago: 3 },
    // The database knows the thread and has no title for it.
    Sess { id: "a3", cwd: Some(at::APP), asked: "plant the garden", index: None, row: Some(("", at::APP)), shape: Shape::New, days_ago: 4 },
    // What was asked first is a line of 2 MB, and nothing else names it.
    Sess { id: "a4", cwd: Some(at::APP), asked: "sort the pictures by colour", index: None, row: Some(("", at::APP)), shape: Shape::Pictures, days_ago: 5 },
    // Written by an older Codex, which kept no database.
    Sess { id: "a5", cwd: Some(at::APP), asked: "mend the fence", index: None, row: None, shape: Shape::Old, days_ago: 6 },
    // Not in the project.
    Sess { id: "o1", cwd: Some(at::OTHER), asked: "paint the shed", index: None, row: Some(("Shed paint", at::OTHER)), shape: Shape::New, days_ago: 7 },
    Sess { id: "o2", cwd: Some(at::NEW_CHAT), asked: "bake the bread", index: Some("Bread"), row: Some(("bake the bread", at::NEW_CHAT)), shape: Shape::New, days_ago: 8 },
    // The file does not say where it was: the database does.
    Sess { id: "o3", cwd: None, asked: "what day is it", index: None, row: Some(("what day is it", at::W)), shape: Shape::New, days_ago: 9 },
];

/// The session that was put away: it is in `archived_sessions/`, and the database says `archived`.
pub const PUT_AWAY: Sess = Sess {
    id: "x1",
    cwd: Some(at::APP),
    asked: "dig the old beds",
    index: None,
    row: Some(("Old garden notes", at::APP)),
    shape: Shape::New,
    days_ago: 20,
};

/// Threads that the database has and whose files are gone (a test of Cursio's own made them): the index knows the first.
pub const GONE: [&str; 2] = ["g1", "g2"];

impl Sess {
    /// The title the session is listed under, when it is the database that is there to say (or is not).
    pub fn title(&self, database: bool) -> &'static str {
        match (self.index, self.row) {
            (Some(name), _) => name,
            (None, Some((title, _))) if database && !title.is_empty() => title,
            _ => self.asked,
        }
    }

    /// Whether the title is a name that Codex Desktop gives it.
    pub fn named(&self, database: bool) -> bool {
        self.index.is_some() || (database && self.row.is_some_and(|(title, _)| !title.is_empty()))
    }

    /// The folder it is listed in: its file says, else the database; none when neither does.
    pub fn folder(&self, database: bool) -> Option<&'static str> {
        self.cwd.or(self.row.filter(|_| database).map(|(_, folder)| folder))
    }
}

/// Words that no one wrote, for the length that a real line has.
pub fn filler(bytes: usize) -> String {
    const WORDS: [&str; 12] = ["mellow", "quartz", "lantern", "pebble", "orbit", "thimble", "juniper", "copper", "harbor", "velvet", "sparrow", "anvil"];
    let mut text = String::with_capacity(bytes + 8);
    let mut word = 0;
    while text.len() < bytes {
        text.push_str(WORDS[word % WORDS.len()]);
        text.push(' ');
        word += 7;
    }
    text.truncate(bytes);
    text
}

/// What a picture pasted into a message is written as: a long string with no quote in it.
pub fn pixels(bytes: usize) -> String {
    format!("data:image/png;base64,{}", "iVBORw0KGgo".repeat(bytes / 11))
}

/// One line of a rollout: a record of `kind` with `payload`.
fn record(shape: Shape, ordinal: usize, kind: &str, payload: Value) -> String {
    let at = format!("2026-09-14T10:{:02}:{:02}.000Z", ordinal / 60 % 60, ordinal % 60);
    match shape {
        Shape::Old => json!({"timestamp": at, "type": kind, "payload": payload}),
        _ => json!({"ordinal": ordinal, "payload": payload, "timestamp": at, "type": kind}),
    }
    .to_string()
}

/// A part of a message that is words (`kind` is `input_text` or `output_text`).
pub fn words(shape: Shape, kind: &str, text: &str) -> Value {
    match shape {
        Shape::Old => json!({"type": kind, "text": text}),
        _ => json!({"text": text, "type": kind}),
    }
}

/// A part of a message that is a picture.
pub fn picture(shape: Shape, bytes: usize) -> Value {
    match shape {
        Shape::Old => json!({"type": "input_image", "image_url": pixels(bytes)}),
        _ => json!({"image_url": pixels(bytes), "type": "input_image"}),
    }
}

/// A message of the conversation.
pub fn message(shape: Shape, role: &str, parts: Vec<Value>) -> Value {
    match shape {
        Shape::Old => json!({"type": "message", "role": role, "content": parts}),
        _ => json!({"content": parts, "role": role, "type": "message"}),
    }
}

/// A line that says a message, as a rollout has it.
pub fn said(shape: Shape, ordinal: usize, role: &str, parts: Vec<Value>) -> String {
    record(shape, ordinal, "response_item", message(shape, role, parts))
}

/// The lines of a session: the eight kinds of line of a rollout, in the order and about the sizes they come in.
pub fn lines(sess: &Sess) -> Vec<String> {
    let shape = sess.shape;
    let folder = sess.cwd.unwrap_or(at::W);
    let mut meta = serde_json::Map::new();
    meta.insert("id".into(), json!(sess.id));
    meta.insert("session_id".into(), json!(sess.id));
    meta.insert("timestamp".into(), json!("2026-09-14T10:00:00.000Z"));
    if let Some(cwd) = sess.cwd {
        meta.insert("cwd".into(), json!(cwd));
    }
    for (key, value) in [("originator", json!("Codex Desktop")), ("cli_version", json!("0.154.0")), ("source", json!("vscode"))] {
        meta.insert(key.into(), value);
    }
    meta.insert("model_provider".into(), json!("acme"));
    meta.insert("context_window".into(), json!(200_000));
    meta.insert("history_mode".into(), json!("legacy"));
    meta.insert("base_instructions".into(), json!(filler(20_000)));
    let input = |text: String| words(shape, "input_text", &text);
    let asked = if shape == Shape::Pictures {
        // Words, then the pictures pasted in with them: 2 MB the line.
        said(shape, 8, "user", vec![input(sess.asked.to_string()), picture(shape, 1_000_000), picture(shape, 1_000_000)])
    } else {
        said(shape, 8, "user", vec![input(sess.asked.to_string())])
    };
    let environment = format!("<environment_context>\n  <cwd>{folder}</cwd>\n  <shell>zsh</shell>\n</environment_context>");
    if shape == Shape::Old {
        return vec![
            record(shape, 0, "session_meta", Value::Object(meta)),
            said(shape, 1, "user", vec![input(environment)]),
            asked,
            said(shape, 3, "assistant", vec![words(shape, "output_text", &filler(300))]),
            record(shape, 4, "event_msg", json!({"type": "token_count", "info": null})),
        ];
    }
    vec![
        record(shape, 0, "session_meta", Value::Object(meta)),
        record(shape, 1, "event_msg", json!({"turn_id": "t1", "type": "task_started"})),
        said(shape, 2, "developer", (0..4).map(|part| input(format!("{}{}", if part == 0 { "<app-context " } else { "" }, filler(4_000)))).collect()),
        said(shape, 3, "developer", vec![input(filler(2_800))]),
        said(shape, 4, "developer", vec![input(filler(900))]),
        said(shape, 5, "user", vec![input(environment)]),
        record(shape, 6, "world_state", json!({"full": true, "state": filler(8_000)})),
        record(
            shape,
            7,
            "turn_context",
            json!({"approval_policy": "never", "cwd": folder, "effort": "high", "model": "acme-1", "summary": "auto", "timezone": "UTC", "turn_id": "t1", "notes": filler(2_000)}),
        ),
        asked,
        record(shape, 9, "event_msg", json!({"item": {"id": "i1", "text": filler(300)}, "type": "item_completed"})),
        record(shape, 10, "event_msg", json!({"item": {"id": "i2", "text": filler(300)}, "type": "item_completed"})),
        record(shape, 11, "response_item", json!({"content": [words(shape, "output_text", &filler(300))], "phase": "commentary", "role": "assistant", "type": "message"})),
        record(shape, 12, "response_item", json!({"arguments": "{\"command\":[\"ls\"]}", "call_id": "c1", "name": "shell", "status": "completed", "type": "function_call"})),
        record(shape, 13, "token_usage_record", json!({"usage": {"input": 1200, "output": 300}, "note": filler(500)})),
        record(shape, 14, "event_msg", json!({"info": null, "type": "token_count"})),
        record(shape, 15, "compacted", json!({"message": filler(200)})),
        record(shape, 16, "inter_agent_communication_metadata", json!({"agent": "main", "turn": 1})),
        record(shape, 17, "event_msg", json!({"settings": filler(1_900), "type": "thread_settings_applied"})),
        record(shape, 18, "event_msg", json!({"turn_id": "t1", "type": "task_complete"})),
    ]
}

/// A thread that Codex went on in a second rollout after it was rewound, shaped as the one pair that was seen was (its keys and its numbers; the
/// words are made up). The first file has the lines the thread kept and, after them, the lines the rewind took away; the second says in `history_base`
/// where the first stops (`end_byte_offset` is the end of one of its lines, and the first file is the longer) and has what was said after.
pub struct Rewound {
    pub id: &'static str,
    pub first: PathBuf,
    pub second: PathBuf,
    /// How many bytes of the first file are the thread's, and how many lines of it.
    pub kept: u64,
    pub kept_lines: usize,
}

/// What a rewound thread's second file is named after: `rollout-<time>-<thread>_<this>.jsonl`.
pub const SECOND_ROLLOUT: &str = "0192e3a1-7c4b-7000-8000-00000000cafe";

/// A rewound thread under `home/sessions/`: its first file was last written five days before `now`, its second three. In the first, the thread asked to
/// plant and to water the sunflowers (kept), then to dig them up (taken away); in the second, to plant the tulips. Each file says what it had used so far,
/// the first one a total that comes after the part that was taken away.
pub fn put_rewound(home: &Path, now: SystemTime) -> Rewound {
    let (id, shape) = ("rw1", Shape::New);
    let input = |text: &str| vec![words(shape, "input_text", text)];
    let output = |text: &str| vec![words(shape, "output_text", text)];
    let total = |ordinal: usize, fresh: u64, out: u64| {
        let usage = json!({"cached_input_tokens": 0, "input_tokens": fresh, "output_tokens": out, "total_tokens": fresh + out});
        record(shape, ordinal, "event_msg", json!({"info": {"total_token_usage": usage}, "type": "token_count"}))
    };
    let meta = |ordinal: usize, base: Option<(usize, u64)>| {
        let mut meta = serde_json::Map::new();
        meta.insert("id".into(), json!(id));
        meta.insert("session_id".into(), json!(id));
        if let Some((lines, bytes)) = base {
            meta.insert("history_base".into(), json!({"end_byte_offset": bytes, "end_ordinal_exclusive": lines, "thread_id": id}));
        }
        for (key, value) in [
            ("history_mode", json!("paginated")),
            ("thread_source", json!("user")),
            ("originator", json!("Codex Desktop")),
            ("cli_version", json!("0.154.0")),
            ("cwd", json!(at::APP)),
            ("model_provider", json!("acme")),
            ("timestamp", json!("2026-09-14T10:00:00.000Z")),
        ] {
            meta.insert(key.into(), value);
        }
        record(shape, ordinal, "session_meta", Value::Object(meta))
    };
    let environment = format!("<environment_context>\n  <cwd>{}</cwd>\n</environment_context>", at::APP);
    let mut first = vec![
        meta(0, None),
        record(shape, 1, "event_msg", json!({"turn_id": "t1", "type": "task_started"})),
        said(shape, 2, "user", input(&environment)),
        said(shape, 3, "user", input("plant the sunflowers")),
        said(shape, 4, "assistant", output("The sunflowers are planted.")),
        total(5, 1_000, 100),
        said(shape, 6, "user", input("water the sunflowers")),
        said(shape, 7, "assistant", output("The sunflowers are watered.")),
    ];
    let kept_lines = first.len();
    let kept = first.iter().map(|line| line.len() as u64 + 1).sum();
    first.extend([
        said(shape, 8, "user", input("dig up the sunflowers")),
        said(shape, 9, "assistant", output("The sunflowers are dug up.")),
        total(10, 1_500, 200),
    ]);
    let second = [
        meta(kept_lines, Some((kept_lines, kept))),
        record(shape, kept_lines + 1, "event_msg", json!({"settings": filler(300), "type": "thread_settings_applied"})),
        record(shape, kept_lines + 2, "event_msg", json!({"started_at": 1_789_380_000, "turn_id": "t2", "type": "task_started"})),
        said(shape, kept_lines + 3, "user", input("plant the tulips")),
        said(shape, kept_lines + 4, "assistant", output("The tulips are in.")),
        total(kept_lines + 5, 400, 50),
    ];
    let sessions = home.join("sessions/2026/09");
    let (first_file, second_file) = (
        sessions.join(format!("10/rollout-2026-09-10T10-00-00-{id}.jsonl")),
        sessions.join(format!("12/rollout-2026-09-12T10-00-00-{id}_{SECOND_ROLLOUT}.jsonl")),
    );
    put(&first_file, &first, Duration::from_secs(5 * 86_400), now);
    put(&second_file, &second, Duration::from_secs(3 * 86_400), now);
    Rewound { id, first: first_file, second: second_file, kept, kept_lines }
}

/// A file of `lines` that was last written `age` seconds before `now`.
pub fn put(path: &Path, lines: &[String], age: Duration, now: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = File::create(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(now - age).unwrap();
}

/// The `threads` table, as Codex Desktop's own file has it (its indexes and triggers are left out: what is read is the rows).
const DDL: &str = "CREATE TABLE threads (
    id TEXT PRIMARY KEY,
    rollout_path TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    source TEXT NOT NULL,
    model_provider TEXT NOT NULL,
    cwd TEXT NOT NULL,
    title TEXT NOT NULL,
    sandbox_policy TEXT NOT NULL,
    approval_mode TEXT NOT NULL,
    tokens_used INTEGER NOT NULL DEFAULT 0,
    has_user_event INTEGER NOT NULL DEFAULT 0,
    archived INTEGER NOT NULL DEFAULT 0,
    archived_at INTEGER,
    git_sha TEXT,
    git_branch TEXT,
    git_origin_url TEXT
, cli_version TEXT NOT NULL DEFAULT '', first_user_message TEXT NOT NULL DEFAULT '', agent_nickname TEXT, agent_role TEXT, memory_mode TEXT NOT NULL DEFAULT 'enabled', model TEXT, reasoning_effort TEXT, agent_path TEXT, created_at_ms INTEGER, updated_at_ms INTEGER, thread_source TEXT, preview TEXT NOT NULL DEFAULT '', recency_at INTEGER NOT NULL DEFAULT 0, recency_at_ms INTEGER NOT NULL DEFAULT 0, history_mode TEXT NOT NULL DEFAULT 'legacy', name TEXT, is_pinned INTEGER NOT NULL DEFAULT 0, thread_section_id TEXT
    REFERENCES thread_sections(id) ON DELETE SET NULL, section_position INTEGER, section_entered_at_ms INTEGER, project_id TEXT
    REFERENCES projects(id) ON DELETE SET NULL, originator TEXT, daybreak_enabled BOOLEAN, creator_user_id TEXT, creator_account_id TEXT);
";

/// A Codex home in a temporary folder.
pub struct Fixture {
    /// Everything is in this folder: a test removes it when it is done.
    pub dir: PathBuf,
    /// `CODEX_HOME`.
    pub home: PathBuf,
    pub now: SystemTime,
    /// Whether the database was made: `sqlite3` is there to make it.
    pub database: bool,
}

impl Fixture {
    pub fn new(name: &str) -> Fixture {
        let dir = std::env::temp_dir().join(format!("cursio-codex-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("codex");
        std::fs::create_dir_all(&home).unwrap();
        let now = SystemTime::now();
        let mut fixture = Fixture { dir, home, now, database: false };
        for sess in &SESSIONS {
            put(&fixture.rollout(sess), &lines(sess), Duration::from_secs(sess.days_ago * 86_400), now);
        }
        let put_away = fixture.home.join("archived_sessions").join("rollout-2026-09-12T08-00-00-x1.json");
        put(&put_away, &lines(&PUT_AWAY), Duration::from_secs(PUT_AWAY.days_ago * 86_400), now);
        fixture.write_index();
        fixture.database = fixture.make_database();
        fixture
    }

    /// The agents' folders, Codex's being this one.
    pub fn homes(&self) -> Homes {
        Homes { claude: self.dir.join("claude"), codex: self.home.clone(), omp: self.dir.join("omp"), pi: self.dir.join("pi") }
    }

    /// Where the file of a session is.
    pub fn rollout(&self, sess: &Sess) -> PathBuf {
        let day = 30 - sess.days_ago;
        self.home.join(format!("sessions/2026/09/{day:02}/rollout-2026-09-{day:02}T10-00-00-{}.jsonl", sess.id))
    }

    /// `session_index.jsonl`: an old name for the first session that is named (the last entry is the name), a line that is not
    /// one, a name for a thread that has no file, and an entry that names nothing.
    fn write_index(&self) {
        let entry = |id: &str, name: &str| json!({"id": id, "thread_name": name, "updated_at": "2026-09-14T10:00:00Z"}).to_string();
        let mut lines = vec![entry("a1", "Widget rename, the first time")];
        lines.push("this line is not JSON".to_string());
        for sess in SESSIONS.iter().chain([&PUT_AWAY]).filter(|sess| sess.index.is_some()) {
            lines.push(entry(sess.id, sess.index.unwrap()));
        }
        lines.push(entry(GONE[0], "Ghost"));
        lines.push(json!({"id": "a3", "updated_at": "2026-09-14T10:00:00Z"}).to_string());
        put(&self.home.join("session_index.jsonl"), &lines, Duration::from_secs(86_400), self.now);
    }

    /// `state_5.sqlite` with ten threads, made by `sqlite3`: false where there is none to make it with.
    fn make_database(&self) -> bool {
        let quoted = |text: &str| format!("'{}'", text.replace('\'', "''"));
        let mut sql = DDL.to_string();
        let mut row = |id: &str, path: &Path, folder: &str, title: &str, archived: bool, originator: &str| {
            sql.push_str(&format!(
                "INSERT INTO threads (id, rollout_path, created_at, updated_at, source, model_provider, cwd, title, sandbox_policy, \
                 approval_mode, archived, first_user_message, preview, originator) VALUES ({}, {}, 1789380000, 1789380100, 'vscode', \
                 'acme', {}, {}, 'danger-full-access', 'never', {}, {}, {}, {});\n",
                quoted(id),
                quoted(&path.to_string_lossy()),
                quoted(folder),
                quoted(title),
                u8::from(archived),
                quoted(title),
                quoted(title),
                quoted(originator),
            ));
        };
        for sess in SESSIONS.iter().filter(|sess| sess.row.is_some()) {
            let (title, folder) = sess.row.unwrap();
            row(sess.id, &self.rollout(sess), folder, title, false, "Codex Desktop");
        }
        let (title, folder) = PUT_AWAY.row.unwrap();
        row(PUT_AWAY.id, &self.home.join("archived_sessions/rollout-2026-09-12T08-00-00-x1.json"), folder, title, true, "Codex Desktop");
        for id in GONE {
            let path = self.home.join(format!("sessions/2026/09/01/rollout-2026-09-01T10-00-00-{id}.jsonl"));
            row(id, &path, at::PROJ, "made by a test", false, "cursio");
        }
        match std::process::Command::new("sqlite3").arg(self.home.join("state_5.sqlite")).arg(sql).output() {
            Ok(done) => done.status.success(),
            Err(_) => false,
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_fixture_is_what_it_says_it_is() {
    let fixture = Fixture::new("fixture");
    // Eight sessions and the one that is put away; the index, and the database where sqlite3 made it.
    let rollouts = |dir: &str| {
        let mut found = Vec::new();
        collect_rollouts_in(&fixture.home.join(dir), &mut found);
        found.len()
    };
    assert_eq!((rollouts("sessions"), rollouts("archived_sessions")), (8, 1));
    // The lines are the eight kinds that Codex writes, in the order it writes them, with the first message ninth.
    let kinds = |sess: &Sess| -> Vec<String> {
        lines(sess).iter().map(|line| serde_json::from_str::<Value>(line).unwrap()["type"].as_str().unwrap().to_string()).collect()
    };
    let new = kinds(&SESSIONS[0]);
    for kind in ["session_meta", "event_msg", "response_item", "turn_context", "world_state", "token_usage_record", "compacted", "inter_agent_communication_metadata"] {
        assert!(new.iter().any(|seen| seen == kind), "{kind}");
    }
    assert_eq!(&new[..9], ["session_meta", "event_msg", "response_item", "response_item", "response_item", "response_item", "world_state", "turn_context", "response_item"]);
    // The old file has no ordinal, the new one has it on each line; the pictures make the ninth line two MB.
    let first = |sess: &Sess| serde_json::from_str::<Value>(&lines(sess)[0]).unwrap();
    assert!(first(&SESSIONS[0]).get("ordinal").is_some() && first(&SESSIONS[4]).get("ordinal").is_none());
    assert!(lines(&SESSIONS[3])[8].len() > 2_000_000 && lines(&SESSIONS[0])[8].len() < 1_000);
    // No folder in the file of the last one; the index has the last entry of a name, a line that is not JSON, and a ghost.
    assert!(first(&SESSIONS[7])["payload"].get("cwd").is_none());
    let index = std::fs::read_to_string(fixture.home.join("session_index.jsonl")).unwrap();
    assert!(index.lines().any(|line| line.contains("Ghost")) && index.lines().any(|line| !line.starts_with('{')));
    if fixture.database {
        let said = std::process::Command::new("sqlite3")
            .arg(fixture.home.join("state_5.sqlite"))
            .arg("select count(*), sum(archived), sum(originator = 'cursio') from threads")
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), "10|1|2");
    } else {
        eprintln!("SKIPPED: no sqlite3 to make a database with; the files are checked");
    }
}

/// The rollouts under `dir`, of any extension, a few folders deep.
fn collect_rollouts_in(dir: &Path, into: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect_rollouts_in(&entry.path(), into);
        } else if entry.file_name().to_string_lossy().starts_with("rollout-") {
            into.push(entry.path());
        }
    }
}
