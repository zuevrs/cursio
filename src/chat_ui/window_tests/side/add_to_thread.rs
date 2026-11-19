//! `Add to the Thread` under an answer of the side (his A994, b2431): the answer is quoted into the Thread's own field as a draft that the person edits and
//! sends, and nothing is sent by it. The button stands beside Copy under an answer that is finished, and only while the Thread is not at work: a Thread that
//! works is not touched. No agent runs: the Thread and the side are told by hand.

use super::asking_states::{QUESTION, ask, names, press_named, works};
use super::*;

const ANSWER: &str = "src/main.rs starts it.";
const QUOTED: &str = "> src/main.rs starts it.\n\n";

fn thread_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).expect("the window is open")
}

/// The button of `Add to the Thread` in a frame: its name and its box.
fn add_button(boxes: &Boxes) -> Option<(String, (f32, f32, f32, f32))> {
    boxes.iter().find(|(name, _)| name.starts_with("msg-add-to-thread-")).map(|(name, at)| (name.clone(), *at))
}

/// A Thread whose side is up, was asked `QUESTION`, has said `ANSWER` and finished it; drawn at 860 by 700.
fn answered(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Said { text: ANSWER.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    (guard, handle, terminal, view, standing)
}

fn draft(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

#[gpui_kit::test]
fn add_to_the_thread_puts_a_finished_answer_in_the_threads_field_as_a_quote_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Said { text: ANSWER.into(), fresh: true }]);
    // While the answer is being written it is no answer yet: nothing to add.
    let writing = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(add_button(&writing).is_none(), "no button under an answer on its way: {:?}", names(&writing));
    side_hears(cx, &standing, vec![Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let (name, add) = add_button(&boxes).unwrap_or_else(|| panic!("a button under the finished answer: {:?}", names(&boxes)));
    let ix = name.trim_start_matches("msg-add-to-thread-");
    let copy = boxes.get(&format!("chat-copy-{ix}")).copied().unwrap_or_else(|| panic!("Copy under the same answer: {:?}", names(&boxes)));
    assert!((add.1 - copy.1).abs() < 1.0 && add.0 >= copy.0 + copy.2 - 0.5, "beside Copy, in its row and after it: {add:?} and {copy:?}");
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    press_named(cx, handle, &name);
    assert_eq!(draft(cx, &view), QUOTED, "the answer is quoted in the Thread's field");
    assert!(said_so().is_empty(), "nothing was sent to the Thread or to the side: {:?}", said_so());
    assert_eq!(what_the_thread_has(cx, &terminal), had, "and the Thread has no new row");
    assert!(thread_has_the_keyboard(cx, handle, &view), "the caret is in the Thread's field, to write after the quote");
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card stays as it was");
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("ready"));
}

#[gpui_kit::test]
fn what_is_written_in_the_threads_field_stays_and_the_quote_comes_after_a_blank_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = answered(cx);
    // The person had begun a message in the Thread's field.
    cx.update_window(handle, |_, window, cx| {
        let focus = gpui_kit::Focusable::focus_handle(&view.read(cx).composer, cx);
        window.focus(&focus, cx);
        view.update(cx, |view, cx| view.type_text("so what I want is:", window, cx));
    })
    .unwrap();
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let (name, _) = add_button(&boxes).unwrap_or_else(|| panic!("the button: {:?}", names(&boxes)));
    press_named(cx, handle, &name);
    assert_eq!(draft(cx, &view), format!("so what I want is:\n\n{QUOTED}"), "what was written stays, and the quote is a paragraph after it");
}

/// The menu of an answer (a right-click, or the Menu key on it) in the card of the side: it is drawn there, and has the line of the button under the answer (b2678),
/// `Add to the Thread`, right after Copy, doing what the button does; where the button is not offered (the Thread works) the line is not either.
#[gpui_kit::test]
fn the_menu_of_an_answer_in_the_card_has_add_to_the_thread_where_the_button_has_it_and_the_line_does_what_the_button_does(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    let (name, _) = add_button(&drawn(cx, handle, &view, 860.0, 700.0)).expect("the button under the finished answer");
    let ix: usize = name.trim_start_matches("msg-add-to-thread-").parse().expect("a row number");
    let rows = cx.update(|cx| view.read(cx).side_rows_view(cx)).expect("the card has its rows");
    let open_menu = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| rows.update(cx, |rows, cx| rows.open_msg_menu(ix, gpui_kit::point(px(120.0), px(120.0)), window, cx))).expect("the window is open");
    };
    open_menu(cx);
    let menu = drawn(cx, handle, &view, 860.0, 700.0);
    let copy = menu.get(&format!("msg-menu-copy-{ix}")).copied().unwrap_or_else(|| panic!("the menu of the answer is drawn in the card, with Copy: {:?}", names(&menu)));
    let line = format!("msg-menu-add-to-thread-{ix}");
    let add = menu.get(&line).copied().unwrap_or_else(|| panic!("`Add to the Thread` is a line of the menu, as the button is under the answer: {:?}", names(&menu)));
    assert!(add.1 >= copy.1 + copy.3 - 0.5, "right after Copy, under it: {add:?} {copy:?}");
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    press_named(cx, handle, &line);
    assert_eq!(draft(cx, &view), QUOTED, "the answer is quoted in the Thread's field, as the button does it");
    assert!(said_so().is_empty() && what_the_thread_has(cx, &terminal) == had, "nothing was sent: {:?}", said_so());
    assert!(thread_has_the_keyboard(cx, handle, &view), "the caret is in the Thread's field");
    assert!(!drawn(cx, handle, &view, 860.0, 700.0).keys().any(|name| name.starts_with("msg-menu-")), "and the menu is shut");
    // The Thread goes to work: the button goes (see below), and the menu has no line for it either.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and now?"), Event::Started, Event::Working { doing: None, secs: 0 }], cx);
            cx.notify();
        })
    });
    drawn(cx, handle, &view, 860.0, 700.0);
    open_menu(cx);
    let busy = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(busy.contains_key(&format!("msg-menu-copy-{ix}")) && !busy.contains_key(&line), "a Thread that works is not touched: {:?}", names(&busy));
}

/// Escape in the menu of an answer shuts the menu; it is not the key that ends the side (the card's own Escape), which the menu's keyboard is under.
#[gpui_kit::test]
fn escape_shuts_the_menu_of_an_answer_in_the_card_and_leaves_the_card_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = answered(cx);
    let (name, _) = add_button(&drawn(cx, handle, &view, 860.0, 700.0)).expect("the button under the finished answer");
    let ix: usize = name.trim_start_matches("msg-add-to-thread-").parse().expect("a row number");
    let rows = cx.update(|cx| view.read(cx).side_rows_view(cx)).expect("the card has its rows");
    cx.update_window(handle, |_, window, cx| rows.update(cx, |rows, cx| rows.open_msg_menu(ix, gpui_kit::point(px(120.0), px(120.0)), window, cx))).expect("the window is open");
    assert!(drawn(cx, handle, &view, 860.0, 700.0).contains_key(&format!("msg-menu-copy-{ix}")), "the menu is up");
    press(cx, handle, "escape");
    let after = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!after.keys().any(|name| name.starts_with("msg-menu-")), "Escape shut the menu: {:?}", names(&after));
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "and the card is still there: that Escape was the menu's");
}

#[gpui_kit::test]
fn a_thread_that_works_is_not_touched_and_its_sides_answer_has_no_button_to_add_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    assert!(add_button(&drawn(cx, handle, &view, 860.0, 700.0)).is_some(), "the Thread is quiet, so the button is there");
    // The Thread goes to work.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and now?"), Event::Started, Event::Working { doing: None, secs: 0 }], cx);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(add_button(&boxes).is_none(), "no button while the Thread works: {:?}", names(&boxes));
    // A press that was already on its way meets the same guard: the Thread's field is not written to while it works.
    let went = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_from_side(QUOTED, window, cx))).expect("the window is open");
    assert!(!went, "the Thread works: nothing was put in its field");
    assert_eq!(draft(cx, &view), "", "its field is as it was");
}
