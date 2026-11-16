//! The prompts of omp's sessions for the history window (`prompts`), against what a file of omp can hold that the first pass of the night audit
//! `night_hostile_sessions` did not see, for the second pass is of what was written after it: a time that no clock holds (a sum with it panics on
//! Windows), a life of thousands of prompts in one file (the list that is kept to be rid of the ones typed twice was searched by each prompt), and the
//! damages that a file can have, in cells that run on Windows as well as on a Unix. A cell is a `Matrix::cell`: no panic, no more than three times
//! the input held at once, and what is good in the files still listed.

use super::prompts::{MOST_PROMPTS, Prompt, omp_prompts, prompts_by};
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// 2026-03-01 10:00:00 UTC in milliseconds.
const THEN: u64 = 1_772_359_200_000;

fn user(text: &str, millis: Option<Value>) -> String {
    let mut message = json!({"role": "user", "content": [{"type": "text", "text": text}]});
    if let Some(millis) = millis {
        message["timestamp"] = millis;
    }
    json!({"type": "message", "id": "m", "parentId": null, "message": message}).to_string()
}

/// A session file in a project folder of the home, with `bytes` in it, last written `ago` seconds before now.
fn session(home: &Path, project: &str, name: &str, bytes: &[u8], ago: u64) -> std::path::PathBuf {
    let dir = home.join("sessions").join(project);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    crate::os_fs::set_modified(&path, SystemTime::now() - Duration::from_secs(ago)).unwrap();
    path
}

fn texts(found: &[Prompt]) -> Vec<&str> {
    found.iter().map(|prompt| prompt.text.as_str()).collect()
}

#[test]
fn a_prompt_with_a_time_that_no_clock_holds_is_listed_at_the_time_its_file_was_written() {
    for stamp in [json!(u64::MAX), json!(1_000_000_000_000_000_u64), json!(i64::MAX as u64), json!(253_402_300_800_000_u64)] {
        let scratch = Scratch::new("prompts-late");
        let home = scratch.create();
        let path = session(home, "--a--", "a_1.jsonl", format!("{}\n{}\n", user("typed late", Some(stamp.clone())), user("typed on time", Some(json!(THEN)))).as_bytes(), 3_600);
        let found = omp_prompts(home, MOST_PROMPTS);
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(texts(&found), ["typed late", "typed on time"], "{stamp}: the file was written after the other prompt was typed");
        assert_eq!(found[0].at, modified, "{stamp}: a time that is no time is the time of the file");
    }
    // What is not a number of milliseconds at all is the time of the file as well.
    let scratch = Scratch::new("prompts-shapes");
    let home = scratch.create();
    let lines: Vec<String> = [json!("yesterday"), json!(-5), json!(1.5e12), json!(null), json!([1]), json!({"a": 1})].into_iter().enumerate().map(|(n, stamp)| user(&format!("typed {n}"), Some(stamp))).collect();
    session(home, "--a--", "a_1.jsonl", format!("{}\n", lines.join("\n")).as_bytes(), 60);
    assert_eq!(omp_prompts(home, MOST_PROMPTS).len(), 6);
}

thread_local! {
    /// How many times the set that rids the list of the prompts typed twice has hashed a text, and how many times it has compared two, on this thread.
    static LOOKS: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// The key of a text in that set (`prompts_by`), which counts what the set does with it: a text is hashed once for each look at it and is compared with another only
/// where the two come to the same place, where a list that each prompt is searched in compares it with every one that is before it.
struct Counted(String);

impl std::hash::Hash for Counted {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        LOOKS.with(|looks| looks.set((looks.get().0 + 1, looks.get().1)));
        self.0.hash(state);
    }
}

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        LOOKS.with(|looks| looks.set((looks.get().0, looks.get().1 + 1)));
        self.0 == other.0
    }
}

impl Eq for Counted {}

#[test]
fn two_hundred_thousand_different_prompts_in_one_file_are_listed_in_the_time_of_a_file_and_not_in_the_square_of_it() {
    // What is held to is a COUNT, and not a clock: how many times the set that rids the list of the prompts typed twice hashes a text and compares two of them, for 2,000,
    // 20,000 and 200,000 different prompts in one file. A set looks at each text once, so ten times the prompts are ten times the looks; a list that each prompt is searched in
    // is a hundred times (50,000 of them were 1,250,000,000 comparisons of text, 2.7 s of CPU where the set takes a tenth of a second). The CPU of a cell is printed with it and
    // is no bound: the whole of a file of 200,000 lines is seven to eleven seconds in this program, where this crate is not optimised, and two or three times that on a busy machine.
    let counts = std::cell::RefCell::new(Vec::new());
    let mut matrix = Matrix::new("prompts life");
    for count in [2_000_usize, 20_000, 200_000] {
        let scratch = Scratch::new(&format!("prompts-life-{count}"));
        let home = scratch.create();
        let lines: Vec<String> = (0..count).map(|n| user(&format!("prompt number {n}"), None)).collect();
        let bytes = format!("{}\n", lines.join("\n")).into_bytes();
        session(home, "--a--", "a_1.jsonl", &bytes, 100);
        matrix.cell_counted(&format!("{count} different prompts in one file"), bytes.len() as u64, 3, || {
            LOOKS.with(|looks| looks.set((0, 0)));
            let found = prompts_by(home, MOST_PROMPTS, |text| Counted(text.to_owned()));
            let (hashed, compared) = LOOKS.with(std::cell::Cell::get);
            eprintln!("MEASURE prompts life | {count} different prompts in one file | {hashed} hashes and {compared} comparisons of text");
            counts.borrow_mut().push(hashed + compared);
            let wanted = (0..MOST_PROMPTS).map(|n| format!("prompt number {}", count - 1 - n)).collect::<Vec<_>>();
            if texts(&found) != wanted {
                return Err(format!("{} listed, the first {:?}", found.len(), texts(&found).first()));
            }
            // Each text is hashed when it is looked at, and again when the set grows and puts what it holds in a larger table: less than four looks for each.
            if hashed > 4 * count as u64 {
                return Err(format!("{hashed} hashes for {count} different prompts: the set looks at a text more than four times"));
            }
            if compared > 2 * count as u64 {
                return Err(format!("{compared} comparisons of text for {count} different prompts: each is compared with more than two others"));
            }
            Ok(())
        });
    }
    matrix.cell_counted("ten times the prompts are about ten times the looks and not a hundred", 0, 1, || {
        let counts = counts.borrow();
        for pair in counts.windows(2) {
            if pair[1] > 12 * pair[0] {
                return Err(format!("{} looks at the texts for ten times the prompts of {} looks: that is a square", pair[1], pair[0]));
            }
        }
        Ok(())
    });
    matrix.end();
}

#[test]
fn the_prompts_of_a_file_with_any_damage_that_a_file_can_have_are_listed_and_so_are_those_of_the_file_beside_it() {
    let (first, second) = (user("first of the damaged", Some(json!(THEN + 1_000))), user("second of the damaged", Some(json!(THEN + 2_000))));
    let end: &[u8] = b"\n";
    let around = |middle: &[u8]| [first.as_bytes(), end, middle, second.as_bytes(), end].concat();
    let both = vec!["second of the damaged", "first of the damaged"];
    let mut cells: Vec<(&str, Vec<u8>, Vec<&str>)> = Vec::new();

    let half = user("third, which was being typed", None);
    cells.push(("cut in the middle of the last line", [around(b"").as_slice(), &half.as_bytes()[..half.len() / 2]].concat(), both.clone()));
    let letters = user("Исправь 🦀 баг", None);
    let cut = letters.find('И').unwrap() + 1;
    cells.push(("cut in the middle of a letter", [around(b"").as_slice(), &letters.as_bytes()[..cut]].concat(), both.clone()));
    cells.push(("no newline at the end", around(b"").strip_suffix(b"\n").unwrap().to_vec(), both.clone()));
    cells.push(("NUL bytes where a crash left a hole", around(&[vec![0_u8; 4096], b"\n".to_vec()].concat()), both.clone()));
    cells.push(("100,000 tiny lines", around(&b"{\"user\":1}\n".repeat(100_000)), both.clone()));
    cells.push(("a Latin-1 line", around(b"{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":\"caf\xE9\"}}\n"), both.clone()));
    let crlf = around(b"").iter().fold(Vec::new(), |mut out, byte| {
        if *byte == b'\n' {
            out.push(b'\r');
        }
        out.push(*byte);
        out
    });
    cells.push(("CRLF line ends", crlf, both.clone()));
    let wrong = [
        "{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":5}}".to_string(),
        "{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":null}}".to_string(),
        "{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":[null,5,{\"type\":\"text\",\"text\":5}]}}".to_string(),
        "{\"type\":\"message\",\"message\":[\"user\"]}".to_string(),
        "{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":1e999}}".to_string(),
        "\"user\"".to_string(),
        format!("{{\"type\":\"message\",\"message\":{{\"role\":\"user\",\"content\":{}{}}}}}", "[".repeat(10_000), "]".repeat(10_000)),
        format!("{{\"user\":{}1{}}}", "{\"a\":".repeat(10_000), "}".repeat(10_000)),
    ]
    .join("\n")
        + "\n";
    cells.push(("lines of the wrong shape and two nested 10,000 deep", around(wrong.as_bytes()), both.clone()));
    let wide: Vec<u8> = [0xFF_u8, 0xFE].into_iter().chain(String::from_utf8_lossy(&around(b"")).encode_utf16().flat_map(u16::to_le_bytes)).collect();
    cells.push(("a UTF-16 file", wide, Vec::new()));
    // A Windows editor puts the mark of a UTF-8 file in front of its first line (`os_fs::drop_mark`): there the first prompt is read, and a Unix reads
    // the line as it is, and loses that one.
    let marked = [vec![0xEF_u8, 0xBB, 0xBF], around(b"")].concat();
    cells.push(("a UTF-8 mark in front of the first line", marked, if cfg!(windows) { both.clone() } else { vec!["second of the damaged"] }));
    let long = format!("{{\"type\":\"message\",\"message\":{{\"role\":\"user\",\"content\":\"{}\"}}}}\n", "x".repeat(20 << 20));
    cells.push(("one line of 20 MB", around(long.as_bytes()), both.clone()));

    let mut matrix = Matrix::new("prompts");
    for (damage, bytes, expected) in cells {
        matrix.cell(damage, bytes.len() as u64, || {
            let scratch = Scratch::new("prompts-damaged");
            let home = scratch.create();
            session(home, "--a--", "good_1.jsonl", format!("{}\n", user("good one", Some(json!(THEN)))).as_bytes(), 7_200);
            session(home, "--b--", "damaged_2.jsonl", &bytes, 3_600);
            let mut wanted = expected.clone();
            wanted.push("good one");
            let got = texts(&omp_prompts(home, MOST_PROMPTS)).into_iter().map(str::to_string).collect::<Vec<_>>();
            if got == wanted { Ok(()) } else { Err(format!("listed {got:?}, wanted {wanted:?}")) }
        });
    }
    // A file that is a folder, and one that is a file of no JSON at all, beside the good one.
    matrix.cell("a folder named like a file and a file of no JSON", 1, || {
        let scratch = Scratch::new("prompts-folder");
        let home = scratch.create();
        session(home, "--a--", "good_1.jsonl", format!("{}\n", user("good one", None)).as_bytes(), 60);
        std::fs::create_dir_all(home.join("sessions/--a--/dir.jsonl")).unwrap();
        session(home, "--a--", "junk_2.jsonl", b"not json at all \"user\"\n[\n", 30);
        session(home, "--a--", "empty_3.jsonl", b"", 20);
        let got = texts(&omp_prompts(home, MOST_PROMPTS)).join("|");
        if got == "good one" { Ok(()) } else { Err(format!("listed {got:?}")) }
    });
    matrix.cell("a file with a name that is not text", 1, || {
        let scratch = Scratch::new("prompts-name");
        let home = scratch.create();
        session(home, "--a--", "good_1.jsonl", format!("{}\n", user("good one", None)).as_bytes(), 60);
        // A name of half of a pair of UTF-16 letters on Windows, of bytes of no letter on a Unix; its end is `.jsonl`, which is text.
        #[cfg(windows)]
        let name = {
            use std::os::windows::ffi::OsStringExt as _;
            std::ffi::OsString::from_wide(&[0x6F, 0xD800, 0x2E, 0x6A, 0x73, 0x6F, 0x6E, 0x6C])
        };
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStringExt as _;
            std::ffi::OsString::from_vec(b"o\xff.jsonl".to_vec())
        };
        // A disk that does not let a name like that be made (a Mac's) has no such file.
        if std::fs::write(home.join("sessions/--a--").join(name), format!("{}\n", user("odd one", None))).is_err() {
            return Ok(());
        }
        let got = texts(&omp_prompts(home, MOST_PROMPTS)).join("|");
        if got.contains("good one") { Ok(()) } else { Err(format!("listed {got:?}")) }
    });
    #[cfg(windows)]
    matrix.cell("a file that another program holds and shares with none", 1, || {
        use std::os::windows::fs::OpenOptionsExt as _;
        let scratch = Scratch::new("prompts-held");
        let home = scratch.create();
        session(home, "--a--", "good_1.jsonl", format!("{}\n", user("good one", None)).as_bytes(), 60);
        let held = session(home, "--a--", "held_2.jsonl", format!("{}\n", user("held one", None)).as_bytes(), 30);
        let _hold = std::fs::OpenOptions::new().read(true).share_mode(0).open(&held).map_err(|error| format!("the stand-in cannot hold it: {error}"))?;
        let got = texts(&omp_prompts(home, MOST_PROMPTS)).join("|");
        if got == "good one" { Ok(()) } else { Err(format!("listed {got:?}")) }
    });
    matrix.end();
}

// What the pass left (b1593): a file that grows while it is read, and a folder of 100,000 files.
#[path = "prompts_leftovers_tests.rs"]
mod leftovers;
