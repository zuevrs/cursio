//! The fold of a finished turn in a window: its line says nothing of what failed (Cursor's way; the dump of the Thread has the number),
//! and the end of a turn takes the words that the agent said between its steps into the fold in the one move of every fold, so that a
//! person who was reading them sees them go in a short time and not in a frame. The logic is in `tests/fold_failures.rs` and
//! `activity::fold_failures`.

use super::*;

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str, ok: bool, details: Vec<Detail>) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok, details, stopped: false }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// A turn that read a file, ran two commands and said its answer (his message, three calls, the answer and the footer: six items). When
/// `fails` the last command fails with its code.
fn a_closed_turn(fails: bool) -> Vec<Event> {
    let out = |text: &str| Detail::Output(text.into());
    let last = if fails { vec![out("test c ... FAILED"), Detail::Exit(101)] } else { vec![out("test c ... ok")] };
    vec![
        Event::User { text: "check the parser".into(), queued: false, files: Vec::new() },
        Event::Started,
        began("a", "Read src/lib.rs", "read"),
        ended("a", "Read src/lib.rs", true, Vec::new()),
        began("b", "Run cargo build", "execute"),
        ended("b", "Run cargo build", true, vec![out("Finished")]),
        began("c", "Run cargo test", "execute"),
        ended("c", "Run cargo test", !fails, last),
        said("All of it ran."),
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

// Cursor's way (fix7_thread_look): a failure is not drawn red and is not counted in the words of the line, and the dump of the Thread keeps the number. MENDED to the new
// fact of b4866: the closed line of a turn whose LAST command failed used to say so after its words (`fix186` t2, b768) while the line of a lone command that failed said nothing,
// and Cursor's line says neither; so the closed line says nothing of a failure and is as wide, and as high, as the line of a turn that had none.
#[gpui_kit::test]
fn the_closed_line_of_a_turn_whose_last_command_failed_says_nothing_of_it_and_is_the_line_of_a_turn_that_had_no_failure(cx: &mut TestAppContext) {
    // Two turns, the same but for the last command: the lines of both say what was done, and neither says that a command failed.
    let mut told = a_closed_turn(false);
    told.extend(a_closed_turn(true));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    // Mended to the new fact: the words of every row begin `TEXT_IN` further in, so the narrow pane that has the room that 480 had is 492.
    for width in [860.0f32, 480.0 + user_box::TEXT_IN] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            // Item 1 is the first of the work of the first turn, and item 7 of the second: each turn is his message, three calls, the answer
            // and the footer.
            assert!(boxes.contains_key("chat-fold-1") && boxes.contains_key("chat-fold-7"), "both turns are one closed line at {width}px: {:?}", boxes.keys().collect::<Vec<_>>());
            let (fine, bad) = (boxes["chat-fold-1"], boxes["chat-fold-7"]);
            assert!((bad.2 - fine.2).abs() <= 0.5, "the line of the turn whose last command failed is as wide as the other ({} against {}) at {width}px", bad.2, fine.2);
            assert!((bad.3 - fine.3).abs() <= 0.5, "and as high at {width}px: {} against {}", bad.3, fine.3);
            assert!(boxes.keys().all(|name| !name.starts_with("chat-last-failed-")), "no note stands after the words of either: {:?}", boxes.keys().collect::<Vec<_>>());
            // What the line does not say, the dump of the Thread does, as a number on the entry of the run that had it.
            let runs = view.read(cx).runs_describe(cx);
            assert!(runs.iter().any(|run| run.starts_with("run 1:") && !run.contains("failed")), "the run that went well has no count: {runs:?}");
            assert!(runs.iter().any(|run| run.starts_with("run 7:") && run.ends_with(" | failed: 1") && !run.contains("last command")), "the run that had a failure has its number and no note: {runs:?}");
            assert!(runs.iter().all(|run| !run.split(" | ").next().unwrap_or_default().contains("1 failed")), "and the words of the line do not count the calls that failed: {runs:?}");
        })
        .unwrap();
    }
}

/// A turn that goes on, as an agent says it: words before the first step and between the steps, and the last words, which are its answer.
fn a_turn_that_goes_on() -> Vec<Event> {
    vec![
        Event::User { text: "fix the parser".into(), queued: false, files: Vec::new() },
        Event::Started,
        said("I will start by reading how the parser takes a line, and then I will look for where it stops."),
        began("t1", "Read src/parser.rs", "read"),
        ended("t1", "Read src/parser.rs", true, Vec::new()),
        said("It stops at the first blank line, so the fix is in the loop that looks for the next one."),
        began("t2", "Edit src/parser.rs", "edit"),
        ended(
            "t2",
            "Edit src/parser.rs",
            true,
            vec![Detail::File("src/parser.rs".into()), Detail::Removed("while !blank(line) {".into()), Detail::Added("while more(line) {".into())],
        ),
        said("The parser reads past a blank line now."),
    ]
}

/// How far the answer (item 5) is under the first thing of the turn, which is the narration (item 1) while the turn goes on and the line of
/// the fold when it is over: the room that what the agent said and did between them takes.
fn span(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, first: &str) -> f32 {
    boxes["chat-said-5"].1 - boxes[first].1
}

#[gpui_kit::test]
fn the_words_between_steps_go_into_the_fold_in_the_move_of_a_fold_when_the_turn_ends_and_not_in_one_frame(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_goes_on());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let going = frames_of(window, cx);
        assert!(!going.contains_key("chat-fold-1"), "a turn that goes on has no fold over its first words: {:?}", going.keys().collect::<Vec<_>>());
        let before = span(&going, "chat-said-1");
        assert!(before > 3.0 * 28.0, "the words and the steps between the narration and the answer take room: {before}");
        // The turn ends. In the frame that it ends in, the words are still there, under the line that now stands over them. (One frame and no
        // more: what is read of it is the boxes of the names that it draws, and the move runs on the clock of the window, which time that
        // goes by between two frames of a test would move on.)
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        let now = boxes_drawn();
        assert!(now.contains_key("chat-fold-1"), "the turn is a line now: {:?}", now.keys().collect::<Vec<_>>());
        let at_the_start = span(&now, "chat-fold-1");
        // (The rows of a fold that is open are set a little closer than the same rows were on their own, so the answer comes up by those
        // gaps in this frame, 16 points of 190 at 860 wide: it is whole but for them. Without the move it is the line and nothing else, 43.)
        assert!(
            at_the_start > before - 30.0,
            "what the agent said stays where it was as the turn ends, under the line that comes: {at_the_start} against {before}"
        );
        // Part of the way: they are going, and the answer comes up as they do.
        crate::widgets::advance_clock(std::time::Duration::from_millis(20));
        window.render_frame(cx);
        let half = span(&boxes_drawn(), "chat-fold-1");
        // Whole: they have gone, and the answer is under the line.
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        let _ = frames_of(window, cx);
        let gone = frames_of(window, cx);
        let at_the_end = span(&gone, "chat-fold-1");
        assert!(half < at_the_start - 5.0 && half > at_the_end + 5.0, "on the way the room is between the two: {at_the_start} > {half} > {at_the_end}");
        assert!(at_the_end < 3.0 * 28.0, "when it is over only the line is over the answer: {at_the_end}");
        assert!(!gone.contains_key("chat-said-1"), "the words of the narration are inside the fold: {:?}", gone.keys().collect::<Vec<_>>());
        assert!(gone.contains_key("chat-said-5"), "the answer stays");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_that_was_not_seen_to_go_on_is_a_line_at_once_and_a_press_on_the_line_opens_the_words_again(cx: &mut TestAppContext) {
    // A conversation that is told whole (a session that is loaded) has nothing to move: it is drawn as it ends up.
    let mut told = a_turn_that_goes_on();
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key("chat-fold-1") && !shut.contains_key("chat-said-1"), "the words are in the fold: {:?}", shut.keys().collect::<Vec<_>>());
        assert!(span(&shut, "chat-fold-1") < 3.0 * 28.0, "the answer is under the line at once");
        click_on(window, cx, "chat-fold-1");
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        let _ = frames_of(window, cx);
        let open = frames_of(window, cx);
        assert!(open.contains_key("chat-said-1") && open.contains_key("chat-said-3"), "a press opens the fold to the words that the agent said, and to the steps");
    })
    .unwrap();
}
