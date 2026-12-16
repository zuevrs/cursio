//! How a very large message enters a Thread: what each stage of taking it in costs the window's thread, and what the Thread holds after it.
//!
//! The words of an answer reach the window as events of at most 16 KiB (`acp::engine::MOST_PIECE`), a chunk of them at a time (`Terminal::flush_incoming_within`: 32 events or 256 KiB),
//! each chunk followed by the list being set (`ChatView::sync`) and its follows, and a frame. A message of five megabytes is so some three hundred events and twenty chunks.
//! An event of the whole message is also told (a test, a session that was written whole): both ways are here, the stages of each counted by what they ask of the allocator (a count is
//! the same on every machine) and timed (a time says where to look and pins nothing).
//!
//! This is a tool, not a check: nothing is asserted and nothing is made unless `CURSIO_BIG_TSV` names the file that the rows are added to (a test run does not pay for it). Run each case by its name,
//! alone: `CURSIO_BIG_TSV=/tmp/intake.tsv cargo test --release --features offscreen large_intake_whole -- --nocapture`.

use super::long_thread_counts::{Watch, measure};
use super::long_thread_tests::{after_the_history, before_the_history};
use super::scroll_scan::*;
use super::*;
use crate::chat::How;
use crate::chat_ui::code_blocks::cut_costs_tests::{code, markdown, ordinary, unicode};
use crate::testkit::alloc::{self, Phase};
use crate::testkit::holds::{Table, asked, ms, resident, size_of};
use std::time::Instant;

/// How many events and bytes a pane applies before it looks at the clock (`terminal::INBOX_CHUNK`, `INBOX_CHUNK_BYTES`), and the most that an event of words is (`acp::engine::MOST_PIECE`).
const CHUNK_EVENTS: usize = 32;
const CHUNK_BYTES: usize = 256 * 1024;
const PIECE: usize = 16 * 1024;

/// The process's flag for motion, put back where a process starts it when a case ends, well or not (the guard of the window's lock is let go after this one).
struct Calm;

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
        crate::chat_ui::code_blocks::NO_REUSE.with(|flag| flag.set(false));
    }
}

/// The Thread of a case. With `CURSIO_BIG_REDUCED_MOTION=1` the person has asked the system for less motion (as many have): the rows that come do not glide and the words are not paced.
fn open_thread(cx: &mut TestAppContext) -> (Opened, Calm) {
    let scene = Scene { name: "intake", history: Vec::new(), later: Vec::new(), front: true, find: false };
    let opened = scene.open_grouped(cx, BIG);
    let calm = Calm;
    // `CURSIO_BIG_NO_REUSE=1`: an answer that stops being written is cut again for it, as it was before the words were spared that.
    if size_of("CURSIO_BIG_NO_REUSE", 0) > 0 {
        crate::chat_ui::code_blocks::NO_REUSE.with(|flag| flag.set(true));
    }
    if size_of("CURSIO_BIG_REDUCED_MOTION", 0) > 0 {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
    }
    (opened, calm)
}

/// The text in the pieces that the engine tells it in: at most `PIECE` bytes, each ending where a character does, the first of them new.
fn pieces_of(text: &str) -> Vec<Event> {
    let mut told = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let mut end = (at + PIECE).min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        told.push(Event::Said { text: text[at..end].to_string(), fresh: at == 0 });
        at = end;
    }
    told
}

/// The events as the wire holds them: the string that a pane hears (`Incoming::Chat`).
fn wire_of(events: &[Event]) -> Vec<String> {
    events.iter().map(|event| serde_json::to_string(event).expect("an event is JSON")).collect()
}

/// The chunks that the pane's pump applies (`terminal::chunk_length`): up to `CHUNK_EVENTS` events and `CHUNK_BYTES` bytes, the first always.
fn chunks_of(frames: Vec<String>) -> Vec<Vec<String>> {
    let mut chunks: Vec<Vec<String>> = Vec::new();
    let mut bytes = 0;
    for frame in frames {
        let full = chunks.last().is_none_or(|last| last.len() >= CHUNK_EVENTS || (!last.is_empty() && bytes + frame.len() > CHUNK_BYTES));
        if full {
            chunks.push(Vec::new());
            bytes = 0;
        }
        bytes += frame.len();
        chunks.last_mut().expect("a chunk").push(frame);
    }
    chunks
}

// ---- the stages ------------------------------------------------------------------------------------------------------------------------------

/// What a stage cost: the time, the requests and bytes asked of the allocator, the requests of half a megabyte and more (a copy of a text, or a text that grew), what each part of the
/// window's work asked, and the changes that the list was told.
struct Spent {
    took: f64,
    requests: u64,
    mb: f64,
    big: Vec<usize>,
    parts: String,
    edits: u64,
    notices: u32,
    rows_asked: usize,
}

fn stage(cx: &mut TestAppContext, opened: &Opened, watch: &Watch, work: impl FnOnce(&mut TestAppContext)) -> Spent {
    let mut big = Vec::new();
    let began = Instant::now();
    let cost = measure(cx, opened, watch, |cx| {
        let ((), sizes) = alloc::big_asked_in(|| work(cx));
        big = sizes;
    });
    let took = ms(began);
    let parts = Phase::ALL
        .iter()
        .zip(&cost.phases)
        .filter(|(_, asked)| asked.requests > 0)
        .map(|(part, asked)| format!("{}={}/{:.1}", part.name(), asked.requests, asked.bytes as f64 / 1_048_576.0))
        .collect::<Vec<_>>()
        .join(" ");
    Spent { took, requests: cost.asked.requests, mb: cost.asked.bytes as f64 / 1_048_576.0, big, parts, edits: cost.list_edits, notices: cost.notified, rows_asked: cost.rows_asked }
}

impl Spent {
    fn say(&self, table: &Table, what: &str) {
        let big: Vec<String> = self.big.iter().map(|size| format!("{:.1}", *size as f64 / 1_048_576.0)).collect();
        table.note(
            what,
            format!(
                "{:.1} ms; {} requests, {:.1} MB; big [{}]; parts {}; list edits {}; notices {}; rows asked {}",
                self.took,
                self.requests,
                self.mb,
                big.join(" "),
                self.parts,
                self.edits,
                self.notices,
                self.rows_asked
            ),
        );
    }
}

fn frame_of(cx: &mut TestAppContext, opened: &Opened) {
    opened.pass(cx, FRAME);
    cx.update_window(opened.handle, |_, window, cx| {
        opened.view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the pane's pump does with some chunks that it takes in one slice of the clock (`Terminal::flush_incoming_within`): each event is decoded and applied, and the one notice that ends the
/// slice sets the list (the observer of the Thread) and what follows it.
fn hears_slice(cx: &mut TestAppContext, opened: &Opened, slice: Vec<Vec<String>>) {
    cx.update_window(opened.handle, |_, _, cx| {
        opened.terminal.update(cx, |terminal, cx| {
            for chunk in slice {
                terminal.hears_batch(chunk, cx);
            }
        })
    })
    .expect("the window is open");
}

fn hears(cx: &mut TestAppContext, opened: &Opened, frames: Vec<String>) {
    hears_slice(cx, opened, vec![frames]);
}

fn held_mb() -> f64 {
    alloc::held_now() as f64 / 1_048_576.0
}

fn rss_mb() -> f64 {
    resident() as f64 / 1_048_576.0
}

/// What the Thread holds once the glide of the rows that came has let go of them: the clock goes on well past what a row stays part of the end of the list (`glide::STAY`, 700 ms), and two frames follow.
fn settled(cx: &mut TestAppContext, opened: &Opened, watch: &Watch, table: &Table) {
    let later = stage(cx, opened, watch, |cx| {
        opened.pass(cx, std::time::Duration::from_millis(1500));
        frame_of(cx, opened);
        frame_of(cx, opened);
    });
    later.say(table, "two_frames_after_a_while");
    table.note("held_mb_rss_mb_settled", format!("{:.1} {:.0}", held_mb(), rss_mb()));
}

// ---- the cases -------------------------------------------------------------------------------------------------------------------------------

/// The message as ONE event: the wire made of it (a test's cost only), its decode alone, then what the window does with it: decode and apply, the list, the frame.
fn whole(cx: &mut TestAppContext, case: &str, text: String) {
    let table = Table::new(&format!("intake_whole_{case}"));
    table.note("message_bytes", text.len());
    let (opened, _calm) = open_thread(cx);
    let watch = Watch::new(cx, &opened);
    hears(cx, &opened, wire_of(&[user("Show me all of it"), Event::Started]));
    frame_of(cx, &opened);
    let event = Event::Said { text, fresh: true };
    let made = Instant::now();
    let json = serde_json::to_string(&event).expect("an event is JSON");
    table.note("wire_made_by_the_test_ms", format!("{:.1}", ms(made)));
    drop(event);
    let decoded = stage(cx, &opened, &watch, |_| drop(std::hint::black_box(serde_json::from_str::<Event>(&json).expect("an event"))));
    decoded.say(&table, "decode_alone");
    let before = (held_mb(), rss_mb());
    let taken = stage(cx, &opened, &watch, |cx| hears(cx, &opened, vec![json]));
    taken.say(&table, "taking_in_decode_apply_list_follows");
    table.note("held_mb_before_after", format!("{:.1} {:.1}; rss {:.0} {:.0}", before.0, held_mb(), before.1, rss_mb()));
    let first = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
    first.say(&table, "first_frame");
    let rest = stage(cx, &opened, &watch, |cx| {
        for _ in 0..10 {
            frame_of(cx, &opened);
        }
    });
    rest.say(&table, "ten_more_frames");
    let ended = stage(cx, &opened, &watch, |cx| hears(cx, &opened, wire_of(&[Event::Done { how: How::Fine, words: "done".into(), secs: 7 }])));
    ended.say(&table, "turn_ends");
    let after = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
    after.say(&table, "frame_after_the_end");
    table.note("rows", cx.update(|cx| opened.view.read(cx).rows.len()));
    table.note("held_mb_rss_mb_at_end", format!("{:.1} {:.0}", held_mb(), rss_mb()));
    settled(cx, &opened, &watch, &table);
}

/// The message as the engine tells it: in pieces, a chunk at a time, `per_slice` chunks to each look at the list (a pump that is slow takes one chunk in its slice of four milliseconds, one
/// that is quick takes many), each slice followed by a frame. `loading`: it is a session that is loaded (the list waits for the end); `stop`: the turn is stopped when that part of the
/// message has come (a tenth of it, a half), and the person goes on with a short turn.
fn in_pieces(cx: &mut TestAppContext, case: &str, text: String, loading: bool, stop: Option<f64>, per_slice: usize) {
    let table = Table::new(&format!("intake_pieces_{case}"));
    table.note("message_bytes", text.len());
    let told = pieces_of(&text);
    let wire = wire_of(&told);
    let wire_bytes: usize = wire.iter().map(String::len).sum();
    let chunks = chunks_of(wire);
    table.note("events_chunks_per_slice", format!("{} {} {per_slice}; wire bytes {wire_bytes}", told.len(), chunks.len()));
    drop(told);
    drop(text);
    let slices: Vec<Vec<Vec<String>>> = chunks.chunks(per_slice.max(1)).map(<[Vec<String>]>::to_vec).collect();
    drop(chunks);
    let (opened, _calm) = open_thread(cx);
    let watch = Watch::new(cx, &opened);
    if loading {
        hears(cx, &opened, wire_of(&before_the_history(1)));
    }
    hears(cx, &opened, wire_of(&[user("Show me all of it"), Event::Started]));
    frame_of(cx, &opened);
    let before = (held_mb(), rss_mb());
    let total = slices.len();
    let every = size_of("CURSIO_BIG_EVERY_SLICE", 0) > 0;
    let stop_at = stop.map(|part| ((total as f64 * part) as usize).max(1));
    let (mut longest, mut longest_frame, mut sum, mut sum_frames) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut requests, mut mb, mut notices) = (0u64, 0.0f64, 0u32);
    let mut quarters = [(0.0f64, 0.0f64); 4];
    for (at, slice) in slices.into_iter().enumerate() {
        let taken = stage(cx, &opened, &watch, |cx| hears_slice(cx, &opened, slice));
        let drawn = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
        longest = longest.max(taken.took);
        longest_frame = longest_frame.max(drawn.took);
        sum += taken.took;
        sum_frames += drawn.took;
        requests += taken.requests + drawn.requests;
        mb += taken.mb + drawn.mb;
        notices += taken.notices;
        let quarter = (at * 4 / total).min(3);
        quarters[quarter].0 = quarters[quarter].0.max(taken.took);
        quarters[quarter].1 = quarters[quarter].1.max(drawn.took);
        if every {
            let rows = cx.update(|cx| opened.view.read(cx).rows.len());
            table.note(
                &format!("slice_{:02}", at + 1),
                format!(
                    "rows {rows}; held {:.0} MB; taking in {:.0} ms ({} requests, {:.0} MB, rows asked {}, edits {}, notices {}) [{}]; frame {:.0} ms ({} requests, {:.0} MB, rows asked {})",
                    held_mb(),
                    taken.took,
                    taken.requests,
                    taken.mb,
                    taken.rows_asked,
                    taken.edits,
                    taken.notices,
                    taken.parts,
                    drawn.took,
                    drawn.requests,
                    drawn.mb,
                    drawn.rows_asked
                ),
            );
        }
        if at == 0 || at + 1 == total || stop_at == Some(at + 1) {
            taken.say(&table, &format!("slice_{}_taking_in", at + 1));
            drawn.say(&table, &format!("slice_{}_frame", at + 1));
        }
        if stop_at == Some(at + 1) {
            break;
        }
    }
    table.note("slices_longest_taking_in_ms", format!("{longest:.1}"));
    table.note("slices_longest_frame_ms", format!("{longest_frame:.1}"));
    table.note("slices_taking_in_together_ms", format!("{sum:.1}"));
    table.note("slices_frames_together_ms", format!("{sum_frames:.1}"));
    table.note("slices_requests_mb_notices", format!("{requests} {mb:.1} {notices}"));
    table.note("longest_taking_in_by_quarter_ms", quarters.iter().map(|(taking, _)| format!("{taking:.1}")).collect::<Vec<_>>().join(" "));
    table.note("longest_frame_by_quarter_ms", quarters.iter().map(|(_, frame)| format!("{frame:.1}")).collect::<Vec<_>>().join(" "));
    let how = if stop.is_some() { How::Stopped } else { How::Fine };
    let end = stage(cx, &opened, &watch, |cx| {
        let mut told = vec![Event::Done { how, words: "done".into(), secs: 7 }];
        if loading {
            told.extend(after_the_history(2));
        }
        hears(cx, &opened, wire_of(&told));
    });
    end.say(&table, if stop.is_some() { "the_turn_is_stopped" } else { "the_turn_ends" });
    let after = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
    after.say(&table, "frame_after_the_end");
    table.note("held_mb_before_after", format!("{:.1} {:.1}; rss {:.0} {:.0}", before.0, held_mb(), before.1, rss_mb()));
    settled(cx, &opened, &watch, &table);
    if stop.is_some() {
        let next = stage(cx, &opened, &watch, |cx| {
            hears(
                cx,
                &opened,
                wire_of(&[user("And now a short one"), Event::Started, Event::Said { text: ordinary(1), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]),
            )
        });
        next.say(&table, "the_next_short_turn");
        let frame = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
        frame.say(&table, "frame_after_the_next_turn");
    }
    table.note("rows", cx.update(|cx| opened.view.read(cx).rows.len()));
}

/// `count` big messages one after another in one Thread: what each costs to take in, and what the Thread holds after each.
fn repeated(cx: &mut TestAppContext, case: &str, count: usize, make: fn(usize) -> String, bytes: usize) {
    let table = Table::new(&format!("intake_repeated_{case}"));
    let (opened, _calm) = open_thread(cx);
    let watch = Watch::new(cx, &opened);
    frame_of(cx, &opened);
    for turn in 0..count {
        let mut text = make(bytes);
        text.insert_str(0, &format!("Reply number {turn}.\n\n"));
        let chunks = chunks_of(wire_of(&pieces_of(&text)));
        drop(text);
        hears(cx, &opened, wire_of(&[user(&format!("Question {turn}")), Event::Started]));
        let (mut longest, mut sum, mut requests, mut mb) = (0.0f64, 0.0f64, 0u64, 0.0f64);
        let mut frame_longest = 0.0f64;
        for chunk in chunks {
            let taken = stage(cx, &opened, &watch, |cx| hears(cx, &opened, chunk));
            let drawn = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
            longest = longest.max(taken.took);
            frame_longest = frame_longest.max(drawn.took);
            sum += taken.took;
            requests += taken.requests;
            mb += taken.mb;
        }
        let end = stage(cx, &opened, &watch, |cx| hears(cx, &opened, wire_of(&[Event::Done { how: How::Fine, words: "done".into(), secs: 7 }])));
        let after = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
        table.note(
            &format!("turn_{turn}"),
            format!(
                "taking in: longest {longest:.1} ms, together {sum:.1} ms, {requests} requests, {mb:.1} MB; longest frame {frame_longest:.1} ms; the end {:.1} ms ({} requests, {:.1} MB), frame after it {:.1} ms; held {:.1} MB, rss {:.0} MB",
                end.took,
                end.requests,
                end.mb,
                after.took,
                held_mb(),
                rss_mb()
            ),
        );
    }
    table.note("rows", cx.update(|cx| opened.view.read(cx).rows.len()));
}

/// Ordinary answers, as the small controls: what a short answer costs to take in and draw, and what a hundred of them hold.
fn short_replies(cx: &mut TestAppContext, count: usize) {
    let table = Table::new("intake_short_replies");
    let (opened, _calm) = open_thread(cx);
    let watch = Watch::new(cx, &opened);
    frame_of(cx, &opened);
    let (mut sum, mut longest, mut requests, mut mb) = (0.0f64, 0.0f64, 0u64, 0.0f64);
    let (mut frame_sum, mut frame_requests, mut frame_mb) = (0.0f64, 0u64, 0.0f64);
    for turn in 0..count {
        let told = vec![user(&format!("Question {turn}")), Event::Started, Event::Said { text: ordinary(turn), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }];
        let taken = stage(cx, &opened, &watch, |cx| hears(cx, &opened, wire_of(&told)));
        let drawn = stage(cx, &opened, &watch, |cx| frame_of(cx, &opened));
        sum += taken.took;
        longest = longest.max(taken.took);
        requests += taken.requests;
        mb += taken.mb;
        frame_sum += drawn.took;
        frame_requests += drawn.requests;
        frame_mb += drawn.mb;
    }
    let count = count as f64;
    table.note("one_turn_taking_in_ms_mean_longest", format!("{:.2} {longest:.2}", sum / count));
    table.note("one_turn_taking_in_requests_mb_mean", format!("{:.0} {:.3}", requests as f64 / count, mb / count));
    table.note("one_turn_frame_ms_mean", format!("{:.2}", frame_sum / count));
    table.note("one_turn_frame_requests_mb_mean", format!("{:.0} {:.3}", frame_requests as f64 / count, frame_mb / count));
    table.note("held_mb_rss_mb_at_end", format!("{:.1} {:.0}", held_mb(), rss_mb()));
}

// ---- the tests that make the rows -------------------------------------------------------------------------------------------------------------

/// How many chunks a look at the list takes in: what `CURSIO_BIG_SLICE` says, else one.
fn slice() -> usize {
    size_of("CURSIO_BIG_SLICE", 1)
}

fn kb(name: &str, standard: usize) -> usize {
    size_of(name, standard) * 1024
}

#[gpui_kit::test]
fn large_intake_whole_markdown(cx: &mut TestAppContext) {
    if asked() {
        whole(cx, "markdown", markdown(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)));
    }
}

#[gpui_kit::test]
fn large_intake_whole_code(cx: &mut TestAppContext) {
    if asked() {
        whole(cx, "code", code(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)));
    }
}

#[gpui_kit::test]
fn large_intake_whole_unicode(cx: &mut TestAppContext) {
    if asked() {
        whole(cx, "unicode", unicode(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)));
    }
}

#[gpui_kit::test]
fn large_intake_whole_small_control(cx: &mut TestAppContext) {
    if asked() {
        whole(cx, "markdown_20kb", markdown(20 * 1024));
    }
}

#[gpui_kit::test]
fn large_intake_pieces_markdown(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, &format!("markdown_live_x{}", slice()), markdown(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)), false, None, slice());
    }
}

#[gpui_kit::test]
fn large_intake_pieces_markdown_loaded(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, "markdown_loaded", markdown(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)), true, None, slice());
    }
}

#[gpui_kit::test]
fn large_intake_pieces_code(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, &format!("code_live_x{}", slice()), code(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)), false, None, slice());
    }
}

#[gpui_kit::test]
fn large_intake_pieces_unicode(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, &format!("unicode_live_x{}", slice()), unicode(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)), false, None, slice());
    }
}

#[gpui_kit::test]
fn large_intake_pieces_small_control(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, &format!("markdown_200kb_live_x{}", slice()), markdown(200 * 1024), false, None, slice());
    }
}

#[gpui_kit::test]
fn large_intake_stopped_half_way(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, &format!("markdown_stopped_half_x{}", slice()), markdown(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)), false, Some(0.5), slice());
    }
}

#[gpui_kit::test]
fn large_intake_stopped_early(cx: &mut TestAppContext) {
    if asked() {
        in_pieces(cx, &format!("markdown_stopped_tenth_x{}", slice()), markdown(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)), false, Some(0.1), slice());
    }
}

#[gpui_kit::test]
fn large_intake_repeated_markdown(cx: &mut TestAppContext) {
    if asked() {
        repeated(cx, "markdown", size_of("CURSIO_BIG_REPEATS", 4), markdown, kb("CURSIO_BIG_REPEAT_KB", 2 * 1024));
    }
}

#[gpui_kit::test]
fn large_intake_short_replies(cx: &mut TestAppContext) {
    if asked() {
        short_replies(cx, size_of("CURSIO_BIG_SHORT_REPLIES", 100));
    }
}
