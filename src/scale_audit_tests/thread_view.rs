//! The rows of the Thread list as the window draws it: what the swap of a preview for the replay of a session costs, what one more chunk of an
//! answer and one more call of a turn cost a Thread that already holds thousands of rows, and what the find costs while an answer is written.
//! They need what a window has, so this file is a child of `chat_ui::window_tests` (a `#[path]` line at the end of its `mod.rs`) and not of
//! `scale_audit_tests`; the generators of the events are `scale_audit_tests::events`, the budgets are `scale_audit_tests::budgets`. The size that
//! a person meets is a Thread of 20,000 updates: 5,000 exchanges of a message, a call with its result, and an answer (b376, `preview_swap.rs`).

use super::omp_field_stays::{Begins, omp_window};
use super::*;
use crate::chat::{ChatLog, Event};
use crate::scale_audit_tests::budgets::check;
use crate::scale_audit_tests::{events, input};
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{fixed, once};
use crate::widgets;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// The conversation is told by hand, and the view is told with it, as the window does it when the pane changes (the observer of `ChatView::new`).
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.note_preview(cx);
            view.come_back_now(cx);
        });
    });
}

/// A window over a Thread that shows the preview of a session and has heard the replay of all of it: one `up` from the swap.
struct Pane {
    _guard: WindowGuard,
    cx: TestAppContext,
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<ChatView>,
}

fn waiting(cx: &TestAppContext, exchanges: usize) -> (Pane, Vec<Event>) {
    let mut cx = cx.clone();
    let (preview, replay, up) = events::session_back(&mut Rng::new(71), exchanges);
    let (guard, handle, terminal, view) = omp_window(&mut cx, Begins::Asked("s-1"), preview);
    size_to(&mut cx, handle, 1000.0, 700.0);
    hear(&mut cx, &terminal, &view, replay);
    settle(&mut cx, handle);
    (Pane { _guard: guard, cx, handle, terminal, view }, up)
}

/// What the window does when the agent says it is up: the replay takes the place of the rows (the log's part, and the list's: its slots, its
/// stamps, the places of the rows), and the end of the update draws the first frame (gpui's test mode draws a dirty window when an update ends).
/// The cost that b376 bounded at 150 ms.
fn swap_work(cx: &TestAppContext, exchanges: usize) -> impl FnOnce() -> Pane {
    let (mut pane, up) = waiting(cx, exchanges);
    move || {
        hear(&mut pane.cx, &pane.terminal, &pane.view, up);
        pane
    }
}

/// An answer that is being written: forty more chunks of it, each with a frame, in a Thread that holds `exchanges` exchanges. What one chunk costs
/// must not depend on how long the Thread is, so the exponent of the row is the one of a flat line.
fn stream_work(cx: &TestAppContext, exchanges: usize) -> impl FnOnce() -> Pane {
    let (mut pane, up) = waiting(cx, exchanges);
    hear(&mut pane.cx, &pane.terminal, &pane.view, up);
    settle(&mut pane.cx, pane.handle);
    let mut rng = Rng::new(72);
    let chunks: Vec<String> = (0..40).map(|at| format!("{} ", input::sentence(&mut rng, at))).collect();
    let begin = vec![events::user(input::sentence(&mut rng, 0)), Event::Started, Event::Said { text: "Looking at it.".to_string(), fresh: true }];
    hear(&mut pane.cx, &pane.terminal, &pane.view, begin);
    settle(&mut pane.cx, pane.handle);
    move || {
        for chunk in chunks {
            hear(&mut pane.cx, &pane.terminal, &pane.view, vec![Event::Said { text: chunk, fresh: false }]);
            pane.cx.update_window(pane.handle, |_, window, cx| window.render_frame(cx)).unwrap();
            pane.cx.run_until_parked();
        }
        pane
    }
}

/// An agent that works in a Thread that already holds `exchanges` exchanges: twenty calls, each told in two pieces (what it began, what it ended)
/// with a frame after each, as an agent does it. What one call costs must not depend on how long the Thread is.
fn tool_work(cx: &TestAppContext, exchanges: usize) -> impl FnOnce() -> Pane {
    let (mut pane, up) = waiting(cx, exchanges);
    hear(&mut pane.cx, &pane.terminal, &pane.view, up);
    settle(&mut pane.cx, pane.handle);
    let mut rng = Rng::new(76);
    let begin = vec![events::user(input::sentence(&mut rng, 0)), Event::Started];
    hear(&mut pane.cx, &pane.terminal, &pane.view, begin);
    settle(&mut pane.cx, pane.handle);
    let calls: Vec<[Event; 2]> = (0..20).map(|at| events::call(&mut rng, format!("live_{at}"), at)).collect();
    move || {
        for call in calls {
            for event in call {
                hear(&mut pane.cx, &pane.terminal, &pane.view, vec![event]);
                pane.cx.update_window(pane.handle, |_, window, cx| window.render_frame(cx)).unwrap();
                pane.cx.run_until_parked();
            }
        }
        pane
    }
}

/// The bar of the find stays open while an answer is written: every chunk is told to the find, which looks again over the items. No window is
/// needed for it.
fn find_work(exchanges: usize) -> impl FnOnce() -> (crate::chat_ui::find::Find, ChatLog) {
    let mut log = ChatLog::default();
    let (preview, replay, up) = events::session_back(&mut Rng::new(74), exchanges);
    for event in preview.into_iter().chain(replay).chain(up) {
        log.apply(event);
    }
    let mut find = crate::chat_ui::find::Find::default();
    find.open(&log.items);
    find.ask(&log.items, "merge fold");
    let mut rng = Rng::new(75);
    let chunks: Vec<String> = (0..40).map(|at| format!("{} ", input::sentence(&mut rng, at))).collect();
    log.apply(Event::Said { text: "Looking at it.".to_string(), fresh: true });
    find.refresh(&log.items);
    move || {
        for chunk in chunks {
            log.apply(Event::Said { text: chunk, fresh: false });
            find.refresh(&log.items);
        }
        (find, log)
    }
}

#[gpui_kit::test]
fn the_swap_of_a_session_that_comes_back_grows_no_faster_than_its_items_and_stays_within_its_budget(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let swap = fixed("thread_view/swap", 300).grow(|exchanges| swap_work(cx, exchanges));
    check(&swap).unwrap_or_else(|why| panic!("{why}"));
}

#[gpui_kit::test]
fn the_chunks_of_an_answer_written_into_a_long_thread_stay_within_their_budget(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let stream = fixed("thread_view/stream_chunks", 300).grow(|exchanges| stream_work(cx, exchanges));
    check(&stream).unwrap_or_else(|why| panic!("{why}"));
}

#[test]
fn the_find_that_stays_open_while_an_answer_is_written_looks_over_the_items_once_for_each_chunk() {
    let refresh = fixed("thread_view/find_refresh", 400).grow(find_work);
    check(&refresh).unwrap_or_else(|why| panic!("{why}"));
}

#[gpui_kit::test]
fn the_calls_of_a_turn_told_one_by_one_to_a_long_thread_stay_within_their_budget(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let calls = fixed("thread_view/tool_events", 200).grow(|exchanges| tool_work(cx, exchanges));
    check(&calls).unwrap_or_else(|why| panic!("{why}"));
}

#[gpui_kit::test]
#[ignore = "the sizes of a real Thread; the orchestrator runs it alone on a quiet mini with CURSIO_FULL_OPT=1 (`.par/runs/night_scaling_not_quadratic/real_sizes.md`)"]
fn the_window_rows_at_the_sizes_of_a_person(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    once("thread_view/swap", 5_000, |exchanges| swap_work(cx, exchanges));
    once("thread_view/stream_chunks", 5_000, |exchanges| stream_work(cx, exchanges));
    once("thread_view/tool_events", 5_000, |exchanges| tool_work(cx, exchanges));
    once("thread_view/find_refresh", 5_000, find_work);
}

/// What `f` cost on this thread's CPU clock, and what it gave.
fn cpu<T>(f: impl FnOnce() -> T) -> (std::time::Duration, T) {
    let began = crate::testkit::mutate::thread_cpu_time();
    let out = f();
    (crate::testkit::mutate::thread_cpu_time().saturating_sub(began), out)
}

/// WHERE the CPU of the swap goes (b376, `preview_swap.rs`: 20,000 updates, a bound of 150 ms that fails on a Mac that swaps). What b376 times is
/// `hear`, and it is three things: the log puts the replay in the place of the preview (`log`); `ChatView::sync` runs `rebuild_after_swap`, which
/// reads ALL the items again, one pass for each thing the list keeps of them (`sync`); and the end of the update draws the window, as gpui's test
/// mode does for a dirty window (`first frame`: the history rail makes its two lists of messages in it, `rail_lists`). Each pass is then timed alone
/// on the log as the swap left it, at three lengths, with the number of items and of rows, so that the report can say which passes there are, that
/// each one is a loop over the updates (the items), and that the only one that is bound by what is on the screen is `build_rows`. The line is
/// `PHASE`; the test asserts nothing about time.
#[gpui_kit::test]
#[ignore = "prints the passes of the swap for the report: cargo test --release --features offscreen where_the_cpu_of_the_swap_goes -- --ignored --nocapture"]
fn where_the_cpu_of_the_swap_goes(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for exchanges in [1_200, 4_800, 10_000] {
        let (mut window, up) = waiting(cx, exchanges);
        let (log_swap, _) = cpu(|| {
            window.cx.update(|cx| window.terminal.update(cx, |terminal, cx| terminal.hears(&up, cx)));
        });
        let mut inside = [std::time::Duration::ZERO; 3];
        let (view_swap, _) = cpu(|| {
            window.cx.update(|cx| {
                window.view.update(cx, |view, cx| {
                    inside[0] = cpu(|| view.sync(cx)).0;
                    inside[1] = cpu(|| view.note_preview(cx)).0;
                    inside[2] = cpu(|| view.come_back_now(cx)).0;
                })
            })
        });
        let first_frame = view_swap.saturating_sub(inside.iter().sum());
        let (frames, _) = cpu(|| settle(&mut window.cx, window.handle));
        let line = window.cx.read(|cx| {
            let view = window.view.read(cx);
            let log = view.terminal.read(cx).chat().expect("a Thread");
            let items = log.items.len();
            let (first_took, from) = cpu(|| chat_msgs::first_from(&log.items));
            let (voices_took, heads) = cpu(|| log.voice_starts());
            let (tree_took, tree) = cpu(|| chat_tools::Tree::of(&log.items));
            let (slots_took, slots) = cpu(|| slots_when(view.thought_rows, view.calls, log.history, &log.items, &heads, &tree, 0, &[], None));
            let (sigs_took, sigs) = cpu(|| signatures_from_with_tree(log, &slots, from, &tree));
            let (summary_took, summary) = cpu(|| RenderSummary::compute(log, &tree));
            let cache = SaidCache::default();
            let (url_took, _) = cpu(|| cursor::session_localhost_url(&log.items));
            let (suggest_took, _) = cpu(|| derive_suggestions(log));
            let (breakdown_took, _) = cpu(|| cursor::context_breakdown(&log.items));
            let (rows_took, rows) = cpu(|| build_rows_range(log, &slots, &sigs, from, from..log.items.len(), summary.last_footer, &cache));
            let (recall_took, _) = cpu(|| {
                let mut recall = Recall::default();
                for item in &log.items {
                    if let Item::User { text, files, queued: false } = item {
                        recall.push(text, files);
                    }
                }
                recall
            });
            let (stamps_took, _) = cpu(|| {
                let mut stamps = HashMap::new();
                sync_stamps_from(&mut stamps, &log.items, 0, crate::sessions::wall_now());
                stamps
            });
            let (rail_took, _) = cpu(|| crate::chat_ui::history_rail::lists_from(&log.items, 0));
            let ms = |took: std::time::Duration| format!("{:.1}", took.as_secs_f64() * 1000.0);
            format!(
                "PHASE swap | {exchanges} exchanges, {} updates, {items} items, {} rows | log {} | sync {} | first frame {} | 4 frames after {} | \
                 passes of sync, each alone: first_from {} voice_starts {} tree {} slots {} signatures {} summary {} (of it: url {} suggestions {} breakdown {}) \
                 build_rows {} recall {} stamps {} | \
                 pass of the first frame, alone: rail_lists {} | ms",
                exchanges * 4,
                rows.len(),
                ms(log_swap),
                ms(inside[0]),
                ms(first_frame),
                ms(frames),
                ms(first_took),
                ms(voices_took),
                ms(tree_took),
                ms(slots_took),
                ms(sigs_took),
                ms(summary_took),
                ms(url_took),
                ms(suggest_took),
                ms(breakdown_took),
                ms(rows_took),
                ms(recall_took),
                ms(stamps_took),
                ms(rail_took),
            )
        });
        println!("{line}");
    }
}
