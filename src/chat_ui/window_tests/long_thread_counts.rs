//! What each step of the window does costs work, and work is counted here and not timed: the requests that a step makes of the allocator (every copy of a row, a text or a list is
//! one), the bytes they ask for, the rows the list is asked to measure and draw, the changes that are made to the list, and the notices that the Thread, its rows and its list give.
//! A count is the same on every machine and in every run, which a clock is not. The same steps are run at each of the sizes of `long_thread_tests`, and a step whose count grows with the
//! size is a step whose cost grows with how long the Thread is and not with the rows that are in view.
//!
//! `CURSIO_LONG_SIZES` (turns, comma between) makes the table for the sizes it says, and `CURSIO_SCAN_TSV` is the file that its rows are added to.

use super::follow_and_line::hear;
use super::long_thread_tests::*;
use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::rows_asked;
use crate::probe;
use crate::testkit::alloc::{Asked, PHASES, Phase, asked_by_phase, held_now};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

/// How many words come into the last row while it streams.
pub(super) const STREAM: usize = 20;

/// What a step cost. `micros` is for the reader of the table who wants to know where to look first, and is no count: nothing asserts it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cost {
    pub asked: Asked,
    /// What each part of `asked` was (`Phase::ALL` is their order).
    pub phases: [Asked; PHASES],
    pub rows_asked: usize,
    pub list_edits: u64,
    pub notified: u32,
    pub micros: u128,
}

impl Default for Cost {
    fn default() -> Self {
        Cost { asked: Asked::default(), phases: [Asked::default(); PHASES], rows_asked: 0, list_edits: 0, notified: 0, micros: 0 }
    }
}

/// The notices of the Thread, of its rows and of the list, counted as the observers of each hear them.
pub(super) struct Watch {
    notified: Rc<Cell<u32>>,
    _subscriptions: Vec<gpui_kit::Subscription>,
}

impl Watch {
    pub(super) fn new(cx: &mut TestAppContext, opened: &Opened) -> Watch {
        let notified = Rc::new(Cell::new(0));
        let subscriptions = cx.update(|cx| {
            let list = opened.view.read(cx).list.clone();
            let (view_count, terminal_count, list_count) = (notified.clone(), notified.clone(), notified.clone());
            vec![
                cx.observe(&opened.view, move |_, _| view_count.set(view_count.get() + 1)),
                cx.observe(&opened.terminal, move |_, _| terminal_count.set(terminal_count.get() + 1)),
                cx.observe(&list, move |_, _| list_count.set(list_count.get() + 1)),
            ]
        });
        Watch { notified, _subscriptions: subscriptions }
    }
}

/// What `work` cost: the requests it made, what the list was asked and how often it was changed, and the notices that were given while it ran.
pub(super) fn measure(cx: &mut TestAppContext, opened: &Opened, watch: &Watch, work: impl FnOnce(&mut TestAppContext)) -> Cost {
    let list = cx.update(|cx| opened.view.read(cx).list.clone());
    let edits = cx.update(|cx| list.read(cx).generation());
    rows_asked::take();
    watch.notified.set(0);
    let began = Instant::now();
    let ((), phases) = asked_by_phase(|| work(cx));
    let micros = began.elapsed().as_micros();
    let rows_asked = rows_asked::take();
    let list_edits = cx.update(|cx| list.read(cx).generation()) - edits;
    let asked = Asked { bytes: phases.iter().map(|part| part.bytes).sum(), requests: phases.iter().map(|part| part.requests).sum() };
    Cost { asked, phases, rows_asked, list_edits, notified: watch.notified.get(), micros }
}

/// What steps that ran one after another cost together, as the one step that they make.
fn summed(costs: &[Cost]) -> Cost {
    let mut total = Cost::default();
    for cost in costs {
        total.asked = Asked { bytes: total.asked.bytes + cost.asked.bytes, requests: total.asked.requests + cost.asked.requests };
        for (all, part) in total.phases.iter_mut().zip(&cost.phases) {
            *all = Asked { bytes: all.bytes + part.bytes, requests: all.requests + part.requests };
        }
        total.rows_asked += cost.rows_asked;
        total.list_edits += cost.list_edits;
        total.notified += cost.notified;
        total.micros += cost.micros;
    }
    total
}

/// One line of the table: what a step cost at a size, as it was run `per` times (frames, words that streamed, steps).
#[derive(Clone, Debug)]
pub(super) struct Line {
    pub op: &'static str,
    pub turns: usize,
    pub per: usize,
    pub cost: Cost,
}

impl Line {
    /// What each part of the step asked of the allocator for one run of it, as `name=requests/bytes`, the parts that asked nothing left out.
    pub(super) fn parts(&self) -> String {
        let per = self.per.max(1) as u64;
        let said: Vec<String> = Phase::ALL
            .iter()
            .zip(&self.cost.phases)
            .filter(|(_, asked)| asked.requests > 0)
            .map(|(part, asked)| format!("{}={}/{}", part.name(), asked.requests / per, asked.bytes / per))
            .collect();
        said.join(" ")
    }

    /// The counts of the line, each for one run of the step.
    pub(super) fn counts(&self) -> [(&'static str, f64); 5] {
        let per = self.per.max(1) as f64;
        [
            ("requests", self.cost.asked.requests as f64 / per),
            ("bytes", self.cost.asked.bytes as f64 / per),
            ("rows_asked", self.cost.rows_asked as f64 / per),
            ("list_edits", self.cost.list_edits as f64 / per),
            ("notices", f64::from(self.cost.notified) / per),
        ]
    }
}

fn resize_to(cx: &mut TestAppContext, opened: &Opened, (width, height): (f32, f32)) {
    cx.update_window(opened.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
}

/// The rows that are in sight are selected from the first to the last, and the selection is copied: how many bytes of words it took.
fn select_and_copy(cx: &mut TestAppContext, opened: &Opened) -> usize {
    cx.update_window(opened.handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        let mut said: Vec<(f32, f32, f32, f32)> = boxes.iter().filter(|(name, _)| name.starts_with("chat-said-")).map(|(_, at)| *at).collect();
        said.sort_by(|one, other| one.1.total_cmp(&other.1));
        let (Some(top), Some(bottom)) = (said.first().copied(), said.last().copied()) else { return };
        window.drag(
            gpui_kit::point(px(top.0 + 8.0), px(top.1 + 6.0)),
            gpui_kit::point(px(bottom.0 + bottom.2 - 8.0), px(bottom.1 + bottom.3 - 6.0)),
            cx,
        );
    })
    .expect("the window is open");
    opened.frame(cx);
    cx.update_window(opened.handle, |_, window, cx| {
        opened.view.update(cx, |view, cx| view.copy_by_key(window, cx));
        opened.view.read(cx).picked.as_ref().map_or(0, |picked| picked.text.len())
    })
    .expect("the window is open")
}

/// Every step of the table at one size, in the order a reader meets them, and what the Thread holds.
pub(super) fn run_size(cx: &mut TestAppContext, turns: usize) -> (Vec<Line>, Shape, Vec<String>) {
    let scene = Scene { name: "long", history: Vec::new(), later: Vec::new(), front: true, find: false };
    let opened = with_test_calls(Calls::Grouped, || scene.open(cx, BIG));
    let watch = Watch::new(cx, &opened);
    let (handle, terminal, view) = (opened.handle, opened.terminal.clone(), opened.view.clone());
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    let step = |lines: &mut Vec<Line>, op: &'static str, per: usize, cost: Cost| lines.push(Line { op, turns, per, cost });

    // The history is built before anything is counted: what is counted is what the window does with it. What the Thread holds is what is held above what was held before the history was built.
    let held_empty = held_now();
    let batches = history_batches(turns);
    let events: usize = batches.iter().map(Vec::len).sum();
    let batch_count = batches.len();
    let cost = measure(cx, &opened, &watch, |cx| {
        hear(cx, handle, &terminal, &view, before_the_history(events));
        for batch in batches {
            hear(cx, handle, &terminal, &view, batch);
        }
    });
    step(&mut lines, "load_the_history", batch_count, cost);
    let cost = measure(cx, &opened, &watch, |cx| {
        hear(cx, handle, &terminal, &view, after_the_history(events));
    });
    step(&mut lines, "first_frame_after_a_load", 1, cost);
    let cost = measure(cx, &opened, &watch, |cx| {
        opened.settle(cx, 600);
    });
    step(&mut lines, "settle_after_a_load", 13, cost);
    let held_loaded = held_now();
    let (shape, built) = cx.update(|cx| {
        let built = opened.view.read(cx).rows.len();
        let log = terminal.read(cx).chat().expect("a conversation");
        (shape_of(log, turns, events), built)
    });
    notes.push(format!("held_after_load_bytes\t{}", held_loaded - held_empty));
    notes.push(format!("rows_built_after_load\t{built}"));

    let cost = measure(cx, &opened, &watch, |cx| {
        for _ in 0..8 {
            opened.frame(cx);
        }
    });
    step(&mut lines, "frame_at_rest", 8, cost);

    hear(cx, handle, &terminal, &view, vec![user("Now go through the rest of the rows"), Event::Started, said("First words of an answer ".into(), true)]);
    opened.settle(cx, 300);
    let cost = measure(cx, &opened, &watch, |cx| {
        for k in 0..STREAM {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, vec![said(format!("token{k} "), false)]);
        }
    });
    step(&mut lines, "frame_while_the_last_row_streams", STREAM, cost);
    hear(cx, handle, &terminal, &view, vec![done()]);
    opened.settle(cx, 600);

    opened.put(cx, Start::Above(600.0));
    let cost = measure(cx, &opened, &watch, |cx| {
        let _ = opened.scan(cx, Wheel::Notch);
    });
    step(&mut lines, "one_scroll_step", FRAMES + 1, cost);

    resize_to(cx, &opened, (SMALL.0, BIG.1));
    let cost = measure(cx, &opened, &watch, |cx| {
        for _ in 0..8 {
            opened.frame(cx);
        }
    });
    step(&mut lines, "resize_of_the_pane", 8, cost);
    resize_to(cx, &opened, BIG);
    opened.settle(cx, 600);
    opened.to_the_end(cx);

    let cost = measure(cx, &opened, &watch, |cx| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_find(window, cx))).expect("the window is open");
        opened.settle(cx, 150);
    });
    step(&mut lines, "find_open", 1, cost);
    let cost = measure(cx, &opened, &watch, |cx| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.find_type(COMMON, window, cx);
                view.find_changed(cx);
            });
        })
        .expect("the window is open");
        opened.settle(cx, 300);
    });
    step(&mut lines, "find_a_word_that_every_turn_has", 1, cost);
    notes.push(format!("find_hits_common\t{}", cx.update(|cx| view.read(cx).find.count())));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_field.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    opened.settle(cx, 150);
    let cost = measure(cx, &opened, &watch, |cx| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.find_type(NEEDLE, window, cx);
                view.find_changed(cx);
            });
        })
        .expect("the window is open");
        opened.settle(cx, 900);
    });
    step(&mut lines, "find_a_word_that_one_turn_has", 1, cost);
    notes.push(format!("find_hits_rare\t{}", cx.update(|cx| view.read(cx).find.count())));
    notes.push(format!("rows_built_after_the_search\t{}", cx.update(|cx| view.read(cx).rows.len())));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_find(window, cx))).expect("the window is open");
    opened.settle(cx, 300);
    opened.to_the_end(cx);

    let cost = measure(cx, &opened, &watch, |cx| {
        cx.update(|cx| view.update(cx, |view, cx| view.glide_to(0, cx)));
        opened.settle(cx, 1500);
    });
    step(&mut lines, "jump_to_the_first_message", 1, cost);
    notes.push(format!("rows_built_after_the_jump\t{}", cx.update(|cx| view.read(cx).rows.len())));
    let last = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())).saturating_sub(1);
    let cost = measure(cx, &opened, &watch, |cx| {
        cx.update(|cx| view.update(cx, |view, cx| view.glide_to(last, cx)));
        opened.settle(cx, 1500);
    });
    step(&mut lines, "jump_to_the_last_message", 1, cost);
    cx.update(|cx| view.update(cx, |view, cx| view.glide_to(0, cx)));
    opened.settle(cx, 1500);
    opened.draw(cx);
    let cost = measure(cx, &opened, &watch, |cx| {
        if probe::centre("chat-latest").is_some() {
            opened.press(cx, "chat-latest");
        }
        opened.settle(cx, 1500);
    });
    step(&mut lines, "the_arrow_that_takes_the_reader_down", 1, cost);

    hear(cx, handle, &terminal, &view, vec![user("And the rows after those"), Event::Started, said("First words of another answer ".into(), true)]);
    opened.settle(cx, 300);
    let cost = measure(cx, &opened, &watch, |cx| {
        for k in 0..STREAM {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, vec![said(format!("token{k} "), false)]);
        }
    });
    step(&mut lines, "frame_while_the_last_row_streams_after_all_rows_were_built", STREAM, cost);
    hear(cx, handle, &terminal, &view, vec![done()]);
    opened.settle(cx, 600);
    notes.push(format!("held_after_the_jump_bytes\t{}", held_now() - held_empty));

    // The search is open while the last row streams: what each word that comes costs when the search has to look at it too.
    hear(cx, handle, &terminal, &view, vec![user("A last thing to ask"), Event::Started, said("First words of the last answer ".into(), true)]);
    opened.settle(cx, 300);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_type(COMMON, window, cx);
            view.find_changed(cx);
        });
    })
    .expect("the window is open");
    opened.settle(cx, 900);
    let cost = measure(cx, &opened, &watch, |cx| {
        for k in 0..STREAM {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, vec![said(format!("token{k} "), false)]);
        }
    });
    step(&mut lines, "frame_while_the_last_row_streams_with_the_search_open", STREAM, cost);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_find(window, cx))).expect("the window is open");
    hear(cx, handle, &terminal, &view, vec![done()]);
    opened.settle(cx, 600);

    let mut picked = 0;
    let cost = measure(cx, &opened, &watch, |cx| {
        picked = select_and_copy(cx, &opened);
    });
    step(&mut lines, "selection_across_rows_and_its_copy", 1, cost);
    notes.push(format!("selected_bytes\t{picked}"));

    let rows = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    let mut filed = false;
    let cost = measure(cx, &opened, &watch, |cx| {
        filed = cx.update(|cx| terminal.update(cx, |terminal, _| terminal.let_go_of_rows(true, true)));
    });
    notes.push(format!("rows_filed\t{filed}\t{rows}"));
    step(&mut lines, "switching_away_the_rows_go_to_a_file", 1, cost);
    notes.push(format!("held_while_filed_bytes\t{}", held_now() - held_empty));
    let cost = measure(cx, &opened, &watch, |cx| {
        opened.draw(cx);
        opened.frame(cx);
    });
    step(&mut lines, "switching_back_the_first_two_frames", 2, cost);
    let cost = measure(cx, &opened, &watch, |cx| {
        for _ in 0..8 {
            opened.frame(cx);
        }
    });
    step(&mut lines, "frame_at_rest_after_coming_back", 8, cost);
    (lines, shape, notes)
}

/// One turn that goes on for `calls` calls and has no end: what each step costs as the turn grows, in a Thread that has no turn before it. The windowing that leaves out the earlier
/// turns of a long Thread cannot leave out any of this, so a cost that grows here is a cost of how long the turn is.
pub(super) fn run_long_turn(cx: &mut TestAppContext, calls: usize) -> (Vec<Line>, Vec<String>) {
    let scene = Scene { name: "long-turn", history: Vec::new(), later: Vec::new(), front: true, find: false };
    let opened = with_test_calls(Calls::Grouped, || scene.open(cx, BIG));
    let watch = Watch::new(cx, &opened);
    let (handle, terminal, view) = (opened.handle, opened.terminal.clone(), opened.view.clone());
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    let step = |lines: &mut Vec<Line>, op: &'static str, per: usize, cost: Cost| lines.push(Line { op, turns: calls, per, cost });

    let told = long_turn_events(calls);
    hear(cx, handle, &terminal, &view, vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
    for chunk in told.chunks(64) {
        hear(cx, handle, &terminal, &view, chunk.to_vec());
    }
    opened.settle(cx, 600);
    let (items, built) = cx.update(|cx| (terminal.read(cx).chat().map_or(0, |log| log.items.len()), view.read(cx).rows.len()));
    notes.push(format!("long_turn_items\t{items}"));
    notes.push(format!("long_turn_rows_built\t{built}"));

    let cost = measure(cx, &opened, &watch, |cx| {
        for _ in 0..8 {
            opened.frame(cx);
        }
    });
    step(&mut lines, "long_turn_frame_at_rest", 8, cost);

    let cost = measure(cx, &opened, &watch, |cx| {
        for k in 0..10 {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, call_events(calls + k));
        }
    });
    step(&mut lines, "long_turn_one_more_call", 10, cost);

    // What the rail and the tabs ask of the Thread for each thing that it is told: what the turn is doing and has done, read from the rows again once for each change (`ChatLog::doing`).
    let mut reads = Vec::new();
    for k in 0..10 {
        hear(cx, handle, &terminal, &view, call_events(calls + 10 + k));
        reads.push(measure(cx, &opened, &watch, |cx| {
            cx.update(|cx| terminal.read(cx).chat().map(|log| log.doing().tally.agents));
        }));
    }
    step(&mut lines, "long_turn_rail_reads", 10, summed(&reads));

    hear(cx, handle, &terminal, &view, vec![said("First words of an answer ".into(), true)]);
    opened.settle(cx, 300);
    let cost = measure(cx, &opened, &watch, |cx| {
        for k in 0..STREAM {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, vec![said(format!("token{k} "), false)]);
        }
    });
    step(&mut lines, "long_turn_last_row_streams", STREAM, cost);

    let cost = measure(cx, &opened, &watch, |cx| {
        hear(cx, handle, &terminal, &view, vec![done()]);
        opened.settle(cx, 600);
    });
    step(&mut lines, "long_turn_ends", 1, cost);
    (lines, notes)
}

/// The history of `turns` turns told behind a preview of its last turns, as a session whose file the window could read is told: what each batch costs while the preview stands, and
/// what it costs when the agent is up and the session takes the place of the preview.
pub(super) fn run_preview(cx: &mut TestAppContext, turns: usize) -> (Vec<Line>, Vec<String>) {
    let scene = Scene { name: "preview", history: Vec::new(), later: Vec::new(), front: true, find: false };
    let opened = with_test_calls(Calls::Grouped, || scene.open(cx, BIG));
    let watch = Watch::new(cx, &opened);
    let (handle, terminal, view) = (opened.handle, opened.terminal.clone(), opened.view.clone());
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    let step = |lines: &mut Vec<Line>, op: &'static str, per: usize, cost: Cost| lines.push(Line { op, turns, per, cost });

    let batches = history_batches(turns);
    let events: usize = batches.iter().map(Vec::len).sum();
    let batch_count = batches.len();
    hear(cx, handle, &terminal, &view, vec![Event::Preview { rows: preview_rows(turns) }]);
    opened.settle(cx, 300);
    let (standing, shown) = cx.update(|cx| (terminal.read(cx).chat().map_or(0, |log| log.preview_rows()), view.read(cx).rows.len()));
    notes.push(format!("preview_rows\t{standing}\t{shown}"));
    let cost = measure(cx, &opened, &watch, |cx| {
        hear(cx, handle, &terminal, &view, before_the_history(events));
        for batch in batches {
            hear(cx, handle, &terminal, &view, batch);
        }
    });
    step(&mut lines, "load_behind_a_preview", batch_count, cost);
    let cost = measure(cx, &opened, &watch, |cx| {
        hear(cx, handle, &terminal, &view, after_the_history(events));
    });
    step(&mut lines, "the_swap_that_ends_a_preview", 1, cost);
    let cost = measure(cx, &opened, &watch, |cx| {
        opened.settle(cx, 600);
    });
    step(&mut lines, "settle_after_the_swap", 13, cost);
    let (items, built) = cx.update(|cx| (terminal.read(cx).chat().map_or(0, |log| log.items.len()), view.read(cx).rows.len()));
    notes.push(format!("preview_items_after_the_swap\t{items}\t{built}"));
    (lines, notes)
}

/// How many turns each size of the table is: `CURSIO_LONG_SIZES` where it says, else the two smallest.
fn sizes_asked() -> Vec<usize> {
    match std::env::var("CURSIO_LONG_SIZES") {
        Ok(sizes) => sizes.split(',').filter_map(|size| size.trim().parse().ok()).collect(),
        Err(_) => SIZES[..2].to_vec(),
    }
}

/// The rows of the table: each step, each count, at each size, with how many times more it is than at the first size.
pub(super) fn growth_rows(all: &[Line]) -> Vec<String> {
    let mut rows = Vec::new();
    let mut ops: Vec<&'static str> = Vec::new();
    for line in all {
        if !ops.contains(&line.op) {
            ops.push(line.op);
        }
    }
    for op in ops {
        let of_op: Vec<&Line> = all.iter().filter(|line| line.op == op).collect();
        let Some(first) = of_op.first() else { continue };
        for (at, (kind, _)) in first.counts().iter().enumerate() {
            let base = first.counts()[at].1;
            for line in &of_op {
                let count = line.counts()[at].1;
                let growth = if base > 0.0 { format!("x{:.2}", count / base) } else if count > 0.0 { "new".to_string() } else { "-".to_string() };
                rows.push(format!("{op}:{kind}\t{}\t{count:.1}\t{growth}", line.turns));
            }
        }
    }
    rows
}

#[gpui_kit::test]
fn the_work_of_each_step_by_the_length_of_the_thread(cx: &mut TestAppContext) {
    // A tool that makes the table of what each step costs at each size of Thread, and no check: it makes nothing unless `CURSIO_SCAN_TSV` names the file that the rows are added to (run it by name,
    // with `CURSIO_LONG_SIZES` for the sizes). It was an ignored test, and the number of ignored tests only goes down.
    if std::env::var_os("CURSIO_SCAN_TSV").is_none() {
        return;
    }
    let mut all = Vec::new();
    for turns in sizes_asked() {
        let (lines, shape, notes) = run_size(cx, turns);
        record(&format!("shape\t{}", shape.row()));
        let (long_turn, long_notes) = run_long_turn(cx, turns);
        let (previewed, preview_notes) = run_preview(cx, turns);
        for note in notes.into_iter().chain(long_notes).chain(preview_notes) {
            record(&format!("note\t{turns}\t{note}"));
        }
        for line in lines.iter().chain(&long_turn).chain(&previewed) {
            record(&format!(
                "raw\t{}\t{}\t{}\trequests={}\tbytes={}\trows_asked={}\tlist_edits={}\tnotices={}\tmicros={}",
                line.op, line.turns, line.per, line.cost.asked.requests, line.cost.asked.bytes, line.cost.rows_asked, line.cost.list_edits, line.cost.notified, line.cost.micros
            ));
            record(&format!("parts\t{}\t{}\t{}\t{}", line.op, line.turns, line.per, line.parts()));
        }
        all.extend(lines);
        all.extend(long_turn);
        all.extend(previewed);
    }
    for row in growth_rows(&all) {
        record(&format!("growth\t{row}"));
    }
}
