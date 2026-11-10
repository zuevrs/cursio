//! Words of blanks beside each call of a model, in a window at the width of one of two panes side by side (about 720 points): the rows of the
//! work stand as close as the list sets them and the run is one line, with the blanks in the items and no row of their own. The logic is in
//! `tests/blank_words.rs`.

use super::*;
use crate::chat::How;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The width of a pane of a window of two panes side by side on a screen 1715 points wide, less the strip at its left.
const WIDTH: f32 = 720.0;

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

/// What omp's own session file holds for the DeepSeek model, by structure: a thought and a call, and beside each step a text block of blanks (two
/// newlines). The items are the message (0), thought (1), read (2), BLANK (3), thought (4), read (5), BLANK (6), thought (7), command (8), BLANK (9),
/// command (10) and the answer (11); with `over` the end of the turn (12). With no `blank` the same work has no item between its steps.
fn what_omp_sent(blank: Option<&str>, over: bool) -> Vec<Event> {
    let between = |said: &mut Vec<Event>| {
        if let Some(blank) = blank {
            said.push(Event::Said { text: blank.into(), fresh: true });
        }
    };
    let mut said = vec![
        Event::User { text: "who are you".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Thought { text: "**Looking at the file**".into() },
        began("r1", "Read src/main.rs", "read"),
        ended("r1", "Read src/main.rs"),
    ];
    between(&mut said);
    said.extend([Event::Thought { text: "**Looking again**".into() }, began("r2", "Read src/lib.rs", "read"), ended("r2", "Read src/lib.rs")]);
    between(&mut said);
    said.extend([Event::Thought { text: "**Running it**".into() }, began("x1", "Run cargo check", "execute"), ended("x1", "Run cargo check")]);
    between(&mut said);
    said.extend([began("x2", "Run cargo test", "execute"), ended("x2", "Run cargo test"), Event::Said { text: "It passes.".into(), fresh: true }]);
    if over {
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 12 });
    }
    said
}

/// The window drawn until it settles at `WIDTH`, the fold of the run (its first item, 1) open or shut as asked, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, open: bool) -> Boxes {
    window.resize(gpui_kit::size(px(WIDTH), px(1100.0)));
    window.bounds_changed(cx);
    view.update(cx, |view, cx| {
        view.folds.insert(1, open);
        cx.notify();
    });
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..2 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// A window of one Thread at `WIDTH`: what it drew, with the work of the Thread set as a test's config has it (a row for each call) or as a person's
/// Thread has it (a run of two rows or more is one closed line).
fn thread_at_rest(cx: &mut TestAppContext, grouped: bool, said: Vec<Event>, open: bool) -> Boxes {
    let (guard, handle, _terminal, view) = if grouped { grouped_window(cx, true, said) } else { chat_window(cx, true, said) };
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, &view, open)).unwrap();
    drop(guard);
    boxes
}

/// The tops of the rows of the work that are drawn, in the order of the items, as `(name, top)`.
fn work_rows(boxes: &Boxes) -> Vec<(String, f32)> {
    let mut rows: Vec<(usize, String, f32)> = boxes
        .iter()
        .filter_map(|(name, place)| {
            let ix = name.strip_prefix("chat-tool-").or_else(|| name.strip_prefix("chat-thought-"))?.parse::<usize>().ok()?;
            Some((ix, name.clone(), place.1))
        })
        .collect();
    rows.sort_by_key(|(ix, ..)| *ix);
    rows.into_iter().map(|(_, name, top)| (name, top)).collect()
}

fn pitches(rows: &[(String, f32)]) -> Vec<f32> {
    rows.windows(2).map(|pair| pair[1].1 - pair[0].1).collect()
}

fn lines_of_runs(boxes: &Boxes) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with("chat-fold-")).cloned().collect()
}

#[gpui_kit::test]
fn the_rows_of_the_work_stand_as_close_as_the_list_sets_them_whatever_the_model_sent_beside_them(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for over in [false, true] {
        let plain = thread_at_rest(cx, false, what_omp_sent(None, over), true);
        let plain_rows = work_rows(&plain);
        let plain_pitch = pitches(&plain_rows);
        assert!(plain_pitch.iter().all(|pitch| (pitch - plain_pitch[0]).abs() <= 0.5), "over {over}: with no blank the rows are an equal pitch apart: {plain_rows:?}");
        // Two newlines, as DeepSeek sends them, and the other kinds of nothing.
        for blank in ["\n\n", " ", "\t\n", "\u{a0}"] {
            let with = thread_at_rest(cx, false, what_omp_sent(Some(blank), over), true);
            let rows = work_rows(&with);
            let names = |rows: &[(String, f32)]| rows.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
            assert_eq!(names(&rows), ["chat-thought-1", "chat-tool-2", "chat-thought-4", "chat-tool-5", "chat-thought-7", "chat-tool-8", "chat-tool-10"], "over {over}, {blank:?}: every row of the work is drawn: {rows:?}");
            let pitch = pitches(&rows);
            assert!(
                pitch.iter().all(|step| (step - plain_pitch[0]).abs() <= 0.5),
                "over {over}, {blank:?}: the rows stand {pitch:?} apart with the blanks of the model among the items, and {plain_pitch:?} apart with none: {rows:?}"
            );
            for blank_row in ["chat-said-3", "chat-said-6", "chat-said-9", "msg-row-3", "msg-row-6", "msg-row-9"] {
                assert!(!with.contains_key(blank_row), "over {over}, {blank:?}: a blank has no row and no name for a script to press: {blank_row}");
            }
        }
    }
}

#[gpui_kit::test]
fn the_work_of_a_thread_that_groups_its_calls_is_one_line_and_not_a_line_for_each_step_of_the_model(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for over in [false, true] {
        let plain = thread_at_rest(cx, true, what_omp_sent(None, over), false);
        let with = thread_at_rest(cx, true, what_omp_sent(Some("\n\n"), over), false);
        assert_eq!(lines_of_runs(&plain), ["chat-fold-1"], "over {over}: the work with no blank is one line: {:?}", plain.keys().collect::<Vec<_>>());
        assert_eq!(lines_of_runs(&with), ["chat-fold-1"], "over {over}: the work with the blanks of the model is one line, and not a line for each step: {:?}", with.keys().collect::<Vec<_>>());
        assert!(work_rows(&with).is_empty(), "over {over}: and its rows are shut inside it: {:?}", work_rows(&with));
        // The line and the answer stand where they stand with no blank: the same distance from the line to the answer.
        let (plain_gap, with_gap) = (gap_of(&plain), gap_of(&with));
        assert!((with_gap - plain_gap).abs() <= 0.5, "over {over}: the answer is {with_gap} under the line of the work and is {plain_gap} under it with no blank");
    }
}

/// How far the top of the answer is under the top of the line of the run: the answer is the last item of the turn, which is item 11 with the
/// blanks and 8 without them, whatever number it has.
fn gap_of(boxes: &Boxes) -> f32 {
    let answer = boxes.iter().filter(|(name, _)| name.starts_with("chat-said-")).map(|(_, place)| place.1).fold(f32::MIN, f32::max);
    answer - boxes["chat-fold-1"].1
}
