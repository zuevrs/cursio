//! `/exit` and `/quit` in a Thread (b2399): the pane of the Thread is closed as a press on its own x closes it, and nothing is said to the agent (an agent that advertises a command of the name keeps it:
//! `chat_ui::tests::slash_exit_doors`). The word is a screen of the agent's terminal that a Thread cannot show, and said to the model it would do nothing.

use super::menus_and_slash::{one_turn, slash_window, write_and_send};
use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// How many times the Thread asked its window to close its pane: told once the update that asked is over (GPUI hands an event to its listeners when the outermost update ends).
fn counting_closes(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<Cell<usize>>, impl Sized + use<>) {
    let closes = Rc::new(Cell::new(0));
    let kept = closes.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::CloseThread) {
                kept.set(kept.get() + 1);
            }
        })
    });
    (closes, listening)
}

fn omp_window(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let hello = Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) };
    slash_window(cx, vec![hello])
}

#[gpui_kit::test]
fn exit_typed_asks_the_window_to_close_the_pane_and_is_not_said_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (closes, _listening) = counting_closes(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/exit", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(closes.get(), 1, "the pane is asked to be closed, once");
    assert!(said_so().is_empty(), "the word is the window's: it does not reach the model, {:?}", said_so());
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as it is for a command that was run")).unwrap();
}

#[gpui_kit::test]
fn quit_does_the_same_whatever_its_case(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (closes, _listening) = counting_closes(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/QUIT", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(closes.get(), 1);
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn words_after_the_name_are_no_close(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (closes, _listening) = counting_closes(&view, cx);
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/exit now", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(closes.get(), 0, "`/exit now` is not the bare word: it goes where every other command with words goes");
}

#[gpui_kit::test]
fn the_row_of_the_menu_closes_the_pane_and_the_word_that_was_begun_leaves_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (closes, _listening) = counting_closes(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/exi", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/exit").count(), 1, "the window's row, and not that of the agent's screen beside it: {rows:?}");
        let at = rows.iter().position(|row| row == "/exit").unwrap();
        view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is not left in the field");
        assert!(view.read(cx).offers().is_none(), "and the list is shut");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(closes.get(), 1);
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_bare_slash_does_not_list_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert!(!rows.iter().any(|row| row == "/exit" || row == "/quit"), "one Return too many on an empty menu would close the Thread: {rows:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn omp_closes_its_pane_by_the_word_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_window(cx);
    let (closes, _listening) = counting_closes(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/exit", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(closes.get(), 1, "omp's screen has the word and a Thread cannot show it: the Thread is what the word ends");
    assert!(said_so().is_empty(), "{:?}", said_so());
}
