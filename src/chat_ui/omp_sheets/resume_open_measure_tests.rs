//! How long the sheet of omp's sessions takes to have a title that can be picked, on histories that are made up for it: a measurement made on purpose and alone
//! (`testkit::measure`), in no ordinary run of the tests. Nothing of the person's is read: omp's home is a folder of this run's, and the sessions in it are files of
//! made-up words. Run it with `CURSIO_MEASURE_RESUME_OPEN=1 cargo test ... the_sheet_of_omp_sessions_has_a_title_to_pick -- --nocapture`.
//!
//! Cold means that none of what Cursio keeps between lists (`head_index`) is there: a test builds no such index, so every list reads the heads of its files. The system's own
//! cache of files is not emptied (that takes the owner of the machine), so the numbers are of files that the system has in memory already: what is left is the work that the list
//! itself makes, which is what a change to the list can change.

use super::picker;
use super::resume::{self, Scope};
use crate::sessions::{self, Past};
use crate::testkit::measure;
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// The variable that asks for the measurement.
const ASKED: &str = "CURSIO_MEASURE_RESUME_OPEN";

/// A history to make: how many sessions the project in front has, how many the other projects have between them, and its name in the report.
struct Shape {
    name: &'static str,
    mine: usize,
    others: usize,
}

const SHAPES: [Shape; 3] = [Shape { name: "quiet", mine: 60, others: 0 }, Shape { name: "busy", mine: 300, others: 200 }, Shape { name: "long", mine: 800, others: 400 }];

/// How many times each list is made: the figures that are said are the median, with the least and the most beside it.
const RUNS: usize = 5;

/// The folder the Thread works in. A session of another folder is in `--other-N--`.
const PROJECT: &str = "/w";

/// How long a session's file is, by its place in the history: a quarter are short, half are of a few dozen kilobytes and a quarter are longer than the part of a file that a
/// list reads (`sessions::HEAD`), which is what a session that was worked in for an afternoon looks like.
fn length_of(at: usize) -> usize {
    match at % 4 {
        0 => 6 * 1024,
        1 | 2 => 64 * 1024,
        _ => 420 * 1024,
    }
}

/// The text of one session: the title omp writes, the session's own record, what was asked, and turns of the agent's up to `length` bytes.
fn text_of(id: &str, title: &str, cwd: &str, length: usize) -> String {
    let mut text = format!(
        "{}\n{}\n{}\n",
        format_args!(r#"{{"type":"title","title":"{title}"}}"#),
        format_args!(r#"{{"type":"session","id":"{id}","cwd":"{cwd}"}}"#),
        format_args!(r#"{{"type":"message","message":{{"role":"user","content":"{title}, please"}}}}"#)
    );
    let turn = format!(r#"{{"type":"message","message":{{"role":"assistant","content":[{{"type":"text","text":"{}"}}]}}}}"#, "x".repeat(2000));
    while text.len() < length {
        text.push_str(&turn);
        text.push('\n');
    }
    text
}

/// Makes `shape` in `home`: the sessions of the project (newest first by their number) and then the others', each as old as a few minutes more than the one before. Gives how many
/// bytes the files hold.
fn make_history(home: &Path, shape: &Shape, now: SystemTime) -> u64 {
    let mut bytes = 0;
    let mut write = |folder: &str, cwd: &str, number: usize| {
        let dir = home.join("sessions").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let id = format!("s{number:05}");
        let text = text_of(&id, &format!("Session {number} of {cwd}"), cwd, length_of(number));
        let path = dir.join(format!("2026-10-27T09-00-00-000Z_{id}.jsonl"));
        std::fs::write(&path, &text).unwrap();
        let age = Duration::from_secs(60 * (7 * number as u64 + 5));
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - age).unwrap();
        bytes += text.len() as u64;
    };
    let total = shape.mine + shape.others;
    for number in 0..total {
        // The sessions of the project and the others' are mixed in time, as the days of a person's work are: every third is another project's while there are any.
        let other = shape.others > 0 && number % 3 == 2 && number / 3 < shape.others;
        if other {
            write(&format!("--other-{}--", number % 7), &format!("/other-{}", number % 7), number);
        } else {
            write("--w--", PROJECT, number);
        }
    }
    bytes
}

/// What the sheet does before a title can be picked, each part timed.
struct Opened {
    list: Duration,
    facts: Duration,
    rows: Duration,
    listed: usize,
}

/// The way the sheet opened before the newest rows were read first: the whole list is read (`resume::list`, `facts_of`), and then the rows are made (`resume::props`, `picker::shown`).
fn open_whole(home: &Path, scope: Scope, now: SystemTime) -> Opened {
    let folder = PathBuf::from(PROJECT);
    let begun = Instant::now();
    let found: Vec<Past> = resume::list(&folder, Some(home), scope, now).expect("the list is read");
    let listed = begun.elapsed();
    let begun = Instant::now();
    let facts = resume::facts_of(&found, Some(folder.as_path()));
    let told = begun.elapsed();
    let begun = Instant::now();
    let props = resume::props(&found, &facts, scope, None, now, None, "w");
    let shown = picker::shown(&props, "");
    assert!(shown.count > 0, "a title to pick");
    Opened { list: listed, facts: told, rows: begun.elapsed(), listed: props.items.len() }
}

/// What the sheet does now (`host::read_sessions`): the newest rows are read and listed first, as in `open_whole`, and then the whole list is read and what it has more is added to the end of the
/// rows (`resume::rest_of`, and the rows made again). Gives the first part's figures, how long the rest took after it, and how many rows the list has in the end.
struct Staged {
    first: Opened,
    rest: Duration,
    whole: usize,
}

fn open_staged(home: &Path, scope: Scope, now: SystemTime) -> Staged {
    let folder = PathBuf::from(PROJECT);
    let begun = Instant::now();
    let found: Vec<Past> = resume::list_first(&folder, Some(home), scope, now).expect("the newest rows are read");
    let listed = begun.elapsed();
    let begun = Instant::now();
    let facts = resume::facts_of(&found, Some(folder.as_path()));
    let told = begun.elapsed();
    let begun = Instant::now();
    let props = resume::props(&found, &facts, scope, None, now, None, "w");
    let shown = picker::shown(&props, "");
    assert!(shown.count > 0, "a title to pick");
    let first = Opened { list: listed, facts: told, rows: begun.elapsed(), listed: props.items.len() };
    let begun = Instant::now();
    let whole: Vec<Past> = resume::list(&folder, Some(home), scope, now).expect("the whole list is read");
    let (more_facts, more) = resume::rest_of(&found, whole, Some(folder.as_path()));
    let (mut all, mut all_facts) = (found, facts);
    all.extend(more);
    all_facts.extend(more_facts);
    let props = resume::props(&all, &all_facts, scope, None, now, None, "w");
    let _ = picker::shown(&props, "");
    Staged { first, rest: begun.elapsed(), whole: props.items.len() }
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// The median of `times` in milliseconds, and the least and the most.
fn spread(times: &mut [Duration]) -> String {
    times.sort();
    format!("{:7.1} ms (least {:6.1}, most {:6.1})", millis(times[times.len() / 2]), millis(times[0]), millis(times[times.len() - 1]))
}

#[test]
fn the_sheet_of_omp_sessions_has_a_title_to_pick_after_this_long_on_a_made_up_history() {
    if !measure::alone(ASKED, Duration::from_secs(900)) {
        return;
    }
    eprintln!("RESUME_OPEN the work before a title can be picked, cold (no kept heads), median of {RUNS} runs; the crate at opt-level 0, its dependencies as the release has them");
    for shape in &SHAPES {
        let place = Scratch::new("resume-open");
        let home = place.create().join("omp");
        let now = sessions::wall_now();
        let began = Instant::now();
        let bytes = make_history(&home, shape, now);
        eprintln!("RESUME_OPEN history {}: {} of the project and {} of others, {:.0} MiB, made in {:.1} s", shape.name, shape.mine, shape.others, bytes as f64 / 1048576.0, began.elapsed().as_secs_f64());
        for scope in [Scope::Folder, Scope::All] {
            let (mut lists, mut facts, mut rows, mut firsts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let (mut first_lists, mut first_facts, mut first_rows, mut first_firsts, mut rests, mut dones) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let (mut listed, mut first_listed, mut whole) = (0, 0, 0);
            for _ in 0..RUNS {
                let opened = open_whole(&home, scope, now);
                listed = opened.listed;
                firsts.push(opened.list + opened.facts + opened.rows);
                lists.push(opened.list);
                facts.push(opened.facts);
                rows.push(opened.rows);
                let staged = open_staged(&home, scope, now);
                first_listed = staged.first.listed;
                whole = staged.whole;
                first_firsts.push(staged.first.list + staged.first.facts + staged.first.rows);
                first_lists.push(staged.first.list);
                first_facts.push(staged.first.facts);
                first_rows.push(staged.first.rows);
                rests.push(staged.rest);
                dones.push(staged.first.list + staged.first.facts + staged.first.rows + staged.rest);
            }
            eprintln!(
                "RESUME_OPEN {:5} {:6} before: the whole list first, rows {:3} | list {} | facts {} | rows {} | FIRST TITLE PICKABLE {}",
                shape.name,
                scope.word(),
                listed,
                spread(&mut lists),
                spread(&mut facts),
                spread(&mut rows),
                spread(&mut firsts)
            );
            eprintln!(
                "RESUME_OPEN {:5} {:6} after:  the newest first,   rows {:3} | list {} | facts {} | rows {} | FIRST TITLE PICKABLE {} | the rest {} | WHOLE LIST of {} rows {}",
                shape.name,
                scope.word(),
                first_listed,
                spread(&mut first_lists),
                spread(&mut first_facts),
                spread(&mut first_rows),
                spread(&mut first_firsts),
                spread(&mut rests),
                whole,
                spread(&mut dones)
            );
        }
    }
}
