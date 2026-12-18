//! The roster over a Manager's field for the starts that are no pane yet (`family::Waiting`, `dispatch`): the row of a start that waits for a Computer stands in the list under the panes, as the
//! one row of an agent's panel, with the reason it waits and `Stop`; a press on `Stop` tells the window which assignment to take back (`ChatEvent::DispatchCancel`) and nothing else; a card
//! with no pane is there for the start alone and goes with it. A real window of GPUI's test context; the window is told the roster by hand and no agent runs. What the window does with the press
//! is tested where the window is (`workspace/dispatch_rows_tests.rs`).

use super::composer_and_bar::frames_of;
use super::foot_height::frames_with_card;
use super::report_row::press;
use super::*;
use crate::family::{Bar, Kin, Waiting};
use crate::rail::Look;
use std::cell::RefCell;
use std::rc::Rc;

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

fn waiting(id: &str, name: &str, says: &str, waits: bool) -> Waiting {
    Waiting { id: id.into(), name: name.into(), word: "Waiting".into(), says: Some(says.into()), waits }
}

fn tell(view: &Entity<ChatView>, kids: Vec<Kin>, starts: Vec<Waiting>, cx: &mut App) {
    let bar = Bar::new(kids, None).with_waiting(starts);
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// The assignments that the Thread asked the window to take back, in the order it asked.
fn listen_for_cancels(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let log = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::DispatchCancel(id) = event {
                log.borrow_mut().push(id.clone());
            }
        })
    });
    (heard, listening)
}

#[gpui_kit::test]
fn a_start_that_waits_for_a_computer_is_a_row_in_the_list_with_its_reason_and_a_stop_that_names_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (heard, _listening) = listen_for_cancels(cx, &view);
    let reason = "devbox: all the places you allowed there are in use (1 of 1)";
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        // Before: one helper at work and no start that waits: the list has no row for a start.
        tell(&view, vec![kin(4, "builder", Look::Working)], Vec::new(), cx);
        let before = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(before.contains_key("chat-family-list"), "the list is open: {:?}", before.keys().filter(|name| name.starts_with("chat-family")).collect::<Vec<_>>());
        assert!(before.keys().all(|name| !name.starts_with("chat-family-waiting")), "no start waits");
        // After: the same helper and one start that waits for a Computer: its row is in the list and has its own Stop inside it, and the helper's row is as it was.
        tell(&view, vec![kin(4, "builder", Look::Working)], vec![waiting("dsp-aaaaaaaaaaaa", "scout", reason, true)], cx);
        let after = frames_of(window, cx);
        let (list, row, stop) = (after["chat-family-list"], after["chat-family-waiting-0"], after["chat-family-waiting-stop-0"]);
        assert!(row.1 >= list.1 - 0.5 && row.1 + row.3 <= list.1 + list.3 + 0.5, "the row is inside the list: {row:?} in {list:?}");
        assert!(stop.0 >= row.0 && stop.0 + stop.2 <= row.0 + row.2 + 0.5 && stop.1 >= row.1 - 0.5 && stop.1 + stop.3 <= row.1 + row.3 + 0.5, "Stop is inside its row: {stop:?} in {row:?}");
        assert!(after.contains_key("chat-family-stop-4"), "the helper's own row still has its own Stop");
        let lines = view.read(cx).family_describe(cx);
        assert!(lines.iter().any(|line| line.starts_with("family bar row: scout") && line.ends_with(reason)), "the dump of the roster lists the start and why it waits: {lines:?}");
    })
    .unwrap();
    press(cx, handle, "chat-family-waiting-stop-0");
    assert_eq!(*heard.borrow(), ["dsp-aaaaaaaaaaaa"], "the press names the assignment and nothing else; the helper is not stopped");
}

#[gpui_kit::test]
fn a_card_with_no_pane_is_there_for_the_start_that_waits_and_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, Vec::new(), vec![waiting("dsp-aaaaaaaaaaaa", "scout", "devbox: all busy", true), waiting("dsp-bbbbbbbbbbbb", "fixer", "devbox: all busy", true)], cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(boxes.contains_key("chat-family-card"), "the card is there: {:?}", boxes.keys().filter(|name| name.starts_with("chat-family")).collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-family-waiting-0") && boxes.contains_key("chat-family-waiting-1"), "a row for each start, in the order they were asked");
        assert!(boxes["chat-family-waiting-0"].1 < boxes["chat-family-waiting-1"].1, "the first asked stands first");
        // The starts went (one was made, the other taken back): the card goes and the names of its rows with it, where a script's `ctl` would click.
        tell(&view, Vec::new(), Vec::new(), cx);
        let gone = frames_of(window, cx);
        assert!(gone.keys().all(|name| !name.starts_with("chat-family-")), "nothing of the roster is drawn: {:?}", gone.keys().filter(|name| name.starts_with("chat-family")).collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_start_held_for_the_person_has_the_same_stop_and_the_row_of_a_start_that_went_is_not_drawn_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (heard, _listening) = listen_for_cancels(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        size_to(window, cx, 900.0);
        tell(&view, vec![kin(4, "builder", Look::Working)], vec![waiting("dsp-cccccccccccc", "scout", "devbox: it may be running", false)], cx);
        let boxes = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        assert!(boxes.contains_key("chat-family-waiting-stop-0"), "a held start can be let go: {:?}", boxes.keys().filter(|name| name.starts_with("chat-family")).collect::<Vec<_>>());
        // It went: the control of its row is not where it was.
        tell(&view, vec![kin(4, "builder", Look::Working)], Vec::new(), cx);
        let after = frames_of(window, cx);
        assert!(!after.contains_key("chat-family-waiting-stop-0") && !after.contains_key("chat-family-waiting-0"), "its row and its Stop are not drawn");
    })
    .unwrap();
    assert!(heard.borrow().is_empty(), "nothing was pressed");
}
