//! The meters of what a person waits for, in a window that is looked at: `bench keys` (how long a key takes to show) and `bench open` (how long a Thread that is started
//! takes to be all there). They are of the offscreen build and pin nothing: they write numbers to the file that the step names.
//!
//! `bench keys SECONDS GAP_MIN GAP_MAX FILE [drafts=sync]` draws a frame at each beat of a display of 60 Hz for SECONDS and types a letter into the Thread in front at random gaps of GAP_MIN to
//! GAP_MAX milliseconds, as a hand does. A key is timed from the moment it was due (when a hand would have pressed it, so that the time it waited for the thread of the window to be
//! free is in it) to the end of the first frame drawn after it: the frame that shows it. FILE gets the summary first, then a line for each key; `FILE.io` gets a line for each write of
//! a file that held the thread of the window for 8 ms or more (when it began, how long, which file). `drafts=sync` writes the drafts on the thread of the window, as the build before
//! the thread of the drafts did, to put the two beside each other.
//!
//! `bench open LIMIT_MS FILE [chatstart LINE]` times a Thread from its start until it says it is ready: with `chatstart LINE` the line is run in the place of the pane in front, as
//! that step does, and the time is counted from there. Each frame is written with its time since the start, what it cost, how many rows the Thread has and its state; the summary
//! says when the first row was drawn, when the Thread was ready and the longest time between the starts of two frames (a stall of the thread that draws).

use super::*;

/// The writes of files that the window's own thread makes, heard while a key run lasts (`atomic_file::hear_writes`): how many, how long they held the thread in all, and each that held
/// it for `SLOW` or more with when it began and the name of the file. A window that is typed in while the disk is busy with something else stalls here.
mod window_writes {
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};

    /// A write that held the window's thread for this long or longer is kept with its name.
    const SLOW: Duration = Duration::from_millis(8);

    #[derive(Default)]
    struct Heard {
        writes: u64,
        held: Duration,
        slow: Vec<(Instant, Duration, String)>,
    }

    static HEARD: Mutex<Heard> = Mutex::new(Heard { writes: 0, held: Duration::ZERO, slow: Vec::new() });

    /// Counts and times a write that was made on the window's thread, which is the one named `main`.
    fn heard(path: &Path, took: Duration) {
        if std::thread::current().name() != Some("main") {
            return;
        }
        let mut seen = HEARD.lock().unwrap_or_else(PoisonError::into_inner);
        seen.writes += 1;
        seen.held += took;
        if took >= SLOW {
            let began = Instant::now().checked_sub(took).unwrap_or_else(Instant::now);
            seen.slow.push((began, took, path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())));
        }
    }

    /// Starts to hear the writes (the first time) and forgets what was heard before.
    pub(super) fn listen() {
        crate::atomic_file::hear_writes(heard);
        let _ = take();
    }

    /// What was heard since the last ask: the writes, the time they held the thread, and the slow ones.
    pub(super) fn take() -> (u64, Duration, Vec<(Instant, Duration, String)>) {
        let mut seen = HEARD.lock().unwrap_or_else(PoisonError::into_inner);
        let seen = std::mem::take(&mut *seen);
        (seen.writes, seen.held, seen.slow)
    }
}
use std::time::Instant;

/// A frame is asked for at each beat of a display of 60 Hz.
const FRAME_EVERY: Duration = Duration::from_micros(16_667);

/// The words that a hand types, one letter at a time.
const TEXT: &str = "the agent reads the file and then runs the tests again to see what it broke ";

/// How many letters are typed before the field is cleared.
const CLEAR_AFTER: usize = 120;

/// The same gaps in every run: a small xorshift.
struct Dice(u64);

impl Dice {
    fn between(&mut self, low: u64, high: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + self.0 % (high - low + 1)
    }
}

fn ms(from: Instant, to: Instant) -> f64 {
    to.saturating_duration_since(from).as_secs_f64() * 1000.0
}

/// A key that was pressed and has not been shown yet: when it was due, when the thread took it up, and what pressing it cost.
struct Pressed {
    due: Instant,
    taken: Instant,
    key_ms: f64,
}

/// What a key cost, in milliseconds: how long it waited for the thread to take it up, the key itself, the frame that showed it, and all of it from the moment it was due.
struct Shown {
    due_at: f64,
    waited: f64,
    key: f64,
    frame: f64,
    whole: f64,
}

pub(super) async fn keys(args: &str, window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    let mut words = args.split_whitespace();
    let seconds = words.next().and_then(|word| word.parse::<f64>().ok()).unwrap_or(10.0).clamp(1.0, 600.0);
    let low = words.next().and_then(|word| word.parse::<u64>().ok()).unwrap_or(70).max(5);
    let high = words.next().and_then(|word| word.parse::<u64>().ok()).unwrap_or(180).max(low);
    let path = words.next().map_or_else(|| script_file("cursio-keys.txt"), str::to_string);
    let drafts_here = words.next() == Some("drafts=sync");
    crate::scrollsave::write_where_asked(drafts_here);
    window_writes::listen();
    // Each letter goes the way a hand's key goes (`Window::dispatch_keystroke`: the key handlers first, then the field that has the keyboard).
    let letters: Vec<Keystroke> = TEXT
        .chars()
        .filter_map(|letter| keystroke_of_words(&if letter == ' ' { "space".to_string() } else { letter.to_string() }, cx).ok())
        .collect();
    let (start, mut dice) = (Instant::now(), Dice(0x9E37_79B9_7F4A_7C15));
    let end = start + Duration::from_secs_f64(seconds);
    let cpu_began = thread_cpu_ms();
    // The first key comes after a short while, when the window has been drawn at its beat for a moment.
    let mut next_key = start + Duration::from_millis(400);
    let mut next_frame = start + FRAME_EVERY;
    let (mut waiting, mut shown, mut frames): (Vec<Pressed>, Vec<Shown>, Vec<f64>) = (Vec::new(), Vec::new(), Vec::new());
    let (mut typed, mut clear_after_frame) = (0usize, false);
    loop {
        let keys_over = next_key >= end;
        if keys_over && waiting.is_empty() {
            break;
        }
        let key_first = !keys_over && next_key <= next_frame;
        let at = if key_first { next_key } else { next_frame };
        let now = Instant::now();
        if at > now {
            cx.background_executor().timer(at - now).await;
        }
        if key_first {
            let taken = Instant::now();
            let letter = letters[typed % letters.len()].clone();
            typed += 1;
            let _ = window.update(cx, |_, window, cx| window.dispatch_keystroke(letter, cx));
            waiting.push(Pressed { due: next_key, taken, key_ms: ms(taken, Instant::now()) });
            clear_after_frame |= typed % CLEAR_AFTER == 0;
            next_key += Duration::from_millis(dice.between(low, high));
        } else {
            let began = Instant::now();
            draw_now(window, cx);
            let ended = Instant::now();
            let frame = ms(began, ended);
            frames.push(frame);
            for pressed in waiting.drain(..) {
                shown.push(Shown {
                    due_at: ms(start, pressed.due),
                    waited: ms(pressed.due, pressed.taken),
                    key: pressed.key_ms,
                    frame,
                    whole: ms(pressed.due, ended),
                });
            }
            // A message that has been written is cleared once its last letter is shown: the field is not left to grow for ever, as a long run would leave it.
            if std::mem::take(&mut clear_after_frame) {
                for words in ["cmd-a", "backspace"] {
                    if let Ok(keystroke) = keystroke_of_words(words, cx) {
                        let _ = window.update(cx, |_, window, cx| window.dispatch_keystroke(keystroke, cx));
                    }
                }
            }
            // The next beat of the display after this frame: a frame that took longer than a beat makes the display wait for the one after it.
            while next_frame <= ended {
                next_frame += FRAME_EVERY;
            }
        }
    }
    crate::scrollsave::write_where_asked(false);
    let (writes, held, slow) = window_writes::take();
    let of = |pick: fn(&Shown) -> f64| shown.iter().map(pick).collect::<Vec<f64>>();
    let (whole, waited, key, frame_of_key) = (of(|s| s.whole), of(|s| s.waited), of(|s| s.key), of(|s| s.frame));
    let summary = format!(
        "keys={} p50={:.2} p95={:.2} p99={:.2} max={:.2} waited_p50={:.2} waited_p99={:.2} waited_max={:.2} key_p50={:.2} key_p99={:.2} key_max={:.2} frame_of_key_p50={:.2} frame_of_key_p99={:.2} frames={} frame_p50={:.2} frame_p95={:.2} frame_p99={:.2} frame_max={:.2} {} busy_ms_per_s={:.1} drafts={} thread_writes={} thread_write_ms={:.1} slow_writes={} slow_write_max_ms={:.1}",
        shown.len(),
        percentile(&whole, 50.0),
        percentile(&whole, 95.0),
        percentile(&whole, 99.0),
        percentile(&whole, 100.0),
        percentile(&waited, 50.0),
        percentile(&waited, 99.0),
        percentile(&waited, 100.0),
        percentile(&key, 50.0),
        percentile(&key, 99.0),
        percentile(&key, 100.0),
        percentile(&frame_of_key, 50.0),
        percentile(&frame_of_key, 99.0),
        frames.len(),
        percentile(&frames, 50.0),
        percentile(&frames, 95.0),
        percentile(&frames, 99.0),
        percentile(&frames, 100.0),
        late_words(&frames, " "),
        (thread_cpu_ms() - cpu_began) / seconds,
        if drafts_here { "sync" } else { "later" },
        writes,
        held.as_secs_f64() * 1000.0,
        slow.len(),
        slow.iter().map(|(_, took, _)| took.as_secs_f64() * 1000.0).fold(0.0, f64::max)
    );
    let mut text = format!("{summary}\nkey\tdue_ms\twaited_ms\tkey_ms\tframe_ms\twhole_ms\n");
    for (at, key) in shown.iter().enumerate() {
        text.push_str(&format!("{at}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\n", key.due_at, key.waited, key.key, key.frame, key.whole));
    }
    if let Err(error) = std::fs::write(&path, text) {
        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(std::path::Path::new(&path), &error));
    }
    let mut writes_text = String::from("at_ms\tms\tfile\n");
    for (began, took, name) in &slow {
        writes_text.push_str(&format!("{:.1}\t{:.1}\t{name}\n", ms(start, *began), took.as_secs_f64() * 1000.0));
    }
    let _ = std::fs::write(format!("{path}.io"), writes_text);
}

/// One frame of an open: when it began (since the start), what it cost, and what the Thread said of itself after it.
struct Beat {
    at: f64,
    cost: f64,
    items: usize,
    ready: bool,
    working: bool,
    state: String,
}

pub(super) async fn open(args: &str, window: &AnyWindowHandle, shell: &WeakEntity<Shell>, cx: &mut gpui_kit::AsyncApp) {
    let mut parts = args.splitn(3, ' ');
    let limit = Duration::from_millis(parts.next().and_then(|word| word.parse::<u64>().ok()).unwrap_or(60_000));
    let path = parts.next().map_or_else(|| script_file("cursio-open.txt"), str::to_string);
    let line = parts.next().and_then(|rest| rest.trim().strip_prefix("chatstart ")).map(|line| line.trim().to_string());
    let (began, cpu_began) = (Instant::now(), thread_cpu_ms());
    if let Some(line) = line {
        let _ = window.update(cx, |_, window, cx| {
            if let Some(workspace) = front(shell, cx) {
                workspace.update(cx, |workspace, cx| workspace.start_chat_here(&line, window, cx));
            }
        });
    }
    let mut beats: Vec<Beat> = Vec::new();
    let mut ready_at: Option<f64> = None;
    let mut after_ready = 0;
    loop {
        let frame_began = Instant::now();
        draw_now(window, cx);
        let frame_ended = Instant::now();
        let status = shell.read_with(cx, |shell, cx| shell.workspace().and_then(|ws| ws.read(cx).chat_bench_state(cx))).ok().flatten();
        let (ready, working, items, state) = status.unwrap_or((false, false, 0, "none".to_string()));
        let at = ms(began, frame_began);
        beats.push(Beat { at, cost: ms(frame_began, frame_ended), items, ready, working, state });
        if ready && !working && items > 0 {
            ready_at.get_or_insert(at);
            after_ready += 1;
            // Three frames more: the swap of the preview for the history is drawn, and the Thread comes to rest.
            if after_ready > 3 {
                break;
            }
        }
        if began.elapsed() >= limit {
            eprintln!("cursio: bench open timed out after {} ms", limit.as_millis());
            break;
        }
        cx.background_executor().timer(Duration::from_millis(16)).await;
    }
    let first_row = beats.iter().find(|beat| beat.items > 0).map(|beat| beat.at);
    let costs: Vec<f64> = beats.iter().map(|beat| beat.cost).collect();
    let (mut max_period, mut max_period_at) = (0.0f64, 0.0f64);
    for pair in beats.windows(2) {
        let period = pair[1].at - pair[0].at;
        if period > max_period {
            (max_period, max_period_at) = (period, pair[1].at);
        }
    }
    let last = beats.last();
    let summary = format!(
        "first_row_ms={} ready_ms={} wall_ms={:.1} frames={} frame_p50={:.2} frame_p99={:.2} frame_max={:.2} max_period_ms={max_period:.1} max_period_at_ms={max_period_at:.1} items={} busy_ms={:.1} rss_mb={:.0}",
        first_row.map_or("none".to_string(), |at| format!("{at:.1}")),
        ready_at.map_or("none".to_string(), |at| format!("{at:.1}")),
        ms(began, Instant::now()),
        beats.len(),
        percentile(&costs, 50.0),
        percentile(&costs, 99.0),
        percentile(&costs, 100.0),
        last.map_or(0, |beat| beat.items),
        thread_cpu_ms() - cpu_began,
        current_rss_bytes() as f64 / (1024.0 * 1024.0)
    );
    let mut text = format!("{summary}\nt_ms\tframe_ms\titems\tready\tworking\tstate\n");
    for beat in &beats {
        text.push_str(&format!("{:.1}\t{:.2}\t{}\t{}\t{}\t{}\n", beat.at, beat.cost, beat.items, beat.ready, beat.working, beat.state.replace('\t', " ").replace('\n', " ")));
    }
    if let Err(error) = std::fs::write(&path, text) {
        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(std::path::Path::new(&path), &error));
    }
}
