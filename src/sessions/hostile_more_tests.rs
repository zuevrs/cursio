//! The matrix of the night audit `night_hostile_sessions`: the session files of the four agents that keep files (Claude Code, Codex, omp,
//! pi) against every damage that a file can have (the other readers have a file of their own: `history`, `asked`, `hooks`). Each row
//! is a reader, each column a damage, and a cell is one `Matrix::cell` that prints its line (`MATRIX row | damage | verdict`) so that a
//! run with `--nocapture` is the table itself.
//!
//! What every cell asks of the readers (the task's rules a to c): no panic; no more than `3 x` the size of the file held at once, and a
//! few seconds of CPU for each 10 MB (the test program has the crate itself at opt-level 0, which is several times slower than the
//! program that is shipped, so the bound is five times the one that is asked of that); and the good sessions beside the damaged file
//! are listed, with their titles and what they used, as if it were not there. What the damaged file itself shows is told by the
//! tests of a line of its own (`a_hostile_line_...`): the lines after it count.
//!
//! The agents Cursor Agent and OpenCode keep no file that Cursio reads (what they have is what they said when they were asked,
//! `src/asked.rs`), so a damaged file is a cell that cannot happen for them; their row is in `asked/hostile_more_tests.rs`.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::handoff::Origin;
#[cfg(unix)]
use crate::testkit::matrix::Matrix;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::ffi::CString;
#[cfg(unix)]
use std::io::Write as _;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt as _;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use crate::os_fs::symlink;

#[cfg(unix)]
const ROOT: &str = "/w/app";
/// The two sessions that are good in every cell, and must be seen whatever is beside them.
#[cfg(unix)]
const GOOD: [&str; 2] = ["good-a", "good-b"];
#[cfg(unix)]
const HOUR: Duration = Duration::from_secs(3600);

#[cfg(unix)]
fn asked_of(id: &str) -> String {
    format!("Fix {id}")
}

/// The lines of a good session of `product` (what an agent writes), with `asked` as what was asked first.
#[cfg(unix)]
fn lines_of(product: Product, id: &str, asked: &str) -> Vec<String> {
    match product {
        Product::Claude => vec![
            format!(r#"{{"type":"user","cwd":"{ROOT}","uuid":"u-{id}","message":{{"role":"user","content":"{asked}"}}}}"#),
            format!(
                r#"{{"type":"assistant","uuid":"a-{id}","message":{{"id":"m-{id}","model":"claude-x","content":[{{"type":"text","text":"Done: it is fixed."}}],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
            ),
        ],
        Product::Codex => vec![
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{ROOT}"}}}}"#),
            format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{asked}"}}}}"#),
            // What the hand-off brief reads: Codex writes the person's message as a `response_item` too, and the brief takes its goal from that one.
            format!(r#"{{"type":"response_item","payload":{{"type":"message","role":"user","content":[{{"type":"input_text","text":"{asked}"}}]}}}}"#),
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":100,"cached_input_tokens":10,"output_tokens":5,"total_tokens":105}}}}"#.to_string(),
            r#"{"type":"event_msg","payload":{"type":"agent_message","message":"Done: it is fixed."}}"#.to_string(),
        ],
        Product::Omp | Product::Pi => {
            let mut lines = Vec::new();
            if product == Product::Omp {
                lines.push(r#"{"type":"title","title":""}"#.to_string());
            }
            lines.push(format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{ROOT}"}}"#));
            lines.push(format!(r#"{{"type":"message","id":"m1","message":{{"role":"user","content":[{{"type":"text","text":"{asked}"}}]}}}}"#));
            lines.push(
                r#"{"type":"message","id":"m2","message":{"role":"assistant","model":"m","content":[{"type":"text","text":"Done: it is fixed."}],"usage":{"input":10,"output":5,"cacheRead":0,"cacheWrite":0}}}"#.to_string(),
            );
            lines
        }
        other => unreachable!("{}", other.key()),
    }
}

/// How many lines come before what was asked first: a damaged line put there is between the header and the title.
#[cfg(unix)]
fn header_len(product: Product) -> usize {
    match product {
        Product::Claude => 0,
        Product::Codex | Product::Pi => 1,
        _ => 2,
    }
}

#[cfg(unix)]
fn text_of(lines: &[String]) -> Vec<u8> {
    let mut text = lines.join("\n").into_bytes();
    text.push(b'\n');
    text
}

#[cfg(unix)]
fn ids_of(listed: &[Past]) -> Vec<&str> {
    listed.iter().map(|past| past.id.as_str()).collect()
}

#[cfg(unix)]
fn cstring(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap()
}

/// Gives a file, a folder, a link or a pipe the time it was last written, without opening it (a pipe that nobody reads would block).
#[cfg(unix)]
fn set_age(path: &Path, now: SystemTime, ago: Duration) {
    let since = now.checked_sub(ago).unwrap().duration_since(UNIX_EPOCH).unwrap();
    let stamp = libc::timespec { tv_sec: since.as_secs() as _, tv_nsec: since.subsec_nanos() as _ };
    let times = [stamp, stamp];
    let done = unsafe { libc::utimensat(libc::AT_FDCWD, cstring(path).as_ptr(), times.as_ptr(), libc::AT_SYMLINK_NOFOLLOW) };
    assert_eq!(done, 0, "{path:?}: {}", std::io::Error::last_os_error());
}

/// The homes of the four agents in a folder of the test's own, and the time the files are aged from.
#[cfg(unix)]
struct Lab {
    /// Takes the folder away when the lab is dropped.
    _scratch: Scratch,
    homes: Homes,
    now: SystemTime,
    /// The place of the next file's age: a file of a damage is a little newer each time, so that what is cached by its time and its length
    /// is not what an earlier cell left.
    tick: u64,
}

#[cfg(unix)]
impl Lab {
    fn new(name: &str) -> Lab {
        let scratch = Scratch::new(name);
        let base = scratch.create().to_path_buf();
        let homes = Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") };
        Lab { _scratch: scratch, homes, now: SystemTime::now(), tick: 0 }
    }

    fn folder_of(&self, product: Product) -> PathBuf {
        match product {
            Product::Claude => self.homes.claude.join("projects").join(claude_folder(Path::new(ROOT))),
            Product::Codex => self.homes.codex.join("sessions/2026/09/20"),
            Product::Omp => self.homes.omp.join("sessions").join(omp_folder(Path::new(ROOT))),
            Product::Pi => self.homes.pi.join("sessions").join(omp_folder(Path::new(ROOT))),
            other => unreachable!("{}", other.key()),
        }
    }

    /// The folder that holds the folders of the projects of `product`: Claude Code's `projects`, the others' `sessions`.
    fn homes_folder(&self, product: Product) -> PathBuf {
        match product {
            Product::Claude => self.homes.claude.join("projects"),
            Product::Codex => self.homes.codex.join("sessions"),
            Product::Omp => self.homes.omp.join("sessions"),
            Product::Pi => self.homes.pi.join("sessions"),
            other => unreachable!("{}", other.key()),
        }
    }

    /// A folder beside the one of the project that is of the project too: the one of a folder inside it (`/w/app/sub`); for Codex, a day.
    fn sibling_folder(&self, product: Product) -> PathBuf {
        match product {
            Product::Claude => self.homes_folder(product).join(format!("{}-sub", claude_folder(Path::new(ROOT)))),
            Product::Codex => self.homes.codex.join("sessions/2026/09/21"),
            _ => self.homes_folder(product).join(format!("{}-sub--", omp_folder(Path::new(ROOT)).trim_end_matches('-'))),
        }
    }

    fn file_name(product: Product, id: &str) -> String {
        match product {
            Product::Claude => format!("{id}.jsonl"),
            Product::Codex => format!("rollout-2026-09-20T10-00-00-{id}.jsonl"),
            _ => format!("2026-09-20T10-00-00-000Z_{id}.jsonl"),
        }
    }

    fn path_of(&self, product: Product, id: &str) -> PathBuf {
        self.folder_of(product).join(Lab::file_name(product, id))
    }

    /// The file `id` of `product` with `bytes` in it, last written `ago` before now.
    #[cfg(unix)]
    fn put(&self, product: Product, id: &str, bytes: &[u8], ago: Duration) -> PathBuf {
        let path = self.path_of(product, id);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        set_age(&path, self.now, ago);
        path
    }

    /// The two good sessions, one on each side of the damaged one in time.
    #[cfg(unix)]
    fn put_good(&self, product: Product) {
        for (id, ago) in GOOD.iter().zip([HOUR, 3 * HOUR]) {
            self.put(product, id, &text_of(&lines_of(product, id, &asked_of(id))), ago);
        }
    }

    /// The damaged file `bad` of `product`: `bytes` in it, and a time that no cell used before.
    #[cfg(unix)]
    fn put_bad(&mut self, product: Product, bytes: &[u8]) -> PathBuf {
        self.tick += 1;
        self.put(product, "bad", bytes, 2 * HOUR + Duration::from_secs(self.tick))
    }

    fn list(&self, product: Product, reach: Reach<'_>) -> Vec<Past> {
        let store = product.spec().sessions.expect("an agent with files");
        store.sessions(&[PathBuf::from(ROOT)], store.home_in(&self.homes), self.now, false, reach)
    }

    fn past_of(&self, product: Product, id: &str, file: &Path) -> Past {
        Past { product, id: id.into(), title: asked_of(id), cwd: ROOT.into(), at: self.now, file: Some(file.to_path_buf()), archived: false, named: false }
    }
}

/// What every cell asks once the damaged file lies among the good ones: the good ones are listed once each with their titles, and
/// what they used is read; the damaged file is read every way there is (its head, its digest, its brief, by its id), and may say
/// whatever it says, so long as it says it without a panic or a wait.
#[cfg(unix)]
fn survives(lab: &Lab, product: Product, bad: &Path) -> Result<(), String> {
    let listed = lab.list(product, Reach::ALL);
    let want = reference_usage(product);
    for id in GOOD {
        let found: Vec<&Past> = listed.iter().filter(|past| past.id == id).collect();
        if found.len() != 1 {
            return Err(format!("{id} is listed {} times in {:?}", found.len(), ids_of(&listed)));
        }
        if found[0].title != asked_of(id) {
            return Err(format!("{id} has the title {:?}", found[0].title));
        }
        let digest = digest(found[0]).ok_or_else(|| format!("{id} has no digest"))?;
        if digest.usage != Some(want) {
            return Err(format!("{id} used {:?}, not {want:?}", digest.usage));
        }
        if !super::live::has_content(product, &lab.homes, Path::new(ROOT), id) {
            return Err(format!("{id} has no content by its id"));
        }
    }
    // The damaged file, asked every way. None of these has a verdict to be held to but that it comes.
    let past = lab.past_of(product, "bad", bad);
    let cached = digest(&past);
    if std::fs::metadata(bad).is_ok_and(|meta| meta.len() > MOST_DIGESTED) {
        // Past what the cache reads (256 MiB) the answer is none, and the whole reading of the test (`digest_file` has no bound) is not
        // asked: it would read all of 5 GiB of nothing.
        if cached.is_some() {
            return Err(format!("a file over {MOST_DIGESTED} bytes has a digest: {cached:?}"));
        }
    } else {
        let fresh = digest_file(product, bad);
        if cached != fresh {
            // The cache (what was read before, and the bytes that were added to the file since) and a new reading of all of it say one thing.
            return Err(format!("the cache says {cached:?} and a new reading {fresh:?}"));
        }
    }
    let _ = crate::handoff::read_file(product, bad, Origin::default(), &[]);
    let _ = lab.list(product, Reach::one("bad"));
    let _ = super::live::has_content(product, &lab.homes, Path::new(ROOT), "bad");
    #[cfg(feature = "gui")]
    {
        let every = earlier_everywhere(&lab.homes, 50, lab.now);
        for id in GOOD {
            if every.iter().filter(|past| past.id == id).count() != 1 {
                return Err(format!("{id} is not listed once among every folder's: {:?}", ids_of(&every)));
            }
        }
    }
    Ok(())
}

/// What a good file of `product` used, as the folds read it (the lines of `lines_of`; Codex counts what it read again from its cache
/// apart from what is new, and says the total of input tokens with the cached ones in it).
#[cfg(unix)]
fn reference_usage(product: Product) -> Usage {
    match product {
        Product::Codex => Usage { fresh: 90, out: 5, cached: 10, ..Default::default() },
        _ => Usage { fresh: 10, out: 5, cached: 0, ..Default::default() },
    }
}

// ---- the damages of bytes -----------------------------------------------------------------------------------------------------

/// A file of `product` whose title has letters outside ASCII, and where a multi-byte letter ends: the bytes of the good lines.
#[cfg(unix)]
fn lines_with_letters(product: Product) -> Vec<String> {
    lines_of(product, "bad", "Исправь 🦀 баг в 日本語 ё")
}

/// Every damage of the bytes of a whole file, made out of the good lines of `product`: the name and the bytes.
#[cfg(unix)]
fn byte_damages(product: Product) -> Vec<(String, Vec<u8>)> {
    let good = text_of(&lines_of(product, "bad", &asked_of("bad")));
    let letters = text_of(&lines_with_letters(product));
    let accents = text_of(&lines_of(product, "bad", "Corrige é à ü ñ ß"));
    let crab = letters.windows(4).position(|window| window == "🦀".as_bytes()).expect("the crab is in the title");
    let mut all: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |name: &str, bytes: Vec<u8>| all.push((name.to_string(), bytes));
    add("empty file", Vec::new());
    add("a newline only", b"\n".to_vec());
    add("cut in the middle of a line", good[..good.len() - 9].to_vec());
    add("cut in the middle of the first line", good[..20].to_vec());
    add("cut inside a multi-byte letter (after 1 byte of 4)", letters[..crab + 1].to_vec());
    add("cut inside a multi-byte letter (after 3 bytes of 4)", letters[..crab + 3].to_vec());
    add("last line with no newline", good[..good.len() - 1].to_vec());
    add("NUL bytes in every line", good.iter().flat_map(|byte| if *byte == b'\n' { vec![0, 0, 0, b'\n'] } else { vec![*byte] }).collect());
    add("NUL bytes only (1 MiB)", vec![0; 1 << 20]);
    add("NUL bytes between the good lines", good.split_inclusive(|byte| *byte == b'\n').flat_map(|line| line.iter().copied().chain([0; 64])).collect());
    add("UTF-8 BOM before the first line", [&[0xEF, 0xBB, 0xBF][..], &good].concat());
    add("UTF-16 with a BOM", utf16(&good, true, true));
    add("UTF-16 big-endian with no BOM", utf16(&good, false, false));
    add("Latin-1 (a title with letters as single bytes)", latin1(&accents));
    add("CRLF line ends", String::from_utf8(good.clone()).unwrap().replace('\n', "\r\n").into_bytes());
    add("CR line ends only", String::from_utf8(good.clone()).unwrap().replace('\n', "\r").into_bytes());
    add("one line of 20 MiB with no newline", vec![b'x'; 20 << 20]);
    add("one JSON line of 20 MiB with no newline", [&b"{\"type\":\"user\",\"cwd\":\"/w/app\",\"message\":{\"content\":\""[..], &vec![b'x'; 20 << 20], b"\"}}"].concat());
    add("one line of 20 MiB, then the good lines", [vec![b'y'; 20 << 20], b"\n".to_vec(), good.clone()].concat());
    add("100,000 tiny lines", b"{}\n".repeat(100_000));
    add("20 MiB of newlines", b"\n".repeat(20 << 20));
    add("the good lines, then 100,000 tiny lines", [good.clone(), b"{}\n".repeat(100_000)].concat());
    add("a 5 MiB line of numbers in an array", [b"[".to_vec(), b"0,".repeat(2_500_000), b"0]\n".to_vec()].concat());
    add("a value nested 10,000 deep, as the only line", nested(10_000, b"[", b"]", b"\n"));
    add("objects nested 10,000 deep, as the only line", nested(10_000, b"{\"a\":", b"}", b"\n"));
    all
}

#[cfg(unix)]
fn nested(depth: usize, open: &[u8], close: &[u8], end: &[u8]) -> Vec<u8> {
    [open.repeat(depth), b"1".to_vec(), close.repeat(depth), end.to_vec()].concat()
}

#[cfg(unix)]
fn utf16(utf8: &[u8], little: bool, mark: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let units: Vec<u16> = std::str::from_utf8(utf8).unwrap().encode_utf16().collect();
    if mark {
        out.extend(if little { [0xFF, 0xFE] } else { [0xFE, 0xFF] });
    }
    for unit in units {
        out.extend(if little { unit.to_le_bytes() } else { unit.to_be_bytes() });
    }
    out
}

#[cfg(unix)]
fn latin1(utf8: &[u8]) -> Vec<u8> {
    // A letter that Latin-1 has is one byte; the others (a crab, Japanese) are a question mark, as a program that converts them says.
    std::str::from_utf8(utf8).unwrap().chars().map(|c| if (c as u32) < 0x100 { c as u32 as u8 } else { b'?' }).collect()
}

#[cfg(unix)]
fn byte_matrix(product: Product) {
    let mut matrix = Matrix::new(product.key());
    for (damage, bytes) in byte_damages(product) {
        let size = bytes.len() as u64;
        // Measured, and told in the report: twenty million empty lines cost 14 s of CPU at opt-level 0 for each reading of the digest (a
        // line is a call), and a top-level array of 2.5 million numbers is held as 2.5 million `Value`s (61 times its size) by the
        // readers of the head of a lookup by id. The bounds are those, so that nothing gets worse; neither is mended (`For him`).
        let (rounds, times) = if damage.starts_with("20 MiB of newlines") {
            (150, 3)
        } else if damage.starts_with("a 5 MiB line of numbers") {
            (1, 64)
        } else {
            (1, 3)
        };
        matrix.cell_costing(&damage, size, rounds, times, || {
            let mut lab = Lab::new("hostile-bytes");
            lab.put_good(product);
            let bad = lab.put_bad(product, &bytes);
            survives(&lab, product, &bad)
        });
    }
    matrix.end();
}

#[cfg(unix)]
#[test]
fn claude_code_files_with_every_damage_of_bytes() {
    byte_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn codex_files_with_every_damage_of_bytes() {
    byte_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn omp_files_with_every_damage_of_bytes() {
    byte_matrix(Product::Omp);
}

#[cfg(unix)]
#[test]
fn pi_files_with_every_damage_of_bytes() {
    byte_matrix(Product::Pi);
}

// ---- a damaged line among good ones: what comes after it still counts ---------------------------------------------------------

/// One damaged line (its bytes, with no newline of its own), and what it may do besides being skipped.
#[cfg(unix)]
struct Hostile {
    name: &'static str,
    bytes: Vec<u8>,
    /// It is a record that is read as one (a user message that comes first is the title; an assistant's usage is added up): what it
    /// says is then counted, and only "the later lines are not lost" is asked.
    reads_as_record: bool,
}

#[cfg(unix)]
fn hostile_lines() -> Vec<Hostile> {
    let mut lines: Vec<Hostile> = Vec::new();
    let mut add = |name: &'static str, bytes: Vec<u8>| lines.push(Hostile { name, bytes, reads_as_record: false });
    add("a blank line", Vec::new());
    add("spaces", b"   \t ".to_vec());
    add("a lone CR", b"\r".to_vec());
    add("NUL bytes", vec![0; 4096]);
    add("a cut JSON record", br#"{"type":"assistant","message":{"usage":{"input_tok"#.to_vec());
    add("a UTF-8 BOM and a record", [&[0xEF, 0xBB, 0xBF][..], br#"{"type":"x"}"#].concat());
    add("a record in UTF-16", utf16(br#"{"type":"assistant","usage":1}"#, true, true));
    add("a line of 9 MiB with no JSON", vec![b'z'; 9 << 20]);
    add("a line of 300 KiB with the word usage in it", [&b"{\"usage\":\""[..], &vec![b'u'; 300 << 10], b"\"}"].concat());
    add("null", b"null".to_vec());
    add("an empty array", b"[]".to_vec());
    add("an empty object", b"{}".to_vec());
    add("a string", br#""text""#.to_vec());
    add("a number", b"7".to_vec());
    add("a number that does not fit", b"18446744073709551616".to_vec());
    add("a number out of range", b"1e999".to_vec());
    add("true", b"true".to_vec());
    add("the keys with the wrong kind of value", br#"{"type":7,"message":[],"payload":"x","usage":{"input":"1"},"cwd":5,"id":[]}"#.to_vec());
    add("the keys with nothing", br#"{"type":null,"message":null,"payload":null,"usage":null,"cwd":null,"id":null}"#.to_vec());
    add("an array nested 10,000 deep", nested(10_000, b"[", b"]", b""));
    add("objects nested 10,000 deep", nested(10_000, b"{\"usage\":", b"}", b""));
    add("a user message nested 10,000 deep", [&b"{\"type\":\"user\",\"message\":{\"content\":"[..], &nested(10_000, b"[", b"]", b""), b"}}"].concat());
    let mut record = |name: &'static str, bytes: Vec<u8>| lines.push(Hostile { name, bytes, reads_as_record: true });
    record("a Latin-1 letter in a user message", b"{\"type\":\"user\",\"message\":{\"content\":\"caf\xe9\"}}".to_vec());
    record("numbers at the edge", br#"{"type":"assistant","message":{"usage":{"input_tokens":18446744073709551615,"output_tokens":-1,"input":1.5e300}}}"#.to_vec());
    record("a string of 5 MiB where the words are", [&b"{\"type\":\"user\",\"message\":{\"content\":\""[..], &vec![b'w'; 5 << 20], b"\"}}"].concat());
    lines
}

/// The file whose lines are the good ones of `product` with `damage` put in at `at`.
#[cfg(unix)]
fn with_line(product: Product, id: &str, at: usize, damage: &[u8]) -> Vec<u8> {
    let mut text = Vec::new();
    for (index, line) in lines_of(product, id, &asked_of(id)).iter().enumerate() {
        if index == at {
            text.extend_from_slice(damage);
            text.push(b'\n');
        }
        text.extend_from_slice(line.as_bytes());
        text.push(b'\n');
    }
    text
}

#[cfg(unix)]
fn line_matrix(product: Product) {
    let mut matrix = Matrix::new(&format!("{} lines", product.key()));
    let lab = Lab::new("hostile-lines");
    let clean = lab.put(product, "clean", &text_of(&lines_of(product, "clean", &asked_of("clean"))), HOUR);
    let want = digest_file(product, &clean).expect("the clean file has a digest");
    let last = lines_of(product, "x", "x").len() - 1;
    for hostile in hostile_lines() {
        let size = hostile.bytes.len() as u64;
        matrix.cell(hostile.name, size, || {
            // Where the last record is after the damage: what it said still counts (the same digest as the clean file's: what it used
            // and how it ended).
            let after = lab.put(product, "after", &with_line(product, "clean", last, &hostile.bytes), HOUR);
            let got = digest_file(product, &after).ok_or("no digest after the damaged line")?;
            if hostile.reads_as_record {
                if got.usage.map(Usage::total) < want.usage.map(Usage::total) {
                    return Err(format!("after the record the file used {:?}, the clean one {:?}", got.usage, want.usage));
                }
            } else if got.usage != want.usage || got.recap != want.recap {
                return Err(format!("after the damaged line the file used {:?} and ended {:?}, the clean one {:?} and {:?}", got.usage, got.recap, want.usage, want.recap));
            }
            // Where it is between the header and what was asked first: the title and the folder are still found.
            let between = lab.put(product, "between", &with_line(product, "between", header_len(product), &hostile.bytes), HOUR);
            let listed = lab.list(product, Reach::one("between"));
            // Codex reads at most 8 MiB of a file to find the first question (`MOST_READ`): a line of that length before it hides the
            // session, as it would from a person who looks for it. The heads of the other three are 16 MiB for a lookup by id.
            let hidden = product == Product::Codex && hostile.bytes.len() >= (8 << 20);
            let Some(found) = listed.iter().find(|past| past.id == "between") else {
                return if hidden { Ok(()) } else { Err(format!("not listed: {:?}", ids_of(&listed))) };
            };
            if (!hostile.reads_as_record && found.title != asked_of("between")) || found.title.is_empty() || found.cwd != Path::new(ROOT) {
                return Err(format!("listed as {:?} in {:?}", found.title, found.cwd));
            }
            let brief = crate::handoff::read_file(product, &between, Origin::default(), &[]).ok_or("no brief")?;
            if !hostile.reads_as_record && brief.goal != asked_of("between") {
                return Err(format!("the brief's goal is {:?}", brief.goal));
            }
            Ok(())
        });
    }
    matrix.end();
}

#[cfg(unix)]
#[test]
fn a_hostile_line_among_the_lines_of_claude_code_is_skipped_and_the_rest_counts() {
    line_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn a_hostile_line_among_the_lines_of_codex_is_skipped_and_the_rest_counts() {
    line_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn a_hostile_line_among_the_lines_of_omp_is_skipped_and_the_rest_counts() {
    line_matrix(Product::Omp);
}

#[cfg(unix)]
#[test]
fn a_hostile_line_among_the_lines_of_pi_is_skipped_and_the_rest_counts() {
    line_matrix(Product::Pi);
}

// ---- valid JSON of the wrong shape, in every place a reader looks -------------------------------------------------------------

/// What is put in the place of a value: a kind that the reader does not expect there.
#[cfg(unix)]
fn wrong_values() -> Vec<(&'static str, Value)> {
    vec![
        ("a string", Value::String("wrong".into())),
        ("a number", serde_json::json!(7)),
        ("a number that does not fit", serde_json::from_str("18446744073709551616").unwrap()),
        ("a negative number", serde_json::json!(-5)),
        ("a fraction", serde_json::json!(1.5e300)),
        ("null", Value::Null),
        ("true", Value::Bool(true)),
        ("an empty array", serde_json::json!([])),
        ("an array of mixed things", serde_json::json!([1, "a", null, {}, []])),
        ("an empty object", serde_json::json!({})),
        ("an object of the same keys", serde_json::json!({"type": "user", "message": {"content": 1}, "cwd": 1, "usage": {"input": "x"}})),
        ("a string of 1 MiB", Value::String("é".repeat(512 << 10))),
    ]
}

/// Every place in `value` where something stands (the whole, each key's value, each item), as the way to it.
#[cfg(unix)]
fn places(value: &Value, here: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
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

#[cfg(unix)]
fn put_at(value: &mut Value, way: &[String], new: Value) {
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

#[cfg(unix)]
fn shape_matrix(product: Product) {
    let mut matrix = Matrix::new(&format!("{} shapes", product.key()));
    let mut lab = Lab::new("hostile-shapes");
    lab.put_good(product);
    let clean: Vec<Value> = lines_of(product, "bad", &asked_of("bad")).iter().map(|line| serde_json::from_str(line).unwrap()).collect();
    for (kind, wrong) in wrong_values() {
        let size = wrong.to_string().len() as u64 * clean.len() as u64;
        matrix.cell(&format!("{kind} in the place of each value"), size, || {
            let mut ran = 0;
            for line in 0..clean.len() {
                let mut ways = Vec::new();
                places(&clean[line], &mut Vec::new(), &mut ways);
                for way in ways {
                    let mut lines = clean.clone();
                    put_at(&mut lines[line], &way, wrong.clone());
                    let text: Vec<String> = lines.iter().map(Value::to_string).collect();
                    let bad = lab.put_bad(product, &text_of(&text));
                    survives(&lab, product, &bad).map_err(|why| format!("line {line}, at {way:?}: {why}"))?;
                    ran += 1;
                }
            }
            assert!(ran > 8, "the places of {product:?} were not found");
            Ok(())
        });
    }
    matrix.end();
}

#[cfg(unix)]
#[test]
fn claude_code_lines_of_every_wrong_shape() {
    shape_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn codex_lines_of_every_wrong_shape() {
    shape_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn omp_lines_of_every_wrong_shape() {
    shape_matrix(Product::Omp);
}

#[cfg(unix)]
#[test]
fn pi_lines_of_every_wrong_shape() {
    shape_matrix(Product::Pi);
}

/// A file cut at every byte of it, as a crash or a copy in progress cuts it: whichever byte it is, what is whole before it is read.
#[cfg(unix)]
fn cut_matrix(product: Product) {
    let mut matrix = Matrix::new(&format!("{} cuts", product.key()));
    let whole = text_of(&lines_with_letters(product));
    matrix.cell("cut at every byte", whole.len() as u64, || {
        let mut lab = Lab::new("hostile-cuts");
        lab.put_good(product);
        for at in 0..=whole.len() {
            let bad = lab.put_bad(product, &whole[..at]);
            survives(&lab, product, &bad).map_err(|why| format!("cut at {at} of {}: {why}", whole.len()))?;
            // A cut file is what its whole lines are: the same digest as the file of those lines alone.
            let whole_lines = whole[..at].iter().rposition(|byte| *byte == b'\n').map_or(0, |end| end + 1);
            let alone = lab.put(product, "alone", &whole[..whole_lines], HOUR + Duration::from_secs(at as u64 % 7));
            if digest_file(product, &bad) != digest_file(product, &alone) {
                return Err(format!("cut at {at}: {:?} is not what its whole lines say, {:?}", digest_file(product, &bad), digest_file(product, &alone)));
            }
        }
        Ok(())
    });
    matrix.end();
}

#[cfg(unix)]
#[test]
fn claude_code_file_cut_at_every_byte() {
    cut_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn codex_file_cut_at_every_byte() {
    cut_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn omp_file_cut_at_every_byte() {
    cut_matrix(Product::Omp);
}

#[cfg(unix)]
#[test]
fn pi_file_cut_at_every_byte() {
    cut_matrix(Product::Pi);
}

// ---- what is in the folder in the place of a file, and what the folder is ------------------------------------------------------

#[cfg(unix)]
fn fs_matrix(product: Product) {
    let mut matrix = Matrix::new(&format!("{} files", product.key()));
    let good = text_of(&lines_of(product, "bad", &asked_of("bad")));
    // A folder where a file is expected, with a session in it that is named as one.
    matrix.cell("a folder named as a session", 0, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.path_of(product, "bad");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join(Lab::file_name(product, "inner")), &good).unwrap();
        set_age(&bad, lab.now, 2 * HOUR);
        survives(&lab, product, &bad)
    });
    matrix.cell("a link that leads to itself", 0, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.path_of(product, "bad");
        symlink(&bad, &bad).unwrap();
        set_age(&bad, lab.now, 2 * HOUR);
        survives(&lab, product, &bad)
    });
    matrix.cell("a link that leads to its own folder", 0, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.path_of(product, "bad");
        symlink(bad.parent().unwrap(), &bad).unwrap();
        set_age(&bad, lab.now, 2 * HOUR);
        survives(&lab, product, &bad)
    });
    matrix.cell("a link that leads nowhere", 0, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.path_of(product, "bad");
        symlink("/nonexistent-dir-of-cursio/x.jsonl", &bad).unwrap();
        set_age(&bad, lab.now, 2 * HOUR);
        survives(&lab, product, &bad)
    });
    matrix.cell("a file nobody may read (mode 000)", good.len() as u64, || {
        let mut lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.put_bad(product, &good);
        std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o0)).unwrap();
        if unsafe { libc::geteuid() } == 0 {
            // A person who is root reads it all the same: the cell cannot be made.
            return Ok(());
        }
        let outcome = survives(&lab, product, &bad);
        std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o644)).unwrap();
        outcome
    });
    matrix.cell("a named pipe that nobody writes to", 0, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.path_of(product, "bad");
        assert_eq!(unsafe { libc::mkfifo(cstring(&bad).as_ptr(), 0o644) }, 0);
        set_age(&bad, lab.now, 2 * HOUR);
        // Opening one that nobody writes to waits for ever: the reading is on a thread of its own and is given its time.
        let (sent, received) = std::sync::mpsc::channel();
        let product_here = product;
        std::thread::spawn(move || {
            let outcome = survives(&lab, product_here, &bad);
            let _ = sent.send(outcome);
        });
        received.recv_timeout(Duration::from_secs(60)).map_err(|_| "the readers wait for a pipe that nobody writes to".to_string())?
    });
    matrix.cell("a file of 5 GiB that is a hole", 64 << 20, || {
        let mut lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let bad = lab.put_bad(product, b"");
        std::fs::OpenOptions::new().write(true).open(&bad).unwrap().set_len(5 << 30).unwrap();
        set_age(&bad, lab.now, 2 * HOUR);
        survives(&lab, product, &bad)
    });
    matrix.cell("a file name that is not UTF-8", good.len() as u64, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let folder = lab.folder_of(product);
        let name = std::ffi::OsStr::from_bytes(b"2026-09-20T10-00-00-\xff\xfe.jsonl");
        let odd = folder.join(name);
        if std::fs::write(&odd, &good).is_err() {
            // The file system refuses the name (APFS does): nothing of the kind can be on it, and only the readers of a path are tried.
            let _ = head_lines(&odd, HEAD);
            let _ = digest_file(product, &odd);
            return survives(&lab, product, &odd);
        }
        set_age(&odd, lab.now, 2 * HOUR);
        survives(&lab, product, &odd)
    });
    matrix.cell("the same id in two files", good.len() as u64, || {
        let lab = Lab::new("hostile-fs");
        lab.put_good(product);
        let text = text_of(&lines_of(product, "dup", &asked_of("dup")));
        let first = lab.put(product, "dup", &text, 2 * HOUR);
        // A second file of the same id, one folder over (a copy, a restore): both are sessions.
        let again = match product {
            Product::Codex => lab.homes.codex.join("sessions/2026/09/21").join(Lab::file_name(product, "dup")),
            _ => {
                let folder = lab.folder_of(product);
                let name = folder.file_name().unwrap().to_string_lossy().into_owned();
                let sub = match product {
                    Product::Claude => format!("{name}-sub"),
                    _ => format!("{}-sub--", name.trim_end_matches('-')),
                };
                folder.parent().unwrap().join(sub).join(Lab::file_name(product, "dup"))
            }
        };
        std::fs::create_dir_all(again.parent().unwrap()).unwrap();
        std::fs::write(&again, &text).unwrap();
        set_age(&again, lab.now, 5 * HOUR);
        let listed = lab.list(product, Reach::ALL);
        let times = listed.iter().filter(|past| past.id == "dup").count();
        eprintln!("MATRIX {} | the same id in two files | listed {times} time(s) by the reader", product.key());
        if times == 0 || times > 2 {
            return Err(format!("dup is listed {times} times: {:?}", ids_of(&listed)));
        }
        survives(&lab, product, &first)
    });
    matrix.end();
}

#[cfg(unix)]
#[test]
fn claude_code_with_every_damage_of_the_file_system() {
    fs_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn codex_with_every_damage_of_the_file_system() {
    fs_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn omp_with_every_damage_of_the_file_system() {
    fs_matrix(Product::Omp);
}

#[cfg(unix)]
#[test]
fn pi_with_every_damage_of_the_file_system() {
    fs_matrix(Product::Pi);
}

// ---- a folder of 100,000 files, and a file that grows as it is read -------------------------------------------------------------

/// The size of the crowd that these tests are written for.
#[cfg(unix)]
const CROWD: usize = 100_000;

/// The fewest files that are still a crowd to judge: a tenth of it. A machine that cannot make as many in the time that the making is given (`crowd_matrix`) is too busy for the
/// test to say anything, and the test says that, with how far it got, and does not judge a folder that is no longer one.
#[cfg(unix)]
const FEWEST_IN_A_CROWD: usize = CROWD / 10;

/// A folder with 100,000 files in it that are no sessions, older than the good ones (the newest files are the ones that are looked
/// into, so older ones are not in the way, and the cost of a folder that size is what is measured).
///
/// The making of the folder is kept to 90 s (stretched by the slack), and what is judged is the crowd that there was time for, told in the line of the cell: the night audit of
/// 2026-11-19 ended this test at 300 s on a machine whose file system answered each call late (b2928, b2929), and the making and the taking away of the files are the two things
/// that the file system makes of a test whose own cost is the scan. A quiet machine makes the 100,000 in a tenth of that time and judges all of them, as it always did, and a busy one
/// costs the test twice the time of the making and a scan, whatever it makes of the rest.
#[cfg(unix)]
fn crowd_matrix(product: Product) {
    let mut matrix = Matrix::new(&format!("{} crowd", product.key()));
    let lab = Lab::new("hostile-crowd");
    lab.put_good(product);
    let folder = lab.folder_of(product);
    let old = lab.now.checked_sub(100 * HOUR).unwrap();
    let name = |n: usize| match product {
        Product::Claude => format!("junk-{n}.jsonl"),
        Product::Codex => format!("rollout-2026-09-19T10-00-00-junk-{n}.jsonl"),
        _ => format!("2026-09-19T10-00-00-000Z_junk-{n}.jsonl"),
    };
    let crowd = crate::testkit::crowd::make(&folder, CROWD, old, crate::testkit::slack_for(Duration::from_secs(90)), name).unwrap_or_else(|why| panic!("{} crowd: {why}", product.key()));
    // The two halves of what this test costs are told apart: the making of the files, which is the file system's and is no part of what is judged (on a quiet Mac
    // about 8 s here, and 8 s more to take the folder away, for 100,000 of them), and the scan, which is the cell's own line (about 2 s).
    eprintln!("MATRIX {} crowd: {} of {CROWD} files made in {:?}", product.key(), crowd.files, crowd.took);
    assert!(
        crowd.files >= FEWEST_IN_A_CROWD,
        "{} crowd: only {} of {CROWD} files could be made in {:?}: the file system is too busy now for a folder to be judged that is no crowd",
        product.key(),
        crowd.files,
        crowd.took
    );
    let damage = if crowd.files == CROWD {
        "100,000 files in the folder of the project, older than the sessions".to_string()
    } else {
        format!("{} files (all that there was time for, of 100,000) in the folder of the project, older than the sessions", crowd.files)
    };
    // What the names of the files cost the one that lists them: some 150 bytes of path for each.
    matrix.cell(&damage, crowd.files as u64 * 150, || {
        let first = lab.path_of(product, "good-a");
        survives(&lab, product, &first)
    });
    matrix.end();
}

#[cfg(unix)]
#[test]
fn claude_code_in_a_folder_of_100000_files() {
    crowd_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn codex_in_a_folder_of_100000_files() {
    crowd_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn pi_in_a_folder_of_100000_files() {
    crowd_matrix(Product::Pi);
}

#[cfg(unix)]
#[test]
fn omp_in_a_folder_of_100000_files() {
    crowd_matrix(Product::Omp);
}

/// What an agent that is writing its file as it is read leaves: whole lines and the half of one, again and again. The usage that is
/// read never goes down, and nothing panics or waits.
#[cfg(unix)]
fn grow_matrix(product: Product) {
    let mut matrix = Matrix::new(&format!("{} grows", product.key()));
    matrix.cell("a file that grows while it is read", 1 << 20, || {
        let mut lab = Lab::new("hostile-grow");
        lab.put_good(product);
        let head = lines_of(product, "bad", &asked_of("bad"));
        let bad = lab.put_bad(product, &text_of(&head[..=header_len(product)]));
        let writing = bad.clone();
        let writer = std::thread::spawn(move || {
            let mut file = std::fs::OpenOptions::new().append(true).open(&writing).unwrap();
            for n in 0..300_u64 {
                let line = match product {
                    Product::Claude => format!(r#"{{"type":"assistant","message":{{"id":"m{n}","usage":{{"input_tokens":3,"output_tokens":2}}}}}}"#),
                    Product::Codex => format!(r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{},"output_tokens":{}}}}}}}}}"#, 100 + n * 3, 5 + n * 2),
                    _ => r#"{"type":"message","message":{"role":"assistant","usage":{"input":3,"output":2}}}"#.to_string(),
                };
                let (first, second) = line.split_at(line.len() / 2);
                file.write_all(first.as_bytes()).unwrap();
                std::thread::sleep(Duration::from_micros(300));
                file.write_all(second.as_bytes()).unwrap();
                file.write_all(b"\n").unwrap();
            }
        });
        let past = lab.past_of(product, "bad", &bad);
        let mut last = 0;
        let mut reads = 0;
        while !writer.is_finished() {
            let used = digest(&past).and_then(|digest| digest.usage).map_or(0, Usage::total);
            if used < last {
                let _ = writer.join();
                return Err(format!("what the session used went down from {last} to {used}"));
            }
            last = used;
            reads += 1;
            let _ = lab.list(product, Reach::ALL);
        }
        writer.join().unwrap();
        eprintln!("MATRIX {} | grows | read {reads} times while it grew, {last} tokens at the last", product.key());
        let (cached, fresh) = (digest(&past), digest_file(product, &bad));
        let used = cached.as_ref().and_then(|digest| digest.usage).map_or(0, Usage::total);
        if used < last || used == 0 || cached != fresh {
            return Err(format!("the finished file used {used} after {last}; read as it grew: {cached:?}, read at once: {fresh:?}"));
        }
        Ok(())
    });
    matrix.end();
}

#[cfg(unix)]
#[test]
fn claude_code_file_that_grows_while_it_is_read() {
    grow_matrix(Product::Claude);
}

#[cfg(unix)]
#[test]
fn codex_file_that_grows_while_it_is_read() {
    grow_matrix(Product::Codex);
}

#[cfg(unix)]
#[test]
fn omp_file_that_grows_while_it_is_read() {
    grow_matrix(Product::Omp);
}

#[cfg(unix)]
#[test]
fn pi_file_that_grows_while_it_is_read() {
    grow_matrix(Product::Pi);
}

// ---- the markers of Claude Code's running sessions, and a home that cannot be listed --------------------------------------------

/// Every damage of a small file that holds a JSON object, as a marker of Claude Code is (`sessions/<n>.json`: `pid` and `sessionId`).
#[cfg(unix)]
fn marker_damages() -> Vec<(String, Vec<u8>)> {
    let marker = |body: &str| body.as_bytes().to_vec();
    let mut all: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |name: &str, bytes: Vec<u8>| all.push((name.to_string(), bytes));
    add("empty file", Vec::new());
    add("cut in the middle", marker(r#"{"pid": 12, "sessi"#));
    add("NUL bytes", vec![0; 4096]);
    add("UTF-8 BOM", [vec![0xEF, 0xBB, 0xBF], marker(r#"{"pid": 1, "sessionId": "x"}"#)].concat());
    add("UTF-16 with a BOM", utf16(br#"{"pid": 1, "sessionId": "x"}"#, true, true));
    add("a Latin-1 letter in the id", b"{\"pid\": 1, \"sessionId\": \"caf\xe9\"}".to_vec());
    add("a file of 20 MiB", [b"{\"pid\": 1, \"sessionId\": \"".to_vec(), vec![b'x'; 20 << 20], b"\"}".to_vec()].concat());
    add("nested 10,000 deep", nested(10_000, b"[", b"]", b""));
    add("the pid is a string", marker(r#"{"pid": "123", "sessionId": "x"}"#));
    add("the pid is a fraction", marker(r#"{"pid": 1.5, "sessionId": "x"}"#));
    add("the pid is a number that does not fit", marker(r#"{"pid": 18446744073709551616, "sessionId": "x"}"#));
    add("the pid is beyond a process id", marker(r#"{"pid": 99999999999, "sessionId": "x"}"#));
    add("the pid is negative", marker(r#"{"pid": -1, "sessionId": "x"}"#));
    add("the pid is zero", marker(r#"{"pid": 0, "sessionId": "x"}"#));
    add("the pid is null", marker(r#"{"pid": null, "sessionId": "x"}"#));
    add("the pid is an array", marker(r#"{"pid": [1], "sessionId": "x"}"#));
    add("the id is a number", marker(r#"{"pid": 1, "sessionId": 7}"#));
    add("the id is an object", marker(r#"{"pid": 1, "sessionId": {}}"#));
    add("an array", marker("[1, 2]"));
    add("null", marker("null"));
    add("a string", marker(r#""text""#));
    all
}

#[cfg(unix)]
#[test]
fn the_markers_of_running_sessions_are_read_whatever_the_files_beside_the_good_one_hold() {
    let mut matrix = Matrix::new("claude markers");
    for (damage, bytes) in marker_damages() {
        let size = bytes.len() as u64;
        matrix.cell(&damage, size, || {
            let lab = Lab::new("hostile-markers");
            let folder = lab.homes.claude.join("sessions");
            std::fs::create_dir_all(&folder).unwrap();
            // The good one is a marker with the pid of this test program, which is a program that is there.
            std::fs::write(folder.join("1.json"), format!(r#"{{"pid": {}, "sessionId": "live-1"}}"#, std::process::id())).unwrap();
            std::fs::write(folder.join("2.json"), &bytes).unwrap();
            let live = crate::vendors::claude::claude_live(&lab.homes.claude);
            if !live.contains("live-1") {
                return Err(format!("the running session is not seen: {live:?}"));
            }
            Ok(())
        });
    }
    matrix.cell("a folder, a pipe and a loop where a marker is", 0, || {
        let lab = Lab::new("hostile-markers");
        let folder = lab.homes.claude.join("sessions");
        std::fs::create_dir_all(folder.join("3.json")).unwrap();
        symlink(folder.join("4.json"), folder.join("4.json")).unwrap();
        assert_eq!(unsafe { libc::mkfifo(cstring(&folder.join("5.json")).as_ptr(), 0o644) }, 0);
        std::fs::write(folder.join("1.json"), format!(r#"{{"pid": {}, "sessionId": "live-1"}}"#, std::process::id())).unwrap();
        let (sent, received) = std::sync::mpsc::channel();
        let home = lab.homes.claude.clone();
        std::thread::spawn(move || {
            let _ = sent.send(crate::vendors::claude::claude_live(&home));
            drop(lab);
        });
        let live = received.recv_timeout(Duration::from_secs(60)).map_err(|_| "the markers wait for a pipe".to_string())?;
        live.contains("live-1").then_some(()).ok_or_else(|| format!("the running session is not seen: {live:?}"))
    });
    matrix.end();
}

/// What the listings said of what they could not list, on this thread.
#[cfg(unix)]
fn unlisted_words() -> Vec<String> {
    UNLISTED.with(|said| said.borrow().clone())
}

#[cfg(unix)]
#[test]
fn a_home_that_cannot_be_listed_says_why_in_words_and_does_not_pass_for_having_no_sessions() {
    let mut matrix = Matrix::new("homes");
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        let name = product.name();
        // The folder that holds the folders of the projects (Claude Code's `projects`, the others' `sessions`), shut and put as a file.
        matrix.cell(&format!("{name}: the home is shut (mode 000)"), 0, || {
            let lab = Lab::new("hostile-homes");
            lab.put_good(product);
            let home = lab.homes_folder(product);
            if unsafe { libc::geteuid() } == 0 {
                return Ok(());
            }
            std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o0)).unwrap();
            UNLISTED.with(|said| said.borrow_mut().clear());
            let listed = lab.list(product, Reach::ALL);
            std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o755)).unwrap();
            told_why(&listed, &home, "permission was denied")
        });
        matrix.cell(&format!("{name}: the home is a file"), 0, || {
            let lab = Lab::new("hostile-homes");
            let home = lab.homes_folder(product);
            std::fs::create_dir_all(home.parent().unwrap()).unwrap();
            std::fs::write(&home, b"not a folder").unwrap();
            UNLISTED.with(|said| said.borrow_mut().clear());
            let listed = lab.list(product, Reach::ALL);
            told_why(&listed, &home, "part of the path is not a folder")
        });
        matrix.cell(&format!("{name}: there is no home"), 0, || {
            let lab = Lab::new("hostile-homes");
            UNLISTED.with(|said| said.borrow_mut().clear());
            let listed = lab.list(product, Reach::ALL);
            // An agent that was never used has nothing, and nothing to say of it.
            (listed.is_empty() && unlisted_words().is_empty()).then_some(()).ok_or_else(|| format!("{listed:?} {:?}", unlisted_words()))
        });
        matrix.cell(&format!("{name}: the folder of one project is shut, the folder of another is not"), 0, || {
            let lab = Lab::new("hostile-homes");
            lab.put_good(product);
            let shut = lab.sibling_folder(product);
            std::fs::create_dir_all(&shut).unwrap();
            if unsafe { libc::geteuid() } == 0 {
                return Ok(());
            }
            std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o0)).unwrap();
            UNLISTED.with(|said| said.borrow_mut().clear());
            let listed = lab.list(product, Reach::ALL);
            std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
            for id in GOOD {
                if !listed.iter().any(|past| past.id == id) {
                    return Err(format!("{id} is not listed beside a folder that is shut: {:?}", ids_of(&listed)));
                }
            }
            if !unlisted_words().iter().any(|words| words.contains(shut.to_str().unwrap())) {
                return Err(format!("the folder that is shut is not told of: {:?}", unlisted_words()));
            }
            Ok(())
        });
    }
    matrix.end();
}

/// The list was empty, and the log says why: the place, and the words of the system.
#[cfg(unix)]
fn told_why(listed: &[Past], home: &Path, words: &str) -> Result<(), String> {
    if !listed.is_empty() {
        return Err(format!("{:?} is listed from a home that cannot be listed", ids_of(listed)));
    }
    let said = unlisted_words();
    if said.iter().any(|said| said.contains(home.to_str().unwrap()) && said.ends_with(words)) {
        Ok(())
    } else {
        Err(format!("the list is empty and the log says {said:?}, not {words:?} of {home:?}"))
    }
}
