//! The readers of `session_picks` against a hostile file (`build221`, question 8).
//!
//! A reader runs on the thread that draws, at the press of the switch, and reads files that belong to a program that Cursio does not control: a log that has grown to two hundred
//! megabytes, a line that is five, a half-written last line, a byte-order mark, a Windows line end, a field of the wrong type, a link to a device, a pipe, a file that nobody may read.
//! One table runs every reader against every one of those shapes, and says what a reader may do: say what the clean file says, or nothing, and take no longer than a second or two. It
//! never panics and never says anything else. A few shapes are said more exactly: what lies before a half-written last line is read, and so is the end of a file that is longer than any
//! session, for the readers of a log (the end is read, never the whole). The line walker of omp reads pi's file as well, with its own words for a model, so pi is a row of the table too.
//! Droid's settings file and Grok's summary are documents of the table, Grok's log of turns and Gemini CLI's chat are logs of it (b5375). The databases of OpenCode, Cursor Agent, Devin and Hermes Agent
//! are read by `sqlite3`, and a file that is no database is a hostile file of their own: cut, with another header, or with a page count that no file of that size has (the last section).
//!
//! Every file is made by the test in a folder of its own and every agent's home is a made-up one (`sessions::homes_for_test`, `procinfo::pin_home_in_test`): no real file is read and
//! no agent runs.

use super::session_picks::{Found, Look};
#[cfg(unix)]
use super::session_picks::{self, Pick};
use super::session_picks_dsh::read_in;
use super::session_picks_fixture::place;
use crate::sessions::{self, Product};
#[cfg(unix)]
use crate::sessions::Homes;
use crate::vendors::dsh::{dsh_past_sessions, dsh_session_has_no_turn};
#[cfg(unix)]
use crate::vendors::dsh::iso_of;
#[cfg(unix)]
use std::any::Any;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The session that every reader is asked for.
const SESSION: &str = "5b0e4c2a-9d11-4f3e-a7c8-2e6f1d9b3a40";
// What the table test and the database test below use (the rigs of the agents, the ways a file can lie, the watch on a reading, the broken databases and the ids that they ask for)
// is built only where those two are, which is for a Unix: three shapes of the table are a link to a device, a pipe and a file that nobody may read, which only a Unix can make.
// The other tests of this file need none of it, so a build for Windows leaves it out and has no dead code.
#[cfg(unix)]
const OPENCODE_SESSION: &str = "ses_hostile1";
#[cfg(unix)]
const CURSOR_CHAT: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f03";

/// How long a reading may take: a whole file of two hundred megabytes read in a second is a fault, and so is a wait on a pipe.
const WITHIN: Duration = Duration::from_secs(3);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// A time after the screen began, as a line of a transcript writes it.
#[cfg(unix)]
fn later() -> String {
    iso_of(now() + 120)
}

/// When the screen began: a minute ago, so that a file written now is after it (and after the seconds that a screen that starts writes its own state in).
#[cfg(unix)]
fn begun() -> SystemTime {
    SystemTime::now() - Duration::from_secs(60)
}

/// How a reader's file is laid out.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Whole lines, the end of which says what is in force (a transcript, a log).
    Lines,
    /// One document (`model.json`, `cli-config.json`): no part of it says anything alone.
    Document,
}

/// One reader with its file, in a made-up home.
#[cfg(unix)]
struct Rig {
    name: &'static str,
    kind: Kind,
    /// Whether the reader looks at the END of a file that is longer than any session (and so says what the clean one says), and not at none of it.
    reads_the_end: bool,
    /// Where the file is.
    file: PathBuf,
    /// The text that says something, one line of it (or of the document) at a time; and the same with a field of the wrong type.
    good: Vec<String>,
    /// How many of the first lines of `good` begin the session (they say which session it is, and what was asked first): the reader finds the session by them, in a file of any length,
    /// and what carries the picks comes after them, at the end.
    head: usize,
    wrong: Vec<String>,
    /// What the clean file says.
    want: Found,
    /// What the reader says of the file as it lies now.
    read: Box<dyn Fn() -> Found>,
    /// The homes and the environment that the test holds in place while the rig lives.
    _pins: Vec<Box<dyn Any>>,
}

#[cfg(unix)]
fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

#[cfg(unix)]
fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[cfg(unix)]
fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

#[cfg(unix)]
fn project(dir: &Path) -> PathBuf {
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// Claude Code's transcript: a reply after the screen began says the model that it ran.
#[cfg(unix)]
fn claude(dir: &Path) -> Rig {
    let root = project(dir);
    let homes = homes_in(dir);
    let file = homes.claude.join("projects").join(sessions::claude_folder(&root)).join(format!("{SESSION}.jsonl"));
    let cwd = root.display();
    let good = vec![
        format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"a question"}}}}"#),
        format!(r#"{{"type":"assistant","cwd":"{cwd}","timestamp":"{}","message":{{"role":"assistant","model":"claude-opus-4-5-20251101","content":"an answer"}}}}"#, later()),
    ];
    let wrong = vec![good[0].clone(), format!(r#"{{"type":"assistant","cwd":"{cwd}","timestamp":12,"message":{{"model":{{"id":5}},"content":7}}}}"#)];
    let pin = sessions::homes_for_test(homes);
    let read = Box::new(move || session_picks::read(&Look { product: Product::Claude, cwd: &root, session: SESSION, since: begun(), alone: true }));
    Rig { name: "claude", kind: Kind::Lines, reads_the_end: true, file, good, head: 1, wrong, want: Found { model: Some(Pick::Ran("claude-opus-4-5-20251101".into())), ..Found::default() }, read, _pins: vec![Box::new(pin)] }
}

/// Codex's rollout: the `turn_context` of a turn after the screen began.
#[cfg(unix)]
fn codex(dir: &Path) -> Rig {
    let root = project(dir);
    let homes = homes_in(dir);
    let file = homes.codex.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-00-00-{SESSION}.jsonl"));
    let cwd = root.display();
    let good = vec![
        format!(r#"{{"type":"session_meta","payload":{{"id":"{SESSION}","cwd":"{cwd}"}}}}"#),
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"a question"}}"#.to_string(),
        format!(r#"{{"type":"turn_context","timestamp":"{}","payload":{{"model":"gpt-5.2-codex","effort":"high"}}}}"#, later()),
    ];
    let wrong = vec![good[0].clone(), good[1].clone(), format!(r#"{{"type":"turn_context","timestamp":"{}","payload":{{"model":["gpt"],"effort":9}}}}"#, later())];
    let pin = sessions::homes_for_test(homes);
    let read = Box::new(move || session_picks::read(&Look { product: Product::Codex, cwd: &root, session: SESSION, since: begun(), alone: true }));
    Rig { name: "codex", kind: Kind::Lines, reads_the_end: true, file, good, head: 2, wrong, want: Found { model: pick("gpt-5.2-codex"), effort: pick("high"), ..Found::default() }, read, _pins: vec![Box::new(pin)] }
}

/// omp's session file: a `model_change` and a `thinking_level_change` line after the screen began.
#[cfg(unix)]
fn omp(dir: &Path) -> Rig {
    let root = project(dir);
    let homes = homes_in(dir);
    let file = homes.omp.join("sessions").join(sessions::omp_folder(&root)).join(format!("2026-10-12T10-00-00-000Z_{SESSION}.jsonl"));
    let cwd = root.display();
    let good = vec![
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{SESSION}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#),
        r#"{"type":"message","id":"u1","message":{"role":"user","content":[{"type":"text","text":"a question"}]}}"#.to_string(),
        format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","model":"anthropic/claude-opus-4-5","role":"default"}}"#, later()),
        format!(r#"{{"type":"thinking_level_change","id":"t1","timestamp":"{}","thinkingLevel":"high","configured":"high"}}"#, later()),
    ];
    let mut wrong = good[..3].to_vec();
    wrong.push(format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","model":{{"a":1}},"role":3}}"#, later()));
    wrong.push(format!(r#"{{"type":"thinking_level_change","id":"t1","timestamp":"{}","thinkingLevel":[1]}}"#, later()));
    let pin = sessions::homes_for_test(homes);
    let read = Box::new(move || session_picks::read(&Look { product: Product::Omp, cwd: &root, session: SESSION, since: begun(), alone: true }));
    Rig { name: "omp", kind: Kind::Lines, reads_the_end: true, file, good, head: 3, wrong, want: Found { model: pick("anthropic/claude-opus-4-5"), effort: pick("high"), ..Found::default() }, read, _pins: vec![Box::new(pin)] }
}

/// pi's session file, which omp's line walker reads too: its `model_change` names the model by `provider` and `modelId`, and its `thinking_level_change` says the level.
#[cfg(unix)]
fn pi(dir: &Path) -> Rig {
    let root = project(dir);
    let homes = homes_in(dir);
    let file = homes.pi.join("sessions").join(sessions::omp_folder(&root)).join(format!("2026-10-12T10-00-00-000Z_{SESSION}.jsonl"));
    let cwd = root.display();
    let good = vec![
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{SESSION}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#),
        r#"{"type":"message","id":"u1","message":{"role":"user","content":[{"type":"text","text":"a question"}]}}"#.to_string(),
        format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","provider":"anthropic","modelId":"claude-opus-4-5"}}"#, later()),
        format!(r#"{{"type":"thinking_level_change","id":"t1","timestamp":"{}","thinkingLevel":"high"}}"#, later()),
    ];
    let mut wrong = good[..3].to_vec();
    wrong.push(format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","provider":{{"a":1}},"modelId":["x"]}}"#, later()));
    wrong.push(format!(r#"{{"type":"thinking_level_change","id":"t1","timestamp":"{}","thinkingLevel":[1]}}"#, later()));
    let pin = sessions::homes_for_test(homes);
    let read = Box::new(move || session_picks::read(&Look { product: Product::Pi, cwd: &root, session: SESSION, since: begun(), alone: true }));
    Rig { name: "pi", kind: Kind::Lines, reads_the_end: true, file, good, head: 3, wrong, want: Found { model: pick("anthropic/claude-opus-4-5"), effort: pick("high"), ..Found::default() }, read, _pins: vec![Box::new(pin)] }
}

/// OpenCode's `model.json` (its database is not there, which is a shape of its own: nothing is found in it).
#[cfg(unix)]
fn opencode(dir: &Path) -> Rig {
    let home = dir.join("home");
    let state = home.join(".local/state/opencode");
    std::fs::create_dir_all(&state).unwrap();
    let pin = crate::procinfo::pin_home_in_test(home);
    let environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let good = lines(&[
        "{",
        r#"  "recent": [{"providerID": "openai", "modelID": "gpt-5.2"}],"#,
        r#"  "favorite": [],"#,
        r#"  "variant": {"openai/gpt-5.2": "max"}"#,
        "}",
    ]);
    let wrong = lines(&["{", r#"  "recent": [{"providerID": 4, "modelID": ["gpt-5.2"]}],"#, r#"  "variant": "max""#, "}"]);
    let read = Box::new(|| session_picks::read(&Look { product: Product::OpenCode, cwd: Path::new("/work/app"), session: OPENCODE_SESSION, since: begun(), alone: true }));
    Rig { name: "opencode", kind: Kind::Document, reads_the_end: false, file: state.join("model.json"), good, head: 0, wrong, want: Found { model: pick("openai/gpt-5.2"), effort: pick("max"), ..Found::default() }, read, _pins: vec![Box::new(pin), Box::new(environment)] }
}

/// Cursor Agent's `cli-config.json`, with no chat store beside it.
#[cfg(unix)]
fn cursor(dir: &Path) -> Rig {
    let base = dir.join(".cursor");
    std::fs::create_dir_all(&base).unwrap();
    let pin = crate::sessions::cursor_live::bases_for_test(crate::cursor_store::Bases::one(&base));
    let good = lines(&[
        "{",
        r#"  "version": 1,"#,
        r#"  "selectedModel": {"modelId": "gpt-5.2", "parameters": [{"id": "effort", "value": "max"}]},"#,
        r#"  "modelParameters": {"gpt-5.2": [{"id": "effort", "value": "max"}]}"#,
        "}",
    ]);
    let wrong = lines(&["{", r#"  "selectedModel": {"modelId": 12, "parameters": "max"},"#, r#"  "modelParameters": [1, 2]"#, "}"]);
    let read = Box::new(|| session_picks::read(&Look { product: Product::Cursor, cwd: Path::new("/work/app"), session: CURSOR_CHAT, since: begun(), alone: true }));
    let want = Found { model: pick("gpt-5.2"), named: vec![("effort".to_string(), "max".to_string())], ..Found::default() };
    Rig { name: "cursor", kind: Kind::Document, reads_the_end: false, file: base.join("cli-config.json"), good, head: 0, wrong, want, read, _pins: vec![Box::new(pin)] }
}

/// dsh's log, as plain lines (the frames of a real one are what `session_picks_dsh_tests` makes).
#[cfg(unix)]
fn dsh(dir: &Path) -> Rig {
    let sessions_dir = dir.join("sessions");
    let cwd = "/work/project";
    let file = sessions_dir.join(crate::asked::dsh_project_key(cwd)).join(crate::asked::dsh_segment(SESSION)).join("session.v3.jsonl.zstd");
    let at = now() + 30;
    let header = |model: &str, effort: &str| {
        format!(
            r#"{{"type":"request/header","seq":11,"time":{},"data":{{"header":{{"config":{{"provider":"deepseek-official","model":"{model}","maxTokens":256000,"reasoningEffort":"{effort}"}},"adapterDefaults":{{"reasoningEffort":false,"maxTokens":true}}}},"reason":"initial"}}}}"#,
            at * 1000 + 327
        )
    };
    let session_line = format!(r#"{{"type":"session","version":3,"id":"{SESSION}","createdAt":1790110894082,"cwd":"{cwd}","isSeeded":false,"delegationDepth":0}}"#);
    let good = vec![session_line.clone(), header("glm-5.3", "max")];
    let wrong = vec![session_line, r#"{"type":"request/header","seq":11,"time":"soon","data":{"header":{"config":{"provider":4,"model":["a"]}}}}"#.to_string()];
    let read = Box::new(move || {
        let since = begun().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let look = Look { product: Product::Dsh, cwd: Path::new(cwd), session: SESSION, since: UNIX_EPOCH + Duration::from_secs(since), alone: true };
        read_in(std::slice::from_ref(&sessions_dir), &look, since)
    });
    Rig { name: "dsh", kind: Kind::Lines, reads_the_end: false, file, good, head: 1, wrong, want: Found { model: pick(r#"["deepseek-official","glm-5.3"]"#), effort: pick("max"), ..Found::default() }, read, _pins: Vec::new() }
}

/// Droid's settings file of a session: the model, the level and the mode that the picks of its screen leave in it (one JSON object; it holds no time, so the file's own date is the time).
#[cfg(unix)]
fn droid(dir: &Path) -> Rig {
    let home = dir.join("home");
    let file = home.join(".factory/sessions/-work-project").join(format!("{SESSION}.settings.json"));
    let pin = crate::procinfo::pin_home_in_test(home);
    let environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let good = lines(&["{", r#"  "autonomyMode": "auto-medium","#, r#"  "interactionMode": "auto","#, r#"  "model": "custom:Local-Flash-0","#, r#"  "reasoningEffort": "high""#, "}"]);
    let wrong = lines(&["{", r#"  "autonomyMode": {"a": 1},"#, r#"  "model": ["custom:Local-Flash-0"],"#, r#"  "reasoningEffort": 9"#, "}"]);
    let read = Box::new(|| session_picks::read(&Look { product: Product::Droid, cwd: Path::new("/work/project"), session: SESSION, since: begun(), alone: true }));
    let want = Found { model: pick("custom:Local-Flash-0"), effort: pick("high"), mode: pick("auto-medium"), ..Found::default() };
    Rig { name: "droid", kind: Kind::Document, reads_the_end: false, file, good, head: 0, wrong, want, read, _pins: vec![Box::new(pin), Box::new(environment)] }
}

/// Grok's `summary.json` of a session, in the folder that is named by the session's id.
#[cfg(unix)]
fn grok_summary(dir: &Path) -> Rig {
    let home = dir.join("home");
    let file = home.join(".grok/sessions/%2Fwork%2Fproject").join(SESSION).join("summary.json");
    let pin = crate::procinfo::pin_home_in_test(home);
    let environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let good = lines(&["{", r#"  "agent_name": "grok-build-plan","#, r#"  "current_model_id": "glm-5.3-flash","#, r#"  "sandbox_profile": "off""#, "}"]);
    let wrong = lines(&["{", r#"  "current_model_id": ["glm-5.3-flash"],"#, r#"  "agent_name": 3"#, "}"]);
    let read = Box::new(|| session_picks::read(&Look { product: Product::Grok, cwd: Path::new("/work/project"), session: SESSION, since: begun(), alone: true }));
    Rig { name: "grok-summary", kind: Kind::Document, reads_the_end: false, file, good, head: 0, wrong, want: Found { model: pick("glm-5.3-flash"), ..Found::default() }, read, _pins: vec![Box::new(pin), Box::new(environment)] }
}

/// Grok's `events.jsonl` of a session, where the summary is not (so the end of the log is what says): the `turn_started` line of a turn after the screen began.
#[cfg(unix)]
fn grok_events(dir: &Path) -> Rig {
    let home = dir.join("home");
    let file = home.join(".grok/sessions/%2Fwork%2Fproject").join(SESSION).join("events.jsonl");
    let pin = crate::procinfo::pin_home_in_test(home);
    let environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let good = vec![format!(r#"{{"model_id":"glm-5.3-flash","session_id":"{SESSION}","ts":"{}","turn_number":1,"type":"turn_started","yolo_mode":false}}"#, later())];
    let wrong = vec![format!(r#"{{"model_id":["glm-5.3-flash"],"session_id":"{SESSION}","ts":"{}","turn_number":1,"type":"turn_started"}}"#, later())];
    let read = Box::new(|| session_picks::read(&Look { product: Product::Grok, cwd: Path::new("/work/project"), session: SESSION, since: begun(), alone: true }));
    Rig { name: "grok-events", kind: Kind::Lines, reads_the_end: true, file, good, head: 0, wrong, want: Found { model: pick("glm-5.3-flash"), ..Found::default() }, read, _pins: vec![Box::new(pin), Box::new(environment)] }
}

/// Gemini CLI's chat file of a session: the `main` line that names the session, a message of the person's, and a reply after the screen began that says the model.
#[cfg(unix)]
fn gemini(dir: &Path) -> Rig {
    let home = dir.join("home");
    let file = home.join(".gemini/tmp/work/chats").join(format!("session-2026-12-04T14-56-{}.jsonl", &SESSION[..8]));
    let pin = crate::procinfo::pin_home_in_test(home);
    let environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let main = format!(r#"{{"sessionId":"{SESSION}","projectHash":"0123456789abcdef","startTime":"2026-12-04T14:56:00.000Z","kind":"main"}}"#);
    let user = format!(r#"{{"id":"d049","timestamp":"{}","type":"user","content":[{{"text":"a question"}}]}}"#, later());
    let good = vec![main.clone(), user.clone(), format!(r#"{{"id":"9f1c","timestamp":"{}","type":"gemini","content":"an answer","model":"gemini-3-flash-preview"}}"#, later())];
    let wrong = vec![main, user, format!(r#"{{"id":"9f1c","timestamp":"{}","type":"gemini","content":"an answer","model":{{"a":1}}}}"#, later())];
    let read = Box::new(|| session_picks::read(&Look { product: Product::Gemini, cwd: Path::new("/work/project"), session: SESSION, since: begun(), alone: true }));
    let want = Found { model: Some(Pick::Ran("gemini-3-flash-preview".to_string())), ..Found::default() };
    Rig { name: "gemini", kind: Kind::Lines, reads_the_end: true, file, good, head: 1, wrong, want, read, _pins: vec![Box::new(pin), Box::new(environment)] }
}

/// The ways a file can lie.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Clean,
    /// Every line ends with a carriage return and a line feed.
    Crlf,
    /// The last line is cut in the middle, as a program that is writing it (or was ended) leaves it.
    HalfLastLine,
    /// A line of five megabytes, between the lines that begin the session and the ones that carry the picks.
    LongLine,
    /// A byte-order mark in front of the clean text.
    Bom,
    /// A field of the wrong type in the place where the pick stands.
    WrongTypes,
    /// A file of two hundred megabytes: the lines that begin the session at its top, holes through the middle, the lines that carry the picks at its end.
    Huge,
    Empty,
    /// Four thousand bytes that are no text.
    Garbage,
    /// A link to a device that never ends.
    Device,
    /// A pipe, which a reader that opens it waits on until someone writes.
    Pipe,
    /// A file that nobody may read.
    Unreadable,
}

#[cfg(unix)]
const SHAPES: [Shape; 12] = [
    Shape::Clean,
    Shape::Crlf,
    Shape::HalfLastLine,
    Shape::LongLine,
    Shape::Bom,
    Shape::WrongTypes,
    Shape::Huge,
    Shape::Empty,
    Shape::Garbage,
    Shape::Device,
    Shape::Pipe,
    Shape::Unreadable,
];

/// The text of `rows`: a line each for a log (with `end` after it), the document's own lines joined by `end`.
#[cfg(unix)]
fn text_of(kind: Kind, rows: &[String], end: &str) -> String {
    match kind {
        Kind::Lines => rows.iter().map(|row| format!("{row}{end}")).collect(),
        Kind::Document => rows.join(end),
    }
}

/// Makes the rig's file as `shape` says.
#[cfg(unix)]
fn lay(rig: &Rig, shape: Shape) {
    use std::io::{Seek, SeekFrom, Write};
    let file = &rig.file;
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(file);
    let clean = text_of(rig.kind, &rig.good, "\n");
    // What begins the session, and what carries the picks after it: a long file has its beginning where the reader finds the session by it, and what was said last at its end.
    let (head, tail) = match rig.kind {
        Kind::Lines => (text_of(Kind::Lines, &rig.good[..rig.head], "\n"), text_of(Kind::Lines, &rig.good[rig.head..], "\n")),
        Kind::Document => (String::new(), clean.clone()),
    };
    let bytes: Vec<u8> = match shape {
        Shape::Clean | Shape::Unreadable => clean.clone().into_bytes(),
        Shape::Crlf => text_of(rig.kind, &rig.good, "\r\n").into_bytes(),
        Shape::HalfLastLine => match rig.kind {
            Kind::Lines => format!("{clean}{}", &rig.good[rig.good.len() - 1][..rig.good[rig.good.len() - 1].len() / 2]).into_bytes(),
            Kind::Document => clean.as_bytes()[..clean.len() / 2].to_vec(),
        },
        Shape::LongLine => format!("{head}{{\"type\":\"assistant\",\"pad\":\"{}\"}}\n{tail}", "x".repeat(5 << 20)).into_bytes(),
        Shape::Bom => [b"\xEF\xBB\xBF".as_slice(), clean.as_bytes()].concat(),
        Shape::WrongTypes => text_of(rig.kind, &rig.wrong, "\n").into_bytes(),
        Shape::Empty | Shape::Huge | Shape::Device | Shape::Pipe => Vec::new(),
        Shape::Garbage => (0..4096u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8).collect(),
    };
    match shape {
        Shape::Huge => {
            let mut made = std::fs::File::create(file).unwrap();
            made.write_all(head.as_bytes()).unwrap();
            made.set_len(200 << 20).unwrap();
            made.seek(SeekFrom::End(0)).unwrap();
            made.write_all(format!("\n{tail}").as_bytes()).unwrap();
        }
        Shape::Device => std::os::unix::fs::symlink("/dev/zero", file).unwrap(),
        Shape::Pipe => {
            let name = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(file.as_os_str())).unwrap();
            // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
            assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0, "a pipe for the test");
        }
        Shape::Unreadable => {
            std::fs::write(file, &bytes).unwrap();
            std::fs::set_permissions(file, <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o000)).unwrap();
        }
        _ => std::fs::write(file, &bytes).unwrap(),
    }
}

/// A reader that opens a pipe and waits on it waits for ever, and so would the gate that runs the test: a reading that is not over in half a minute ends the process, naming
/// the reader and the file it was on.
#[cfg(unix)]
struct Watch(std::sync::Arc<std::sync::atomic::AtomicBool>);

#[cfg(unix)]
impl Watch {
    fn on(what: String) -> Watch {
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = done.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(30));
            if !seen.load(std::sync::atomic::Ordering::SeqCst) {
                eprintln!("{what}: a reader waits for ever on this file");
                std::process::exit(101);
            }
        });
        Watch(done)
    }
}

#[cfg(unix)]
impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// How a rig is made in a folder of its own.
#[cfg(unix)]
type Make = fn(&Path) -> Rig;

/// What the readers may do with a hostile file, for each of them and each shape.
#[cfg(unix)]
#[test]
fn every_reader_says_what_the_clean_file_says_or_nothing_for_every_hostile_file_and_takes_no_longer_than_it_may() {
    let rigs: [(&str, Make); 11] = [
        ("claude", claude),
        ("codex", codex),
        ("omp", omp),
        ("pi", pi),
        ("opencode", opencode),
        ("cursor", cursor),
        ("dsh", dsh),
        ("droid", droid),
        ("grok-summary", grok_summary),
        ("grok-events", grok_events),
        ("gemini", gemini),
    ];
    let mut faults = Vec::new();
    for (name, make) in rigs {
        for shape in SHAPES {
            let dir = place(&format!("hostile-{name}-{shape:?}"));
            let rig = make(&dir);
            lay(&rig, shape);
            let _watch = Watch::on(format!("{name} / {shape:?}"));
            let started = Instant::now();
            let found = (rig.read)();
            let took = started.elapsed();
            let exactly = |faults: &mut Vec<String>, want: &Found, why: &str| {
                if found != *want {
                    faults.push(format!("{} / {shape:?}: {why}: wanted {want:?}, found {found:?}", rig.name));
                }
            };
            if took > WITHIN {
                faults.push(format!("{} / {shape:?}: took {took:?}", rig.name));
            }
            if found != rig.want && !found.is_empty() {
                faults.push(format!("{} / {shape:?}: said something else than the clean file does: {found:?}", rig.name));
            }
            match shape {
                Shape::Clean | Shape::Crlf => exactly(&mut faults, &rig.want, "a clean file and a Windows line end are read"),
                Shape::HalfLastLine if rig.kind == Kind::Lines => exactly(&mut faults, &rig.want, "what lies before a half-written last line is read"),
                Shape::LongLine if rig.kind == Kind::Lines && rig.reads_the_end => exactly(&mut faults, &rig.want, "a line of five megabytes is let go of and the lines after it are read"),
                Shape::Huge if rig.reads_the_end => exactly(&mut faults, &rig.want, "the end of a file of two hundred megabytes is read"),
                _ => {}
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// A zstd frame of `blocks` run-length blocks of 128 KiB each: four bytes a block on disk and a hundred and twenty-eight kilobytes of one letter decoded.
fn frame_of_one_letter(blocks: usize) -> Vec<u8> {
    let mut bytes = vec![0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x38];
    for at in 0..blocks {
        // Block header: the last-block bit, the type 1 (run length), and the size of 128 KiB, in three bytes, least significant first.
        let header: u32 = (131_072 << 3) | (1 << 1) | u32::from(at + 1 == blocks);
        bytes.extend_from_slice(&header.to_le_bytes()[..3]);
        bytes.push(b'a');
    }
    bytes
}

#[test]
fn a_log_that_decodes_to_far_more_than_a_session_is_let_go_of_and_not_decoded_whole() {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let dir = place("hostile-bomb");
    let sessions_dir = dir.join("sessions");
    let cwd = "/work/project";
    let file = sessions_dir.join(crate::asked::dsh_project_key(cwd)).join(crate::asked::dsh_segment(SESSION)).join("session.v3.jsonl.zstd");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // Ninety-six mebibytes of one letter from three kilobytes on disk, and after it, in a frame of its own, a request that names a model: a reader that decodes the whole of it says
    // that model, and one that is given room for a session's log and no more says nothing.
    let at = now() + 30;
    let request = format!(r#"{{"type":"request/context","seq":12,"time":{},"data":{{"provider":"deepseek-official","model":"glm-5.3"}}}}"#, at * 1000);
    let mut bomb = frame_of_one_letter(768);
    bomb.extend_from_slice(&compress_to_vec(format!("\n{request}\n").as_bytes(), CompressionLevel::Uncompressed));
    assert!(bomb.len() < 10_000, "the file is small: {}", bomb.len());
    std::fs::write(&file, &bomb).unwrap();
    let since = now() - 60;
    let look = Look { product: Product::Dsh, cwd: Path::new(cwd), session: SESSION, since: UNIX_EPOCH + Duration::from_secs(since), alone: true };
    let started = Instant::now();
    let found = read_in(std::slice::from_ref(&sessions_dir), &look, since);
    let took = started.elapsed();
    assert_eq!(found, Found::default(), "a log that is ninety-six mebibytes decoded is no session's: nothing is read of it");
    assert!(took < crate::testkit::slack_for(WITHIN), "the reading was not given up in time: {took:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `decode_bytes_within` is the bound that the bomb test above relies on: the room is exact, a log beyond it is let go of whole (never the part that fitted), and the plain call that
/// everything else uses has no limit, as it had none.
#[test]
fn a_log_is_decoded_within_the_room_it_is_given_and_let_go_of_whole_beyond_it() {
    use crate::acp::dsh_history::{decode_bytes, decode_bytes_within};
    // Four blocks of one letter: a handful of bytes on disk, half a mebibyte decoded.
    let bytes = frame_of_one_letter(4);
    let whole = 4 * 131_072;
    assert_eq!(decode_bytes_within(&bytes, 1 << 20).map(|text| text.len()), Some(whole), "within the room it is decoded");
    assert_eq!(decode_bytes_within(&bytes, whole).map(|text| text.len()), Some(whole), "the room is exact");
    assert_eq!(decode_bytes_within(&bytes, whole - 1), None, "one byte beyond the room is nothing, and not the part that fitted");
    assert_eq!(decode_bytes_within(&bytes, 256 << 10), None);
    assert_eq!(decode_bytes(&bytes).map(|text| text.len()), Some(whole), "the plain call has no limit");
    // A log that is not compressed is held to the room as well.
    let plain = b"{\"type\":\"session\"}\n";
    assert_eq!(decode_bytes_within(plain, 5), None);
    assert!(decode_bytes_within(plain, 100).is_some());
}

// ---- the other readers of a dsh log (the list of sessions, the question whether nothing was said, the digest, the replay) ----------------------------------------------------

/// The folder that these logs are said to be of.
const LOG_CWD: &str = "/work/project";

/// The header that begins a dsh log, as dsh writes it, naming the session `id`.
fn log_header(id: &str) -> String {
    format!(r#"{{"type":"session","version":3,"id":"{id}","createdAt":1790110894082,"cwd":"{LOG_CWD}","isSeeded":false,"delegationDepth":0}}"#)
}

/// A dsh log of `lines` in the folder `dir`, laid out as dsh lays its sessions (`sessions/<project>/<session>/session.v3.jsonl.zstd`): the sessions folder, and the file. With `bomb` the
/// log has ninety-six mebibytes of one letter in front of the lines, from three kilobytes on disk, and the lines in a frame of their own: a reader that decodes the whole of it reads
/// them, and one that is given room for a session's log and no more reads nothing.
fn dsh_log(dir: &Path, lines: &[String], bomb: bool) -> (PathBuf, PathBuf) {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let sessions_dir = dir.join("sessions");
    let file = sessions_dir.join(crate::asked::dsh_project_key(LOG_CWD)).join(crate::asked::dsh_segment(SESSION)).join("session.v3.jsonl.zstd");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut bytes = if bomb { frame_of_one_letter(768) } else { Vec::new() };
    let text: String = lines.iter().map(|line| format!("\n{line}")).collect::<String>() + "\n";
    bytes.extend_from_slice(&compress_to_vec(text.as_bytes(), CompressionLevel::Uncompressed));
    assert!(bytes.len() < 10_000, "the file is small: {}", bytes.len());
    std::fs::write(&file, &bytes).unwrap();
    (sessions_dir, file)
}

#[test]
fn the_list_of_sessions_has_the_row_of_a_log_that_is_let_go_of_with_no_title_and_never_none() {
    let dir = place("hostile-bomb-list");
    let said = r#"{"type":"user/message","seq":1,"time":1790110894100,"data":{"id":"u1","source":{"kind":"user"},"content":[{"type":"text","text":"Hello from dsh"}]}}"#.to_string();
    let title = r#"{"type":"session/title","seq":3,"time":1790110894102,"data":{"title":"What the log says of itself"}}"#.to_string();
    let lines = [log_header("named-in-the-log"), said, title];
    let listed = |sessions_dir: &Path| dsh_past_sessions(&[PathBuf::from(LOG_CWD)], sessions_dir, SystemTime::now());
    // A small log names its session and its title.
    let (small, _) = dsh_log(&dir.join("small"), &lines, false);
    let rows = listed(&small);
    assert_eq!(rows.len(), 1, "a small log is listed");
    assert_eq!((rows[0].id.as_str(), rows[0].title.as_str()), ("named-in-the-log", "What the log says of itself"));
    // The same lines behind ninety-six mebibytes of one letter are not read: the row is there, with the name of its folder for an id and `dsh session` for a title, as for a log that cannot be
    // read, and the list did not decode them.
    let (bomb, _) = dsh_log(&dir.join("bomb"), &lines, true);
    let started = Instant::now();
    let rows = listed(&bomb);
    let took = started.elapsed();
    assert_eq!(rows.len(), 1, "a log that is let go of is a session that is listed, and not dropped");
    assert_eq!((rows[0].id.as_str(), rows[0].title.as_str()), (crate::asked::dsh_segment(SESSION).as_str(), "dsh session"), "nothing of it was read");
    assert!(took < crate::testkit::slack_for(WITHIN), "the list took {took:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_log_that_is_let_go_of_is_not_said_to_be_one_that_nothing_was_said_in() {
    let dir = place("hostile-bomb-empty");
    let lines = [log_header(SESSION)];
    // A log of its header and nothing else is a session that nothing was said in.
    let (small, _) = dsh_log(&dir.join("small"), &lines, false);
    assert!(dsh_session_has_no_turn(&small, LOG_CWD, SESSION), "a log of a header is empty");
    // The same header behind ninety-six mebibytes of one letter is not read, and a log that is not read is never taken for empty: the session stays in the lists.
    let (bomb, _) = dsh_log(&dir.join("bomb"), &lines, true);
    let started = Instant::now();
    let empty = dsh_session_has_no_turn(&bomb, LOG_CWD, SESSION);
    let took = started.elapsed();
    assert!(!empty, "a log that is let go of is not said to be empty");
    assert!(took < crate::testkit::slack_for(WITHIN), "the question took {took:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_log_that_is_let_go_of_has_no_digest_and_a_small_one_has_what_it_used() {
    let dir = place("hostile-bomb-digest");
    let used = r#"{"type":"usage","seq":9,"time":1790110894200,"data":{"input_tokens":1200,"output_tokens":340}}"#.to_string();
    let lines = [log_header(SESSION), used];
    let past = |file: PathBuf| sessions::Past { product: Product::Dsh, id: SESSION.to_string(), title: String::new(), cwd: PathBuf::from(LOG_CWD), at: SystemTime::now(), file: Some(file), archived: false, named: false };
    let (_, small) = dsh_log(&dir.join("small"), &lines, false);
    assert_eq!(sessions::digest(&past(small)).and_then(|digest| digest.usage).map(|usage| usage.total()), Some(1540), "a small log says what it used");
    // The same lines behind ninety-six mebibytes of one letter are not added up: the log has no digest.
    let (_, bomb) = dsh_log(&dir.join("bomb"), &lines, true);
    let started = Instant::now();
    let digest = sessions::digest(&past(bomb));
    let took = started.elapsed();
    assert_eq!(digest, None, "a log that is let go of has no digest");
    assert!(took < crate::testkit::slack_for(WITHIN), "the digest took {took:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_replay_of_a_log_that_is_let_go_of_is_none_and_a_small_one_has_its_messages() {
    use crate::acp::dsh_history::load_from;
    let dir = place("hostile-bomb-replay");
    let said = r#"{"type":"user/message","seq":1,"time":1790110894100,"data":{"id":"u1","source":{"kind":"user"},"content":[{"type":"text","text":"Hello from dsh"}]}}"#.to_string();
    let lines = [log_header(SESSION), said];
    let (small, _) = dsh_log(&dir.join("small"), &lines, false);
    let history = load_from(&small, SESSION, Path::new(LOG_CWD)).expect("a small log is replayed");
    assert!(!history.updates.is_empty(), "its message is in the replay");
    // The same lines behind ninety-six mebibytes of one letter are not replayed: the session opens with none.
    let (bomb, _) = dsh_log(&dir.join("bomb"), &lines, true);
    let started = Instant::now();
    let replayed = load_from(&bomb, SESSION, Path::new(LOG_CWD));
    let took = started.elapsed();
    assert_eq!(replayed, None, "a log that is let go of has no replay");
    assert!(took < crate::testkit::slack_for(WITHIN), "the replay took {took:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A dsh log of `lines` as plain text (a reader decodes a log that is not compressed as it decodes one that is), laid out as `dsh_log` lays it, and made `size` bytes long by a hole after
/// the lines: no byte of the hole is written, so a log over the size that every reader takes costs the test nothing.
fn dsh_log_of_size(dir: &Path, lines: &[String], size: u64) -> (PathBuf, PathBuf) {
    let sessions_dir = dir.join("sessions");
    let file = sessions_dir.join(crate::asked::dsh_project_key(LOG_CWD)).join(crate::asked::dsh_segment(SESSION)).join("session.v3.jsonl.zstd");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    assert!((text.len() as u64) < size, "the lines are the head of the log: {} of {size}", text.len());
    std::fs::write(&file, &text).unwrap();
    std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(size).unwrap();
    (sessions_dir, file)
}

#[test]
fn a_log_over_the_size_that_a_reader_takes_is_let_go_of_unread_by_the_list_and_the_digest_and_one_of_that_size_is_read() {
    let dir = place("hostile-big-log");
    let said = r#"{"type":"user/message","seq":1,"time":1790110894100,"data":{"id":"u1","source":{"kind":"user"},"content":[{"type":"text","text":"Hello from dsh"}]}}"#.to_string();
    let title = r#"{"type":"session/title","seq":3,"time":1790110894102,"data":{"title":"What the log says of itself"}}"#.to_string();
    let used = r#"{"type":"usage","seq":9,"time":1790110894200,"data":{"input_tokens":1200,"output_tokens":340}}"#.to_string();
    let lines = [log_header("named-in-the-log"), said, title, used];
    let listed = |sessions_dir: &Path| dsh_past_sessions(&[PathBuf::from(LOG_CWD)], sessions_dir, SystemTime::now());
    let used_by = |file: PathBuf| {
        let past = sessions::Past { product: Product::Dsh, id: SESSION.to_string(), title: String::new(), cwd: PathBuf::from(LOG_CWD), at: SystemTime::now(), file: Some(file), archived: false, named: false };
        sessions::digest(&past).map(|digest| digest.usage.map(|usage| usage.total()))
    };
    let most = crate::vendors::dsh::MOST_LOG;
    // A log of exactly the size is read by both: the row says what the log says of itself, and the digest has what it used.
    let (at, at_file) = dsh_log_of_size(&dir.join("at"), &lines, most);
    let rows = listed(&at);
    assert_eq!(rows.len(), 1, "a log of the size is listed");
    assert_eq!((rows[0].id.as_str(), rows[0].title.as_str()), ("named-in-the-log", "What the log says of itself"), "a log of the size is read by the list");
    assert_eq!(used_by(at_file), Some(Some(1540)), "a log of the size is read by the digest");
    // One byte more is let go of by both, in well under a second: the row is still listed, with the name of its folder for an id and `dsh session` for a title, as for a log that cannot be
    // read, and the log has no digest.
    let (over, over_file) = dsh_log_of_size(&dir.join("over"), &lines, most + 1);
    let started = Instant::now();
    let rows = listed(&over);
    let listing = started.elapsed();
    assert_eq!(rows.len(), 1, "a log that is let go of is a session that is listed, and not dropped");
    assert_eq!((rows[0].id.as_str(), rows[0].title.as_str()), (crate::asked::dsh_segment(SESSION).as_str(), "dsh session"), "the list did not read a log over the size");
    let started = Instant::now();
    let digest = used_by(over_file);
    let digesting = started.elapsed();
    assert_eq!(digest, None, "the digest did not read a log over the size");
    assert!(listing < crate::testkit::slack_for(Duration::from_secs(1)), "the list took {listing:?}");
    assert!(digesting < crate::testkit::slack_for(Duration::from_secs(1)), "the digest took {digesting:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the databases of OpenCode and Cursor Agent: a file that sqlite3 is given and that is no database ---------------------------------------------------------------------------

/// How a database is broken: cut in the middle, as a copy that did not end leaves it; its first sixteen bytes other words; or a header that says the file has two billion pages and that
/// the count is to be trusted (the change counter and the number it is valid for agree), which a file of a few pages never does.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Broken {
    Truncated,
    WrongHeader,
    HugePageCount,
}

#[cfg(unix)]
impl Broken {
    const ALL: [Broken; 3] = [Broken::Truncated, Broken::WrongHeader, Broken::HugePageCount];

    /// Breaks the database in `file` as this says.
    fn on(self, file: &Path) {
        let mut bytes = std::fs::read(file).expect("the database that the test made");
        assert!(bytes.len() >= 8192, "a database of more than one page: {} bytes", bytes.len());
        match self {
            Broken::Truncated => bytes.truncate(bytes.len() / 2),
            Broken::WrongHeader => bytes[..16].copy_from_slice(b"NOT a database!\0"),
            Broken::HugePageCount => {
                bytes[28..32].copy_from_slice(&0x7FFF_FFFF_u32.to_be_bytes());
                let counter: [u8; 4] = bytes[24..28].try_into().unwrap();
                bytes[92..96].copy_from_slice(&counter);
            }
        }
        std::fs::write(file, &bytes).unwrap();
    }
}

/// What a reader says of a broken database, and how long it took: nothing, and soon.
#[cfg(unix)]
fn says_nothing(name: &str, broken: Broken, read: &dyn Fn() -> Found, faults: &mut Vec<String>) {
    let _watch = Watch::on(format!("{name} / {broken:?}"));
    let started = Instant::now();
    let found = read();
    let took = started.elapsed();
    if !found.is_empty() {
        faults.push(format!("{name} / {broken:?}: said {found:?} of a database that is broken"));
    }
    if took > crate::testkit::slack_for(WITHIN) {
        faults.push(format!("{name} / {broken:?}: took {took:?}"));
    }
}

/// The row that Cursor Agent's store keeps of a chat: its mode and the model of its last message.
#[cfg(unix)]
const CURSOR_FACTS: &str = r#"{"agentId":"7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f03","mode":"plan","lastUsedModel":"gpt-5.2","createdAt":1}"#;

/// The readers that ask `sqlite3` are given a file that is no database: the unbroken one says what it holds (so the reader does look at it), and the same file, broken three ways, says nothing,
/// takes no longer than a second or two, and never panics. Where there is no `sqlite3` to make the databases with, the test says so and passes.
#[cfg(unix)]
#[test]
fn a_database_that_is_cut_or_has_other_words_for_a_header_or_claims_two_billion_pages_is_read_as_nothing_by_opencode_and_cursor_agent() {
    use super::session_picks_fixture::{CursorChat, cursor_base, opencode_home, seconds_ago, seconds_on, user};
    let mut faults = Vec::new();
    for broken in Broken::ALL {
        // OpenCode: a message of the person's in its database, after the screen began.
        let messages = [(OPENCODE_SESSION, seconds_ago(60), user("build", "openai/gpt-5.2", Some("max")))];
        if let Some((home, _pin)) = opencode_home(&format!("hostile-db-opencode-{broken:?}"), &messages, None) {
            let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
            let read = || session_picks::read(&Look { product: Product::OpenCode, cwd: Path::new("/work/app"), session: OPENCODE_SESSION, since: seconds_ago(3600), alone: true });
            let clean = Found { model: pick("openai/gpt-5.2"), effort: pick("max"), mode: pick("build"), ..Found::default() };
            if read() != clean {
                faults.push(format!("opencode / {broken:?}: the database as it was made is not read: {:?}", read()));
            }
            broken.on(&home.join(".local/share/opencode/opencode.db"));
            says_nothing("opencode", broken, &read, &mut faults);
            let _ = std::fs::remove_dir_all(&home);
        }
        // Cursor Agent: the store of a chat, written after the screen began, with the chat's mode and the model of its last message.
        let folder = place(&format!("hostile-db-cursor-{broken:?}-project"));
        let chat = CursorChat { facts: CURSOR_FACTS, store_at: seconds_on(60), turn_at: Some(seconds_on(60)) };
        if let Some(base) = cursor_base(&format!("hostile-db-cursor-{broken:?}"), &folder, CURSOR_CHAT, &chat, None) {
            let _bases = crate::sessions::cursor_live::bases_for_test(crate::cursor_store::Bases::one(&base));
            let read = || session_picks::read(&Look { product: Product::Cursor, cwd: &folder, session: CURSOR_CHAT, since: seconds_ago(60), alone: true });
            let clean = Found { model: pick("gpt-5.2"), mode: pick("plan"), ..Found::default() };
            if read() != clean {
                faults.push(format!("cursor / {broken:?}: the store as it was made is not read: {:?}", read()));
            }
            let store = crate::cursor_store::chat_dir(&base, &crate::cursor_store::chat_hash(&base, &folder), CURSOR_CHAT).join("store.db");
            broken.on(&store);
            // The reader looks only at a store that was written after the screen began: what the break wrote is dated as the made one was, so that it is the file that is read and not the date.
            std::fs::File::options().write(true).open(&store).unwrap().set_modified(seconds_on(60)).unwrap();
            says_nothing("cursor", broken, &read, &mut faults);
            let _ = std::fs::remove_dir_all(base.parent().unwrap());
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// The readers of Devin and Hermes Agent ask `sqlite3` too: the unbroken database says what its row holds (so the reader does look at it), and the same file, broken three ways, says nothing, takes
/// no longer than a second or two, and never panics. Where there is no `sqlite3` to make the databases with, the test says so and passes.
#[cfg(unix)]
#[test]
fn a_database_that_is_cut_or_has_other_words_for_a_header_or_claims_two_billion_pages_is_read_as_nothing_by_devin_and_hermes_agent() {
    use super::session_picks_fixture::{devin_home, hermes_home, session_row, sql_text};
    let mut faults = Vec::new();
    let at = (now() + 30).to_string();
    for broken in Broken::ALL {
        // Devin: the row of the session, last active after the screen began.
        let rows = [session_row(&sql_text("sable-starflower"), &sql_text("swe-1-6-fast"), &sql_text("smart"), &at)];
        if let Some((home, _pin)) = devin_home(&format!("hostile-db-devin-{broken:?}"), &rows) {
            let read = || session_picks::read(&Look { product: Product::Devin, cwd: Path::new("/work/project"), session: "sable-starflower", since: begun(), alone: true });
            let clean = Found { model: pick("swe-1-6-fast"), mode: pick("smart"), ..Found::default() };
            if read() != clean {
                faults.push(format!("devin / {broken:?}: the database as it was made is not read: {:?}", read()));
            }
            broken.on(&home.join(".local/share/devin/cli/sessions.db"));
            says_nothing("devin", broken, &read, &mut faults);
            let _ = std::fs::remove_dir_all(&home);
        }
        // Hermes Agent: the row of the session, with the provider it ran through.
        let rows = [session_row(&sql_text(SESSION), &sql_text("glm-5.3-flash"), &sql_text("custom"), &format!("{at}.5"))];
        if let Some((home, _pin)) = hermes_home(&format!("hostile-db-hermes-{broken:?}"), &rows) {
            let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
            let read = || session_picks::read(&Look { product: Product::Hermes, cwd: Path::new("/work/project"), session: SESSION, since: begun(), alone: true });
            let clean = Found { model: pick("custom:glm-5.3-flash"), ..Found::default() };
            if read() != clean {
                faults.push(format!("hermes / {broken:?}: the database as it was made is not read: {:?}", read()));
            }
            broken.on(&home.join(".hermes/state.db"));
            says_nothing("hermes", broken, &read, &mut faults);
            let _ = std::fs::remove_dir_all(&home);
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
