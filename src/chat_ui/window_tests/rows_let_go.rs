//! What the window keeps of the rows that are above the ones it builds: a Thread that is lived in for a day builds only its last rows (`chat_msgs::first_from`), and what was made for a
//! row that went above them (the blocks of its answer, the stops of the keyboard that its row asked for) is let go of; the answers are made again where the person asks for those rows, and a stop where its row is drawn. The rule is
//! pinned by what the caches hold after each step, and never by how long a step took.

use super::follow_and_line::hear;
use super::scroll_scan::{answer, done, said, user};
use super::*;

/// One turn as the engine tells it: a message, and an answer long enough to be a row for each of its blocks (more than `code_blocks::SPLIT_BYTES`), so that the window caches its blocks.
fn turn(at: usize) -> Vec<Event> {
    vec![user(&format!("Question {at}")), Event::Started, said(answer(3, 120), true), done()]
}

/// The items whose answers the window has cached, in order, and where the built rows begin.
fn cached(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Vec<usize>, usize) {
    cx.update(|cx| {
        let view = view.read(cx);
        let mut held: Vec<usize> = view.said_blocks.borrow().keys().copied().collect();
        held.sort_unstable();
        (held, view.from)
    })
}

/// The items that the stops of the window were asked for by their number, in order, each once.
fn stopped(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<usize> {
    cx.update(|cx| {
        let mut held: Vec<usize> = view.read(cx).stops.borrow().keys().filter_map(|name| crate::chat_ui::stops::item_of_stop(name)).collect();
        held.sort_unstable();
        held.dedup();
        held
    })
}

#[gpui_kit::test]
fn the_answers_and_stops_made_for_rows_above_the_built_ones_are_let_go_and_the_answers_made_again_where_those_rows_are_asked_for(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // The Thread grows in front of the reader, a turn at a time, past the rows that are built at first: the built rows move on to the end (`sync`: twice what is built).
    for at in 0..220 {
        hear(cx, handle, &terminal, &view, turn(at));
    }
    let (held, from) = cached(cx, &view);
    assert!(from > 0, "the rows that are built have moved on from the first: {from}");
    assert!(!held.is_empty(), "the answers of the rows that are built are cached");
    assert!(held.iter().all(|at| *at >= from), "no answer is cached for a row above the built ones (they begin at {from}): {held:?}");
    let stops = stopped(cx, &view);
    assert!(stops.iter().all(|at| *at >= from), "no stop is held for a row above the built ones (they begin at {from}): {:?}", &stops[..stops.len().min(6)]);

    // The person asks for the earlier rows: they are built again, and the answers among them are cached once more.
    cx.update(|cx| view.update(cx, |view, cx| view.widen_to(0, cx)));
    let (held, from) = cached(cx, &view);
    assert_eq!(from, 0, "all the rows are built");
    assert_eq!(held.first().copied(), Some(1), "the first answer of the Thread (its second item) is cached again: {:?}", &held[..held.len().min(4)]);
}

#[gpui_kit::test]
fn the_stops_of_the_rows_above_the_given_item_go_and_the_thread_own_stops_and_the_rows_from_it_on_stay(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let named = |cx: &mut TestAppContext, name: &str| cx.update(|cx| view.read(cx).stops.borrow().contains_key(name));
    cx.update(|cx| {
        let view = view.read(cx);
        for name in ["msg-row-2", "tool-open-3", "thought-open-4", "msg-row-5", "chat-fold-8", "keep-send", "call-open-t3-1"] {
            view.stop_handle(name, cx);
        }
        view.group_handle("msg-row-1", cx);
        view.group_handle("chat-fold-9", cx);
        view.let_go_of_stops_above(5);
    });
    for gone in ["msg-row-2", "tool-open-3", "thought-open-4", "msg-row-1#group"] {
        assert!(!named(cx, gone), "the stop `{gone}` is of a row above item 5, which is not built");
    }
    for stays in ["msg-row-5", "chat-fold-8", "chat-fold-9#group", "keep-send", "call-open-t3-1"] {
        assert!(named(cx, stays), "the stop `{stays}` is of a row from item 5 on, or no row's");
    }
}

#[test]
fn a_stop_that_a_row_asks_for_by_its_number_says_which_item_it_is_for_and_the_others_stay() {
    use crate::chat_ui::stops::item_of_stop;
    assert_eq!(item_of_stop("msg-row-12"), Some(12));
    assert_eq!(item_of_stop("msg-row-12#group"), Some(12));
    assert_eq!(item_of_stop("tool-open-7"), Some(7));
    assert_eq!(item_of_stop("thought-open-0"), Some(0));
    assert_eq!(item_of_stop("chat-fold-301#group"), Some(301));
    // What is the Thread's own, or is named by a call's id, belongs to no row that goes above the built ones.
    assert_eq!(item_of_stop("chat-send-stop"), None);
    assert_eq!(item_of_stop("call-open-t3-1"), None);
    assert_eq!(item_of_stop("msg-row-"), None);
    assert_eq!(item_of_stop("msg-row-x"), None);
}
