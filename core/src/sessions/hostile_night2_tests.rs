//! The second pass of the night audit `night_hostile_sessions`, on what was written after the first: the preview of a session's last exchanges
//! (`tail`), a session found by its id (`filed`) and the list of a project when a file of it cannot be opened, against the damages that a file can
//! have, in cells that run on Windows as well as on a Unix (the table of the first pass, `hostile_more_tests`, is made with C strings and
//! `utimensat` and runs on a Unix only). A cell is a `Matrix::cell`: no panic, no more than three times the input held at once, and what
//! is good in the file still read.

use super::*;
use crate::chat::PreviewRow;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use super::tail::{EXCHANGES, last_exchanges};

const ROOT: &str = "/w/app";

/// The line of what the person asked, in the words of `product`.
fn user_line(product: Product, text: &str) -> String {
    let line = match product {
        Product::Claude => json!({"type": "user", "cwd": ROOT, "message": {"role": "user", "content": text}}),
        Product::Codex => json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]}}),
        _ => json!({"type": "message", "id": "m", "message": {"role": "user", "content": [{"type": "text", "text": text}]}}),
    };
    line.to_string()
}

/// The line of what the agent said, in the words of `product`.
fn agent_line(product: Product, text: &str) -> String {
    let line = match product {
        Product::Claude => json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}),
        Product::Codex => json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": text}]}}),
        _ => json!({"type": "message", "id": "m", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}}),
    };
    line.to_string()
}

/// The question `q{n}` and its answer `a{n}`, as the lines of a file, each with its end.
fn exchange(product: Product, n: usize) -> Vec<u8> {
    format!("{}\n{}\n", user_line(product, &format!("q{n}")), agent_line(product, &format!("a{n}"))).into_bytes()
}

fn said_by(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

/// The file that a cell reads: `bytes` in `s.jsonl` of a folder that goes when the cell is over.
fn written(bytes: &[u8]) -> (Scratch, PathBuf) {
    let scratch = Scratch::new("night2-tail");
    let path = scratch.create().join("s.jsonl");
    std::fs::write(&path, bytes).unwrap();
    (scratch, path)
}

#[test]
fn the_last_exchanges_of_each_agent_are_read_from_a_file_with_any_damage_that_a_file_can_have() {
    let both = ["user: q0", "agent: a0", "user: q1", "agent: a1"];
    let after = ["user: q1", "agent: a1"];
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        let (first, second) = (exchange(product, 0), exchange(product, 1));
        let around = |middle: &[u8]| [first.as_slice(), middle, second.as_slice()].concat();
        let mut cells: Vec<(&str, Vec<u8>, Vec<&str>)> = Vec::new();
        let half = agent_line(product, "an answer that was being written");
        cells.push(("an empty file", Vec::new(), Vec::new()));
        cells.push(("cut in the middle of the last line", [first.clone(), second.clone(), half.as_bytes()[..half.len() / 2].to_vec()].concat(), both.to_vec()));
        let letters = user_line(product, "Исправь 🦀 баг");
        let cut = letters.find('И').unwrap() + 1;
        cells.push(("cut in the middle of a letter", [first.clone(), second.clone(), letters.as_bytes()[..cut].to_vec()].concat(), both.to_vec()));
        cells.push(("no newline at the end", second.strip_suffix(b"\n").map(|rest| [first.as_slice(), rest].concat()).unwrap(), both.to_vec()));
        cells.push(("NUL bytes where a crash left a hole between lines", around(&[vec![0_u8; 4096], b"\n".to_vec()].concat()), both.to_vec()));
        cells.push(("NUL bytes at the end", [first.clone(), second.clone(), vec![0_u8; 65_536]].concat(), both.to_vec()));
        cells.push(("100,000 tiny lines", around(&b"{\"a\":1}\n".repeat(100_000)), both.to_vec()));
        cells.push(("a Latin-1 line", around(b"{\"type\":\"user\",\"message\":{\"content\":\"caf\xE9\"}}\n"), both.to_vec()));
        let crlf = [first.clone(), second.clone()].concat().iter().fold(Vec::new(), |mut out, byte| {
            if *byte == b'\n' {
                out.push(b'\r');
            }
            out.push(*byte);
            out
        });
        cells.push(("CRLF line ends", crlf, both.to_vec()));
        let wrong = [
            "{\"type\":\"user\",\"message\":5}".to_string(),
            "[]".to_string(),
            "null".to_string(),
            "\"x\"".to_string(),
            "5".to_string(),
            "{\"type\":\"assistant\",\"message\":{\"content\":\"not a list\"}}".to_string(),
            "{\"type\":\"response_item\",\"payload\":[]}".to_string(),
            "{\"type\":\"message\",\"message\":null}".to_string(),
            "{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":1e999}}".to_string(),
            format!("{{\"type\":\"user\",\"message\":{{\"content\":{}{}}}}}", "[".repeat(10_000), "]".repeat(10_000)),
            format!("{}1{}", "{\"a\":".repeat(10_000), "}".repeat(10_000)),
        ]
        .join("\n")
            + "\n";
        cells.push(("lines of the wrong shape and one nested 10,000 deep", around(wrong.as_bytes()), both.to_vec()));
        let utf16: Vec<u8> = [0xFF_u8, 0xFE].into_iter().chain(String::from_utf8_lossy(&[first.clone(), second.clone()].concat()).encode_utf16().flat_map(u16::to_le_bytes)).collect();
        cells.push(("a UTF-16 file", utf16, Vec::new()));
        // A Windows editor puts the mark of a UTF-8 file in front of its first line, and the readers of the windows' own files drop it there
        // (`os_fs::drop_mark`); a Unix leaves the line as it is, and the question that stood in it is the one thing that is lost.
        let marked = [vec![0xEF_u8, 0xBB, 0xBF], first.clone(), second.clone()].concat();
        cells.push(("a UTF-8 mark in front of the first line", marked, if cfg!(windows) { both.to_vec() } else { after.to_vec() }));
        cells.push(("one line of 20 MB between the exchanges", around(&[format!("{{\"type\":\"user\",\"message\":{{\"content\":\"{}\"}}}}", "x".repeat(20 << 20)).into_bytes(), b"\n".to_vec()].concat()), after.to_vec()));

        let mut matrix = Matrix::new(&format!("tail {}", product.key()));
        for (damage, bytes, expected) in cells {
            let size = bytes.len() as u64;
            matrix.cell(damage, size, || {
                let (_scratch, path) = written(&bytes);
                let got = said_by(&last_exchanges(product, &path, EXCHANGES));
                if got == expected { Ok(()) } else { Err(format!("read {got:?}, wanted {expected:?}")) }
            });
        }
        // The last line is longer than all that is read from the end. The end of the file said nothing, and this cell only looked that the answer
        // is not a stop; since b1591 the windows before the end are read as well (`tail::before_the_end`), and the exchanges before the line are found.
        let long_end = [first.clone(), second.clone(), b"x".repeat(20 << 20)].concat();
        matrix.cell("one line of 20 MB with no end, the last", long_end.len() as u64, || {
            let (_scratch, path) = written(&long_end);
            let got = said_by(&last_exchanges(product, &path, EXCHANGES));
            if got == both { Ok(()) } else { Err(format!("read {got:?}, wanted {both:?}")) }
        });
        matrix.cell("a folder where the file is", 0, || {
            let scratch = Scratch::new("night2-tail");
            let path = scratch.create().join("s.jsonl");
            std::fs::create_dir(&path).unwrap();
            let got = said_by(&last_exchanges(product, &path, EXCHANGES));
            if got.is_empty() { Ok(()) } else { Err(format!("a folder says {got:?}")) }
        });
        matrix.cell("a file whose name is not text", 1 << 10, || {
            let scratch = Scratch::new("night2-tail");
            let path = scratch.create().join(not_text(product));
            // A disk that does not let a name like that be made (a Mac's) has no such file.
            if std::fs::write(&path, [first.clone(), second.clone()].concat()).is_err() {
                return Ok(());
            }
            let got = said_by(&last_exchanges(product, &path, EXCHANGES));
            if got == both { Ok(()) } else { Err(format!("read {got:?}")) }
        });
        #[cfg(windows)]
        matrix.cell("a file that another program holds and shares with none", 1 << 10, || {
            use std::os::windows::fs::OpenOptionsExt as _;
            let (_scratch, path) = written(&[first.clone(), second.clone()].concat());
            let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).map_err(|error| format!("the stand-in cannot hold it: {error}"))?;
            let got = said_by(&last_exchanges(product, &path, EXCHANGES));
            if got.is_empty() { Ok(()) } else { Err(format!("a held file says {got:?}")) }
        });
        matrix.cell("a file that grows while it is read", 1 << 20, || {
            use std::io::Write as _;
            let (_scratch, path) = written(&exchange(product, 0));
            let writer = {
                let path = path.clone();
                std::thread::spawn(move || {
                    let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                    for n in 1..=200 {
                        let bytes = exchange(product, n);
                        let (head, rest) = bytes.split_at(bytes.len() / 3);
                        file.write_all(head).unwrap();
                        file.flush().unwrap();
                        std::thread::yield_now();
                        file.write_all(rest).unwrap();
                    }
                })
            };
            let mut reads = 0;
            while !writer.is_finished() {
                let rows = last_exchanges(product, &path, EXCHANGES);
                // What is read begins with the person's words, and a question is followed by its answer and not by another question.
                if let Some(at) = rows.chunks(2).position(|pair| !pair[0].user || pair.get(1).is_some_and(|answer| answer.user)) {
                    return Err(format!("the pair {at} is not a question and its answer: {:?}", said_by(&rows)));
                }
                reads += 1;
                std::thread::yield_now();
            }
            writer.join().unwrap();
            let last = said_by(&last_exchanges(product, &path, EXCHANGES));
            let wanted: Vec<String> = (193..=200).flat_map(|n| [format!("user: q{n}"), format!("agent: a{n}")]).collect();
            if last == wanted { Ok(()) } else { Err(format!("after {reads} reads of a file that grew, the last read says {last:?}")) }
        });
        matrix.end();
    }
}

#[test]
fn a_time_in_a_session_file_that_no_clock_holds_does_not_take_the_window_down_when_it_is_shown() {
    // The path of a time from an omp file to the window: the message's own `timestamp` in milliseconds is read as it stands, and the log of the
    // Thread turns it into a moment when a row is drawn (`ChatLog::told_time`). A moment past the year 30828 is a panic on Windows.
    for stamp in ["18446744073709551615", "1000000000000000", "9223372036854775807", "253402300800000"] {
        let line = format!(r#"{{"type":"message","id":"m","message":{{"role":"user","timestamp":{stamp},"content":[{{"type":"text","text":"late words"}}]}}}}"#);
        let (_scratch, path) = written(format!("{line}\n{}", String::from_utf8(exchange(Product::Omp, 7)).unwrap()).as_bytes());
        let rows = last_exchanges(Product::Omp, &path, EXCHANGES);
        assert_eq!(said_by(&rows), ["user: late words", "user: q7", "agent: a7"], "{stamp}");
        let mut log = crate::chat::ChatLog::default();
        log.apply(crate::chat::Event::Reset);
        log.apply(crate::chat::Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) });
        log.apply(crate::chat::Event::Preview { rows });
        for ix in 0..3 {
            let _ = log.told_time(ix);
        }
        assert_eq!(log.told_time(0), None, "{stamp}: no calendar holds it");
    }
}

/// The folders of a Claude Code home that has the session `id` in two of its projects: `a-first` and `z-second` (a folder reads in the order of its
/// names on the disk of Windows, and the first is the first that is looked in).
fn two_copies(first: &str, second: &str) -> (Scratch, Homes, PathBuf, PathBuf) {
    let scratch = Scratch::new("night2-twice");
    let base = scratch.create().to_path_buf();
    let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
    let (one, two) = (homes.claude.join("projects").join("a-first").join("copy-1.jsonl"), homes.claude.join("projects").join("z-second").join("copy-1.jsonl"));
    for (path, text) in [(&one, first), (&two, second)] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    (scratch, homes, one, two)
}

#[test]
fn a_session_that_two_folders_have_is_found_in_the_copy_that_has_words_in_it() {
    // A session that was forked into another project and not gone on with has a header in it and nothing asked: it is no session that was written,
    // and that is no reason to say that the other copy, which is one, is not there.
    let header = "{\"type\":\"summary\",\"summary\":\"Fixing a bug\"}\n";
    let (_scratch, homes, _one, two) = two_copies(header, &format!("{}\n", user_line(Product::Claude, "fix the build")));
    let found = filed::anywhere(Product::Claude, &homes, "copy-1").expect("the copy that has words in it is found");
    assert_eq!((found.id.as_str(), found.title.as_str()), ("copy-1", "fix the build"));
    assert_eq!(found.file.as_deref(), Some(two.as_path()));
    // An empty copy in front of it, and one that is not a session's lines at all.
    for first in ["", "\u{0}\u{0}\u{0}\n", "not json\n[1, 2\n"] {
        let (_scratch, homes, _one, two) = two_copies(first, &format!("{}\n", user_line(Product::Claude, "fix the build")));
        assert_eq!(filed::anywhere(Product::Claude, &homes, "copy-1").and_then(|past| past.file).as_deref(), Some(two.as_path()), "{first:?}");
    }
}

/// Makes `path` a file that cannot be opened for as long as what is returned lives: another program holds it and shares it with none (Windows), or its
/// mode is 000 (a Unix). None where that could not be made so (a Unix that runs as root reads what the mode forbids).
fn shut(path: &Path) -> Option<Box<dyn std::any::Any>> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(path).ok()?;
        Some(Box::new(held))
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).ok()?;
        std::fs::File::open(path).is_err().then(|| Box::new(()) as Box<dyn std::any::Any>)
    }
}

#[test]
fn a_copy_of_a_session_that_cannot_be_opened_does_not_hide_the_copy_that_can() {
    let words = format!("{}\n", user_line(Product::Claude, "fix the build"));
    let (_scratch, homes, one, two) = two_copies(&words, &words);
    let Some(_shut) = shut(&one) else { return };
    let found = filed::anywhere(Product::Claude, &homes, "copy-1").expect("the copy that can be opened is found");
    assert_eq!(found.file.as_deref(), Some(two.as_path()));
}

#[test]
fn a_session_file_of_a_project_that_another_program_holds_is_left_out_and_the_others_are_listed() {
    let scratch = Scratch::new("night2-list");
    let base = scratch.create().to_path_buf();
    let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
    let root = base.join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let folder = homes.claude.join("projects").join(claude_folder(&root));
    std::fs::create_dir_all(&folder).unwrap();
    let cwd = root.to_str().unwrap();
    let now = SystemTime::now();
    for id in ["s-a", "s-b", "s-c"] {
        let line = json!({"type": "user", "cwd": cwd, "message": {"role": "user", "content": format!("asked in {id}")}}).to_string();
        let path = folder.join(format!("{id}.jsonl"));
        std::fs::write(&path, format!("{line}\n")).unwrap();
        crate::os_fs::set_modified(&path, now - Duration::from_secs(3_600)).unwrap();
    }
    let Some(_shut) = shut(&folder.join("s-b.jsonl")) else { return };
    let mut ids: Vec<String> = earlier(&root, &homes, 10, now).into_iter().map(|past| past.id).collect();
    ids.sort();
    assert_eq!(ids, ["s-a", "s-c"], "the file that cannot be read is left out and the ones beside it are listed");
}

// ---- the list of each agent, with a file beside the good ones that has a damage that a Windows adds or that every system can ----------------------

const GOOD: [&str; 2] = ["good-a", "good-b"];
const HOUR: Duration = Duration::from_secs(3600);

fn asked_of(id: &str) -> String {
    format!("Fix {id}")
}

/// The lines of a good session of `product` that was begun in `cwd`, as the agent writes them, with `asked` as what was asked first.
fn lines_of(product: Product, id: &str, asked: &str, cwd: &str) -> Vec<String> {
    match product {
        Product::Claude => vec![json!({"type": "user", "cwd": cwd, "uuid": format!("u-{id}"), "message": {"role": "user", "content": asked}}).to_string()],
        Product::Codex => vec![
            json!({"type": "session_meta", "payload": {"id": id, "cwd": cwd}}).to_string(),
            json!({"type": "event_msg", "payload": {"type": "user_message", "message": asked}}).to_string(),
            json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": asked}]}}).to_string(),
        ],
        Product::Omp | Product::Pi => {
            let mut lines = Vec::new();
            if product == Product::Omp {
                lines.push(json!({"type": "title", "title": ""}).to_string());
            }
            lines.push(json!({"type": "session", "version": 3, "id": id, "timestamp": "2026-09-20T10:00:00Z", "cwd": cwd}).to_string());
            lines.push(json!({"type": "message", "id": "m1", "message": {"role": "user", "content": [{"type": "text", "text": asked}]}}).to_string());
            lines
        }
        other => unreachable!("{}", other.key()),
    }
}

fn text_of(product: Product, id: &str, asked: &str, cwd: &str) -> String {
    format!("{}\n", lines_of(product, id, asked, cwd).join("\n"))
}

/// The homes of the four agents in a folder of the test's own, and a project in it that the sessions are of.
struct Lab {
    _scratch: Scratch,
    homes: Homes,
    root: PathBuf,
    cwd: String,
    now: SystemTime,
}

impl Lab {
    fn new() -> Lab {
        let scratch = Scratch::new("night2-lists");
        let base = scratch.create().to_path_buf();
        let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
        let root = base.join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let cwd = root.to_str().unwrap().to_string();
        Lab { _scratch: scratch, homes, root, cwd, now: SystemTime::now() }
    }

    fn folder_of(&self, product: Product) -> PathBuf {
        match product {
            Product::Claude => self.homes.claude.join("projects").join(claude_folder(&self.root)),
            Product::Codex => self.homes.codex.join("sessions/2026/09/20"),
            Product::Omp => self.homes.omp.join("sessions").join(omp_folder(&self.root)),
            Product::Pi => self.homes.pi.join("sessions").join(omp_folder(&self.root)),
            other => unreachable!("{}", other.key()),
        }
    }

    fn name_of(product: Product, id: &str) -> String {
        match product {
            Product::Claude => format!("{id}.jsonl"),
            Product::Codex => format!("rollout-2026-09-20T10-00-00-{id}.jsonl"),
            _ => format!("2026-09-20T10-00-00-000Z_{id}.jsonl"),
        }
    }

    /// `name` in the folder of `product` with `bytes` in it, last written `ago` before now.
    fn put(&self, product: Product, name: &std::ffi::OsStr, bytes: &[u8], ago: Duration) -> PathBuf {
        let path = self.folder_of(product).join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        crate::os_fs::set_modified(&path, self.now - ago).unwrap();
        path
    }

    /// The two good sessions, one on each side of the damaged one in time.
    fn put_good(&self, product: Product) {
        for (id, ago) in GOOD.iter().zip([HOUR, 3 * HOUR]) {
            self.put(product, Lab::name_of(product, id).as_ref(), text_of(product, id, &asked_of(id), &self.cwd).as_bytes(), ago);
        }
    }

    /// What the Sessions panel lists of the project, for `product`.
    fn list(&self, product: Product) -> Vec<Past> {
        let store = product.spec().sessions.expect("an agent with files");
        store.sessions(std::slice::from_ref(&self.root), store.home_in(&self.homes), self.now, false, Reach::ALL)
    }

    /// What every cell asks once the damaged file lies among the good ones: the good ones are listed once each with their titles.
    fn good_are_listed(&self, product: Product) -> Result<(), String> {
        let listed = self.list(product);
        for id in GOOD {
            let found: Vec<&Past> = listed.iter().filter(|past| past.id == id).collect();
            if found.len() != 1 {
                return Err(format!("{id} is listed {} times in {:?}", found.len(), listed.iter().map(|past| past.id.as_str()).collect::<Vec<_>>()));
            }
            if found[0].title != asked_of(id) {
                return Err(format!("{id} has the title {:?}", found[0].title));
            }
        }
        Ok(())
    }
}

fn utf16(utf8: &[u8]) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(String::from_utf8_lossy(utf8).encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// The damage `index` of the bytes of a session file of `product` (None past the last): its name and the bytes. Made one at a time, for the files
/// of 20 MB are not all held at once.
fn damage(product: Product, cwd: &str, index: usize) -> Option<(&'static str, Vec<u8>)> {
    let good = || text_of(product, "bad", &asked_of("bad"), cwd).into_bytes();
    let tiny = || (0..100_000).map(|n| format!("{n}\n")).collect::<String>().into_bytes();
    Some(match index {
        0 => ("an empty file", Vec::new()),
        1 => ("1 MiB of NUL bytes", vec![0; 1 << 20]),
        2 => {
            let letters = text_of(product, "bad", "Исправь 🦀 баг", cwd);
            let crab = letters.find('🦀').unwrap();
            ("cut in the middle of a letter", letters.as_bytes()[..crab + 2].to_vec())
        }
        3 => {
            let whole = good();
            ("no newline at the end", whole[..whole.len() - 1].to_vec())
        }
        4 => ("a UTF-16 file", utf16(&good())),
        5 => ("a UTF-8 mark before the first line", [vec![0xEF, 0xBB, 0xBF], good()].concat()),
        6 => ("CRLF line ends", text_of(product, "bad", &asked_of("bad"), cwd).replace('\n', "\r\n").into_bytes()),
        7 => {
            let nested = format!("{}1{}\n{}1{}\n", "[".repeat(10_000), "]".repeat(10_000), "{\"a\":".repeat(10_000), "}".repeat(10_000));
            ("lines of the wrong shape, two of them nested 10,000 deep, before the good ones", [nested.into_bytes(), b"null\n7\n\"text\"\n[]\n".to_vec(), good()].concat())
        }
        8 => ("100,000 tiny lines before the good ones", [tiny(), good()].concat()),
        9 => ("one line of 20 MB", vec![b'x'; 20 << 20]),
        10 => ("one line of 20 MB before the good ones", [vec![b'x'; 20 << 20], b"\n".to_vec(), good()].concat()),
        11 => {
            let whole = good();
            ("cut in the middle of the last line", whole[..whole.len() - 5].to_vec())
        }
        12 => {
            let text = text_of(product, "bad", "caf@@", cwd);
            let at = text.find("@@").unwrap();
            ("a Latin-1 letter in what was asked", [&text.as_bytes()[..at], &[0xE9_u8], &text.as_bytes()[at + 2..]].concat())
        }
        _ => return None,
    })
}

/// A name that is not text, of the file of `product`: half of a pair of UTF-16 letters where a Windows has one (its names are 16-bit), bytes of no
/// letter where a Unix has.
fn not_text(product: Product) -> std::ffi::OsString {
    let name = Lab::name_of(product, "odd");
    let stem = name.strip_suffix(".jsonl").unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        let wide: Vec<u16> = stem.encode_utf16().chain([0xD800]).chain(".jsonl".encode_utf16()).collect();
        std::ffi::OsString::from_wide(&wide)
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        let mut bytes = stem.as_bytes().to_vec();
        bytes.extend_from_slice(b"\xff.jsonl");
        std::ffi::OsString::from_vec(bytes)
    }
}

fn list_row(product: Product) {
    let mut matrix = Matrix::new(&format!("list {}", product.key()));
    for index in 0.. {
        let lab = Lab::new();
        let Some((name, bytes)) = damage(product, &lab.cwd, index) else { break };
        matrix.cell(name, bytes.len() as u64, move || {
            lab.put_good(product);
            lab.put(product, Lab::name_of(product, "bad").as_ref(), &bytes, 2 * HOUR);
            lab.good_are_listed(product)
        });
    }
    let lab = Lab::new();
    matrix.cell("a folder named like a session file", 0, move || {
        lab.put_good(product);
        std::fs::create_dir_all(lab.folder_of(product).join(Lab::name_of(product, "bad"))).unwrap();
        lab.good_are_listed(product)
    });
    let lab = Lab::new();
    matrix.cell("a file whose name is not text", 1 << 10, move || {
        lab.put_good(product);
        let path = lab.folder_of(product).join(not_text(product));
        // A disk that does not let a name like that be made (a Mac's) has no such file.
        if std::fs::write(&path, text_of(product, "odd", &asked_of("odd"), &lab.cwd)).is_err() {
            return Ok(());
        }
        lab.good_are_listed(product)
    });
    #[cfg(windows)]
    {
        let lab = Lab::new();
        matrix.cell("a file that another program holds and shares with none", 1 << 10, move || {
            use std::os::windows::fs::OpenOptionsExt as _;
            lab.put_good(product);
            let bad = lab.put(product, Lab::name_of(product, "bad").as_ref(), text_of(product, "bad", &asked_of("bad"), &lab.cwd).as_bytes(), 2 * HOUR);
            let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&bad).map_err(|error| format!("the stand-in cannot hold it: {error}"))?;
            lab.good_are_listed(product)
        });
    }
    matrix.end();
}

#[test]
fn the_list_of_claude_code_has_the_good_sessions_whatever_file_lies_beside_them() {
    list_row(Product::Claude);
}

#[test]
fn the_list_of_codex_has_the_good_sessions_whatever_file_lies_beside_them() {
    list_row(Product::Codex);
}

#[test]
fn the_list_of_omp_has_the_good_sessions_whatever_file_lies_beside_them() {
    list_row(Product::Omp);
}

#[test]
fn the_list_of_pi_has_the_good_sessions_whatever_file_lies_beside_them() {
    list_row(Product::Pi);
}

// What the pass left (b1591 to b1593), written after it and in its lab: a last line that is longer than what is read.
#[path = "hostile_leftovers_tests.rs"]
mod leftovers;

#[path = "hostile_markers_tests.rs"]
mod markers;

#[path = "hostile_under_a_file_tests.rs"]
mod under_a_file;

#[path = "hostile_twins_tests.rs"]
mod twins;
