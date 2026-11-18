//! The Thread as Cursor draws it (2026-10-20, `fix7_thread_look`, options A of `design5_thread_look`), in a window: the New line, a
//! failure that is not red, plain commands, and the room between rows. What has no window is `tests/thread_look.rs`.

use super::*;
use crate::chat::How;

/// Eight turns at rest, so that the list is long enough for the reader to be above its end.
fn history() -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..8 {
        said.push(Event::User { text: format!("Loaded turn {n}"), queued: false, files: Vec::new() });
        said.push(Event::Started);
        said.push(Event::Said { text: format!("History paragraph {n}: {}", "word ".repeat(24)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

#[gpui_kit::test]
fn the_new_line_is_a_rule_with_its_word_in_the_middle_and_is_twenty_eight_points_high(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, history());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.render_frame(cx);
        // The reader is above the end while a turn arrives, and then reads down to it: the New line stays over the turn that came.
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_item(6, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Started,
                    Event::Said { text: "An answer that came while the reader was above.".into(), fresh: true },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        list.update(cx, |list, cx| list.scroll_to_end(cx));
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        let line = boxes.get("chat-new-line").copied().expect("the New line is drawn");
        let word = boxes.get("chat-new-line-word").copied().expect("its word is drawn");
        assert!((line.3 - 28.0).abs() <= 1.0, "the line is 28 points high as it was: {line:?}");
        // Cursor's: the word stands in the middle of a rule that runs to both edges of the column, not at the start of it.
        let (middle, word_middle) = (line.0 + line.2 / 2.0, word.0 + word.2 / 2.0);
        assert!((middle - word_middle).abs() <= 1.0, "the word is in the middle of the line: line {line:?}, word {word:?}");
        assert!(word.2 < line.2 / 4.0, "and the rule is what is long: line {line:?}, word {word:?}");
        assert!(word.1 >= line.1 && word.1 + word.3 <= line.1 + line.3, "the word is inside the line's height: line {line:?}, word {word:?}");
    })
    .unwrap();
}

// ---- Failures (A) ----

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str, ok: bool, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok, details, stopped: false }
}

/// A turn of a read that went well (item 1), one that failed (2), an edit that went well (3), one that failed (4), a command that went well
/// (5), one that failed with its code and its lines (6) and one that failed with one line (7).
fn failures() -> Vec<Event> {
    let out = |text: &str| Detail::Output(text.into());
    vec![
        Event::User { text: "check the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        began("r1", "Read src/lib.rs", "read"),
        ended("r1", "Read src/lib.rs", true, vec![out("fn main() {}")]),
        began("r2", "Read missing/config.toml", "read"),
        ended("r2", "Read missing/config.toml", false, vec![out("No such file or directory")]),
        began("e1", "Edit src/lib.rs", "edit"),
        ended("e1", "Edit src/lib.rs", true, vec![Detail::File("src/lib.rs".into()), Detail::Removed("a".into()), Detail::Added("b".into())]),
        began("e2", "Edit src/gone.rs", "edit"),
        ended("e2", "Edit src/gone.rs", false, vec![out("the old text was not found")]),
        began("c1", "Run cargo check", "execute"),
        ended("c1", "Run cargo check", true, vec![out("Finished")]),
        began("c2", "Run cargo build --release", "execute"),
        ended("c2", "Run cargo build --release", false, vec![out("error[E0425]: cannot find value"), out("error: could not compile"), Detail::Exit(101)]),
        began("c3", "Run ls missing", "execute"),
        ended("c3", "Run ls missing", false, vec![out("ls: missing: No such file or directory")]),
        Event::Said { text: "The build does not compile.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

// Cursor's way (fix7_thread_look): a failure is not drawn red. Mended to the new fact: the row of a command that ended with a code has
// the quiet word `exit 101` at its end (window_tests/command_exit.rs), so what is pinned here is that no word of a failure is drawn in a box of its own.
#[gpui_kit::test]
fn a_call_that_failed_has_no_red_word_at_the_end_of_its_row_and_no_line_under_it_and_a_read_or_an_edit_says_it_was_attempted(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, failures());
    for width in [860.0f32, 600.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(1000.0)));
            window.bounds_changed(cx);
            // The run is open: every row of it is drawn.
            view.update(cx, |view, cx| {
                view.folds.insert(1, true);
                cx.notify();
            });
            for _ in 0..3 {
                window.render_frame(cx);
            }
            let boxes = frames_of(window, cx);
            let when = format!("at {width}px");
            for ix in 1..=7 {
                assert!(boxes.contains_key(&format!("chat-tool-{ix}")), "the row {ix} is drawn {when}: {:?}", boxes.keys().collect::<Vec<_>>());
                for name in ["chat-tool-fail-", "chat-tool-exit-", "chat-tool-failed-"] {
                    assert!(!boxes.contains_key(&format!("{name}{ix}")), "{name}{ix} is drawn {when}");
                }
                assert!(boxes[&format!("chat-tool-{ix}")].3 <= 30.0, "the row {ix} is one line {when}: {:?}", boxes[&format!("chat-tool-{ix}")]);
            }
            let verb = |ix: usize| boxes[&format!("chat-verb-{ix}")].2;
            // `Read attempted` and `Edit attempted` are words of their own; a read, an edit or a command that went well says its own verb, and a
            // command that failed says its verb too (its code is the chip at the end of the row, not a word of the verb).
            assert!(verb(2) > verb(1) * 2.0, "the read that failed says more than `Read` {when}: {} against {}", verb(2), verb(1));
            assert!(verb(4) > verb(3) * 2.0, "the edit that failed says more than `Edited` {when}: {} against {}", verb(4), verb(3));
            for ix in [6, 7] {
                assert!((verb(ix) - verb(5)).abs() <= 0.5, "the command {ix} that failed says `Ran` as the one that did not {when}: {} against {}", verb(ix), verb(5));
            }
            // The dump says the number the line leaves out.
            let runs = view.read(cx).runs_describe(cx);
            assert!(runs.iter().any(|run| run.starts_with("run 1:") && run.ends_with(" | failed: 4")), "the run has its four failures counted {when}: {runs:?}");
        })
        .unwrap();
    }
}

// ---- Commands (A) ----

/// A turn that ran `calls` commands that went well and said so.
fn commands(calls: usize) -> Vec<Event> {
    let mut said = vec![Event::User { text: "look around".into(), queued: false, files: Vec::new() }, Event::Started];
    for n in 1..=calls {
        let title = format!("Run ls dir{n}");
        said.push(began(&format!("c{n}"), &title, "execute"));
        said.push(ended(&format!("c{n}"), &title, true, vec![Detail::Output(format!("file{n}"))]));
    }
    said.push(Event::Said { text: "That is all there is.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

// Cursor's way (fix7_thread_look): a line that says `Ran 1 command` over the one row that says it was one thing twice.
#[gpui_kit::test]
fn a_turn_that_ran_one_command_shows_the_command_as_a_row_and_has_no_fold(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, commands(1));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-tool-1"), "the command has its row, shut or open of itself: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(names_with(&boxes, "chat-fold-").is_empty(), "and nothing folds it: {:?}", names_with(&boxes, "chat-fold-"));
        assert!(boxes["chat-tool-1"].3 <= 30.0, "the row is one line: {:?}", boxes["chat-tool-1"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_that_ran_two_commands_has_its_fold_and_the_commands_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, commands(2));
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        assert_eq!(names_with(&shut, "chat-fold-"), vec!["chat-fold-1"], "the two commands are one fold: {:?}", shut.keys().collect::<Vec<_>>());
        assert!(names_with(&shut, "chat-tool-").is_empty(), "shut, and no row of a command is drawn");
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        let open = drawn_again(window, cx);
        // MENDED to the new fact (b2486): in the frame in which the run opens the first row stands a step under the line, in the room that opens with it, and the second at its own gap
        // from the line, so the order from the top is not the order of the rows until the opening has gone by; that both rows are drawn is what is pinned.
        let mut rows = names_with(&open, "chat-tool-");
        rows.sort();
        assert_eq!(rows, vec!["chat-tool-1", "chat-tool-2"], "open, both rows are drawn");
    })
    .unwrap();
}

// ---- Gaps (A) ----

// Cursor's way (fix7_thread_look): a row of a call is one line of the prose of the list's room and `TOOL_BOX` to press, calls are a step of the
// S scale more than that apart, the answer is 14 under the last call, and what the user said is 14 over what comes after it. Measured at both
// widths of the pictures of the study. (Mended to the glass numbers, `build15_thread_type_b`: the row is 26 to press and takes 24, a call is
// 28 from the next; it was 24, 22 and 26 at the classic ones. A row is never under the 24 that a hand finds, `controls::HIT`.)
#[gpui_kit::test]
fn the_rows_of_a_turn_stand_the_way_cursor_puts_them_and_every_row_is_twenty_six_points_to_press(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, commands(3));
    for width in [860.0f32, 600.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(1000.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                view.folds.insert(1, true);
                cx.notify();
            });
            // The rows of the run arrive (`Tempo::ARRIVE`) and its fold opens: the clock goes past both, and then they stand where they stand.
            for _ in 0..3 {
                window.render_frame(cx);
            }
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            for _ in 0..3 {
                window.render_frame(cx);
            }
            let boxes = frames_of(window, cx);
            let at = |name: &str| boxes.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn at {width}px: {:?}", boxes.keys().collect::<Vec<_>>()));
            // The boxes of the dump are whole points (the probe prints them rounded), so a difference of two of them is told to a point.
            let near = |got: f32, want: f32, what: &str| assert!((got - want).abs() <= 1.0, "{what}: {got} against {want} at {width}px: {boxes:?}");
            let (fold, first, second, third, answer) = (at("chat-fold-1"), at("chat-tool-1"), at("chat-tool-2"), at("chat-tool-3"), at("chat-said-4"));
            let (press, takes) = (rich::TOOL_BOX, rich::TOOL_BOX - 2.0);
            assert_eq!((press, takes), (26.0, 24.0), "a row is 26 to press and takes 24 of the list's room, a line of the prose");
            for (ix, row) in [(1, first), (2, second), (3, third)] {
                assert!(row.3 >= press - 0.01 && row.3 >= crate::controls::HIT, "the row {ix} is {press} points to press at {width}px: {row:?}");
            }
            near(second.1 - first.1, takes + S1, "calls are 28 apart");
            near(third.1 - second.1, takes + S1, "calls are 28 apart, all of them");
            // The box of a row is 26 high and takes 24 of the room: one point of it is over the neighbour's room on each side.
            // MENDED to the new fact (b2486, Cursor's group): the first call is a step (14) under the line of its run, and the calls are 4 from each other.
            near(first.1 + 1.0 - (fold.1 + fold.3 - 1.0), crate::chat_ui::list_slots::STEP, "the first call is 14 under the line of its run, and the calls are 4 from each other");
            near(answer.1 - (third.1 + third.3 - 1.0), 14.0, "the answer is 14 under the last call");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_answer_is_fourteen_points_under_a_call_that_is_no_run(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, commands(1));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        let (call, answer) = (boxes["chat-tool-1"], boxes["chat-said-2"]);
        assert!(call.3 >= rich::TOOL_BOX - 0.01, "the row is {} points to press: {call:?}", rich::TOOL_BOX);
        // The probe prints whole points: a difference of two of its boxes is told to a point.
        assert!((answer.1 - (call.1 + call.3 - 1.0) - 14.0).abs() <= 1.0, "the answer is 14 under the call: {call:?} {answer:?} {boxes:?}");
    })
    .unwrap();
}
