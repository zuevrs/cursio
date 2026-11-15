//! The prompts of omp's sessions for the history window (`prompts`), against what a file of omp can hold that the first pass of the night audit
//! `night_hostile_sessions` did not see, for the second pass is of what was written after it: a time that no clock holds (a sum with it panics on
//! Windows), a life of thousands of prompts in one file (the list that is kept to be rid of the ones typed twice was searched by each prompt), and the
//! damages that a file can have, in cells that run on Windows as well as on a Unix. A cell is a `Matrix::cell`: no panic, no more than three times
//! the input held at once, and what is good in the files still listed.

use super::prompts::{MOST_PROMPTS, Prompt, omp_prompts};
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

#[test]
fn two_hundred_thousand_different_prompts_in_one_file_are_listed_in_the_time_of_a_file_and_not_in_the_square_of_it() {
    let scratch = Scratch::new("prompts-life");
    let home = scratch.create();
    // 200,000 and not fewer: the square of 50,000 took 2.7 s of CPU where a list of them takes a tenth of a second, which the bound of a cell lets pass.
    let lines: Vec<String> = (0..200_000).map(|n| user(&format!("prompt number {n}"), None)).collect();
    let bytes = format!("{}\n", lines.join("\n")).into_bytes();
    session(home, "--a--", "a_1.jsonl", &bytes, 100);
    let mut matrix = Matrix::new("prompts life");
    matrix.cell("200,000 different prompts in one file", bytes.len() as u64, || {
        let found = omp_prompts(home, MOST_PROMPTS);
        let wanted = (0..MOST_PROMPTS).map(|n| format!("prompt number {}", 199_999 - n)).collect::<Vec<_>>();
        if texts(&found) == wanted { Ok(()) } else { Err(format!("{} listed, the first {:?}", found.len(), texts(&found).first())) }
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
