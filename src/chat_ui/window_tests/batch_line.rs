//! The line of a batch of work, as the window draws it (his A987a, b2488 and b2489): the words are Cursor's (the action, then the details, then the stat of the edits) and,
//! while the batch is open, the action is the present verb (`Editing 1 file, explored 1 file, ran 1 command +2 -1`), swept as the verb of a call that runs is; when the agent
//! says something after the work the batch is settled, and the verb is the past one in the same place and still. The data of the words is in `activity/batch_words_tests.rs`
//! and `tests/batch_line_words.rs`. A box is read as the window drew it: `chat-runverb-N` is the action (and has the second name `-at-work` while it is swept),
//! `chat-runwords-N` the details of a line that counts up, `chat-runplus-N` and `chat-runminus-N` the two halves of the stat.

use super::follow_and_line::began;
use super::glyph_field::{pass as step, without_motion};
use super::message_time::{at, boxes, said, settle, size_to, tell, user};
use super::*;
use crate::chat::{Detail, Event};
use std::time::Duration;

/// A call that begins and ends, with what it printed or changed.
fn call(id: &str, title: &str, kind: &str, details: Vec<Detail>) -> [Event; 2] {
    [began(id, title, kind), Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }]
}

/// The first batch of a turn that goes on: a command, a read and an edit of three lines (one taken away, two put in): `Editing 1 file, explored 1 file, ran 1 command +2 -1`.
fn first_batch() -> Vec<Event> {
    let mut told = vec![user("tidy the parser"), Event::Started, Event::Working { doing: None, secs: 0 }];
    told.extend(call("c1", "Run cargo test", "execute", Vec::new()));
    told.extend(call("r1", "Read src/parser.rs", "read", Vec::new()));
    told.extend(call("e1", "Edited src/lib.rs", "edit", vec![Detail::File("/w/src/lib.rs".into()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())]));
    told
}

/// The same batch with many more things looked at and run, so that the words of its line are longer than a narrow pane.
fn long_batch() -> Vec<Event> {
    let mut told = first_batch();
    for n in 2..11 {
        told.extend(call(&format!("r{n}"), &format!("Read src/part{n}.rs"), "read", Vec::new()));
    }
    for n in 2..7 {
        told.extend(call(&format!("c{n}"), &format!("Run cargo test part{n}"), "execute", Vec::new()));
    }
    told
}

/// Time goes by on both clocks, and the Thread is drawn again at it.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    step(cx, Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

fn window(cx: &mut TestAppContext, told: Vec<Event>, width: f32) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = grouped_window(cx, true, told);
    size_to(cx, handle, width, 1_100.0);
    later(cx, handle, &view, 2_000);
    (guard, handle, terminal, view)
}

/// A box as the window drew it: `(x, y, width, height)`.
type Square = (f32, f32, f32, f32);

/// The line of a run: the item that it is of, whether its action is swept, and the box of its action.
type RunLine = (usize, bool, Square);

/// The lines of the runs that the window drew, from the top of the Thread down.
fn verbs(found: &super::message_time::Boxes) -> Vec<RunLine> {
    let mut lines: Vec<_> = found
        .iter()
        .filter_map(|(name, one)| {
            let ix: usize = name.strip_prefix("chat-runverb-")?.parse().ok()?;
            Some((ix, found.contains_key(&format!("chat-runverb-{ix}-at-work")), *one))
        })
        .collect();
    lines.sort_by_key(|(ix, ..)| *ix);
    lines
}

fn describe(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).runs_describe(cx))
}

#[gpui_kit::test]
fn the_line_of_a_batch_at_work_has_its_action_its_details_and_its_stat_in_one_row_from_the_edge_of_the_text(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = window(cx, first_batch(), 860.0);
    // What the dump says of the run is the line as it settles: the same words in the past. Mended to the new fact (b3958): the one file that was changed is said by its name; the
    // one that was read after it is one of the things looked at, and is counted.
    assert_eq!(describe(cx, &view), vec!["run 1: Edited lib.rs, explored 1 file, ran 1 command +2 -1".to_string()]);
    let found = boxes(cx, handle);
    let names: Vec<_> = found.keys().filter(|name| name.starts_with("chat-run")).collect();
    assert!(found.contains_key("chat-runverb-1") && found.contains_key("chat-runverb-1-at-work"), "the action of a batch that is open is swept, and says so: {names:?}");
    let (line, verb, words, plus, minus) = (at(&found, "chat-fold-1"), at(&found, "chat-runverb-1"), at(&found, "chat-runwords-1"), at(&found, "chat-runplus-1"), at(&found, "chat-runminus-1"));
    // The action comes first, then the details, then the two halves of the stat, each after the one before and none over it.
    assert!(verb.0 + verb.2 <= words.0 + 0.5, "the details come after the action: {verb:?} {words:?}");
    assert!(words.0 + words.2 <= plus.0 + 0.5, "the stat comes after the details: {words:?} {plus:?}");
    assert!(plus.0 + plus.2 <= minus.0 + 0.5, "the part that was taken out comes after the part that was put in: {plus:?} {minus:?}");
    // They are one row: the middle of each is at the height of the middle of the action.
    let row = verb.1 + verb.3 / 2.0;
    for (what, part) in [("details", words), ("plus", plus), ("minus", minus)] {
        assert!((part.1 + part.3 / 2.0 - row).abs() <= 2.0, "the {what} are in the row of the action: {part:?} against {verb:?}");
    }
    // And the words begin where the words of the prose begin: the line stands at the edge of the column and has the room of the one outdent on both sides.
    assert!((verb.0 - (line.0 + crate::chat_ui::user_box::OUTDENT)).abs() <= 0.5, "the action begins at the edge of the text: {verb:?} in {line:?}");
    assert!(minus.0 + minus.2 <= line.0 + line.2 + 0.5, "and the stat is inside the line: {minus:?} in {line:?}");
}

#[gpui_kit::test]
fn the_action_turns_to_the_past_in_the_same_place_when_the_agent_says_something_after_the_work(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = window(cx, first_batch(), 860.0);
    let before = boxes(cx, handle);
    let (verb, plus) = (at(&before, "chat-runverb-1"), at(&before, "chat-runplus-1"));
    assert!(before.contains_key("chat-runverb-1-at-work"), "the batch is open: {:?}", verbs(&before));
    // The agent says what it found: the batch is over, and the turn goes on.
    tell(cx, handle, &terminal, &view, vec![said("The parser is tidier now; I will run the tests.")]);
    later(cx, handle, &view, 800);
    let after = boxes(cx, handle);
    assert!(after.contains_key("chat-runverb-1"), "the line has its action still: {:?}", verbs(&after));
    assert!(!after.contains_key("chat-runverb-1-at-work"), "and it is not swept any more: {:?}", verbs(&after));
    let (now, stat) = (at(&after, "chat-runverb-1"), at(&after, "chat-runplus-1"));
    assert!((now.0 - verb.0).abs() <= 0.5 && (now.1 - verb.1).abs() <= 0.5, "the action stays where it was: {verb:?} then {now:?}");
    // Mended to the new fact (the words of the line are 15, `THREAD_ROW`, where they were 14): `Editing` and `Edited` differ by 9 points at 15 (by 8 at 14), and the stat is that much to the left.
    assert!((stat.0 - plus.0).abs() <= 9.5, "and so does the stat, but for the width of the verb, which is a word longer or shorter than `Editing`: {plus:?} then {stat:?}");
    // The words that the dump gives are the same as they were.
    assert_eq!(describe(cx, &view), vec!["run 1: Edited lib.rs, explored 1 file, ran 1 command +2 -1".to_string()]);
}

#[gpui_kit::test]
fn of_two_batches_with_a_sentence_between_only_the_one_that_goes_on_is_swept(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = first_batch();
    told.push(said("Now the tests, one after the other."));
    told.extend(call("c7", "Run cargo test one", "execute", Vec::new()));
    told.extend(call("c8", "Run cargo test two", "execute", Vec::new()));
    let (_guard, handle, _terminal, view) = window(cx, told, 860.0);
    let found = boxes(cx, handle);
    let lines = verbs(&found);
    assert_eq!(lines.len(), 2, "two runs, each with the action in its line: {lines:?} in {:?}", describe(cx, &view));
    assert!(!lines[0].1, "the first batch is over, the agent spoke after it: {lines:?}");
    assert!(lines[1].1, "the second goes on: {lines:?}");
    assert!(lines[0].2.1 < lines[1].2.1, "the first is above the second: {lines:?}");
}

#[gpui_kit::test]
fn the_stat_is_never_cut_and_the_details_are_what_a_narrow_pane_cuts(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = window(cx, long_batch(), 1_400.0);
    let wide = boxes(cx, handle);
    let (w_words, w_plus, w_minus) = (at(&wide, "chat-runwords-1"), at(&wide, "chat-runplus-1"), at(&wide, "chat-runminus-1"));
    size_to(cx, handle, 380.0, 1_100.0);
    later(cx, handle, &view, 800);
    let narrow = boxes(cx, handle);
    let (line, n_words, n_plus, n_minus) = (at(&narrow, "chat-fold-1"), at(&narrow, "chat-runwords-1"), at(&narrow, "chat-runplus-1"), at(&narrow, "chat-runminus-1"));
    assert!(n_words.2 + 1.0 < w_words.2, "the details are cut by the narrow pane: {w_words:?} wide, {n_words:?} narrow");
    assert!((n_plus.2 - w_plus.2).abs() <= 0.5 && (n_minus.2 - w_minus.2).abs() <= 0.5, "the stat is not: {w_plus:?} {w_minus:?} wide, {n_plus:?} {n_minus:?} narrow");
    assert!(n_minus.0 + n_minus.2 <= line.0 + line.2 + 0.5, "and it stays inside the line: {n_minus:?} in {line:?}");
}

#[gpui_kit::test]
fn with_reduced_motion_the_action_is_plain_words_in_the_same_place(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = window(cx, first_batch(), 860.0);
    let moving = boxes(cx, handle);
    let (verb, words) = (at(&moving, "chat-runverb-1"), at(&moving, "chat-runwords-1"));
    without_motion(cx, |cx| {
        later(cx, handle, &view, 800);
        let still = boxes(cx, handle);
        assert!(still.contains_key("chat-runverb-1-at-work"), "an open batch is told to a script as it is without motion: {:?}", verbs(&still));
        let (now, details) = (at(&still, "chat-runverb-1"), at(&still, "chat-runwords-1"));
        assert!((now.2 - verb.2).abs() <= 0.5 && (now.1 - verb.1).abs() <= 0.5, "the action takes the same room as plain words: {verb:?} swept, {now:?} plain");
        assert!((details.0 - words.0).abs() <= 0.5, "and the details begin where they did: {words:?} then {details:?}");
    });
}
