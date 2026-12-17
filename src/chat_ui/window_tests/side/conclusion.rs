//! A conclusion carried out of a side's answer, in a window (`side/conclusion.rs`): the words that are selected in an answer of the card of a side, or of the panel of omp's own
//! side question, are offered by a small bar over the end of the selection, and the one action of the bar adds just those words, with the question that they answer, to the end of
//! the Thread's draft. It sends nothing, starts nothing, and leaves what the draft held (its words and its files) where it was. No agent runs: the Thread and the side are
//! told by hand.

use super::asking_states::{QUESTION, ask, names, works};
use super::super::edit_and_revert::click_named;
use super::omp_side::omp_thread;
use super::*;
use crate::chat::btw::Status;
use gpui_kit::base::TextSelection;

const ANSWER: &str = "src/main.rs starts the app. Nothing else does.";
const SOURCE: &str = "> \u{2014} From a side question: which file starts it?\n\n";

fn draft(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

fn selected(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, cx| TextSelection::has_selection(window, cx)).expect("the window is open")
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

/// A drag along the first words of what is drawn inside `area` (a box of the frame): it looks for the line of the answer from the top of the box down, as the rows put his words
/// and the answer in it one under the other, and stops at the first line where the window has a selection. Whether it found one.
fn drag_over_the_answer(cx: &mut TestAppContext, handle: AnyWindowHandle, area: (f32, f32, f32, f32), from: f32, to: f32) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let mut y = area.1 + 6.0;
        while y < area.1 + area.3 - 4.0 {
            window.drag(gpui_kit::point(px(area.0 + from), px(y)), gpui_kit::point(px(area.0 + to), px(y)), cx);
            window.render_frame(cx);
            if TextSelection::has_selection(window, cx) {
                return true;
            }
            y += 6.0;
        }
        false
    })
    .expect("the window is open")
}

/// The card of the side is drawn and the drag has taken some of its answer: the boxes of the frame that has the bar.
fn selected_in_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    let boxes = drawn(cx, handle, view, 860.0, 700.0);
    let list = boxes["chat-side-answer"];
    assert!(drag_over_the_answer(cx, handle, list, 22.0, 130.0), "a drag along a line of the answer selects words: {:?}", names(&boxes));
    drawn_again(cx, handle, view)
}

/// One more frame, without moving anything: the bar reads the selection in the frames, not at the release.
fn drawn_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// The words that a conclusion in the draft holds, between the quote mark and the line that says where they are from.
fn words_of(draft: &str) -> String {
    let inside = draft.strip_prefix("> ").unwrap_or_else(|| panic!("a quote: {draft:?}"));
    inside.strip_suffix(&format!("\n>\n{SOURCE}")).unwrap_or_else(|| panic!("the source line closes it: {draft:?}")).to_string()
}

fn the_keyboard_is_in_the_threads_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn a_selection_in_an_answer_of_the_side_has_a_bar_that_adds_just_the_selected_words_with_their_question_to_the_draft(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    let boxes = selected_in_the_card(cx, handle, &view);
    let bar = boxes.get("chat-conclusion-menu").copied().unwrap_or_else(|| panic!("the bar is over the selection: {:?}", names(&boxes)));
    let card = boxes["chat-side-card"];
    assert!(bar.0 >= card.0 - 40.0 && bar.0 + bar.2 <= card.0 + card.2 + 40.0, "it floats over the selection in the card, not over the Thread: {bar:?} and {card:?}");
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-conclusion-add")).expect("the window is open");
    let draft = draft(cx, &view);
    let words = words_of(&draft);
    assert!(!words.is_empty() && words.len() < ANSWER.len() && ANSWER.contains(&words), "just the words that were selected, not the whole answer: {words:?}");
    assert!(said_so().is_empty(), "nothing was sent to the Thread or to the side: {:?}", said_so());
    assert_eq!(what_the_thread_has(cx, &terminal), had, "and the Thread has no new row");
    assert!(the_keyboard_is_in_the_threads_field(cx, handle, &view), "the caret is in the Thread's field, to write after the quote");
    let after = drawn_again(cx, handle, &view);
    assert!(!after.contains_key("chat-conclusion-menu") && !selected(cx, handle), "the bar is let go of with the selection: {:?}", names(&after));
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card stays as it was");
}

#[gpui_kit::test]
fn what_the_draft_held_stays_and_the_conclusion_comes_after_it_with_the_files_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = answered(cx);
    let file = crate::testkit::scratch::dir("side-conclusion").join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    cx.update_window(handle, |_, window, cx| {
        let focus = gpui_kit::Focusable::focus_handle(&view.read(cx).composer, cx);
        window.focus(&focus, cx);
        view.update(cx, |view, cx| {
            view.type_text("so what I want is:", window, cx);
            view.attach(std::slice::from_ref(&file), cx);
        });
    })
    .unwrap();
    let files = cx.update(|cx| view.read(cx).attached());
    assert_eq!(files.len(), 1, "a file went along with the draft");
    selected_in_the_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-conclusion-add")).expect("the window is open");
    let draft = draft(cx, &view);
    assert!(draft.starts_with("so what I want is:\n\n> "), "what was written stays, and the conclusion is a paragraph after it: {draft:?}");
    assert!(draft.ends_with(SOURCE), "{draft:?}");
    assert_eq!(cx.update(|cx| view.read(cx).attached()), files, "the files are the ones that were there");
}

/// The Thread is at work and a question of its agent waits: the case that a side is asked in. The draft takes the conclusion all the same, and the question is not answered
/// by it.
#[gpui_kit::test]
fn a_thread_that_works_and_asks_takes_the_conclusion_into_its_draft_and_is_told_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    let ask = Event::Ask {
        id: 7,
        what: crate::chat::AskKind::Permission,
        title: "Edit src/main.rs".into(),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: crate::chat::Shape::default(),
    };
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and now?"), Event::Started, Event::Working { doing: None, secs: 0 }, ask], cx);
            cx.notify();
        })
    });
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some() && log.asked().is_some())), "the Thread works and a question waits");
    let boxes = selected_in_the_card(cx, handle, &view);
    assert!(boxes.contains_key("chat-conclusion-menu"), "the bar is offered while the Thread works: {:?}", names(&boxes));
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-conclusion-add")).expect("the window is open");
    assert!(draft(cx, &view).ends_with(SOURCE), "the draft has it: {:?}", draft(cx, &view));
    assert!(said_so().is_empty(), "nothing was said to the agent, and no choice was made for the question: {:?}", said_so());
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some() && log.asked().is_some())), "the question still waits");
    assert_eq!(what_the_thread_has(cx, &terminal), had);
}

#[gpui_kit::test]
fn the_key_of_the_quote_adds_the_selection_while_the_bar_is_up_and_escape_takes_only_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = answered(cx);
    cx.update(crate::app::bind_keys);
    selected_in_the_card(cx, handle, &view);
    // Escape is the bar's first: the bar and the selection go, the card stays, and the draft is as it was.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let after = drawn_again(cx, handle, &view);
    assert!(!after.contains_key("chat-conclusion-menu") && !selected(cx, handle), "{:?}", names(&after));
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card stays");
    assert_eq!(draft(cx, &view), "");
    // A second selection; the key of the Thread's quote adds it.
    selected_in_the_card(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-l", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let draft = draft(cx, &view);
    assert!(draft.starts_with("> ") && draft.ends_with(SOURCE), "{draft:?}");
    // What the key adds is added where the keyboard goes: the Thread's field, to write after it.
    assert!(the_keyboard_is_in_the_threads_field(cx, handle, &view));
}

#[gpui_kit::test]
fn an_answer_that_is_being_written_is_not_offered(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Said { text: ANSWER.into(), fresh: true }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    // The words may be selected, for the kit allows it, but the card does not offer them while they move.
    drag_over_the_answer(cx, handle, boxes["chat-side-answer"], 22.0, 130.0);
    let boxes = drawn_again(cx, handle, &view);
    assert!(!boxes.contains_key("chat-conclusion-menu"), "no bar while the answer is on its way: {:?}", names(&boxes));
}

fn omp_answered(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view, _standing) = omp_thread(cx);
    assert!(open(cx, handle, &view), "omp has a side question of its own");
    let asked = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_beside(QUESTION, window, cx))).expect("the window is open");
    assert_eq!(asked, Ok(()));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            let turn = Event::BtwTurn { topic: "t1".into(), turn: 0, question: QUESTION.into(), answer: ANSWER.into(), status: Status::Complete, why: None, at: Some(10) };
            terminal.hears(&[turn], cx);
            cx.notify();
        })
    });
    drawn(cx, handle, &view, 860.0, 700.0);
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn the_panel_of_omps_own_side_question_offers_the_same_bar_and_adds_the_same_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_answered(cx);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let answer = boxes.get("btw-answer-0").copied().unwrap_or_else(|| panic!("the answer is drawn: {:?}", names(&boxes)));
    assert!(drag_over_the_answer(cx, handle, answer, 4.0, 110.0), "a drag along the answer selects words");
    let boxes = drawn_again(cx, handle, &view);
    assert!(boxes.contains_key("chat-conclusion-menu"), "the bar is over the selection in the panel: {:?}", names(&boxes));
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-conclusion-add")).expect("the window is open");
    let draft = draft(cx, &view);
    let words = words_of(&draft);
    assert!(!words.is_empty() && words.len() < ANSWER.len() && ANSWER.contains(&words), "just the words that were selected: {words:?}");
    assert!(said_so().is_empty(), "nothing was sent to omp or to the model: {:?}", said_so());
    assert_eq!(what_the_thread_has(cx, &terminal), had);
    assert!(cx.update(|cx| view.read(cx).btw_is_open()), "the panel stays");
    assert!(!drawn_again(cx, handle, &view).contains_key("chat-conclusion-menu"), "and the bar is gone");
}

#[cfg(test)]
mod rules {
    use crate::chat_msgs::Now;
    use crate::chat_ui::side::conclusion::thread_takes;

    #[test]
    fn a_draft_takes_a_conclusion_whenever_its_agent_is_up_at_work_or_not() {
        assert!(thread_takes(Now { open: true, busy: false, can_fork: true }));
        assert!(thread_takes(Now { open: true, busy: true, can_fork: false }), "a draft is not a turn");
        assert!(!thread_takes(Now { open: false, busy: false, can_fork: true }), "an agent that is not up has no draft to add to");
    }
}
