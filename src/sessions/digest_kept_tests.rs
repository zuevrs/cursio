//! What one run of the program read of a session's file is kept for the next (`head_index`): after a start the files of a month are not read again, one that changed is, and one that may still be
//! written to is never kept. A file is looked at by its own path, so each test has files of its own: what the others hold in memory is not touched.

use super::*;
use std::io::Write as _;
use std::sync::Arc;

/// One answer of omp that used `input` tokens, long enough that a few of them are more than the head of a file that is looked at to tell whether it is the same (`HEAD_CHECK`).
fn answer(input: u64) -> String {
    let pad = "x".repeat(1500);
    format!(r#"{{"type":"message","message":{{"role":"assistant","model":"m1","usage":{{"input":{input},"output":10,"cacheRead":0,"cacheWrite":0}},"content":[{{"type":"text","text":"Done with {input}. {pad}"}}]}}}}"#)
}

fn past_of(path: &Path) -> Past {
    Past {
        product: Product::Omp,
        id: "kept".to_string(),
        title: "session".to_string(),
        cwd: PathBuf::from("/w/app"),
        at: SystemTime::now(),
        file: Some(path.to_path_buf()),
        archived: false,
        named: false,
    }
}

/// The file's time of last write, a day ago: long enough for what was read of it to be kept.
fn age(path: &Path) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(86_400)).unwrap();
}

fn write_aged(path: &Path, answers: &[u64]) {
    let text: String = answers.iter().map(|input| answer(*input) + "\n").collect();
    std::fs::write(path, text).unwrap();
    age(path);
}

fn opens() -> usize {
    DIGEST_OPENS.with(std::cell::Cell::get)
}

fn reset() {
    DIGEST_OPENS.with(|opens| opens.set(0));
    DIGEST_BYTES.with(|bytes| bytes.set(0));
}

/// A new run of the program that has the answers that the last one wrote down in `kept`: nothing of this file is in memory.
fn next_run(path: &Path, kept: &Path) -> Arc<head_index::Index> {
    digests().lock().unwrap().remove(path);
    Arc::new(head_index::Index::new(kept.to_path_buf()))
}

#[test]
fn a_file_that_one_run_read_is_not_opened_by_the_next_and_says_the_same() {
    let dir = crate::testkit::scratch::fresh("digest-kept-restart");
    let (path, kept) = (dir.join("a.jsonl"), dir.join("kept.json"));
    write_aged(&path, &[100, 200, 300]);
    let past = past_of(&path);

    let first_run = Arc::new(head_index::Index::new(kept.clone()));
    reset();
    let first = head_index::with_index(&first_run, || digest(&past)).expect("a digest");
    assert_eq!(opens(), 1, "the first run read the file");
    assert_eq!(first.usage, Some(Usage { fresh: 600, out: 30, cached: 0, ..Default::default() }));
    first_run.flush();
    assert!(kept.is_file(), "what it read is written down");

    let second_run = next_run(&path, &kept);
    reset();
    let again = head_index::with_index(&second_run, || digest(&past)).expect("a digest");
    assert_eq!(opens(), 0, "the next run did not open the file");
    assert_eq!(again, first, "and has what the first run read");
    let held = digests().lock().unwrap().get(&path).map(|entry| entry.digest.clone());
    assert_eq!(held, Some(first), "what was kept is in memory after the first look, so a second look is a stat");
}

#[test]
fn a_file_that_changed_since_is_read_from_its_first_byte_and_then_by_its_tail() {
    let dir = crate::testkit::scratch::fresh("digest-kept-changed");
    let (path, kept) = (dir.join("a.jsonl"), dir.join("kept.json"));
    write_aged(&path, &[100, 200]);
    let past = past_of(&path);
    let first_run = Arc::new(head_index::Index::new(kept.clone()));
    head_index::with_index(&first_run, || digest(&past)).expect("a digest");
    first_run.flush();

    // A turn was added while the program was not running.
    let second_run = next_run(&path, &kept);
    let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{}", answer(400)).unwrap();
    drop(file);
    age(&path);
    reset();
    let grown = head_index::with_index(&second_run, || digest(&past)).expect("a digest");
    assert_eq!(opens(), 1, "a file that grew is read");
    assert_eq!(grown.usage, Some(Usage { fresh: 700, out: 30, cached: 0, ..Default::default() }), "all of it, and no turn twice");
    assert_eq!(Some(grown.clone()), digest_file(Product::Omp, &path), "as a read from the first byte says it");

    // And the turn that comes after is read by itself, as it is for a file that this run has read.
    let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{}", answer(800)).unwrap();
    drop(file);
    age(&path);
    reset();
    let later = head_index::with_index(&second_run, || digest(&past)).expect("a digest");
    assert_eq!(later.usage, Some(Usage { fresh: 1500, out: 40, cached: 0, ..Default::default() }));
    assert!(DIGEST_BYTES.with(std::cell::Cell::get) < std::fs::metadata(&path).unwrap().len(), "not the whole file again");
}

#[test]
fn a_file_that_may_still_be_written_to_is_read_each_time_and_nothing_of_it_is_kept() {
    let dir = crate::testkit::scratch::fresh("digest-kept-racy");
    let (path, kept) = (dir.join("a.jsonl"), dir.join("kept.json"));
    std::fs::write(&path, answer(100) + "\n").unwrap();
    // Its time of last write is not yet past, as a file's is that was written a moment ago, whatever the load of the machine that runs the test.
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(3_600)).unwrap();
    drop(file);
    let past = past_of(&path);
    let run = Arc::new(head_index::Index::new(kept.clone()));
    reset();
    head_index::with_index(&run, || digest(&past)).expect("a digest");
    run.flush();
    assert!(!kept.exists(), "a file that was written to a moment ago is not written down");
    digests().lock().unwrap().remove(&path);
    head_index::with_index(&run, || digest(&past)).expect("a digest");
    assert_eq!(opens(), 2, "and the next look reads it");
}

#[test]
fn what_one_build_kept_of_a_file_is_not_believed_by_a_build_that_adds_up_otherwise() {
    let dir = crate::testkit::scratch::fresh("digest-kept-version");
    let (path, kept) = (dir.join("a.jsonl"), dir.join("kept.json"));
    write_aged(&path, &[100]);
    let past = past_of(&path);
    let run = Arc::new(head_index::Index::new(kept.clone()));
    head_index::with_index(&run, || digest(&past)).expect("a digest");
    // What a build with another way of adding up wrote under its own name: the name is not this build's, so the file is read.
    let stored = std::fs::read_to_string(&kept).unwrap_or_default();
    assert!(stored.is_empty(), "nothing is written before the flush");
    run.flush();
    let stored = std::fs::read_to_string(&kept).unwrap();
    assert!(stored.contains(&kept_kind(Product::Omp)), "what is kept is under the name of this way of adding up: {stored}");
    std::fs::write(&kept, stored.replace(&kept_kind(Product::Omp), "digest0 omp")).unwrap();
    let other = next_run(&path, &kept);
    reset();
    head_index::with_index(&other, || digest(&past)).expect("a digest");
    assert_eq!(opens(), 1, "an answer of another build is no answer");
}
