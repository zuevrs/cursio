//! The rows of the sessions that an agent keeps in a file of its own: what the preview reads from the end of one, what the index reads from all
//! of one, and what the index of many costs to build and to ask. The size that a person meets is ONE Claude Code file of 273 MB (12,516 lines of
//! about 22 KB: the tool results) and 300 or more sessions in the list.

use super::input;
use crate::session_index::{Index, Record, Said, Who, Words};
use crate::sessions::Product;
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{Grown, fixed, once};
use crate::testkit::scratch::Scratch;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A Claude Code file of `mib` MiB in a folder of its own: the folder goes when the value that holds it is dropped.
fn session_file(mib: usize, seed: u64) -> (Scratch, PathBuf) {
    let dir = Scratch::new("scale-session");
    let file = dir.create().join("session.jsonl");
    std::fs::write(&file, input::claude_session(&mut Rng::new(seed), mib << 20).0).unwrap();
    (dir, file)
}

/// The preview of a session that comes back: its last eight exchanges, read from the END of the file (the last 8 MiB of it at most). The size
/// of the file must not matter, so the exponent is the one of a flat line. Real: 273 MiB.
fn tail_work(mib: usize) -> impl FnOnce() -> (Vec<crate::chat::PreviewRow>, Scratch) {
    let (dir, file) = session_file(mib, 21);
    move || (crate::sessions::tail::last_exchanges(Product::Claude, &file, crate::sessions::tail::EXCHANGES), dir)
}

pub(super) fn tail_preview() -> Grown {
    fixed("sessions/tail_preview", 10).reads_files().grow(tail_work)
}

/// What the index reads from a whole file, line by line: every line that is not a big tool result is parsed (the file is read to 512 MiB, the
/// words are kept to 4 MiB). Real: 273 MiB.
fn read_work(mib: usize) -> impl FnOnce() -> (Option<Vec<Said>>, Scratch) {
    let (dir, file) = session_file(mib, 22);
    move || (crate::session_index::read_messages(Product::Claude, &file), dir)
}

pub(super) fn read_messages() -> Grown {
    fixed("sessions/read_messages", 4).reads_files().grow(read_work)
}

/// The records of `threads` sessions of a person's: each with forty messages of a few sentences.
fn records(threads: usize, seed: u64) -> Vec<Arc<Record>> {
    let mut rng = Rng::new(seed);
    (0..threads)
        .map(|at| {
            let messages = (0..40)
                .map(|number| Said {
                    who: if number % 2 == 0 { Who::You } else { Who::Agent },
                    at: None,
                    text: format!("{} {}", input::sentence(&mut rng, number), input::sentence(&mut rng, number + 1)).into_boxed_str(),
                })
                .collect();
            Arc::new(Record {
                product: Product::Claude,
                id: format!("session-{at}"),
                cwd: format!("/work/project-{}", at % 12),
                title: input::sentence(&mut rng, at),
                at: 1_700_000_000 + at as u64 * 60,
                file: PathBuf::from(format!("/nonexistent/session-{at}.jsonl")),
                len: 1 << 20,
                stamp: at as u64,
                messages,
            })
        })
        .collect()
}

/// What an input is made of: how many sessions, and the seed of their words.
type Made = (usize, u64);

std::thread_local! {
    /// What a size of a row was made of, kept for its other runs: a row is run three times at each of its sizes, the records and the index are the SAME
    /// each time, and making them (15,360 sessions of forty messages at the largest size of `index_search`) was most of the time of the whole audit.
    /// They are made before the clock starts, so the clock and the memory that a run is held to are what they were.
    static RECORDS: RefCell<HashMap<Made, Vec<Arc<Record>>>> = RefCell::new(HashMap::new());
    static INDEXES: RefCell<HashMap<Made, Arc<Index>>> = RefCell::new(HashMap::new());
}

/// The records of `threads` sessions, made the first time they are asked for and handed on after that.
fn records_kept(threads: usize, seed: u64) -> Vec<Arc<Record>> {
    RECORDS.with(|kept| kept.borrow_mut().entry((threads, seed)).or_insert_with(|| records(threads, seed)).clone())
}

/// The index of the records of `threads` sessions, built the first time it is asked for and handed on after that.
fn index_kept(threads: usize, seed: u64) -> Arc<Index> {
    INDEXES.with(|kept| kept.borrow_mut().entry((threads, seed)).or_insert_with(|| Arc::new(Index::build(records(threads, seed)))).clone())
}

/// The index is built from the records of every session: its words are put in order once. Real: 300 sessions.
fn build_work(threads: usize) -> impl FnOnce() -> Index {
    let records = records_kept(threads, 23);
    move || Index::build(records)
}

pub(super) fn index_build() -> Grown {
    fixed("sessions/index_build", 96).grow(build_work)
}

/// A search over the index of the sessions: the words that are asked for are found in about one message in a few. Real: 300 sessions.
fn search_work(threads: usize) -> impl FnOnce() -> (crate::session_index::Found, Arc<Index>) {
    let index = index_kept(threads, 24);
    let words = Words::parse("agent thread").expect("two words that are worth a search");
    move || (index.search(&words, 20), index)
}

pub(super) fn index_search() -> Grown {
    fixed("sessions/index_search", 960).grow(search_work)
}

#[test]
#[ignore = "the sizes of a real home; run it alone on a quiet machine with CURSIO_FULL_OPT=1 (the study `night_scaling_not_quadratic` says how)"]
fn the_session_rows_at_the_sizes_of_a_person() {
    once("sessions/tail_preview", 273, tail_work);
    once("sessions/read_messages", 273, read_work);
    once("sessions/index_build", 300, build_work);
    once("sessions/index_search", 300, search_work);
}
