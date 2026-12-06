//! A Thread's rows lie in a file while the Thread is out of sight and unread (`chat::Rows`), and come back whole where the person reads them: the Thread looks as it did, a scroll up
//! reaches a row that was in the file, and the find counts and steps to a word that only a row in the file holds. The agent is a stand-in that is told by hand: 667 turns, 2,001 rows.

use super::jump_glide::let_the_jump_end;
use super::strip_narrow::{Boxes, boxes, settle, size_to};
use super::thought_line::at_rest;
use super::*;
use crate::chat::How;
use crate::widgets;

/// How many turns the Thread has: its rows are three to a turn (the question, the answer and the footer).
const TURNS: usize = 667;
/// The turn that says the word that the find looks for, and the row of its answer.
const NEEDLE_TURN: usize = 13;
const NEEDLE_ROW: usize = 3 * NEEDLE_TURN + 1;
const NEEDLE: &str = "zeppelin";
/// A row within the part of the Thread that the window builds first (the last 300 rows) and far above its end: the answer of turn 600, with 200 rows under it.
const FAR_ROW: usize = 3 * 600 + 1;

fn a_long_thread() -> Vec<Event> {
    let mut events = Vec::new();
    for turn in 0..TURNS {
        events.push(Event::User { text: format!("Question {turn}"), queued: false, files: Vec::new() });
        events.push(Event::Started);
        let said = if turn == NEEDLE_TURN { format!("The {NEEDLE} is in hangar {turn}.") } else { format!("Answer {turn}: nothing to say of it.") };
        events.push(Event::Said { text: said, fresh: true });
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    events
}

/// How many rows the Thread has, asked of the log (a count does not read the rows).
fn rows(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

fn rows_are_filed(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.items.is_filed()))
}

/// The look that the window makes at a Thread that is out of sight, as it makes it for a system that is short of memory: the rows go to the file at once (`tune_history_after`).
fn left_alone(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.let_go_of_rows(true, true)))
}

/// What differs between two pictures of the window, for the words of an assert that failed: the names that only one of them has and the names that stand in another place.
fn differences(before: &Boxes, after: &Boxes) -> String {
    let only_before: Vec<&String> = before.keys().filter(|name| !after.contains_key(*name)).collect();
    let only_after: Vec<&String> = after.keys().filter(|name| !before.contains_key(*name)).collect();
    let moved: Vec<String> = before.iter().filter_map(|(name, was)| after.get(name).filter(|now| *now != was).map(|now| format!("{name}: {was:?} then {now:?}"))).collect();
    format!("only before: {only_before:?}; only after: {only_after:?}; moved: {moved:?}")
}

/// The field is emptied and `text` is typed, and the bar is told as the field tells it: how many items the find then counts.
fn found(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, text: &str) -> usize {
    view.update(cx, |view, cx| view.find_field.update(cx, |field, cx| field.clear(window, cx)));
    view.update(cx, |view, cx| {
        view.find_type(text, window, cx);
        view.find_changed(cx);
    });
    view.read(cx).find.count()
}

#[gpui_kit::test]
fn a_thread_whose_rows_lie_in_a_file_looks_as_it_did_when_it_is_read_again(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_long_thread());
    assert_eq!(rows(cx, &terminal), 3 * TURNS);
    // A pane wide enough for the strip of the history rail, so that what the strip shows of the Thread is part of the picture, and settled before the first picture is taken: the strip
    // learns the room it has a frame after the pane's size is known, so a picture taken in the same breath as a resize shows the room of the size before.
    size_to(cx, handle, 1280.0, 700.0);
    // The reader is far above the end, where no turn is the last.
    cx.update(|cx| view.update(cx, |view, cx| view.reveal(FAR_ROW, cx)));
    settle(cx, handle);
    let before = boxes(cx, handle);
    assert!(before.keys().any(|name| name.starts_with("chat-said-")), "the Thread draws its rows: {:?}", before.keys().collect::<Vec<_>>());
    assert!(before.contains_key("history-rail"), "the strip is drawn at this width: {:?}", before.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    assert!(left_alone(cx, &terminal), "the rows go to the file");
    assert!(rows_are_filed(cx, &terminal));
    assert_eq!(rows(cx, &terminal), 3 * TURNS, "the count is told with the rows in the file");
    assert!(rows_are_filed(cx, &terminal), "and asking it did not bring them back");
    settle(cx, handle);
    assert!(!rows_are_filed(cx, &terminal), "the first frame read them back");
    let after = boxes(cx, handle);
    assert!(before == after, "the Thread draws the same rows in the same places, with the same strip: {}", differences(&before, &after));
}

#[gpui_kit::test]
fn a_scroll_up_reaches_a_row_that_was_in_the_file_and_the_find_counts_and_steps_to_its_words(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_long_thread());
    cx.update_window(handle, |_, window, cx| {
        let drawn = at_rest(window, cx);
        assert!(!drawn.contains_key(&format!("chat-said-{NEEDLE_ROW}")), "the row of the word is far above the end and is not drawn");
    })
    .unwrap();
    assert!(left_alone(cx, &terminal));
    // The person goes up to the row. The window builds the last 300 rows of a long Thread and the rest when it is asked (the way to the earlier rows, a tick of the strip, a find): the
    // row is built, read back from the file and drawn.
    let drawn = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.reveal(NEEDLE_ROW, cx));
            at_rest(window, cx)
        })
        .unwrap();
    assert!(drawn.contains_key(&format!("chat-said-{NEEDLE_ROW}")), "the row that was in the file is drawn: {:?}", drawn.keys().filter(|name| name.starts_with("chat-said-")).collect::<Vec<_>>());
    assert!(!rows_are_filed(cx, &terminal));
    // The Thread is left again, and the find reads the file's rows: it counts the one row that says the word and steps to it.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        at_rest(window, cx);
    })
    .unwrap();
    assert!(left_alone(cx, &terminal));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        assert_eq!(found(&view, window, cx, NEEDLE), 1, "one row of the file says the word");
        assert_eq!(found(&view, window, cx, "nowhere to be seen"), 0);
        assert_eq!(found(&view, window, cx, NEEDLE), 1);
        view.update(cx, |view, cx| view.find_step(true, cx));
    })
    .unwrap();
    let_the_jump_end(cx, handle);
    let drawn = cx.update_window(handle, |_, window, cx| at_rest(window, cx)).unwrap();
    assert!(drawn.contains_key(&format!("chat-said-{NEEDLE_ROW}")), "the find stepped to the row that was in the file: {:?}", drawn.keys().filter(|name| name.starts_with("chat-said-")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_thread_that_went_to_its_file_has_already_answered_what_the_saves_of_the_window_ask(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, _view) = chat_window(cx, true, a_long_thread());
    let signs_before = cx.update(|cx| crate::chat::sign_in_signs::of_rows(&terminal.read(cx).chat().expect("a Thread").items));
    assert!(left_alone(cx, &terminal), "the rows went to their file");
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a Thread");
        assert!(log.items.is_filed());
        // The saves and looks ask with these names (`workspace::carry_on`, `card::turn_group`, `sign_in_memory`). A question that would read the rows if it were asked finds the answer kept: nothing is read back.
        let seam: Option<String> = log.items.memo(crate::chat::filed_rows::SEAM, |_| panic!("the rows were read back for the note of a switch of agent"));
        let kept = log.items.memo(crate::chat::filed_rows::LAST_KEPT, |_| -> Option<(usize, crate::chat_checkpoint::Turn)> { panic!("the rows were read back for the last kept turn") });
        assert!(seam.is_none() && kept.is_none(), "this Thread was never switched and kept no turn");
        let signs = log.items.memo(crate::chat::filed_rows::SIGN_IN, |_| -> (usize, bool) { panic!("the rows were read back for the sign-in of the agent") });
        assert_eq!(signs, signs_before, "the answer that was kept is the answer of the rows as they were");
        assert!(signs.0 > 0 && !signs.1, "this agent spoke and never asked to sign in: {signs:?}");
        assert!(log.items.is_filed(), "and the rows are still in their file");
    });
}
