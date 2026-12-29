//! What a refresh does with a Thread that does not fit in what is left of the size that the index may have. The Threads are taken newest first, and the taking used to STOP at the first Thread that
//! would go past the size, so one big Thread among small ones cost every older Thread that would have fitted. It is left out now and counted, and the next ones are looked at: only a size that is
//! already reached ends the taking, as it did. What was left out is said once when the refresh is done, in the log that the window has (a line for each Thread would be a line at each refresh).

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::time::Duration;

/// A Thread of one message that has `letters` letters after its first words, in a file of its own in `dir`, last written `at` seconds after the start of time.
fn source(dir: &Path, id: &str, at: u64, letters: usize) -> Source {
    let file = dir.join(format!("{id}.jsonl"));
    let line = json!({"type": "user", "message": {"content": format!("{id} lockfile {}", "w".repeat(letters))}});
    std::fs::write(&file, format!("{line}\n")).unwrap();
    Source { product: Product::Claude, id: id.to_string(), cwd: "/w".into(), title: format!("Thread {id}"), at: UNIX_EPOCH + Duration::from_secs(at), file }
}

/// What the Thread costs against the size, as a refresh counts it.
fn cost_of(source: &Source) -> u64 {
    let messages = read_messages(source.product, &source.file).expect("a file that can be read");
    Record { product: source.product, id: source.id.clone(), cwd: source.cwd.clone(), title: source.title.clone(), at: 0, file: source.file.clone(), len: 0, stamp: 0, messages }.cost()
}

/// The ids that the index holds, newest first (every Thread here says `lockfile`).
fn held(index: &Index) -> Vec<String> {
    index.search(&Words::parse("lockfile").expect("a word"), 8).hits.into_iter().map(|hit| hit.id).collect()
}

/// The lines that the log of the window was given by this thread. The window has its log, and a test that wants to see what a refresh says takes it for the whole process.
#[cfg(feature = "gui")]
mod said {
    use std::sync::{Mutex, Once, PoisonError};
    use std::thread::ThreadId;

    static LINES: Mutex<Vec<(ThreadId, String)>> = Mutex::new(Vec::new());

    struct Keep;

    impl log::Log for Keep {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }

        fn log(&self, record: &log::Record) {
            LINES.lock().unwrap_or_else(PoisonError::into_inner).push((std::thread::current().id(), record.args().to_string()));
        }

        fn flush(&self) {}
    }

    /// Takes the log, once, for every test that asks.
    pub fn install() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            log::set_logger(&Keep).expect("no other log in the tests");
            log::set_max_level(log::LevelFilter::Info);
        });
    }

    /// What this thread said so far.
    pub fn by_this_thread() -> Vec<String> {
        let me = std::thread::current().id();
        LINES.lock().unwrap_or_else(PoisonError::into_inner).iter().filter(|(who, _)| *who == me).map(|(_, line)| line.clone()).collect()
    }
}

#[test]
fn a_thread_too_big_for_what_is_left_is_left_out_and_the_older_one_that_fits_is_kept_and_the_count_is_said_once() {
    #[cfg(feature = "gui")]
    said::install();
    let scratch = Scratch::new("index-too-big");
    scratch.create();
    // Newest first: a small one, then one that is far bigger than the size, then a small one, a second big one and a last small one.
    let sources = [
        source(&scratch, "first", 5_000, 20),
        source(&scratch, "big-one", 4_000, 9_000),
        source(&scratch, "third", 3_000, 20),
        source(&scratch, "big-two", 2_000, 9_000),
        source(&scratch, "fifth", 1_000, 20),
    ];
    let limit = cost_of(&sources[0]) + cost_of(&sources[2]) + cost_of(&sources[4]) + 100;
    assert!(cost_of(&sources[1]) > limit && cost_of(&sources[3]) > limit, "the two big ones do not fit in the size at all");
    let Refreshed::New(index) = refresh(&scratch.join("home").join(FILE), &sources, limit, None) else { panic!("a first read builds the index") };
    assert_eq!(held(&index), ["first", "third", "fifth"], "the three small ones are kept, the big ones are left out, and the taking went on past them");
    #[cfg(feature = "gui")]
    {
        let lines = said::by_this_thread();
        assert_eq!(lines.len(), 1, "what was left out is said once and not for each: {lines:?}");
        assert!(lines[0].contains("2 skipped"), "{lines:?}");
    }
}

#[test]
fn a_size_that_the_first_thread_reaches_ends_the_taking_there_and_nothing_is_said_of_the_rest() {
    #[cfg(feature = "gui")]
    said::install();
    let scratch = Scratch::new("index-reached");
    scratch.create();
    let sources = [source(&scratch, "first", 3_000, 20), source(&scratch, "second", 2_000, 20), source(&scratch, "third", 1_000, 9_000)];
    // The size is what the first Thread takes: it is reached by the first, and the second and third are not read for it.
    let limit = cost_of(&sources[0]);
    let Refreshed::New(index) = refresh(&scratch.join("home").join(FILE), &sources, limit, None) else { panic!("a first read builds the index") };
    assert_eq!(held(&index), ["first"]);
    #[cfg(feature = "gui")]
    assert_eq!(said::by_this_thread(), Vec::<String>::new(), "a size that is reached is the end of the taking, and what comes after it is not counted as left out");
}
