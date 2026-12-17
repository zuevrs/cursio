//! A block of an answer that a plugin draws (`visual::slot`, `visual::fence`), in a real Thread: it is its source while the agent is still saying it and when it was never closed, and is asked of the plugin
//! only when it is whole, once; the drawing stands in place of the code when the plugin answers and the code stands again when the plugin goes; and the switch to the source, the keyboard that reaches it
//! and the copy of the exact source are there all along. No plugin runs: the book is told by hand which language a plugin draws, and what it answered.

use super::*;
use crate::chat::How;
use crate::chat_ui::visual::fence::{self, Provider, Via};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A source that holds what a careless copy would lose: a tab, two spaces, a space at the end of a line, a blank line, and letters of other scripts.
const SOURCE: &str = "todo: write the guide\n  doing:\tthe tab and  two spaces \n\nunicode: \u{fc}n\u{ef} \u{1f980}\nlast";

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// What the window asked of plugins: the number of the ask, the language and the source.
type Asked = Rc<RefCell<Vec<(u64, String, String)>>>;

/// A book in which one plugin of code draws `kanban`, and what it is asked.
fn a_plugin_draws_kanban() -> Asked {
    let asked: Asked = Rc::default();
    let sink = asked.clone();
    let _ = fence::install(vec![Provider { lang: "kanban".into(), plugin: "boards".into(), via: Via::Code }], Rc::new(move |ask| sink.borrow_mut().push((ask.id, ask.lang, ask.code))));
    asked
}

/// An answer with a block in it: still being said, or over.
fn answer(text: &str, over: bool) -> Vec<Event> {
    let mut said = vec![Event::User { text: "show the board".into(), queued: false, files: Vec::new() }];
    if !over {
        said.push(Event::Started);
    }
    said.push(Event::Said { text: text.to_string(), fresh: true });
    if over {
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The number of the card of the block: the box that ends in it, and not a part of the card (`chat-visual-copy-3`).
fn card_of(boxes: &Boxes) -> Option<usize> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-visual-")?.parse().ok())
}

fn drawn_by_plugin(boxes: &Boxes, id: usize) -> bool {
    boxes.contains_key(&format!("chat-visual-plugin-{id}"))
}

fn a_drawing() -> crate::tsp::Native {
    crate::tsp::panel::news(&json!({ "k": "col", "c": [{ "id": "words", "k": "text", "p": { "text": "three cards" } }] })).expect("a document that a panel takes")
}

/// One frame of the window at the size of a Thread, and the names that it drew.
fn frame(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.bounds_changed(cx);
    frames_of(window, cx)
}

#[gpui_kit::test]
fn a_block_that_the_agent_is_still_saying_is_its_source_and_is_asked_of_no_plugin(cx: &mut TestAppContext) {
    let asked = a_plugin_draws_kanban();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(&format!("Here is the board:\n\n```kanban\n{SOURCE}"), false));
    cx.update_window(handle, |_, window, cx| {
        let boxes = frame(window, cx);
        let id = card_of(&boxes).unwrap_or_else(|| panic!("the block has its card: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
        assert!(!drawn_by_plugin(&boxes, id), "a block that is not whole is not drawn");
        assert!(boxes.contains_key(&format!("chat-visual-copy-{id}")), "and its source is one press from the clipboard all the same");
        assert!(asked.borrow().is_empty(), "a part of a block is never given to a plugin as a block: {:?}", asked.borrow());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_block_that_was_never_closed_stays_its_source_when_the_answer_is_over(cx: &mut TestAppContext) {
    let asked = a_plugin_draws_kanban();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(&format!("Here is the board:\n\n```kanban\n{SOURCE}"), true));
    cx.update_window(handle, |_, window, cx| {
        let boxes = frame(window, cx);
        let id = card_of(&boxes).expect("the block has its card");
        assert!(!drawn_by_plugin(&boxes, id));
        assert!(asked.borrow().is_empty(), "a fence that nobody closed is not a block: {:?}", asked.borrow());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_whole_block_is_asked_once_with_its_exact_source_and_is_drawn_when_the_plugin_answers(cx: &mut TestAppContext) {
    let asked = a_plugin_draws_kanban();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer(&format!("Here is the board:\n\n```kanban\n{SOURCE}\n```\n\nThat is all of it."), true));
    cx.update_window(handle, |_, window, cx| {
        let boxes = frame(window, cx);
        let id = card_of(&boxes).expect("the block has its card");
        assert!(!drawn_by_plugin(&boxes, id), "until the plugin answers the block is its source");
        let asks = asked.borrow().clone();
        assert_eq!(asks.len(), 1, "the plugin is asked once: {asks:?}");
        assert_eq!((asks[0].1.as_str(), asks[0].2.as_str()), ("kanban", SOURCE), "with the language and the source as the fence held them, and nothing else of the answer");
        // However often the frame is built, the same block is not asked again.
        let _ = frames_of(window, cx);
        let _ = frames_of(window, cx);
        assert_eq!(asked.borrow().len(), 1, "a frame is no reason to ask again");

        let watching = fence::answered(asks[0].0, Some(a_drawing()), None);
        assert_eq!(watching.len(), 1, "the card that waited is told");
        fence::remeasure(watching, cx);
        let boxes = frames_of(window, cx);
        assert!(drawn_by_plugin(&boxes, id), "the plugin's drawing stands in the place of the code: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
        assert!(boxes.contains_key(&format!("chat-visual-source-{id}")) && boxes.contains_key(&format!("chat-visual-preview-{id}")), "with the switch to the source and back");
        assert!(boxes.contains_key(&format!("chat-visual-copy-{id}")), "and the copy of the source");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_source_is_one_press_or_one_key_away_from_the_drawing_and_back_and_the_copy_is_exact(cx: &mut TestAppContext) {
    let asked = a_plugin_draws_kanban();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, answer(&format!("Here is the board:\n\n```kanban\n{SOURCE}\n```\n\nThat is all of it."), true));
    let id = cx
        .update_window(handle, |_, window, cx| {
            let boxes = frame(window, cx);
            let id = card_of(&boxes).expect("the block has its card");
            let ask = asked.borrow()[0].0;
            let watching = fence::answered(ask, Some(a_drawing()), None);
            fence::remeasure(watching, cx);
            assert!(drawn_by_plugin(&frames_of(window, cx), id));
            id
        })
        .unwrap();

    // The keyboard: Tab reaches the stop of `Source`, and Enter presses it as a click does.
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle(&format!("chat-visual-source-{id}"), cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some(format!("chat-visual-source-{id}").as_str()), "the stop of Source has the keyboard");
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).is_open(&format!("visual-{id}-source"), false), "Enter on Source shows the source");
        let boxes = frames_of(window, cx);
        assert!(!drawn_by_plugin(&boxes, id), "and the drawing goes while the source is shown");
        assert!(boxes.contains_key(&format!("chat-visual-copy-{id}")), "the copy is there");
    })
    .unwrap();

    // The copy is the source exactly as it was written, whatever is shown.
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
    cx.update_window(handle, |_, window, cx| super::mentions_and_drafts::click_on(window, cx, &format!("chat-visual-copy-{id}"))).unwrap();
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(SOURCE), "the clipboard has the source, with its tab, its spaces, its blank line and its letters");

    // Back to the drawing with the pointer.
    cx.update_window(handle, |_, window, cx| super::mentions_and_drafts::click_on(window, cx, &format!("chat-visual-preview-{id}"))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(!view.read(cx).is_open(&format!("visual-{id}-source"), false));
        assert!(drawn_by_plugin(&frames_of(window, cx), id), "Preview brings the drawing back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_plugin_that_goes_while_its_block_is_in_view_leaves_the_block_its_code_and_the_row_is_measured_again(cx: &mut TestAppContext) {
    let asked = a_plugin_draws_kanban();
    // Some answers above the block, so that the Thread is a list of rows and the block's row is measured; the block is in the last, which is the one in view.
    let mut said = Vec::new();
    for n in 0..6 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: {}", "word ".repeat(40)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said.extend(answer(&format!("Here is the board:\n\n```kanban\n{SOURCE}\n```\n\nThat is all of it."), true));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frame(window, cx);
        let id = card_of(&boxes).expect("the block has its card");
        let watching = fence::answered(asked.borrow()[0].0, Some(a_drawing()), None);
        fence::remeasure(watching, cx);
        let boxes = frames_of(window, cx);
        assert!(drawn_by_plugin(&boxes, id));

        // The plugin is turned off while the block is in view: the book is told that nobody draws any more, and the cards that showed a drawing are woken to measure their rows again.
        let told = fence::install(Vec::new(), Rc::new(|_| {}));
        assert_eq!(told.len(), 1, "the card that showed the drawing is told that the plugin went");
        fence::remeasure(told, cx);
        let boxes = frames_of(window, cx);
        assert!(!drawn_by_plugin(&boxes, id), "the drawing is gone");
        assert!(boxes.keys().all(|name| !name.starts_with("chat-visual-")), "no card of a plugin is left, the block is the code block it always was: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());

        // The plugin comes back: the same block is asked again, and it was not drawn in the meantime.
        let before = asked.borrow().len();
        fence::install(vec![Provider { lang: "kanban".into(), plugin: "boards".into(), via: Via::Code }], Rc::new({
            let sink = asked.clone();
            move |ask| sink.borrow_mut().push((ask.id, ask.lang, ask.code))
        }));
        let _ = frames_of(window, cx);
        assert_eq!(asked.borrow().len(), before + 1, "a plugin that is back is asked again for what it drew before");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_language_that_no_plugin_draws_is_the_code_block_it_always_was(cx: &mut TestAppContext) {
    let asked = a_plugin_draws_kanban();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answer("A board in another word:\n\n```gantt\nplan: a\n```\n\nand code:\n\n```rust\nfn main() {}\n```\n", true));
    cx.update_window(handle, |_, window, cx| {
        let boxes = frame(window, cx);
        assert!(boxes.keys().all(|name| !name.starts_with("chat-visual-")), "no card of a plugin for a word that no plugin draws: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(asked.borrow().is_empty(), "and nothing is asked of a plugin: {:?}", asked.borrow());
    })
    .unwrap();
}
