//! What it costs a Thread to take in the replay of a session: said in what the work asks of the allocator, which is the same on every machine, and, in tables that a
//! person asks for on purpose (`CURSIO_REPLAY_TABLES=1`, see `tables_are_asked_for`), in milliseconds of the thread's own CPU clock beside the wall clock. No test here is
//! held to a time, for a time on a machine that others use is not a fact of the code (`wall_clock_bound_tests`): what is pinned is a count.
//!
//! The sessions are made here, in memory. A replay is what a window hears when it goes back to a session: the preview of its last words (`Event::Preview`), the count
//! (`Event::Loading`), the agent's telling of all of it, which waits behind the preview, then the `Hello` that says the agent is up, which swaps the told rows in for the
//! preview's (`ChatLog::end_preview`), and `Resumed`. The same events are also sent the way they travel to a window: written as frames of the pane's screen, found again by
//! the scanner, read as JSON and heard (`through_the_wire`), so that the stages of that road can be told apart.

use super::*;
use crate::osc::{Heard, REPORT_LIMIT, Scanner, Taps, advance, emulator};
use crate::testkit::alloc::{Asked, asked_in, held_now, peak_of};
use crate::testkit::mutate::{Rng, thread_cpu_time};
use crate::testkit::scale::{YARDSTICK_OF_THE_MINI, slowness_of, yardstick};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::fmt::Write as _;
use std::hash::Hasher;
use std::time::{Duration, Instant};

/// The key of the pane that the frames are written with: 32 hex digits, as a key is.
const KEY: &str = "0123456789abcdef0123456789abcdef";

/// Whether a person asked for the tables (`CURSIO_REPLAY_TABLES=1 cargo test ... chat::replay_cost_tests -- --nocapture --test-threads=1`): without it each table does nothing,
/// so none of them needs an `ignore` (the number of those only goes down, `win_rules`).
fn tables_are_asked_for() -> bool {
    std::env::var_os("CURSIO_REPLAY_TABLES").is_some()
}

/// The sizes of a session that the tables tell, in events.
const SIZES: [usize; 3] = [200, 2_000, 20_000];

/// How many of the last rows of a session its preview shows.
const PREVIEW_ROWS: usize = 16;

/// How the words of a session are cut up, and what stands between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Telling {
    /// A line from the person and a line back.
    Short,
    /// A question, a thought of a thousand letters and an answer of four thousand, each of them in one event.
    Long,
    /// The same kind of answer, which came in pieces of 64 letters: an event for each.
    Pieces,
    /// An answer of thirty-two thousand letters that came in pieces of 64: five hundred events that each add to the same row.
    Streamed,
    /// A question, a thought, three calls with what they printed (the ids begin again in each turn, as an agent numbers them) and a short answer.
    Mixed,
}

impl Telling {
    const ALL: [Telling; 5] = [Telling::Short, Telling::Long, Telling::Pieces, Telling::Streamed, Telling::Mixed];

    fn name(self) -> &'static str {
        match self {
            Telling::Short => "short",
            Telling::Long => "long",
            Telling::Pieces => "pieces",
            Telling::Streamed => "streamed",
            Telling::Mixed => "mixed",
        }
    }

    /// The letters of the answer that comes in pieces (none for the others).
    fn answer(self) -> usize {
        match self {
            Telling::Pieces => 4_000,
            Telling::Streamed => 32_000,
            _ => 0,
        }
    }
}

const WORDS: [&str; 16] = ["read", "the", "file", "then", "run", "tests", "and", "check", "each", "call", "before", "it", "ends", "with", "output", "lines"];

/// About `len` letters of words, and a line break now and then: the same for the same `rng`.
fn words(rng: &mut Rng, len: usize) -> String {
    let mut text = String::with_capacity(len + 8);
    while text.len() < len {
        if !text.is_empty() {
            text.push(if rng.below(16) == 0 { '\n' } else { ' ' });
        }
        text.push_str(WORDS[rng.below(WORDS.len())]);
    }
    text
}

fn told_user(text: String) -> Event {
    Event::User { text, queued: false, files: Vec::new() }
}

fn told_said(text: String, fresh: bool) -> Event {
    Event::Said { text, fresh }
}

fn tool_began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.to_string(), title: title.to_string(), kind: kind.to_string(), parent: None, agent: None, args: None }
}

fn tool_ended(id: &str, title: &str, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.to_string(), title: title.to_string(), ok: true, details, stopped: false }
}

fn hello(ready: bool) -> Event {
    let cwd = if cfg!(windows) { r"C:\work\project" } else { "/work/project" };
    Event::Hello { who: "Claude Code".to_string(), cwd: cwd.to_string(), ready, session: Some("s-1".to_string()) }
}

/// `events` events of a session, told as an agent tells it again: the same for the same `telling` and `seed`.
fn session(telling: Telling, events: usize, seed: u64) -> Vec<Event> {
    let mut rng = Rng::new(0x5EED + 17 * seed + telling as u64);
    let mut told = Vec::with_capacity(events + 520);
    while told.len() < events {
        match telling {
            Telling::Short => {
                told.push(told_user(words(&mut rng, 48)));
                told.push(told_said(words(&mut rng, 96), true));
            }
            Telling::Long => {
                told.push(told_user(words(&mut rng, 300)));
                told.push(Event::Thought { text: words(&mut rng, 1_000) });
                told.push(told_said(words(&mut rng, 4_000), true));
            }
            Telling::Pieces | Telling::Streamed => {
                told.push(told_user(words(&mut rng, 120)));
                let answer = words(&mut rng, telling.answer());
                for (at, piece) in answer.as_bytes().chunks(64).enumerate() {
                    told.push(told_said(String::from_utf8_lossy(piece).into_owned(), at == 0));
                }
            }
            Telling::Mixed => {
                told.push(told_user(words(&mut rng, 80)));
                told.push(Event::Thought { text: words(&mut rng, 200) });
                told.push(tool_began("call-1", "Read src/main.rs", "read"));
                let read = vec![Detail::File("src/main.rs".to_string()), Detail::Output(words(&mut rng, 60)), Detail::Output(words(&mut rng, 60))];
                told.push(tool_ended("call-1", "Read src/main.rs", read));
                told.push(tool_began("call-2", "Run cargo test", "execute"));
                let printed: Vec<Detail> = (0..12).map(|_| Detail::Output(words(&mut rng, 70))).collect();
                let mut shown = printed[..4].to_vec();
                shown.push(Detail::Left(8));
                told.push(tool_ended("call-2", "Run cargo test", shown));
                told.push(Event::Output { id: "call-2".to_string(), lines: printed });
                told.push(tool_began("call-3", "Edit src/lib.rs", "edit"));
                let changed = vec![
                    Detail::File("src/lib.rs".to_string()),
                    Detail::Removed(words(&mut rng, 40)),
                    Detail::Added(words(&mut rng, 40)),
                    Detail::Same(words(&mut rng, 40)),
                ];
                told.push(tool_ended("call-3", "Edit src/lib.rs", changed));
                told.push(told_said(words(&mut rng, 300), true));
            }
        }
    }
    told.truncate(events);
    told
}

/// The last rows of a session as a preview shows them: what the person asked and what the agent said, each message in one row.
fn preview_of(told: &[Event]) -> Vec<PreviewRow> {
    let mut rows: Vec<PreviewRow> = Vec::new();
    for event in told {
        match event {
            Event::User { text, .. } => rows.push(PreviewRow { user: true, text: text.clone(), at: None }),
            Event::Said { text, fresh } => {
                // A piece that does not begin a message goes on the row of the agent's words that stands last.
                let goes_on = !*fresh && rows.last().is_some_and(|row| !row.user);
                if goes_on {
                    if let Some(row) = rows.last_mut() {
                        row.text.push_str(text);
                    }
                } else {
                    rows.push(PreviewRow { user: false, text: text.clone(), at: None });
                }
            }
            _ => {}
        }
    }
    let from = rows.len().saturating_sub(PREVIEW_ROWS);
    rows.split_off(from)
}

/// What a window hears when it goes back to a session, in the order it hears it.
struct Opening {
    /// `Reset`, the `Hello` of an agent that is not up yet, and the preview.
    first: Vec<Event>,
    /// The count and the session, which wait behind the preview.
    told: Vec<Event>,
    /// The `Hello` of an agent that is up, which swaps the rows in, and `Resumed`.
    last: Vec<Event>,
}

impl Opening {
    fn events(&self) -> impl Iterator<Item = &Event> {
        self.first.iter().chain(&self.told).chain(&self.last)
    }

    fn count(&self) -> usize {
        self.first.len() + self.told.len() + self.last.len()
    }
}

fn make_opening(telling: Telling, events: usize, seed: u64) -> Opening {
    let whole = session(telling, events, seed);
    let rows = preview_of(&whole);
    let mut told = Vec::with_capacity(whole.len() + 1);
    told.push(Event::Loading { total: whole.len() as u64 });
    told.extend(whole);
    Opening {
        first: vec![Event::Reset, hello(false), Event::Preview { rows }],
        told,
        last: vec![hello(true), Event::Resumed { loaded: true, told: events as u64 }],
    }
}

/// What one replay cost, counted for the thread that ran it.
struct Pass {
    /// The CPU time of the thread: for the events that come before the session (the preview), for the session behind it, and for the end that swaps it in.
    cpu: [Duration; 3],
    wall: Duration,
    /// What was asked of the allocator in all, whether it was given back or not.
    asked: Asked,
    /// The most that was held at once above what was held when the replay began (the events that it was handed are held then).
    peak: usize,
    /// What the log holds when it is told, over what it was before the events were made.
    retained: isize,
    /// What the events themselves hold.
    handed: isize,
    rows: usize,
}

impl Pass {
    fn cpu_all(&self) -> Duration {
        self.cpu.iter().sum()
    }
}

/// The CPU time of this thread that `work` took, with what it gave.
fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let began = thread_cpu_time();
    let out = work();
    (out, thread_cpu_time().saturating_sub(began))
}

/// Tells a fresh log what a window hears when it goes back to a session. The events are copied before anything is counted, and let go of as they are told, so that what is
/// counted is what the log does with them.
fn replay(opening: &Opening) -> (ChatLog, Pass) {
    let held_first = held_now();
    let parts = [opening.first.clone(), opening.told.clone(), opening.last.clone()];
    let handed = held_now() - held_first;
    let wall_began = Instant::now();
    let ((log, cpu, asked), peak) = peak_of(|| {
        let mut log = ChatLog::default();
        let mut cpu = [Duration::ZERO; 3];
        let mut asked = Asked::default();
        for (part, events) in parts.into_iter().enumerate() {
            let began = thread_cpu_time();
            let ((), got) = asked_in(|| {
                for event in events {
                    log.apply(event);
                }
            });
            cpu[part] = thread_cpu_time().saturating_sub(began);
            asked.bytes += got.bytes;
            asked.requests += got.requests;
        }
        (log, cpu, asked)
    });
    let wall = wall_began.elapsed();
    let retained = held_now() - held_first;
    let rows = log.items.len();
    (log, Pass { cpu, wall, asked, peak, retained, handed, rows })
}

/// What a log holds, as one number: each row as it is written, and the counters that the window reads. The same events give the same number, and a change in what a replay
/// makes shows in it.
fn digest(log: &ChatLog) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut line = String::new();
    for item in &log.items {
        line.clear();
        let _ = write!(line, "{item:?}");
        hasher.write(line.as_bytes());
    }
    line.clear();
    let _ = write!(line, "{:?} {} {} {} {}", log.swapped, log.told, log.news, log.history, log.swaps);
    hasher.write(line.as_bytes());
    hasher.finish()
}

fn kind_of(event: &Event) -> &'static str {
    match event {
        Event::User { .. } => "user",
        Event::Said { .. } => "said",
        Event::Thought { .. } => "thought",
        Event::ToolBegan { .. } => "tool began",
        Event::ToolEnded { .. } => "tool ended",
        Event::Output { .. } => "output",
        _ => "other",
    }
}

/// The bytes of words that an event carries, which a row made of it holds at least once.
fn payload(event: &Event) -> usize {
    fn details(list: &[Detail]) -> usize {
        list.iter()
            .map(|detail| match detail {
                Detail::Output(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) | Detail::File(text) => text.len(),
                _ => 0,
            })
            .sum()
    }
    match event {
        Event::User { text, .. } | Event::Said { text, .. } | Event::Thought { text, .. } => text.len(),
        Event::ToolBegan { id, title, kind, .. } => id.len() + title.len() + kind.len(),
        Event::ToolEnded { id, title, details: list, .. } => id.len() + title.len() + details(list),
        Event::Output { id, lines } => id.len() + details(lines),
        _ => 0,
    }
}

/// What the events of each kind carry in all.
fn payload_by_kind(opening: &Opening) -> Vec<(&'static str, usize)> {
    let mut table: Vec<(&'static str, usize)> = Vec::new();
    for event in opening.events() {
        let kind = kind_of(event);
        match table.iter_mut().find(|row| row.0 == kind) {
            Some(row) => row.1 += payload(event),
            None => table.push((kind, payload(event))),
        }
    }
    table
}

/// What each kind of event asked of the allocator while a session was told: how many there were of it, and what each asked on average.
fn asked_by_kind(opening: &Opening) -> Vec<(&'static str, usize, Asked)> {
    let mut table: Vec<(&'static str, usize, Asked)> = Vec::new();
    let mut log = ChatLog::default();
    for event in opening.events().cloned() {
        let kind = kind_of(&event);
        let ((), asked) = asked_in(|| log.apply(event));
        match table.iter_mut().find(|row| row.0 == kind) {
            Some(row) => {
                row.1 += 1;
                row.2.bytes += asked.bytes;
                row.2.requests += asked.requests;
            }
            None => table.push((kind, 1, asked)),
        }
    }
    table
}

/// One stage of the road that events travel to a window.
#[derive(Clone, Copy, Default)]
struct Stage {
    cpu: Duration,
    asked: Asked,
}

fn measured<T>(work: impl FnOnce() -> T) -> (T, Stage) {
    let ((out, asked), cpu) = timed(|| asked_in(work));
    (out, Stage { cpu, asked })
}

struct Stages {
    /// The bytes that the pane's screen holds for the session, and the frames in them.
    bytes: usize,
    frames: usize,
    /// The events that the window took in (a window that hears all from the beginning takes all).
    taken: usize,
    scan: Stage,
    decode: Stage,
    apply: Stage,
}

/// Tells a fresh log the events of `opening` the way they come to a window: each is written as a frame (`event_command`), the frames are read in pieces of `piece` bytes by the
/// scanner that finds them, each is opened with the key and read as JSON, and heard (`Hearing`) before it is told to the log. The frames are made before anything is counted.
fn through_the_wire(opening: &Opening, piece: usize) -> (ChatLog, Stages) {
    let token = Token::parse(KEY).expect("the key is 32 hex digits");
    let mut bytes = Vec::new();
    for event in opening.events() {
        bytes.extend_from_slice(event_command(&token, event).as_bytes());
    }
    let (frames, scan) = measured(|| {
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        let mut frames = Vec::new();
        for part in bytes.chunks(piece) {
            for heard in scanner.hear(part) {
                if let Heard::Chat(frame) = heard {
                    frames.push(frame);
                }
            }
        }
        frames
    });
    let (events, decode) = measured(|| {
        frames.iter().filter_map(|frame| open(frame, &token).and_then(|json| serde_json::from_str::<Event>(json).ok())).collect::<Vec<Event>>()
    });
    let ((log, taken), apply) = measured(|| {
        let mut log = ChatLog::default();
        let mut hearing = Hearing::default();
        let mut taken = 0;
        for event in events {
            if hearing.hear(&event) == Next::Take {
                taken += 1;
                log.apply(event);
            }
        }
        (log, taken)
    });
    (log, Stages { bytes: bytes.len(), frames: frames.len(), taken, scan, decode, apply })
}

fn ms(time: Duration) -> String {
    format!("{:.3}", time.as_secs_f64() * 1_000.0)
}

fn kib(bytes: u64) -> u64 {
    bytes / 1024
}

/// The median, the least and the most of some readings.
fn spread(readings: &[Duration]) -> (Duration, Duration, Duration) {
    let mut sorted = readings.to_vec();
    sorted.sort();
    (sorted[sorted.len() / 2], sorted[0], sorted[sorted.len() - 1])
}

/// How many readings of a replay are taken at a size, after the first.
fn readings_at(events: usize) -> usize {
    match events {
        0..=500 => 40,
        501..=5_000 => 15,
        _ => 7,
    }
}

/// How slow this thread's core is now beside a quiet quick one (1.00 is that, and it is never less): what other work on the machine takes from it.
fn slowness() -> f64 {
    slowness_of(yardstick(), YARDSTICK_OF_THE_MINI)
}

// ---- the tables -------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_replay_at_the_sizes_of_a_session() {
    if !tables_are_asked_for() {
        return;
    }
    println!(
        "PROFILE os={} arch={} debug_assertions={} cores={} label={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        cfg!(debug_assertions),
        std::thread::available_parallelism().map_or(0, |cores| cores.get()),
        std::env::var("CURSIO_REPLAY_LABEL").unwrap_or_else(|_| "-".to_string()),
    );
    // The clock is made ready (it reads the cycle rate once) before any reading.
    let _ = thread_cpu_time();
    for events in SIZES {
        let slow_before = slowness();
        for telling in Telling::ALL {
            let (opening, built) = timed(|| make_opening(telling, events, 0));
            let (log, cold) = replay(&opening);
            let cold_digest = digest(&log);
            drop(log);
            let (mut warm, mut dropped, mut last_digest) = (Vec::new(), Vec::new(), cold_digest);
            for at in 0..readings_at(events) {
                let (log, pass) = replay(&opening);
                if at + 1 == readings_at(events) {
                    last_digest = digest(&log);
                }
                dropped.push(timed(|| drop(log)).1);
                warm.push(pass);
            }
            assert_eq!(cold_digest, last_digest, "a replay of the same events makes the same rows each time");
            let cpus: Vec<Duration> = warm.iter().map(Pass::cpu_all).collect();
            let walls: Vec<Duration> = warm.iter().map(|pass| pass.wall).collect();
            let (cpu_mid, cpu_least, cpu_most) = spread(&cpus);
            let (wall_mid, wall_least, wall_most) = spread(&walls);
            let mut by_cpu: Vec<&Pass> = warm.iter().collect();
            by_cpu.sort_by_key(|pass| pass.cpu_all());
            let mid = by_cpu[by_cpu.len() / 2];
            println!(
                "REPLAY {:<8} {:>6} events: cpu median {} least {} most {} ms, wall median {} least {} most {} ms; parts preview/behind/swap {}/{}/{} ms; cold cpu {} wall {} ms; made in {} ms, let go of in {} ms",
                telling.name(),
                events,
                ms(cpu_mid),
                ms(cpu_least),
                ms(cpu_most),
                ms(wall_mid),
                ms(wall_least),
                ms(wall_most),
                ms(mid.cpu[0]),
                ms(mid.cpu[1]),
                ms(mid.cpu[2]),
                ms(cold.cpu_all()),
                ms(cold.wall),
                ms(built),
                ms(spread(&dropped).0),
            );
            println!(
                "       memory: events hold {} KiB, asked {} KiB in {} requests ({:.2} times what the events hold), peak above the events {} KiB, the log keeps {} KiB; rows {}; digest {:016x}",
                kib(mid.handed.max(0) as u64),
                kib(mid.asked.bytes),
                mid.asked.requests,
                mid.asked.bytes as f64 / mid.handed.max(1) as f64,
                kib(mid.peak as u64),
                kib(mid.retained.max(0) as u64),
                mid.rows,
                cold_digest,
            );
        }
        println!("YARDSTICK {events} events: {slow_before:.2} before and {:.2} after (1.00 is a quiet quick core)", slowness());
    }
}

#[test]
fn the_copies_a_replay_makes_by_kind_of_event() {
    if !tables_are_asked_for() {
        return;
    }
    let _ = thread_cpu_time();
    for telling in Telling::ALL {
        let opening = make_opening(telling, 2_000, 0);
        let (_, pass) = replay(&opening);
        println!("KINDS {:<8} 2000 events hold {} KiB, the replay asked {} KiB in {} requests", telling.name(), kib(pass.handed.max(0) as u64), kib(pass.asked.bytes), pass.asked.requests);
        let carried = payload_by_kind(&opening);
        for (kind, count, asked) in asked_by_kind(&opening) {
            let words = carried.iter().find(|row| row.0 == kind).map_or(0, |row| row.1);
            let times = if words == 0 { "-".to_string() } else { format!("{:.2}", asked.bytes as f64 / words as f64) };
            println!(
                "       {:<10} {:>5} events: {:>9} bytes in {:>6} requests, each asks {:>8.1} bytes in {:>5.2} requests; they carry {:>9} bytes of words, asked {:>5} times as much",
                kind,
                count,
                asked.bytes,
                asked.requests,
                asked.bytes as f64 / count as f64,
                asked.requests as f64 / count as f64,
                words,
                times,
            );
        }
    }
}

#[test]
fn the_road_of_a_replay_by_stages() {
    if !tables_are_asked_for() {
        return;
    }
    let _ = thread_cpu_time();
    for events in SIZES {
        for telling in Telling::ALL {
            let opening = make_opening(telling, events, 0);
            for piece in [4_096, 65_536] {
                let mut readings: Vec<Stages> = Vec::new();
                let mut digests = Vec::new();
                for _ in 0..3 {
                    let (log, stages) = through_the_wire(&opening, piece);
                    digests.push(digest(&log));
                    readings.push(stages);
                }
                assert!(digests.iter().all(|one| *one == digests[0]), "the same bytes make the same rows each time");
                let median = |stage: fn(&Stages) -> Stage| {
                    let mut all: Vec<Stage> = readings.iter().map(stage).collect();
                    all.sort_by_key(|stage| stage.cpu);
                    all[all.len() / 2]
                };
                let (scan, decode, apply) = (median(|s| s.scan), median(|s| s.decode), median(|s| s.apply));
                let first = &readings[0];
                println!(
                    "WIRE {:<8} {:>6} events {:>6} KiB in {} frames, read {:>5} KiB at a time, {} taken: scan {} ms ({} KiB, {} requests), read as JSON {} ms ({} KiB, {} requests), told to the log {} ms ({} KiB, {} requests)",
                    telling.name(),
                    events,
                    kib(first.bytes as u64),
                    first.frames,
                    piece / 1024,
                    first.taken,
                    ms(scan.cpu),
                    kib(scan.asked.bytes),
                    scan.asked.requests,
                    ms(decode.cpu),
                    kib(decode.asked.bytes),
                    decode.asked.requests,
                    ms(apply.cpu),
                    kib(apply.asked.bytes),
                    apply.asked.requests,
                );
            }
        }
    }
}

/// Opens the same session `opens` times, one after another, each log let go of before the next: what each opening cost, and what the thread holds after it that it did not hold before.
fn opened_again(opening: &Opening, opens: usize) -> Vec<(Pass, isize)> {
    let mut all = Vec::new();
    for _ in 0..opens {
        let held_before = held_now();
        let (log, pass) = replay(opening);
        drop(log);
        all.push((pass, held_now() - held_before));
    }
    all
}

/// Opens the same session `opens` times on ONE log, as a window does that is told a session again from its beginning: `Reset` takes out what the opening before it made. For each
/// opening: the CPU time of `Reset` and of the events after it, what was asked of the allocator, and what the thread holds above what it held when the log was made.
fn reopened(opening: &Opening, opens: usize) -> Vec<(Duration, Duration, Asked, isize)> {
    let mut log = ChatLog::default();
    let held_start = held_now();
    let mut all = Vec::new();
    for _ in 0..opens {
        let mut feed = opening.events().cloned().collect::<Vec<Event>>().into_iter();
        let (times, asked) = asked_in(|| {
            let first = feed.next().expect("an opening begins with `Reset`");
            let ((), reset) = timed(|| log.apply(first));
            let ((), rest) = timed(|| {
                for event in feed {
                    log.apply(event);
                }
            });
            (reset, rest)
        });
        all.push((times.0, times.1, asked, held_now() - held_start));
    }
    all
}

/// Tells several sessions to as many logs a slice of events at a time, in turn, as a window does that has several Threads open and hears each of them as it goes. The slices
/// are cloned before anything is counted.
fn told_in_turn(openings: &[Opening], slice: usize) -> (Vec<ChatLog>, Asked, Duration) {
    let mut feeds: Vec<std::vec::IntoIter<Event>> = openings.iter().map(|opening| opening.events().cloned().collect::<Vec<Event>>().into_iter()).collect();
    let mut logs: Vec<ChatLog> = openings.iter().map(|_| ChatLog::default()).collect();
    let (asked, cpu) = timed(|| {
        asked_in(|| {
            let mut told_any = true;
            while told_any {
                told_any = false;
                for (log, feed) in logs.iter_mut().zip(feeds.iter_mut()) {
                    for event in feed.by_ref().take(slice) {
                        log.apply(event);
                        told_any = true;
                    }
                }
            }
        })
        .1
    });
    (logs, asked, cpu)
}

#[test]
fn a_session_opened_again_and_four_threads_switched_between() {
    if !tables_are_asked_for() {
        return;
    }
    let _ = thread_cpu_time();
    let opening = make_opening(Telling::Mixed, 2_000, 0);
    let opens = opened_again(&opening, 12);
    for (at, (pass, left)) in opens.iter().enumerate() {
        println!(
            "AGAIN open {:>2}: cpu {} ms (preview/behind/swap {}/{}/{}), wall {} ms, asked {} KiB in {} requests, the thread holds {} bytes more than before it",
            at + 1,
            ms(pass.cpu_all()),
            ms(pass.cpu[0]),
            ms(pass.cpu[1]),
            ms(pass.cpu[2]),
            ms(pass.wall),
            kib(pass.asked.bytes),
            pass.asked.requests,
            left,
        );
    }
    for (at, (reset, rest, asked, held)) in reopened(&opening, 8).into_iter().enumerate() {
        println!(
            "REOPEN open {:>2} on one log: Reset {} ms, the events after it {} ms, asked {} KiB in {} requests, the thread holds {} KiB with the log",
            at + 1,
            ms(reset),
            ms(rest),
            kib(asked.bytes),
            asked.requests,
            held / 1024,
        );
    }
    let sessions = [
        make_opening(Telling::Mixed, 2_000, 0),
        make_opening(Telling::Long, 2_000, 1),
        make_opening(Telling::Short, 2_000, 2),
        make_opening(Telling::Pieces, 2_000, 3),
    ];
    for slice in [10, 100] {
        let (alone_cpu, alone_asked) = sessions.iter().fold((Duration::ZERO, Asked::default()), |(cpu, asked), opening| {
            let (log, pass) = replay(opening);
            drop(log);
            (cpu + pass.cpu_all(), Asked { bytes: asked.bytes + pass.asked.bytes, requests: asked.requests + pass.asked.requests })
        });
        let (logs, together_asked, together_cpu) = told_in_turn(&sessions, slice);
        println!(
            "SWITCH four Threads of 2000 events, {slice} events in turn: cpu {} ms against {} ms one after another; asked {} KiB in {} requests against {} KiB in {} requests",
            ms(together_cpu),
            ms(alone_cpu),
            kib(together_asked.bytes),
            together_asked.requests,
            kib(alone_asked.bytes),
            alone_asked.requests,
        );
        drop(logs);
    }
}

// ---- what is pinned: counts ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_session_is_made_of_the_events_it_is_asked_for_and_the_same_way_each_time() {
    for telling in Telling::ALL {
        for events in [1, 7, 200, 2_000] {
            let one = session(telling, events, 0);
            assert_eq!(one.len(), events, "{} events of a {} session", events, telling.name());
            assert!(one == session(telling, events, 0), "a {} session is made the same way each time", telling.name());
        }
        assert!(session(telling, 300, 0) != session(telling, 300, 1), "another seed tells other words ({})", telling.name());
    }
}

#[test]
fn a_replay_makes_the_rows_that_the_session_says_and_leaves_nothing_filed() {
    for telling in Telling::ALL {
        let opening = make_opening(telling, 1_000, 0);
        let (log, pass) = replay(&opening);
        assert_eq!(log.swaps, 1, "the told rows took the preview's place once ({})", telling.name());
        assert!(!log.previewing(), "{}", telling.name());
        assert_eq!(log.history, log.items.len(), "`Resumed` makes all that was told the session's own history ({})", telling.name());
        assert!(!log.items.is_filed(), "a replay of a thousand events is no reason to file rows ({})", telling.name());
        assert_eq!(pass.rows, log.items.len());
        let said = opening.told.iter().filter(|event| matches!(event, Event::User { .. } | Event::Thought { .. } | Event::ToolBegan { .. })).count();
        assert!(log.items.len() >= said, "every message, thought and call is a row of its own ({}): {} rows for {} of them", telling.name(), log.items.len(), said);
    }
}

#[test]
fn a_session_told_eight_times_longer_asks_the_allocator_for_about_eight_times_as_much() {
    for telling in Telling::ALL {
        let (small, big) = (replay(&make_opening(telling, 1_000, 0)).1, replay(&make_opening(telling, 8_000, 0)).1);
        // Linear is 8; a quarter more is room for what does not grow with the session (the log itself, the preview).
        assert!(
            big.asked.requests <= small.asked.requests * 10,
            "{}: {} requests for 1000 events and {} for 8000",
            telling.name(),
            small.asked.requests,
            big.asked.requests
        );
        assert!(big.asked.bytes <= small.asked.bytes * 10, "{}: {} bytes for 1000 events and {} for 8000", telling.name(), small.asked.bytes, big.asked.bytes);
        assert!(big.peak <= small.peak.max(1) * 10, "{}: a peak of {} bytes for 1000 events and {} for 8000", telling.name(), small.peak, big.peak);
    }
}

#[test]
fn a_replay_asks_for_no_more_than_a_few_times_what_its_events_hold() {
    for telling in Telling::ALL {
        let (log, pass) = replay(&make_opening(telling, 2_000, 0));
        drop(log);
        let handed = pass.handed.max(1) as u64;
        assert!(pass.asked.bytes <= handed * 3, "{}: the events hold {} bytes and the replay asked for {}", telling.name(), handed, pass.asked.bytes);
        // A row is made of an event with at most a copy of its words and a place in the rows that grow: well under two requests for each event.
        assert!(pass.asked.requests <= 2 * 2_000, "{}: {} requests for 2000 events", telling.name(), pass.asked.requests);
    }
}

#[test]
fn a_session_opened_again_costs_what_it_cost_before_and_leaves_nothing_behind() {
    let opening = make_opening(Telling::Mixed, 2_000, 0);
    let opens = opened_again(&opening, 6);
    let (second, last) = (&opens[1], &opens[5]);
    let near = |one: u64, other: u64| one.abs_diff(other) * 20 <= one.max(other);
    assert!(near(second.0.asked.bytes, last.0.asked.bytes), "the second opening asked {} bytes and the sixth {}", second.0.asked.bytes, last.0.asked.bytes);
    assert!(near(second.0.asked.requests, last.0.asked.requests), "the second opening asked {} times and the sixth {}", second.0.asked.requests, last.0.asked.requests);
    let left_after_the_first: isize = opens[1..].iter().map(|(_, left)| *left).sum();
    assert!(left_after_the_first < 16 * 1024, "the five openings after the first left {left_after_the_first} bytes held that were not held before them");
}

#[test]
fn a_session_told_again_on_the_same_log_holds_no_more_than_it_did_the_first_time() {
    for telling in [Telling::Mixed, Telling::Long, Telling::Streamed] {
        let opening = make_opening(telling, 1_000, 0);
        let opens = reopened(&opening, 5);
        let (first, last) = (opens[0].3, opens[4].3);
        // The first opening makes what the log holds; each one after it takes that out with `Reset` and makes it again.
        assert!(last <= first + first / 10 + 4096, "{}: the thread held {first} bytes with the log after the first opening and {last} after the fifth", telling.name());
        let (second, fifth) = (opens[1].2, opens[4].2);
        assert!(
            fifth.requests <= second.requests + second.requests / 20 && second.requests <= fifth.requests + fifth.requests / 20,
            "{}: the second opening asked {} times and the fifth {}",
            telling.name(),
            second.requests,
            fifth.requests
        );
    }
}

#[test]
fn four_sessions_told_in_turn_ask_what_they_ask_told_one_at_a_time_and_make_the_same_rows() {
    let sessions = [
        make_opening(Telling::Mixed, 1_000, 0),
        make_opening(Telling::Long, 1_000, 1),
        make_opening(Telling::Short, 1_000, 2),
        make_opening(Telling::Pieces, 1_000, 3),
    ];
    let (mut bytes, mut requests, mut alone) = (0, 0, Vec::new());
    for opening in &sessions {
        let (log, pass) = replay(opening);
        bytes += pass.asked.bytes;
        requests += pass.asked.requests;
        alone.push(digest(&log));
    }
    for slice in [1, 7, 100] {
        let (logs, asked, _) = told_in_turn(&sessions, slice);
        let together: Vec<u64> = logs.iter().map(digest).collect();
        assert_eq!(together, alone, "each log has the rows that it would have had alone, told {slice} at a time");
        // The slices are told through a log that is made for each, so what it asks for beside the count of the one-at-a-time replays is that of the logs themselves: nothing grows with the turns.
        assert!(asked.requests <= requests + requests / 20 && asked.bytes <= bytes + bytes / 20, "told {slice} at a time: {} KiB in {} requests, one at a time {} KiB in {}", kib(asked.bytes), asked.requests, kib(bytes), requests);
    }
}

#[test]
fn what_a_program_writes_is_heard_whole_in_reads_of_any_size_and_makes_the_same_rows() {
    for telling in Telling::ALL {
        let opening = make_opening(telling, 400, 0);
        let (direct, _) = replay(&opening);
        for piece in [1_000, 4_096, 65_536] {
            let (heard, stages) = through_the_wire(&opening, piece);
            assert_eq!(stages.frames, opening.count(), "every event is a frame, read {piece} bytes at a time ({})", telling.name());
            assert_eq!(stages.taken, opening.count(), "a window that hears from the beginning takes every event ({})", telling.name());
            assert_eq!(digest(&heard), digest(&direct), "the rows are what the events make, read {piece} bytes at a time ({})", telling.name());
        }
    }
}

// ---- the words of an agent on Windows ----------------------------------------------------------------------------------------------------

/// A session as an agent on Windows tells it: the lines of what it says end in CR LF, each line that a command printed or a change shows keeps the CR that ended it, and the
/// files have a drive and backslashes.
fn windows_shaped(events: Vec<Event>) -> Vec<Event> {
    const FROM: &str = "src/";
    const TO: &str = r"C:\work\project\src\";
    let crlf = |text: String| text.replace('\n', "\r\n");
    let drive = |text: String| text.replace(FROM, TO);
    let printed = |details: Vec<Detail>| -> Vec<Detail> {
        details
            .into_iter()
            .map(|detail| match detail {
                Detail::Output(text) => Detail::Output(format!("{text}\r")),
                Detail::File(name) => Detail::File(drive(name)),
                Detail::Added(text) => Detail::Added(format!("{text}\r")),
                Detail::Removed(text) => Detail::Removed(format!("{text}\r")),
                Detail::Same(text) => Detail::Same(format!("{text}\r")),
                other => other,
            })
            .collect()
    };
    events
        .into_iter()
        .map(|event| match event {
            Event::User { text, queued, files } => Event::User { text: crlf(text), queued, files },
            Event::Said { text, fresh } => Event::Said { text: crlf(text), fresh },
            Event::Thought { text } => Event::Thought { text: crlf(text) },
            Event::ToolBegan { id, title, kind, parent, agent, args } => Event::ToolBegan { id, title: drive(title), kind, parent, agent, args },
            Event::ToolEnded { id, title, ok, details, stopped } => Event::ToolEnded { id, title: drive(title), ok, details: printed(details), stopped },
            Event::Output { id, lines } => Event::Output { id, lines: printed(lines) },
            other => other,
        })
        .collect()
}

/// What a window hears when it goes back to a session that an agent on Windows tells (`windows_shaped`): the preview is made from the same words.
fn windows_opening(telling: Telling, events: usize, seed: u64) -> Opening {
    let whole = windows_shaped(session(telling, events, seed));
    let rows = preview_of(&whole);
    let mut told = Vec::with_capacity(whole.len() + 1);
    told.push(Event::Loading { total: whole.len() as u64 });
    told.extend(whole);
    Opening {
        first: vec![Event::Reset, hello(false), Event::Preview { rows }],
        told,
        last: vec![hello(true), Event::Resumed { loaded: true, told: events as u64 }],
    }
}

#[test]
fn rows_as_an_agent_on_windows_tells_them_beside_the_same_rows_with_plain_line_ends() {
    if !tables_are_asked_for() {
        return;
    }
    let _ = thread_cpu_time();
    for events in [2_000, 20_000] {
        for telling in [Telling::Mixed, Telling::Long, Telling::Streamed] {
            let (plain, windows) = (make_opening(telling, events, 0), windows_opening(telling, events, 0));
            let (mut plain_cpu, mut windows_cpu) = (Vec::new(), Vec::new());
            let (mut plain_pass, mut windows_pass) = (None, None);
            // One after the other, so that what the machine does meanwhile is done to both.
            for _ in 0..readings_at(events) {
                let (log, pass) = replay(&plain);
                drop(log);
                plain_cpu.push(pass.cpu_all());
                plain_pass = Some(pass);
                let (log, pass) = replay(&windows);
                drop(log);
                windows_cpu.push(pass.cpu_all());
                windows_pass = Some(pass);
            }
            for (flavor, cpus, pass) in [("lf", &plain_cpu, plain_pass), ("crlf", &windows_cpu, windows_pass)] {
                let (mid, least, most) = spread(cpus);
                let pass = pass.expect("at least one reading");
                println!(
                    "SHAPE {:<8} {:>6} events, {:<4}: cpu median {} least {} most {} ms; events hold {} KiB, asked {} KiB in {} requests, the log keeps {} KiB",
                    telling.name(),
                    events,
                    flavor,
                    ms(mid),
                    ms(least),
                    ms(most),
                    kib(pass.handed.max(0) as u64),
                    kib(pass.asked.bytes),
                    pass.asked.requests,
                    kib(pass.retained.max(0) as u64),
                );
            }
        }
    }
}

#[test]
fn rows_as_an_agent_on_windows_tells_them_ask_for_no_more_than_the_same_rows_with_plain_line_ends() {
    for telling in [Telling::Short, Telling::Long, Telling::Streamed, Telling::Mixed] {
        let (plain, windows) = (make_opening(telling, 2_000, 0), windows_opening(telling, 2_000, 0));
        let ((plain_log, plain_pass), (windows_log, windows_pass)) = (replay(&plain), replay(&windows));
        assert_eq!(windows_log.items.len(), plain_log.items.len(), "the same events make the same number of rows ({})", telling.name());
        // A CR is a byte more in each line, and a drive a few more in each path: the bytes grow a little and the number of requests not at all.
        assert!(
            windows_pass.asked.requests <= plain_pass.asked.requests + plain_pass.asked.requests / 20,
            "{}: {} requests for plain line ends and {} for CR LF",
            telling.name(),
            plain_pass.asked.requests,
            windows_pass.asked.requests
        );
        assert!(
            windows_pass.asked.bytes <= plain_pass.asked.bytes + plain_pass.asked.bytes / 4,
            "{}: {} bytes for plain line ends and {} for CR LF",
            telling.name(),
            plain_pass.asked.bytes,
            windows_pass.asked.bytes
        );
    }
}

// ---- the pane's screen -------------------------------------------------------------------------------------------------------------------

/// The size of the screen of a pane in these tests.
struct Pane;

impl Dimensions for Pane {
    fn total_lines(&self) -> usize {
        24
    }

    fn screen_lines(&self) -> usize {
        24
    }

    fn columns(&self) -> usize {
        80
    }
}

/// What the emulator of a pane has to say goes nowhere: no program is on the other end.
#[derive(Clone, Copy)]
struct Silent;

impl EventListener for Silent {
    fn send_event(&self, _event: PtyEvent) {}
}

/// What the screen of a pane is given for a replay: every event as a frame, one after the other.
fn frames_of(opening: &Opening) -> Vec<u8> {
    let token = Token::parse(KEY).expect("the key is 32 hex digits");
    let mut bytes = Vec::new();
    for event in opening.events() {
        bytes.extend_from_slice(event_command(&token, event).as_bytes());
    }
    bytes
}

/// Gives the emulator of a pane, set as the window and the server set theirs, `bytes` `read` at a time as the reads of the pty come: the stage that it was, and the emulator after it.
fn through_the_emulator(bytes: &[u8], read: usize) -> (Stage, Term<Silent>) {
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Pane, Silent);
    let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
    let ((), stage) = measured(|| {
        for part in bytes.chunks(read) {
            advance(&mut parser, &mut term, &mut taps, None, part);
        }
    });
    (stage, term)
}

/// `len` bytes of what a program prints: lines of words that end in CR LF.
fn printed_text(len: usize) -> Vec<u8> {
    let mut rng = Rng::new(7);
    let mut text = Vec::with_capacity(len + 96);
    while text.len() < len {
        text.extend_from_slice(words(&mut rng, 76).replace('\n', " ").as_bytes());
        text.extend_from_slice(b"\r\n");
    }
    text.truncate(len);
    text
}

#[test]
fn the_bytes_of_a_replay_through_the_emulator_of_a_pane() {
    if !tables_are_asked_for() {
        return;
    }
    let _ = thread_cpu_time();
    for events in [2_000, 20_000] {
        for telling in [Telling::Short, Telling::Long, Telling::Mixed] {
            let bytes = frames_of(&make_opening(telling, events, 0));
            let text = printed_text(bytes.len());
            for read in [1_024, 4_096, 16_384, 65_536] {
                let median = |given: &[u8]| {
                    let mut all: Vec<Stage> = (0..3).map(|_| through_the_emulator(given, read).0).collect();
                    all.sort_by_key(|stage| stage.cpu);
                    all[1]
                };
                let (frames, control) = (median(&bytes), median(&text));
                println!(
                    "PANE {:<6} {:>6} events {:>6} KiB, read {:>2} KiB at a time: the frames take {} ms ({} KiB, {} requests); as many bytes of text take {} ms ({} KiB, {} requests)",
                    telling.name(),
                    events,
                    kib(bytes.len() as u64),
                    read / 1024,
                    ms(frames.cpu),
                    kib(frames.asked.bytes),
                    frames.asked.requests,
                    ms(control.cpu),
                    kib(control.asked.bytes),
                    control.asked.requests,
                );
            }
        }
    }
}

#[test]
fn what_a_program_writes_for_a_replay_draws_nothing_on_its_pane_whatever_the_reads() {
    let plans: [(usize, &[usize]); 2] = [(30, &[1, 7, 500]), (300, &[1_000, 4_096, 65_536])];
    for telling in [Telling::Short, Telling::Long, Telling::Mixed] {
        for (events, reads) in plans {
            let bytes = frames_of(&make_opening(telling, events, 0));
            for &read in reads {
                let (_, term) = through_the_emulator(&bytes, read);
                let (line, column) = (term.grid().cursor.point.line.0, term.grid().cursor.point.column.0);
                assert_eq!((line, column), (0, 0), "{}: {events} events were drawn on the pane, read {read} bytes at a time", telling.name());
                assert_eq!(term.grid().history_size(), 0, "{}: {events} events made the pane scroll, read {read} bytes at a time", telling.name());
            }
        }
    }
}

// ---- the queue between the pipe of a console and its pane ---------------------------------------------------------------------------------

/// What it takes to carry `bytes` through the queue that stands between the pipe of a console and the reader of its pane (`os_conpty::Output`), put in `chunk` bytes at a time by the thread
/// that reads the pipe and taken out by the reader of the pane into a buffer of `buffer` bytes: the wall time, the CPU time of each of the two threads, how many reads the reader made, and
/// how many bytes it read.
fn through_the_queue(bytes: &[u8], chunk: usize, buffer: usize) -> (Duration, Duration, Duration, usize, usize) {
    let output = std::sync::Arc::new(crate::os_conpty::Output::new());
    let reading = std::thread::spawn({
        let output = std::sync::Arc::clone(&output);
        move || {
            let mut room = vec![0u8; buffer];
            let (mut total, mut reads) = (0, 0);
            let ((), cpu) = timed(|| {
                while let Some(count) = output.read(&mut room, None).filter(|count| *count > 0) {
                    total += count;
                    reads += 1;
                }
            });
            (total, reads, cpu)
        }
    });
    let began = Instant::now();
    let ((), put_cpu) = timed(|| {
        for part in bytes.chunks(chunk) {
            output.push(part);
        }
        output.end();
    });
    let (total, reads, read_cpu) = reading.join().expect("the reader of the queue ends with it");
    (began.elapsed(), put_cpu, read_cpu, reads, total)
}

#[test]
fn the_bytes_of_a_replay_through_the_queue_of_a_console() {
    if !tables_are_asked_for() {
        return;
    }
    let _ = thread_cpu_time();
    for telling in [Telling::Short, Telling::Long, Telling::Mixed] {
        let bytes = frames_of(&make_opening(telling, 20_000, 0));
        for chunk in [1_024, 4_096, 16_384, 65_536] {
            for buffer in [4_096, 65_536] {
                let mut readings: Vec<(Duration, Duration, Duration, usize, usize)> = (0..3).map(|_| through_the_queue(&bytes, chunk, buffer)).collect();
                readings.sort_by_key(|reading| reading.0);
                let (wall, put, read, reads, total) = readings[1];
                assert_eq!(total, bytes.len(), "the reader of the queue was given every byte, put {chunk} at a time");
                println!(
                    "QUEUE {:<6} 20000 events {:>6} KiB, put {:>2} KiB at a time, read into {:>2} KiB: wall {} ms, the thread that puts {} ms of CPU, the reader {} ms in {} reads of {} bytes on average",
                    telling.name(),
                    kib(bytes.len() as u64),
                    chunk / 1024,
                    buffer / 1024,
                    ms(wall),
                    ms(put),
                    ms(read),
                    reads,
                    total / reads.max(1),
                );
            }
        }
    }
}
