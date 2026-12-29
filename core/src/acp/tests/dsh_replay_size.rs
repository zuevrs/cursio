//! The replay of a dsh session is held to the size that every other reader of a dsh log is held to (`vendors::dsh::MOST_LOG`, b3027). `load_file` read the whole file into memory and asked how long
//! its text was after, so a log of hundreds of megabytes was held entire to be let go of. A log of exactly that size is replayed, and one of a byte more is let go of unread, in well under a second.

use crate::acp::dsh_history::{MAX_REPLAY_MESSAGES, load_file, load_from};
use crate::testkit::scratch::Scratch;
use crate::vendors::dsh::MOST_LOG;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SESSION: &str = "5b0e4c2a-9d11-4f3e-a7c8-2e6f1d9b3a40";
const CWD: &str = "/work/project";

/// A dsh log of a header and one message as plain text (a reader decodes a log that is not compressed as it decodes one that is), laid out as dsh lays its sessions
/// (`sessions/<project>/<session>/session.v3.jsonl.zstd`), and made `size` bytes long by a hole after the lines: no byte of the hole is written, so a log over the size costs the test nothing.
/// The sessions folder and the file.
fn log_of_size(dir: &Path, size: u64) -> (PathBuf, PathBuf) {
    let header = format!(r#"{{"type":"session","version":3,"id":"{SESSION}","createdAt":1790110894082,"cwd":"{CWD}","isSeeded":false,"delegationDepth":0}}"#);
    let said = r#"{"type":"user/message","seq":1,"time":1790110894100,"data":{"id":"u1","source":{"kind":"user"},"content":[{"type":"text","text":"Hello from dsh"}]}}"#;
    let sessions_dir = dir.join("sessions");
    let file = sessions_dir.join(crate::asked::dsh_project_key(CWD)).join(crate::asked::dsh_segment(SESSION)).join("session.v3.jsonl.zstd");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let text = format!("{header}\n{said}\n");
    assert!((text.len() as u64) < size, "the lines are the head of the log: {} of {size}", text.len());
    std::fs::write(&file, &text).unwrap();
    std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(size).unwrap();
    (sessions_dir, file)
}

#[test]
fn a_log_of_the_size_that_every_reader_takes_is_replayed_and_one_of_a_byte_more_is_let_go_of_unread() {
    let scratch = Scratch::new("dsh-replay-size");
    let dir = scratch.create().to_path_buf();
    // Exactly the size: the message is in the replay, whichever way the replay is asked for.
    let (at, at_file) = log_of_size(&dir.join("at"), MOST_LOG);
    let history = load_from(&at, SESSION, Path::new(CWD)).expect("a log of the size is replayed");
    assert!(!history.updates.is_empty(), "its message is in the replay");
    assert!(load_file(&at_file, MAX_REPLAY_MESSAGES).is_some_and(|history| !history.updates.is_empty()));
    // One byte more: the session opens with none, and the file is not held in memory to find that out.
    let (over, over_file) = log_of_size(&dir.join("over"), MOST_LOG + 1);
    let started = Instant::now();
    let by_folder = load_from(&over, SESSION, Path::new(CWD));
    let by_file = load_file(&over_file, MAX_REPLAY_MESSAGES);
    let took = started.elapsed();
    assert_eq!(by_folder, None, "a log over the size has no replay");
    assert_eq!(by_file, None, "a log over the size has no replay, asked for by its file");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(1)), "the replay took {took:?}");
}
