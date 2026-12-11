//! What one key costs in a Thread of many rows while an answer is being written into it. A time is not a fact that a test can hold (the machine, its load and the build decide it), so none is
//! asserted: the walk goes over Threads of a few hundred and of two thousand rows, types a letter for each piece of an answer that arrives, and asserts what is true on every machine (each
//! letter is in the field when the walk ends, and the summary of the rows that the frame reads is no older than the rows once the window has taken a piece in). What it costs is printed:
//! `cargo test --release --features offscreen typing_big_thread -- --nocapture`, on a quiet machine and with the build that the frames are measured with, says how long a letter takes from the key
//! to the frame that shows it while a piece of the answer arrives with each letter, so that the sizes are set side by side and any growth with the rows is seen. Three shapes of Thread are
//! walked: one of questions and answers that were never closed with the end of a turn (`Words`, the way the walk always was), the same with a command run between two pieces (`Command`), and a
//! Thread as a long day leaves it (`Day`: each turn is a question, two commands, an answer and the line that ends the turn, and the answer that arrives is the next turn's; `DayCommand` with a command
//! between two pieces of it, as a turn that works is). The walk that is
//! meant to be run by hand, with the sizes that a day's work comes to (`CURSIO_TYPING_ROWS=200,2000,20000`, and `CURSIO_TYPING_KEYS` for the letters; the test is ignored, it takes minutes at the
//! opt-level of the tests), prints for each walk the time of the thread that did the work too (CPU time, which a loaded machine does not stretch). The same numbers from a window of the real app are
//! what `bench start` of the scripts of the composer's folder gives.

use super::menus_and_slash::drawn_again;
use super::*;
use crate::chat::{Detail, Event, How};
use crate::testkit::mutate::thread_cpu_time;
use std::time::Instant;

/// The sizes of the Threads that the walk goes over, in rows.
const SIZES: [usize; 2] = [200, 2_000];

/// How many letters are typed, one with each piece of the answer.
const KEYS: usize = 24;

/// What the Thread that is typed into looks like.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// Questions and answers, a turn after a turn, none of them closed by the end of its turn.
    Words,
    /// The same, with a command that ran between two pieces of the answer that arrives.
    Command,
    /// A day's work: question, two commands, answer and the end of the turn, and the answer that arrives is the next turn's.
    Day,
    /// The same, with a command that ran between two pieces of the answer that arrives: the turn that goes on is not words alone.
    DayCommand,
}

impl Shape {
    fn label(self) -> &'static str {
        match self {
            Shape::Words => "",
            Shape::Command => " and a command with each piece",
            Shape::Day => " as a day leaves it",
            Shape::DayCommand => " as a day leaves it and a command with each piece",
        }
    }

    /// Whether the turns told before were closed with the end of the turn.
    fn is_a_day(self) -> bool {
        matches!(self, Shape::Day | Shape::DayCommand)
    }

    /// Whether a command runs between two pieces of the answer that arrives.
    fn runs_commands(self) -> bool {
        matches!(self, Shape::Command | Shape::DayCommand)
    }
}

/// A Thread of `rows` rows told from its beginning.
fn told(rows: usize, shape: Shape) -> Vec<Event> {
    let mut events = Vec::with_capacity(rows * 2);
    if shape.is_a_day() {
        for turn in 0..rows / 5 {
            events.push(Event::User { text: format!("Question {turn}: what does the module number {turn} do?"), queued: false, files: Vec::new() });
            for call in 0..2 {
                let (id, title) = (format!("day-{turn}-{call}"), format!("Run step {turn}.{call}"));
                events.push(Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "execute".into(), parent: None, agent: None, args: None });
                events.push(Event::ToolEnded { id, title, ok: true, details: vec![Detail::Output(format!("step {turn}.{call} done"))], stopped: false });
            }
            events.push(Event::Said { text: format!("The module {turn} does a few things.\n\n- the first\n- the second, with `code {turn}` in it\n\nThen it stops."), fresh: true });
            events.push(Event::Done { how: How::Fine, words: String::new(), secs: 3 });
        }
        return events;
    }
    for turn in 0..rows / 2 {
        events.push(Event::User { text: format!("Question {turn}: what does the module number {turn} do?"), queued: false, files: Vec::new() });
        events.push(Event::Said { text: format!("The module {turn} does a few things.\n\n- the first\n- the second, with `code {turn}` in it\n\nThen it stops."), fresh: true });
    }
    events
}

/// The value at the fraction `at` of the sorted times.
fn at(sorted: &[f64], fraction: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * fraction).round() as usize]
}

/// What a walk found: the times of each part of a key, in milliseconds, from the wall and from the CPU of this thread.
struct Walk {
    pieces: Vec<f64>,
    takes: Vec<f64>,
    keys: Vec<f64>,
    frames: Vec<f64>,
    whole: Vec<f64>,
    cpu_takes: Vec<f64>,
    cpu_keys: Vec<f64>,
    cpu_frames: Vec<f64>,
    stale_heard: usize,
    stale_taken: usize,
}

/// Types `letters` letters into a Thread of `rows` rows of this `shape`, one with each piece of an answer that arrives, and reports what each part cost.
fn walk(cx: &mut TestAppContext, rows: usize, shape: Shape, letters: usize) -> Walk {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(rows, shape));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = drawn_again(window, cx);
    })
    .unwrap();
    if shape.is_a_day() {
        // The turn that goes on: a question, and the agent at work on it.
        let begin = [Event::User { text: "Go on with the next module.".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }];
        terminal.update(cx, |terminal, cx| terminal.hears(&begin, cx));
        cx.run_until_parked();
        cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
    }
    // A piece of the answer, the key, and the frame that shows both, each by itself: where the cost of a key grows with the rows, if it does, is the one that grows.
    let mut found = Walk {
        pieces: Vec::new(),
        takes: Vec::new(),
        keys: Vec::new(),
        frames: Vec::new(),
        whole: Vec::new(),
        cpu_takes: Vec::new(),
        cpu_keys: Vec::new(),
        cpu_frames: Vec::new(),
        stale_heard: 0,
        stale_taken: 0,
    };
    // How many times the summary of the rows that the frame reads (`RenderSummary`) was older than the rows: when the piece had been heard, and when the window had taken it in. Where it is, the
    // frame walks the rows itself for what the summary holds.
    let behind = |cx: &mut TestAppContext| cx.read(|cx| terminal.read(cx).chat().is_some_and(|log| view.read(cx).render_summary.told != log.told));
    let ms = |from: Instant, to: Instant| to.duration_since(from).as_secs_f64() * 1000.0;
    let cpu = |from: std::time::Duration, to: std::time::Duration| to.saturating_sub(from).as_secs_f64() * 1000.0;
    for key in 0..letters {
        let began = Instant::now();
        let mut piece = Vec::new();
        if shape.runs_commands() {
            // A command that ran, between two pieces of the answer: the end of the rows is not words alone then.
            let (id, title) = (format!("call-{key}"), format!("Run step {key}"));
            piece.push(Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "execute".into(), parent: None, agent: None, args: None });
            piece.push(Event::ToolEnded { id, title, ok: true, details: vec![Detail::Output(format!("step {key} done"))], stopped: false });
        }
        piece.push(Event::Said { text: format!(" word{key}"), fresh: key == 0 });
        terminal.update(cx, |terminal, cx| terminal.hears(&piece, cx));
        cx.run_until_parked();
        let heard = Instant::now();
        found.stale_heard += usize::from(behind(cx));
        // The window takes a piece in as it does when the terminal tells it (`sync`): the cost of a piece that the keys wait behind.
        let cpu_heard = thread_cpu_time();
        cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
        let taken = Instant::now();
        let cpu_taken = thread_cpu_time();
        found.stale_taken += usize::from(behind(cx));
        cx.update_window(handle, |_, window, cx| window.input("a", cx)).unwrap();
        let typed = Instant::now();
        let cpu_typed = thread_cpu_time();
        cx.update_window(handle, |_, window, cx| {
            let _ = drawn_again(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        let drawn = Instant::now();
        let cpu_drawn = thread_cpu_time();
        found.pieces.push(ms(began, heard));
        found.takes.push(ms(heard, taken));
        found.keys.push(ms(taken, typed));
        found.frames.push(ms(typed, drawn));
        found.whole.push(ms(taken, drawn));
        found.cpu_takes.push(cpu(cpu_heard, cpu_taken));
        found.cpu_keys.push(cpu(cpu_taken, cpu_typed));
        found.cpu_frames.push(cpu(cpu_typed, cpu_drawn));
    }
    for times in [&mut found.pieces, &mut found.takes, &mut found.keys, &mut found.frames, &mut found.whole, &mut found.cpu_takes, &mut found.cpu_keys, &mut found.cpu_frames] {
        times.sort_by(|a, b| a.total_cmp(b));
    }
    // What is true whatever the machine: the letters that were typed are in the field, and a piece that the window has taken in is in the summary that the frame reads.
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "a".repeat(letters), "{rows} rows{}: every letter went into the field", shape.label());
    assert_eq!(found.stale_taken, 0, "{rows} rows{}: the summary of the rows was older than the rows after a piece was taken in", shape.label());
    found
}

/// What a walk says, in one line: the times of its parts at the median, and for the CPU of the thread besides.
fn say(rows: usize, shape: Shape, letters: usize, found: &Walk) {
    eprintln!(
        "typing_big_thread: {rows:>6} rows{}: a key to its frame takes p50 {:.2} ms, p95 {:.2} ms, worst {:.2} ms; of it the key {:.2} ms and the frame {:.2} ms at the median; a piece of the answer takes {:.2} ms to be heard and {:.2} ms (p95 {:.2}) for the window to take in; CPU of the thread at the median: take {:.2} ms, key {:.2} ms, frame {:.2} ms ({letters} keys, an answer arriving with each; the summary of the rows was behind after {} of the pieces were heard and after {} were taken in)",
        shape.label(),
        at(&found.whole, 0.5),
        at(&found.whole, 0.95),
        at(&found.whole, 1.0),
        at(&found.keys, 0.5),
        at(&found.frames, 0.5),
        at(&found.pieces, 0.5),
        at(&found.takes, 0.5),
        at(&found.takes, 0.95),
        at(&found.cpu_takes, 0.5),
        at(&found.cpu_keys, 0.5),
        at(&found.cpu_frames, 0.5),
        found.stale_heard,
        found.stale_taken
    );
}

#[gpui_kit::test]
fn a_key_typed_while_an_answer_arrives_in_a_big_thread_goes_into_the_field_and_leaves_the_summary_whole(cx: &mut TestAppContext) {
    for (rows, shape) in SIZES.into_iter().flat_map(|rows| [(rows, Shape::Words), (rows, Shape::Command), (rows, Shape::Day), (rows, Shape::DayCommand)]) {
        let found = walk(cx, rows, shape, KEYS);
        say(rows, shape, KEYS, &found);
    }
}

/// The sizes of the Threads for the walk that is run by hand: `CURSIO_TYPING_ROWS` is a list ("200,2000,20000"), and the Threads of a day's work are what it holds by default.
fn sizes_by_hand() -> Vec<usize> {
    std::env::var("CURSIO_TYPING_ROWS")
        .ok()
        .map(|list| list.split(',').filter_map(|size| size.trim().parse().ok()).collect::<Vec<usize>>())
        .filter(|sizes| !sizes.is_empty())
        .unwrap_or_else(|| vec![200, 2_000, 20_000])
}

#[gpui_kit::test]
#[ignore = "a measurement for the one who runs it by hand (a Thread of twenty thousand rows takes minutes at the opt-level of the tests): CURSIO_TYPING_ROWS, CURSIO_TYPING_KEYS, CURSIO_TYPING_SHAPES (words, command, day, daycommand)"]
fn a_key_typed_in_a_thread_of_a_day_costs_what_it_costs_in_a_short_one_by_hand(cx: &mut TestAppContext) {
    let letters = std::env::var("CURSIO_TYPING_KEYS").ok().and_then(|keys| keys.parse().ok()).unwrap_or(KEYS);
    let shapes = std::env::var("CURSIO_TYPING_SHAPES").unwrap_or_else(|_| "day".into());
    for rows in sizes_by_hand() {
        for (name, shape) in [("words", Shape::Words), ("command", Shape::Command), ("day", Shape::Day), ("daycommand", Shape::DayCommand)] {
            if !shapes.split(',').any(|wanted| wanted.trim() == name) {
                continue;
            }
            let found = walk(cx, rows, shape, letters);
            say(rows, shape, letters, &found);
        }
    }
}
