//! How long the window's thread is held by what a person does in a Thread that holds a great deal: twenty thousand rows, a message of five megabytes, a table of ten
//! thousand rows, a block of ten thousand lines. A hold is one stretch of work that the thread does without going back to its loop: what an event that the window is told
//! costs to take in, the tasks that run between two frames, a frame, the handler of a wheel, a drag or a key. The rows say the longest of those and the sum for each thing that
//! a person does, and what the program holds after it.
//!
//! This is a tool, not a check: nothing is asserted and nothing is made unless `CURSIO_BIG_TSV` names the file that the rows are added to (a test run does not pay for it).
//! A time is not a fact a test can hold, so it pins nothing; it says where to look. The window of a unit test has a stand-in text system that shapes no glyph, so what a frame
//! costs here is the cost of the rows, the layout and the lists, and never more than the real frame costs. Run each case by its name, alone, so that what the program holds is its own:
//! `CURSIO_BIG_TSV=/tmp/big.tsv cargo test --release --features offscreen big_case_markdown -- --nocapture`.

use super::composer_and_bar::frames_of;
use super::long_thread_counts::{Line, Watch, measure};
use super::long_thread_tests::{COMMON, NEEDLE, after_the_history, before_the_history, history_batches, shape_of};
use super::scroll_scan::*;
use super::*;
use crate::acp::Detail;
use crate::chat_ui::code_blocks::{SaidCache, ensure_said};
use crate::testkit::holds::{Holds, Table, asked, ms, size_of};
use std::time::Instant;

/// One frame of a screen: the clocks go on and the tasks that were waiting run (a hold of their own), then the window draws (another). The longest of the two is what a person waits.
fn frame(cx: &mut TestAppContext, opened: &Opened, tasks: &mut Holds, drawn: &mut Holds) {
    tasks.time(|| opened.pass(cx, FRAME));
    drawn.time(|| {
        cx.update_window(opened.handle, |_, window, cx| {
            opened.view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    });
}

/// `frames` frames; the holds of the frames, and of the tasks between them, as one.
fn frames_run(cx: &mut TestAppContext, opened: &Opened, frames: usize) -> Holds {
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    for _ in 0..frames {
        frame(cx, opened, &mut tasks, &mut drawn);
    }
    tasks.with(drawn)
}

/// `frames` frames, each counted on its own (`long_thread_counts::measure`): what it took, what it asked the allocator for and in
/// which part of the window's work, how many rows the list was asked for, how often the list was changed and how many notices were
/// given. A frame that costs more than the others says why. The holds of all of them are returned as `frames_run` returns them.
fn counted_frames(cx: &mut TestAppContext, opened: &Opened, table: &Table, label: &str, frames: usize) -> Holds {
    let watch = Watch::new(cx, opened);
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    for at in 0..frames {
        let (mut task, mut draw) = (Holds::default(), Holds::default());
        let cost = measure(cx, opened, &watch, |cx| frame(cx, opened, &mut task, &mut draw));
        let line = Line { op: "frame", turns: 0, per: 1, cost };
        table.note(
            &format!("{label}_{at}"),
            format!(
                "tasks {:.1} ms, draw {:.1} ms; {} requests, {:.1} MB; rows asked {}; list edits {}; notices {}; {}",
                task.longest,
                draw.longest,
                cost.asked.requests,
                cost.asked.bytes as f64 / 1_048_576.0,
                cost.rows_asked,
                cost.list_edits,
                cost.notified,
                line.parts()
            ),
        );
        tasks = tasks.with(task);
        drawn = drawn.with(draw);
    }
    tasks.with(drawn)
}

/// What the window is told, and the frame drawn after it: the holds of taking it in and of the frame.
fn tell(cx: &mut TestAppContext, opened: &Opened, told: Vec<Event>, taken: &mut Holds, drawn: &mut Holds) {
    cx.update_window(opened.handle, |_, window, cx| {
        taken.time(|| {
            opened.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            opened.view.update(cx, |view, cx| view.sync(cx));
        });
        drawn.time(|| window.render_frame(cx));
    })
    .expect("the window is open");
}

fn open_thread(cx: &mut TestAppContext) -> Opened {
    let scene = Scene { name: "big", history: Vec::new(), later: Vec::new(), front: true, find: false };
    scene.open_grouped(cx, BIG)
}

fn resize_to(cx: &mut TestAppContext, opened: &Opened, (width, height): (f32, f32)) {
    cx.update_window(opened.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
}

/// The wheel moves the list `notches` times by `points`; each move is followed by one frame. The handler is one hold and the frame another.
fn scroll_by(cx: &mut TestAppContext, opened: &Opened, hand: Wheel, moves: usize) -> (Holds, Holds) {
    let (mut handler, mut tasks, mut drawn) = (Holds::default(), Holds::default(), Holds::default());
    for _ in 0..moves {
        let at = opened.read(cx);
        let at = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
        handler.time(|| {
            cx.update_window(opened.handle, |_, window, cx| window.dispatch_event(hand.event(at), cx)).expect("the window is open");
        });
        frame(cx, opened, &mut tasks, &mut drawn);
    }
    (handler, tasks.with(drawn))
}

/// The rows in sight are selected from the first to the last, and the selection is copied with the key of Copy: the drag, and the copy.
fn select_and_copy(cx: &mut TestAppContext, opened: &Opened) -> (Holds, Holds, usize) {
    cx.update(crate::app::bind_keys);
    let (mut dragged, mut copied) = (Holds::default(), Holds::default());
    let said: Vec<(f32, f32, f32, f32)> = cx
        .update_window(opened.handle, |_, window, cx| {
            let boxes = frames_of(window, cx);
            let mut said: Vec<(f32, f32, f32, f32)> = boxes.iter().filter(|(name, _)| name.starts_with("chat-said-")).map(|(_, at)| *at).collect();
            said.sort_by(|one, other| one.1.total_cmp(&other.1));
            said
        })
        .expect("the window is open");
    let (Some(top), Some(bottom)) = (said.first().copied(), said.last().copied()) else { return (dragged, copied, 0) };
    dragged.time(|| {
        cx.update_window(opened.handle, |_, window, cx| {
            window.drag(
                gpui_kit::point(px(top.0 + 8.0), px(top.1 + 6.0)),
                gpui_kit::point(px(bottom.0 + bottom.2 - 8.0), px(bottom.1 + bottom.3 - 6.0)),
                cx,
            );
        })
        .expect("the window is open");
    });
    frames_run(cx, opened, 2);
    copied.time(|| {
        cx.update_window(opened.handle, |_, window, cx| {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
            window.press(&crate::testkit::chords::secondary("c"), cx);
        })
        .expect("the window is open");
    });
    let bytes = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()).map_or(0, |text| text.len()));
    (dragged, copied, bytes)
}

/// What a person does in a Thread that is long or has something very large in it: the same things for every case, each timed by its holds.
fn interactions(cx: &mut TestAppContext, opened: &Opened, table: &Table, common: &str, rare: &str) {
    let (handle, view, terminal) = (opened.handle, opened.view.clone(), opened.terminal.clone());
    opened.to_the_end(cx);

    // A frame of a Thread at rest, as the screen asks for it.
    table.put("frame_at_rest", frames_run(cx, opened, 8));

    // The hand moves the list: a notch of a wheel, ten of them one after the other, and the long fling of a trackpad.
    let (handler, frames) = scroll_by(cx, opened, Wheel::Notch, 1);
    table.put("wheel_notch_handler", handler);
    table.put("wheel_notch_frame", frames);
    let (handler, frames) = scroll_by(cx, opened, Wheel::Pixels(80.0), 30);
    table.put("scroll_30_steps_up_handler", handler);
    table.put("scroll_30_steps_up_frame", frames);
    let (handler, frames) = scroll_by(cx, opened, Wheel::Pixels(-600.0), 30);
    table.put("fling_30_screens_handler", handler);
    table.put("fling_30_screens_frame", frames);

    // The jump to the end, to the first message and the arrow that takes the reader down.
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    let mut jump = Holds::default();
    jump.time(|| {
        cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx))));
    });
    for _ in 0..40 {
        frame(cx, opened, &mut tasks, &mut drawn);
    }
    table.put("jump_to_the_end_call", jump);
    table.put("jump_to_the_end_frames", tasks.with(drawn));
    let items = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    let mut jump = Holds::default();
    jump.time(|| cx.update(|cx| view.update(cx, |view, cx| view.glide_to(0, cx))));
    for _ in 0..40 {
        frame(cx, opened, &mut tasks, &mut drawn);
    }
    table.put("jump_to_the_first_message_call", jump);
    table.put("jump_to_the_first_message_frames", tasks.with(drawn));
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    let mut jump = Holds::default();
    jump.time(|| cx.update(|cx| view.update(cx, |view, cx| view.glide_to(items.saturating_sub(1), cx))));
    for _ in 0..40 {
        frame(cx, opened, &mut tasks, &mut drawn);
    }
    table.put("jump_to_the_last_message_call", jump);
    table.put("jump_to_the_last_message_frames", tasks.with(drawn));
    opened.to_the_end(cx);

    // Find in the Thread: the strip opens, a word that is everywhere is typed, then a word that is nowhere much, the next hit is asked for, the strip shuts.
    let mut open = Holds::default();
    open.time(|| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_find(window, cx))).expect("the window is open");
    });
    table.put("find_open_call", open);
    table.put("find_open_frames", frames_run(cx, opened, 8));
    for (word, name) in [(common, "find_type_a_word_every_row_has"), (rare, "find_type_a_word_one_row_has")] {
        let mut typed = Holds::default();
        typed.time(|| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.find_field.update(cx, |field, cx| field.clear(window, cx));
                    view.find_type(word, window, cx);
                    view.find_changed(cx);
                });
            })
            .expect("the window is open");
        });
        table.put(&format!("{name}_call"), typed);
        table.put(&format!("{name}_frames"), frames_run(cx, opened, 40));
        table.note(&format!("{name}_hits"), cx.update(|cx| view.read(cx).find.count()));
        let mut stepped = Holds::default();
        for _ in 0..5 {
            stepped.time(|| cx.update(|cx| view.update(cx, |view, cx| view.find_step(true, cx))));
        }
        table.put(&format!("{name}_next_hit_call"), stepped);
        table.put(&format!("{name}_next_hit_frames"), frames_run(cx, opened, 40));
    }
    let mut shut = Holds::default();
    shut.time(|| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_find(window, cx))).expect("the window is open");
    });
    table.put("find_close_call", shut);
    table.put("find_close_frames", frames_run(cx, opened, 8));
    opened.to_the_end(cx);

    // The rows in sight are selected and the selection is copied.
    let (dragged, copied, bytes) = select_and_copy(cx, opened);
    table.put("select_in_sight_drag", dragged);
    table.put("select_in_sight_copy", copied);
    table.note("selected_bytes", bytes);
    table.put("after_select_frames", frames_run(cx, opened, 8));

    // The pane is made narrow and wide again: every row is laid out again.
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    let mut sized = Holds::default();
    for pane in [(SMALL.0, BIG.1), BIG] {
        sized.time(|| resize_to(cx, opened, pane));
        for _ in 0..4 {
            frame(cx, opened, &mut tasks, &mut drawn);
        }
    }
    table.put("resize_twice_call", sized);
    table.put("resize_twice_frames", tasks.with(drawn));
    opened.to_the_end(cx);

    // The agent answers while all of that is in the Thread: a word at a time into a new last row.
    let (mut taken, mut drawn, mut tasks) = (Holds::default(), Holds::default(), Holds::default());
    tell(cx, opened, vec![user("And now the rest"), Event::Started, said("First words of an answer ".into(), true)], &mut taken, &mut drawn);
    opened.settle(cx, 300);
    let (mut taken, mut drawn) = (Holds::default(), Holds::default());
    for k in 0..30 {
        tasks.time(|| opened.pass(cx, FRAME));
        tell(cx, opened, vec![said(format!("token{k} "), false)], &mut taken, &mut drawn);
    }
    table.put("a_word_arrives_taking_in", taken);
    table.put("a_word_arrives_frame", drawn);
    tell(cx, opened, vec![done()], &mut Holds::default(), &mut Holds::default());
    opened.settle(cx, 600);

    // A key in the field of the message while the Thread is this long.
    let mut keys = Holds::default();
    let mut key_frames = Holds::default();
    for letter in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        keys.time(|| {
            cx.update_window(handle, |_, window, cx| window.input(letter, cx)).expect("the window is open");
        });
        key_frames.time(|| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
            })
            .expect("the window is open");
        });
    }
    table.put("type_8_keys_handler", keys);
    table.put("type_8_keys_frame", key_frames);
}

// ---- the cases ---------------------------------------------------------------------------------------------------------------------------

/// A paragraph of prose, no two alike.
fn prose(n: usize, k: usize) -> String {
    let words = 30 + (n * 7 + k * 3) % 25;
    let said: Vec<String> = (0..words).map(|word| format!("word{}", (n * 11 + k * 5 + word) % 211)).collect();
    format!("{COMMON} step {n} part {k}: {}", said.join(" "))
}

/// A message of about `bytes` bytes in the shapes of an answer: headings, paragraphs, a list with a bit of code and a link in it.
fn markdown_of(bytes: usize) -> String {
    let mut text = String::with_capacity(bytes + 2048);
    let mut n = 0;
    while text.len() < bytes {
        text.push_str(&format!(
            "## Section {n}\n\n{}\n\n{}\n\n- first point of {n}, with `code_{n}` in it\n- second point of {n}, **bold** and _italic_\n- third point with a [link](https://example.com/{n})\n\n",
            prose(n, 0),
            prose(n, 1)
        ));
        if n == 17 {
            text.push_str(&format!("The {NEEDLE} is the one word that no other section says.\n\n"));
        }
        n += 1;
    }
    text
}

fn table_of(rows: usize) -> String {
    let mut text = String::from("| id | name | kind | size | note |\n|---:|---|---|---:|---|\n");
    for n in 0..rows {
        text.push_str(&format!("| {n} | {COMMON}_{n} | {} | {} | a few words about row {n} |\n", ["list", "map", "set", "queue"][n % 4], n * 7 % 1000));
        if n == 17 {
            text.push_str(&format!("| 17b | {NEEDLE} | the one | 1 | only row with it |\n"));
        }
    }
    text
}

fn code_of(lines: usize) -> String {
    let mut text = String::from("```rust\n");
    for n in 0..lines {
        text.push_str(&format!("    let step_{n} = rows.iter().filter(|row| row.height > {n}.0).count(); // {COMMON} line {n}\n"));
        if n == 17 {
            text.push_str(&format!("    let {NEEDLE} = 1;\n"));
        }
    }
    text.push_str("```\n");
    text
}

/// A Thread whose one answer is `text`, told as a session that is loaded tells it: the question, the answer, the end of the turn.
fn one_big_answer(cx: &mut TestAppContext, case: &str, text: String, common: &str) {
    let table = Table::new(case);
    let opened = open_thread(cx);
    table.note("message_bytes", text.len());
    let (mut taken, mut drawn) = (Holds::default(), Holds::default());
    let before = Instant::now();
    tell(cx, &opened, vec![user("Show me all of it")], &mut taken, &mut drawn);
    tell(cx, &opened, vec![Event::Started, said(text, true), done()], &mut taken, &mut drawn);
    table.note("load_wall_ms", format!("{:.1}", ms(before)));
    table.put("load_taking_in", taken);
    table.put("load_first_frame", drawn);
    table.put("frames_after_load", counted_frames(cx, &opened, &table, "frame_after_load", 14));
    table.note("rows_built_after_load", cx.update(|cx| opened.view.read(cx).rows.len()));
    interactions(cx, &opened, &table, common, NEEDLE);
}

/// A Thread whose one answer is `text`, as a session that is loaded gives it: the history comes between the words that say that it is
/// loading and the words that say that it is there, so the answer is in view as it stands and is not paced.
fn one_big_answer_loaded(cx: &mut TestAppContext, case: &str, text: String, common: &str) {
    let table = Table::new(case);
    let opened = open_thread(cx);
    table.note("message_bytes", text.len());
    let (mut taken, mut drawn) = (Holds::default(), Holds::default());
    let before = Instant::now();
    tell(cx, &opened, before_the_history(4), &mut taken, &mut drawn);
    tell(cx, &opened, vec![user("Show me all of it"), Event::Started, said(text, true), done()], &mut taken, &mut drawn);
    tell(cx, &opened, after_the_history(4), &mut taken, &mut drawn);
    table.note("load_wall_ms", format!("{:.1}", ms(before)));
    table.put("load_taking_in", taken);
    table.put("load_first_frame", drawn);
    table.put("frames_after_load", counted_frames(cx, &opened, &table, "frame_after_load", 14));
    table.note("rows_built_after_load", cx.update(|cx| opened.view.read(cx).rows.len()));
    table.note("pace_is_idle_after_load", cx.update(|cx| opened.view.read(cx).reveal.is_idle()));
    interactions(cx, &opened, &table, common, NEEDLE);
}

#[gpui_kit::test]
fn big_case_markdown_message(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let kb = size_of("CURSIO_BIG_MARKDOWN_KB", 5 * 1024);
    one_big_answer(cx, &format!("markdown_{kb}kb"), markdown_of(kb * 1024), "word7");
}

/// The same message, in a Thread that is opened on a session that holds it (the answer is not paced).
#[gpui_kit::test]
fn big_case_markdown_message_loaded(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let kb = size_of("CURSIO_BIG_MARKDOWN_KB", 5 * 1024);
    one_big_answer_loaded(cx, &format!("markdown_loaded_{kb}kb"), markdown_of(kb * 1024), "word7");
}

/// What it costs to cut a long answer into its blocks once, cold, as the Thread does when it is told the answer: the first read, and the
/// read of the same text again (the entry is there and is known by a hash of the text).
#[test]
fn big_case_markdown_one_read() {
    if !asked() {
        return;
    }
    let kb = size_of("CURSIO_BIG_MARKDOWN_KB", 5 * 1024);
    let text = markdown_of(kb * 1024);
    let table = Table::new(&format!("markdown_one_read_{kb}kb"));
    table.note("message_bytes", text.len());
    for (name, writing) in [("over", false), ("being_written", true)] {
        let cache = SaidCache::default();
        if writing {
            cache.set_writing(Some(0));
        }
        let mut cold = Holds::default();
        let entry = cold.time(|| ensure_said(&cache, 0, &text));
        table.put(&format!("answer_{name}_first_read"), cold);
        table.note(&format!("answer_{name}_blocks"), entry.blocks.len());
        let mut again = Holds::default();
        again.time(|| ensure_said(&cache, 0, &text));
        table.put(&format!("answer_{name}_the_same_text_read_again"), again);
    }
}

/// A message that comes as an answer does while the agent writes it: in pieces, each taken in and drawn at once, the clock going on
/// between them. What a piece costs is said for each quarter of the pieces, which is where a cost that grows with the length of the
/// message shows.
#[gpui_kit::test]
fn big_case_markdown_streamed(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let kb = size_of("CURSIO_BIG_STREAM_KB", 512);
    let piece = size_of("CURSIO_BIG_STREAM_PIECE", 2048);
    let text = markdown_of(kb * 1024);
    let table = Table::new(&format!("markdown_streamed_{kb}kb"));
    table.note("message_bytes", text.len());
    table.note("piece_bytes", piece);
    let opened = open_thread(cx);
    tell(cx, &opened, vec![user("Show me all of it"), Event::Started], &mut Holds::default(), &mut Holds::default());
    let quarter = text.len() / 4 + 1;
    let mut parts: [(Holds, Holds, Holds); 4] = Default::default();
    let mut at = 0;
    while at < text.len() {
        let mut end = (at + piece).min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        let (tasks, taken, drawn) = &mut parts[at / quarter];
        tasks.time(|| opened.pass(cx, FRAME));
        tell(cx, &opened, vec![said(text[at..end].to_string(), at == 0)], taken, drawn);
        at = end;
    }
    for (number, (tasks, taken, drawn)) in parts.into_iter().enumerate() {
        table.put(&format!("stream_quarter_{}_clock_goes_on", number + 1), tasks);
        table.put(&format!("stream_quarter_{}_taking_in", number + 1), taken);
        table.put(&format!("stream_quarter_{}_frame", number + 1), drawn);
    }
    let (mut ended_taken, mut ended_drawn) = (Holds::default(), Holds::default());
    tell(cx, &opened, vec![done()], &mut ended_taken, &mut ended_drawn);
    table.put("stream_the_turn_ends", ended_taken.with(ended_drawn));
    table.put("frames_after_the_stream", counted_frames(cx, &opened, &table, "frame_after_the_stream", 14));
}

#[gpui_kit::test]
fn big_case_table_in_a_message(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let rows = size_of("CURSIO_BIG_TABLE_ROWS", 10_000);
    one_big_answer(cx, &format!("table_{rows}rows"), format!("Here is the table:\n\n{}\nAnd a word after it.", table_of(rows)), "kind");
}

#[gpui_kit::test]
fn big_case_code_block_in_a_message(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let lines = size_of("CURSIO_BIG_CODE_LINES", 10_000);
    one_big_answer(cx, &format!("code_{lines}lines"), format!("Here is the code:\n\n{}\nAnd a word after it.", code_of(lines)), "rows");
}

#[gpui_kit::test]
fn big_case_thread_of_many_rows(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let turns = size_of("CURSIO_BIG_TURNS", 3_000);
    let table = Table::new(&format!("thread_{turns}turns"));
    let opened = open_thread(cx);
    let batches = history_batches(turns);
    let events: usize = batches.iter().map(Vec::len).sum();
    let (mut taken, mut drawn) = (Holds::default(), Holds::default());
    let before = Instant::now();
    tell(cx, &opened, before_the_history(events), &mut taken, &mut drawn);
    for batch in batches {
        tell(cx, &opened, batch, &mut taken, &mut drawn);
    }
    tell(cx, &opened, after_the_history(events), &mut taken, &mut drawn);
    table.note("load_wall_ms", format!("{:.1}", ms(before)));
    table.put("load_taking_in_per_batch", taken);
    table.put("load_frame_per_batch", drawn);
    table.put("frames_after_load", frames_run(cx, &opened, 14));
    let shape = cx.update(|cx| shape_of(opened.terminal.read(cx).chat().expect("a conversation"), turns, events));
    table.note("items", shape.items);
    table.note("events", shape.events);
    table.note("rows_built_after_load", cx.update(|cx| opened.view.read(cx).rows.len()));
    interactions(cx, &opened, &table, COMMON, NEEDLE);

    // A Thread that nobody looks at lies in a file of its own and is read back, all of it, by the first look at it (`chat::Rows`): the thread that files and the thread that looks are the
    // window's own, so the filing and the reading back are holds of it.
    let items: Vec<crate::chat::Item> = cx.update(|cx| opened.terminal.read(cx).chat().map(|log| log.items.iter().cloned().collect()).unwrap_or_default());
    let scratch = crate::testkit::scratch::Scratch::new("big-case-rows");
    let mut rows = crate::chat::Rows::new(items);
    table.note("rows_to_file", rows.len());
    let mut filing = Holds::default();
    filing.time(|| rows.file_away(scratch.path()).expect("the rows are filed"));
    table.put("the_rows_are_filed", filing);
    let mut reading = Holds::default();
    let looked = reading.time(|| rows.iter().count());
    table.put("the_first_look_reads_the_rows_back", reading);
    table.note("rows_read_back", looked);

    // The whole Thread is copied as Markdown or kept as a file: the document is made on the window's thread from every row.
    let mut copied = Holds::default();
    let markdown = copied.time(|| crate::chat::export::thread_markdown("The agent", &rows));
    table.put("copy_the_whole_thread_as_markdown", copied);
    table.note("markdown_bytes", markdown.len());
    let mut kept = Holds::default();
    let file = kept.time(|| cx.update(|cx| opened.terminal.read(cx).chat().and_then(|log| crate::chat::thread_file::to_json(log, "A long Thread", "/work"))));
    table.put("export_the_whole_thread_as_a_file", kept);
    table.note("thread_file_bytes", file.map_or(0, |text| text.len()));
}

/// What a command printed: `count` lines of about a hundred bytes each.
fn printed_lines(count: usize) -> Vec<Detail> {
    (0..count).map(|k| Detail::Output(format!("{:<96}{:04}", format!("test {COMMON}_{k} ... ok, took {}ms", k % 977), k % 10_000))).collect()
}

/// A command that printed a great deal: the program files all of it, and tells the window the part that one event holds and the file (`acp::transcript`), as it does for a command
/// of any length. The window reads from the file the rows that a card sets, and the card is opened to them.
#[gpui_kit::test]
fn big_case_tool_output(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let megabytes = size_of("CURSIO_BIG_TOOL_MB", 50);
    let table = Table::new(&format!("tool_output_{megabytes}mb"));
    let count = megabytes * 1024 * 1024 / 101;
    let printed = printed_lines(count);
    table.note("lines_printed", count);
    let mut filing = Holds::default();
    let filed = filing.time(|| crate::chat::filed_output::file_away(&printed));
    table.put("the_program_files_all_of_it_this_is_not_the_windows_thread", filing);
    let Some((name, lines)) = filed else {
        table.note("filed", "the lines could not be filed");
        return;
    };
    let mut told_lines: Vec<Detail> = printed[..200].to_vec();
    told_lines.push(Detail::Left(count - 400));
    told_lines.extend_from_slice(&printed[count - 200..]);
    let (id, title) = ("big-1", "cargo test --all");
    let mut reading = Holds::default();
    let rows = reading.time(|| crate::chat::filed_output::whole_of_file(&name, lines));
    table.put("the_rows_of_a_card_are_read_from_the_file", reading);
    table.note("rows_a_card_sets", rows.as_ref().map_or(0, Vec::len));

    let opened = open_thread(cx);
    let (mut taken, mut drawn) = (Holds::default(), Holds::default());
    tell(cx, &opened, vec![user("Run all the tests"), Event::Started], &mut taken, &mut drawn);
    let told = vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: printed[count - 3..].to_vec(), stopped: false },
        Event::Output { id: id.into(), lines: told_lines },
        Event::Filed { id: id.into(), name: name.clone(), lines },
        said("It printed a great deal, and all of it passed.".into(), true),
        done(),
    ];
    // What the program had in hand is let go: what is held from here on is what the window keeps.
    drop(printed);
    let (mut taken, mut drawn) = (Holds::default(), Holds::default());
    tell(cx, &opened, told, &mut taken, &mut drawn);
    table.put("the_call_is_told_taking_in", taken);
    table.put("the_call_is_told_frame", drawn);
    opened.settle(cx, 600);
    opened.to_the_end(cx);
    table.put("frame_at_rest_with_the_card_shut", frames_run(cx, &opened, 8));

    // The card is opened, then opened to all of its lines.
    let view = opened.view.clone();
    let mut pressed = Holds::default();
    pressed.time(|| cx.update(|cx| view.update(cx, |view, cx| view.toggle("tool-1", 1, cx))));
    table.put("open_the_card_call", pressed);
    table.put("open_the_card_frames", frames_run(cx, &opened, 8));
    let mut pressed = Holds::default();
    pressed.time(|| cx.update(|cx| view.update(cx, |view, cx| view.toggle("all-1", 1, cx))));
    table.put("open_the_card_to_all_its_lines_call", pressed);
    table.put("open_the_card_to_all_its_lines_frames", frames_run(cx, &opened, 8));
    table.put("frame_at_rest_with_the_card_open_to_all", frames_run(cx, &opened, 8));
    interactions(cx, &opened, &table, COMMON, NEEDLE);
    let _ = std::fs::remove_file(crate::config::data_dir().join("tool-output").join(&name));
}
