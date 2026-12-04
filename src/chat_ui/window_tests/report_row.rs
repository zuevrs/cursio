//! The report of a helper in a Manager's Thread is a row with something to press (`Item::Report`, `build214` t1): the helper's mark, its name as a button
//! that asks the window to open its pane (the door that `Open` of the roster is), and a chevron that unfolds the whole of what it said where the line holds
//! only the first of it. A helper whose pane is no longer among the ones this Thread started has its name as words, and a short report has no chevron.
//! The window is told the roster by hand and the reports as the engine tells them: no agent runs.

use super::composer_and_bar::frames_of;
use super::mentions_and_drafts::click_on;
use super::*;
use crate::chat::{Event, How};
use crate::family::{Bar, Kin};
use crate::rail::Look;
use crate::wire::AgentState;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

fn report(pane: u32, name: &str, state: AgentState, said: &str) -> Event {
    Event::Report { pane, name: name.into(), state, said: said.into() }
}

/// A Manager's Thread: the person asked for work, the helpers reported (items 1 and on), and the Manager took note of the last report.
fn manager_thread(reports: Vec<Event>) -> Vec<Event> {
    let mut said = vec![Event::User { text: "build the settings page".into(), queued: false, files: Vec::new() }];
    said.extend(reports);
    said.push(Event::Said { text: "Noted.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

/// The window is told this roster, as the workspace tells it at every drawing.
fn tell(view: &Entity<ChatView>, kids: Vec<Kin>, cx: &mut App) {
    let bar = Bar::new(kids, None);
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

/// A pane `width` wide and tall enough for every row of these Threads, even with a long report open, drawn three times so that what is laid out has settled
/// (the line of a note is cut to the width the list has said it has).
fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(4000.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// The pane numbers that a press on a name asked the window to open.
pub(super) fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<u32>>>, gpui_kit::Subscription) {
    let opened = Rc::new(RefCell::new(Vec::<u32>::new()));
    let heard = opened.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::FamilyOpen(pane) = event {
                heard.borrow_mut().push(*pane);
            }
        })
    });
    (opened, listening)
}

/// A press on `name` in a turn of the window of its own: what the press made the Thread say is heard by `listen` when this returns, and not before (an
/// event is told when the turn that made it ends).
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, name)).unwrap();
}

fn drawn(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-report")).collect()
}

#[gpui_kit::test]
fn a_report_is_one_row_with_the_helpers_mark_and_its_name_as_a_button_that_asks_for_its_pane(cx: &mut TestAppContext) {
    let said = manager_thread(vec![
        report(4, "builder", AgentState::Done, "Settings page written"),
        report(5, "reviewer", AgentState::Waiting, "Run the tests before I merge?"),
        report(6, "fixer", AgentState::Error, "Build failed: missing semicolon in settings.rs"),
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let (opened, _listening) = listen(cx, &view);
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
            tell(&view, vec![kin(4, "builder", Look::Done), kin(5, "reviewer", Look::Waiting), kin(6, "fixer", Look::Error)], cx);
            size_to(window, cx, 860.0);
            let boxes = frames_of(window, cx);
            for ix in [1usize, 2, 3] {
                let (mark, name, words) = (
                    boxes.get(&format!("chat-report-mark-{ix}")).copied().unwrap_or_else(|| panic!("{appearance:?}: the row {ix} has the helper's mark: {:?}", drawn(&boxes))),
                    boxes.get(&format!("chat-report-name-{ix}")).copied().unwrap_or_else(|| panic!("{appearance:?}: and its name as a button: {:?}", drawn(&boxes))),
                    boxes.get(&format!("chat-report-{ix}")).copied().unwrap_or_else(|| panic!("{appearance:?}: and its words: {:?}", drawn(&boxes))),
                );
                assert!(mark.0 + mark.2 <= name.0 + 0.5 && name.0 + name.2 <= words.0 + 0.5, "{appearance:?}: the mark, the name and the words stand in that order on one line: {mark:?} {name:?} {words:?}");
                assert!(name.3 <= 20.0 && (words.3 - name.3).abs() <= 1.0, "{appearance:?}: one line of the small words: the name {name:?}, the words {words:?}");
                assert!(!boxes.contains_key(&format!("chat-report-more-{ix}")), "{appearance:?}: a report that fits its line has no chevron: {:?}", drawn(&boxes));
            }
        })
        .unwrap();
        // A press on a name asks for the pane of that helper, and on nothing else of the row.
        opened.borrow_mut().clear();
        press(cx, handle, "chat-report-name-2");
        assert_eq!(*opened.borrow(), [5], "{appearance:?}: the name of the reviewer asks for pane 5");
        press(cx, handle, "chat-report-name-3");
        assert_eq!(*opened.borrow(), [5, 6], "{appearance:?}: and the name of the fixer for pane 6");
        press(cx, handle, "chat-report-3");
        assert_eq!(*opened.borrow(), [5, 6], "{appearance:?}: its words are words and ask for nothing");
    }
}

#[gpui_kit::test]
fn the_name_of_a_helper_that_is_gone_is_words_with_nothing_to_press(cx: &mut TestAppContext) {
    let said = manager_thread(vec![report(4, "builder", AgentState::Done, "Settings page written"), report(9, "scout", AgentState::Done, "Read the lockfile")]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let (opened, _listening) = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        // No roster at all, as a Thread that is read from the agent's own file has none: neither name is a button, and both are still said.
        size_to(window, cx, 860.0);
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-report-name-1") && !boxes.contains_key("chat-report-name-2"), "no pane, no button: {:?}", drawn(&boxes));
        assert!(boxes.contains_key("chat-report-1") && boxes.contains_key("chat-report-mark-1"), "the row is there with its words and its mark: {:?}", drawn(&boxes));
        // The roster has builder (pane 4) only: scout's pane was closed, and its name is the only one that stops being a button.
        tell(&view, vec![kin(4, "builder", Look::Done)], cx);
        size_to(window, cx, 860.0);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-report-name-1"), "the helper that is still there has its button: {:?}", drawn(&boxes));
        assert!(!boxes.contains_key("chat-report-name-2"), "the one that went has none: {:?}", drawn(&boxes));
        assert!(boxes.contains_key("chat-report-2"), "but its report is still read: {:?}", drawn(&boxes));
    })
    .unwrap();
    press(cx, handle, "chat-report-2");
    assert!(opened.borrow().is_empty(), "words open nothing");
    press(cx, handle, "chat-report-name-1");
    assert_eq!(*opened.borrow(), [4], "and the name of the helper that is there opens its pane");
}

#[gpui_kit::test]
fn a_report_of_more_than_a_line_has_a_chevron_that_unfolds_all_of_it_and_folds_it_again(cx: &mut TestAppContext) {
    let sentence = "The settings page is written and its tests pass, and the one thing left open is the dark theme of the toggle. ";
    let three_hundred = sentence.repeat(3);
    let twelve_hundred = sentence.repeat(11);
    let several_lines = "Build failed\nmissing semicolon in settings.rs\nthe fix is one character\nnothing else changed";
    let said = manager_thread(vec![
        report(4, "builder", AgentState::Done, three_hundred.trim()),
        report(5, "writer", AgentState::Done, twelve_hundred.trim()),
        report(6, "fixer", AgentState::Error, several_lines),
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    for width in [860.0f32, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            tell(&view, vec![kin(4, "builder", Look::Done), kin(5, "writer", Look::Done), kin(6, "fixer", Look::Error)], cx);
            size_to(window, cx, width);
            let rest = frames_of(window, cx);
            for ix in [1usize, 2, 3] {
                let (words, chevron) = (rest[&format!("chat-report-{ix}")], rest.get(&format!("chat-report-more-{ix}")).copied().unwrap_or_else(|| panic!("{width}: a long report has a chevron: {:?}", drawn(&rest))));
                assert!(words.3 <= 20.0, "{width}: shut, it is one line: {words:?}");
                assert!(words.0 + words.2 <= chevron.0 + 0.5, "{width}: its words end where its chevron begins: {words:?} {chevron:?}");
                assert!(chevron.0 + chevron.2 <= width + 0.5, "{width}: and the chevron is inside the pane: {chevron:?}");
            }
            // Open: all of what the worker said is drawn, in as many lines as it takes, and the rows under it move down by as much.
            let (under_rest, three_rest) = (rest["msg-row-4"], rest["chat-report-3"]);
            click_on(window, cx, "chat-report-more-2");
            let open = frames_of(window, cx);
            let (long, short) = (open["chat-report-2"], open["chat-report-1"]);
            // Mended in r235 to the new fact: `manager::wake_after_name` runs a report into one line and cuts it at 240 letters inside its quotation (`WAKE_SAID_MOST`), so
            // twelve hundred letters unfold as the 240 that the row keeps: three lines of 18 at the least, where they used to take four or more.
            assert!(long.3 >= 3.0 * 18.0 && long.3 > short.3 + 2.0 * 18.0, "{width}: twelve hundred letters take lines: {long:?} against the shut {short:?}");
            // (A shut row is a little taller than its one line of words, so what moves is a little less than what the words grew by.) Mended in r235 to the new fact: the words grow by
            // three lines and not ten, and a share of that growth is no measure of the room that a shut row has over its words, which is a few points: the rows under it move by what the
            // words grew, less at most six points of that room.
            let moved = open["msg-row-4"].1 - under_rest.1;
            assert!(moved > (long.3 - 18.75) - 6.0, "{width}: the answer under it moved down by what was unfolded: {:?} was {under_rest:?}, the words grew from {short:?} to {long:?}", open["msg-row-4"]);
            assert!(open["chat-report-3"].1 > three_rest.1, "{width}: so did the report under it");
            // The chevron of another row is not this one's: only this row opened.
            assert!(open["chat-report-1"].3 <= 20.0, "{width}: the row beside it stays shut: {short:?}");
            click_on(window, cx, "chat-report-more-2");
            let shut = frames_of(window, cx);
            assert!(shut["chat-report-2"].3 <= 20.0, "{width}: a second press folds it again: {:?}", shut["chat-report-2"]);
            assert!((shut["msg-row-4"].1 - under_rest.1).abs() <= 0.5, "{width}: and everything stands where it stood: {:?} was {under_rest:?}", shut["msg-row-4"]);
            // A report of several short lines opens to all of them, in the frame of the press (it goes on from the words of the shut one, which the library
            // would set a moment later if it were the same view).
            click_on(window, cx, "chat-report-more-3");
            let lines = frames_of(window, cx);
            // Mended in r235 to the new fact: a report of several lines is run into one line of words (`manager::in_one_line`), so it opens to all of its words in as many lines as the
            // room makes of them (two at 860 points, more at 360), and no longer to the four lines that it was written in.
            assert!(lines["chat-report-3"].3 >= 2.0 * 18.0 - 1.0, "{width}: the words are as many lines as the room makes of them: {:?}", lines["chat-report-3"]);
            click_on(window, cx, "chat-report-more-3");
        })
        .unwrap();
    }
}
