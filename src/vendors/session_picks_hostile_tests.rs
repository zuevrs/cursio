//! The readers of `session_picks` against a hostile file (`build221`, question 8).
//!
//! A reader runs on the thread that draws, at the press of the switch, and reads files that belong to a program that Cursio does not control: a log that has grown to two hundred
//! megabytes, a line that is five, a half-written last line, a byte-order mark, a Windows line end, a field of the wrong type, a link to a device, a pipe, a file that nobody may read.
//! One table runs every reader against every one of those shapes, and says what a reader may do: say what the clean file says, or nothing, and take no longer than a second or two. It
//! never panics and never says anything else. A few shapes are said more exactly: what lies before a half-written last line is read, and so is the end of a file that is longer than any
//! session, for the readers of a log (the end is read, never the whole).
//!
//! Every file is made by the test in a folder of its own and every agent's home is a made-up one (`sessions::homes_for_test`, `procinfo::pin_home_in_test`): no real file is read and
//! no agent runs.

use super::session_picks::{self, Found, Look, Pick};
use super::session_picks_dsh::read_in;
use super::session_picks_fixture::place;
use crate::sessions::{self, Homes, Product};
use crate::vendors::dsh::iso_of;
use std::any::Any;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The session that every reader is asked for.
const SESSION: &str = "5b0e4c2a-9d11-4f3e-a7c8-2e6f1d9b3a40";
const OPENCODE_SESSION: &str = "ses_hostile1";
const CURSOR_CHAT: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f03";

/// How long a reading may take: a whole file of two hundred megabytes read in a second is a fault, and so is a wait on a pipe.
const WITHIN: Duration = Duration::from_secs(3);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// A time after the screen began, as a line of a transcript writes it.
fn later() -> String {
    iso_of(now() + 120)
}

/// When the screen began: a minute ago, so that a file written now is after it (and after the seconds that a screen that starts writes its own state in).
fn begun() -> SystemTime {
    SystemTime::now() - Duration::from_secs(60)
}

/// How a reader's file is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Whole lines, the end of which says what is in force (a transcript, a log).
    Lines,
    /// One document (`model.json`, `cli-config.json`): no part of it says anything alone.
    Document,
}

/// One reader with its file, in a made-up home.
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

fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

fn project(dir: &Path) -> PathBuf {
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// Claude Code's transcript: a reply after the screen began says the model that it ran.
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

/// OpenCode's `model.json` (its database is not there, which is a shape of its own: nothing is found in it).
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

/// The ways a file can lie.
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
fn text_of(kind: Kind, rows: &[String], end: &str) -> String {
    match kind {
        Kind::Lines => rows.iter().map(|row| format!("{row}{end}")).collect(),
        Kind::Document => rows.join(end),
    }
}

/// Makes the rig's file as `shape` says.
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
        #[cfg(unix)]
        Shape::Device => std::os::unix::fs::symlink("/dev/zero", file).unwrap(),
        #[cfg(unix)]
        Shape::Pipe => {
            let name = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(file.as_os_str())).unwrap();
            // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
            assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0, "a pipe for the test");
        }
        #[cfg(unix)]
        Shape::Unreadable => {
            std::fs::write(file, &bytes).unwrap();
            std::fs::set_permissions(file, <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o000)).unwrap();
        }
        _ => std::fs::write(file, &bytes).unwrap(),
    }
}

/// A reader that opens a pipe and waits on it waits for ever, and so would the gate that runs the test: a reading that is not over in half a minute ends the process, naming
/// the reader and the file it was on.
struct Watch(std::sync::Arc<std::sync::atomic::AtomicBool>);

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
    let rigs: [(&str, Make); 6] = [("claude", claude), ("codex", codex), ("omp", omp), ("opencode", opencode), ("cursor", cursor), ("dsh", dsh)];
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
