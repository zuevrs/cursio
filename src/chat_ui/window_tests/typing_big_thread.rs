//! What one key costs in a Thread of many rows while an answer is being written into it. It measures and pins nothing: a time is not a fact that a test can hold (the machine, its load and the
//! build decide it), so the test is ignored and is run by hand, `cargo test --release --features offscreen typing_big_thread -- --ignored --nocapture`, on a quiet machine and with the build that
//! the frames are measured with. It prints, for Threads of a few hundred, a few thousand and twenty thousand rows, how long a letter takes from the key to the frame that shows it while a piece of
//! the answer arrives with each letter, so that the two ends are set side by side and any growth with the rows is seen. The same numbers from a window of the real app are what `bench start` of the
//! scripts of the composer's folder gives.

use super::menus_and_slash::drawn_again;
use super::*;
use crate::chat::Event;
use std::time::Instant;

/// A Thread of `rows` rows told from its beginning: what was asked and what was answered, a turn after a turn.
fn told(rows: usize) -> Vec<Event> {
    let mut events = Vec::with_capacity(rows);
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

#[gpui_kit::test]
#[ignore = "measures; run by hand on a quiet machine"]
fn measure_a_key_in_threads_of_a_few_hundred_a_few_thousand_and_twenty_thousand_rows_while_an_answer_is_written(cx: &mut TestAppContext) {
    for (rows, calls) in [(200usize, false), (2_000, false), (20_000, false), (200, true), (2_000, true), (20_000, true)] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, told(rows));
        cx.update(crate::app::bind_keys);
        cx.update_window(handle, |_, window, cx| {
            let field = view.read(cx).focus.clone();
            window.focus(&field, cx);
            let _ = drawn_again(window, cx);
        })
        .unwrap();
        // A piece of the answer, the key, and the frame that shows both, each by itself: where the cost of a key grows with the rows, if it does, is the one that grows.
        let (mut pieces, mut takes, mut keys, mut frames, mut whole) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        // How many times the summary of the rows that the frame reads (`RenderSummary`) was older than the rows: when the piece had been heard, and when the window had taken it in. Where it is, the
        // frame walks the rows itself for what the summary holds.
        let (mut stale_heard, mut stale_taken) = (0, 0);
        let behind = |cx: &mut TestAppContext| cx.read(|cx| terminal.read(cx).chat().is_some_and(|log| view.read(cx).render_summary.told != log.told));
        for key in 0..80 {
            let began = Instant::now();
            let mut piece = Vec::new();
            if calls {
                // A command that ran, between two pieces of the answer: the end of the rows is not words alone then.
                let (id, title) = (format!("call-{key}"), format!("Run step {key}"));
                piece.push(Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "execute".into(), parent: None, agent: None, args: None });
                piece.push(Event::ToolEnded { id, title, ok: true, details: vec![crate::chat::Detail::Output(format!("step {key} done"))], stopped: false });
            }
            piece.push(Event::Said { text: format!(" word{key}"), fresh: key == 0 });
            terminal.update(cx, |terminal, cx| terminal.hears(&piece, cx));
            cx.run_until_parked();
            let heard = Instant::now();
            stale_heard += usize::from(behind(cx));
            // The window takes a piece in as it does when the terminal tells it (`sync`): the cost of a piece that the keys wait behind.
            cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
            let taken = Instant::now();
            stale_taken += usize::from(behind(cx));
            cx.update_window(handle, |_, window, cx| window.input("a", cx)).unwrap();
            let typed = Instant::now();
            cx.update_window(handle, |_, window, cx| {
                let _ = drawn_again(window, cx);
            })
            .unwrap();
            cx.run_until_parked();
            let drawn = Instant::now();
            let ms = |from: Instant, to: Instant| to.duration_since(from).as_secs_f64() * 1000.0;
            pieces.push(ms(began, heard));
            takes.push(ms(heard, taken));
            keys.push(ms(taken, typed));
            frames.push(ms(typed, drawn));
            whole.push(ms(taken, drawn));
        }
        for times in [&mut pieces, &mut takes, &mut keys, &mut frames, &mut whole] {
            times.sort_by(|a, b| a.total_cmp(b));
        }
        eprintln!(
            "typing_big_thread: {rows:>6} rows{}: a key to its frame takes p50 {:.2} ms, p95 {:.2} ms, worst {:.2} ms; of it the key {:.2} ms and the frame {:.2} ms at the median; a piece of the answer takes {:.2} ms to be heard and {:.2} ms (p95 {:.2}) for the window to take in (80 keys, an answer arriving with each; the summary of the rows was behind after {stale_heard} of the pieces were heard and after {stale_taken} were taken in)",
            if calls { " and a command with each piece" } else { "" },
            at(&whole, 0.5),
            at(&whole, 0.95),
            at(&whole, 1.0),
            at(&keys, 0.5),
            at(&frames, 0.5),
            at(&pieces, 0.5),
            at(&takes, 0.5),
            at(&takes, 0.95)
        );
    }
}
