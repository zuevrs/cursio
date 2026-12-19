//! What the window's own thread does for one key typed in the one search when everything is large: twelve thousand sessions in the list, thirty thousand files, five thousand lines of history and
//! twelve thousand Threads in the index of the words. The rows are made again from what is typed (`refilter`), on the thread that draws, so the work below is what each key holds the window up
//! for, by part: the sessions, the files, the history, the words, and the four together. It is a measurement that is made on purpose and alone (`testkit::measure`), on the CPU clock of the
//! thread: the numbers are those of a build of the tests at opt-level 0 on the machine that runs it, which say which part is large and how much more than the others, and are no latency of a
//! release build.

use super::*;
use crate::session_index::{Index, Record, Said, Who};
use crate::sessions::Product;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

const THREADS: usize = 12_000;
const FILES: usize = 30_000;
const LINES: usize = 5_000;
const NOW: u64 = 1_800_000_000;
/// How many times a query is made again after its first, which is the one that finds nothing warm.
const WARM_RUNS: usize = 5;

fn said(who: Who, text: String) -> Said {
    Said { who, at: None, text: text.into() }
}

fn product_of(n: usize) -> Product {
    if n % 2 == 0 { Product::Claude } else { Product::Codex }
}

/// Thread `n`: the person asks about the cache, the agent says that it is stale, the person thanks it.
fn record(n: usize) -> Arc<Record> {
    Arc::new(Record {
        product: product_of(n),
        id: format!("t{n:05}"),
        cwd: format!("/work/p{:02}", n % 50),
        title: format!("Thread {n}"),
        at: NOW - n as u64 * 600,
        file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
        len: 1,
        stamp: 1,
        messages: vec![
            said(Who::You, format!("please check the cache number {n}")),
            said(Who::Agent, format!("the cache of number {n} is stale")),
            said(Who::You, "thanks, the cache looks fine".to_string()),
        ],
    })
}

fn sessions() -> Vec<Entry> {
    (0..THREADS)
        .map(|n| {
            let past = crate::sessions::Past {
                product: product_of(n),
                id: format!("t{n:05}"),
                title: format!("Thread {n}"),
                cwd: PathBuf::from(format!("/work/p{:02}", n % 50)),
                at: UNIX_EPOCH,
                file: None,
                archived: false,
                named: false,
            };
            Entry::session(&past, &past.title, "api", "3d ago")
        })
        .collect()
}

fn paths() -> Arc<Vec<String>> {
    Arc::new((0..FILES).map(|n| format!("src/module{}/part{}/file_{n}_cache.rs", n % 40, n % 7)).collect())
}

fn lines() -> Arc<Vec<String>> {
    Arc::new((0..LINES).map(|n| format!("cargo test --locked --release --features offscreen cache_{n}")).collect())
}

/// What `work` costs the thread that runs it, and what it made.
fn spent<R>(work: impl FnOnce() -> R) -> (R, Duration) {
    let began = thread_cpu_time();
    let made = work();
    (made, thread_cpu_time().saturating_sub(began))
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

#[test]
fn the_work_that_one_key_holds_the_window_thread_for_in_the_one_search_is_measured_by_part_on_a_large_index() {
    if !crate::testkit::measure::alone("CURSIO_MEASURE_SEARCH_KEYS", Duration::from_secs(900)) {
        return;
    }
    let (index, built) = spent(|| Arc::new(Index::build((0..THREADS).map(record).collect())));
    let (entries, listed) = spent(sessions);
    println!(
        "SEARCH-KEYS | made once | index of {THREADS} Threads {:.0} ms | {THREADS} session rows {:.0} ms | CPU of one thread, opt-level 0",
        millis(built),
        millis(listed)
    );

    let (files, history) = (paths(), lines());
    let parts: [(&str, &[Entry], Sources); 5] = [
        ("sessions", &entries, Sources::default()),
        ("files", &[], Sources { files: files.clone(), ..Sources::default() }),
        ("history", &[], Sources { history: history.clone(), ..Sources::default() }),
        ("words", &[], Sources { words: Some(index.clone()), ..Sources::default() }),
        ("all four", &entries, Sources { files, history, words: Some(index), ..Sources::default() }),
    ];
    // Nothing typed (the list as the search opens), a first letter (the words are not looked for, nearly everything matches), words that the files and the Threads say, and words that nothing says.
    let queries = [(Narrow::All, ""), (Narrow::All, "c"), (Narrow::All, "cache"), (Narrow::All, "cache number 1"), (Narrow::All, "zebrafish"), (Narrow::Words, "cache")];
    for (part, entries, sources) in parts {
        let one = One { sources, recent: Vec::new() };
        for (narrow, query) in queries {
            let (rows, first) = spent(|| search(entries, &one, narrow, query).len());
            let mut warm: Vec<Duration> = (0..WARM_RUNS).map(|_| spent(|| search(entries, &one, narrow, query)).1).collect();
            warm.sort();
            println!(
                "SEARCH-KEYS | {part} | {narrow:?} {query:?} | first {:.1} ms | warm {:.1} ms (the middle of {WARM_RUNS}; the most {:.1} ms) | {rows} rows",
                millis(first),
                millis(warm[WARM_RUNS / 2]),
                millis(warm[WARM_RUNS - 1])
            );
        }
    }
}
