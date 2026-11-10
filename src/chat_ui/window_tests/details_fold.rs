//! `<details><summary>...</summary>...</details>` in what the agent said is a fold (`build227`, L2): a quiet card with the chevron of the rows of a tool and the
//! summary at its head, shut unless the tag said `open`, and what is inside it under the head when it is open. The library read the tags as flat HTML, which
//! says no words, so an answer that a person on GitHub sees as a fold was drawn open, the summary and the body one after the other. It opens to a press and to
//! Enter on its head, and a find that looks at a word that only the body says opens it. How the lines of an answer are cut into folds is `chat_ui/folds.rs`.

use super::thought_line::{a_second, at_rest, message};
use super::*;
use crate::chat::How;

/// An answer with a fold in the middle of it, and a word that only the body of the fold says.
const ANSWER: &str = "Here is why it fails.\n\n<details>\n<summary>Why it fails</summary>\n\nThe hidden words about a zebra.\n\n</details>\n\nThat is all.";
/// The same with a fold that the tag says is open.
const OPEN_ANSWER: &str = "Here it is.\n\n<details open>\n<summary>Shown</summary>\n\nThe words of an open fold.\n\n</details>\n\nThat is all.";

fn turn(text: &str) -> Vec<Event> {
    vec![message("why"), Event::Said { text: text.into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]
}

/// The number that the fold of an answer is known by in a script (`chat-details-N`), when one is drawn.
fn fold_id(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Option<String> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-details-head-").map(str::to_string))
}

#[gpui_kit::test]
fn a_details_is_a_fold_that_is_shut_at_rest_and_a_press_on_its_head_opens_it_and_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(ANSWER));
    for width in [860.0f32, 410.0] {
        cx.update_window(handle, |_, window, cx| {
            let when = format!("at {width}px");
            let shut = drawn_at(window, cx, width);
            let id = fold_id(&shut).unwrap_or_else(|| panic!("the answer has a fold {when}: {:?}", names_with(&shut, "chat-")));
            let (card, head) = (shut[&format!("chat-details-{id}")], shut[&format!("chat-details-head-{id}")]);
            assert!(card.3 <= 36.0 && head.3 <= 32.0, "shut, it is its head and no more {when}: card {card:?}, head {head:?}");
            assert!(card.0 >= 0.0 && card.0 + card.2 <= width + 0.01, "inside the pane {when}: {card:?}");
            assert!(!shut.contains_key(&format!("chat-details-body-{id}")), "nothing of what it holds is drawn while it is shut {when}");
            click_on(window, cx, &format!("chat-details-head-{id}"));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let open = drawn_again(window, cx);
            let body = open.get(&format!("chat-details-body-{id}")).copied().unwrap_or_else(|| panic!("it opens {when}: {:?}", names_with(&open, "chat-details-")));
            let card = open[&format!("chat-details-{id}")];
            assert!(body.3 >= 16.0 && body.0 >= card.0 - 0.01 && body.0 + body.2 <= card.0 + card.2 + 0.01 && body.1 + body.3 <= card.1 + card.3 + 0.01, "its words are inside it {when}: card {card:?}, body {body:?}");
            click_on(window, cx, &format!("chat-details-head-{id}"));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let shut_again = drawn_again(window, cx);
            assert!(!shut_again.contains_key(&format!("chat-details-body-{id}")), "and shut again {when}: {:?}", names_with(&shut_again, "chat-details-"));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn enter_on_the_head_of_a_fold_opens_it_as_a_press_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn(ANSWER));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        let id = fold_id(&shut).expect("the answer has a fold");
        // The head is a stop of the Tab key like the rows of a tool: the keyboard put on it, Enter turns the fold over.
        let stop = view.read(cx).stop_handle(&format!("details-open-{id}"), cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some(format!("details-open-{id}").as_str()), "the keyboard is on the head");
        window.press("enter", cx);
        window.render_frame(cx);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let open = drawn_again(window, cx);
        assert!(open.contains_key(&format!("chat-details-body-{id}")), "Enter opened it: {:?}", names_with(&open, "chat-details-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_details_that_says_open_is_open_at_rest_and_a_press_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(OPEN_ANSWER));
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_at(window, cx, 860.0);
        let id = fold_id(&open).expect("the answer has a fold");
        assert!(open.contains_key(&format!("chat-details-body-{id}")), "its tag says open: {:?}", names_with(&open, "chat-details-"));
        click_on(window, cx, &format!("chat-details-head-{id}"));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key(&format!("chat-details-body-{id}")), "a press shut it: {:?}", names_with(&shut, "chat-details-"));
    })
    .unwrap();
}

/// The find asked for `words`, over the items of the Thread, and a second drawn after it: the boxes of the last frame.
fn found(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, words: &str) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    let items = terminal.read(cx).chat().unwrap().items.clone();
    view.update(cx, |view, cx| {
        view.find.open(&items);
        view.find.ask(&items, words);
        cx.notify();
    });
    a_second(window, cx);
    frames_of(window, cx)
}

#[gpui_kit::test]
fn a_find_for_a_word_that_only_the_body_of_a_shut_fold_says_opens_it_and_shuts_it_again_when_it_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, turn(ANSWER));
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        let id = fold_id(&shut).expect("the answer has a fold");
        assert!(!shut.contains_key(&format!("chat-details-body-{id}")), "shut at rest: {:?}", names_with(&shut, "chat-details-"));
        // The word is said by the body of the fold only: the find counts it, and the fold opens for it.
        let lit = found(window, cx, &terminal, &view, "zebra");
        assert_eq!(view.read(cx).find.item(), Some(1), "the find reads the words of the fold's body");
        assert!(lit.contains_key(&format!("chat-details-body-{id}")), "the fold that holds the match is open: {:?}", names_with(&lit, "chat-details-"));
        // A word that the answer says outside the fold does not open it.
        let outside = found(window, cx, &terminal, &view, "that is all");
        assert!(!outside.contains_key(&format!("chat-details-body-{id}")), "a match outside it leaves it shut: {:?}", names_with(&outside, "chat-details-"));
        let again = found(window, cx, &terminal, &view, "zebra");
        assert!(again.contains_key(&format!("chat-details-body-{id}")));
        view.update(cx, |view, cx| {
            view.find.close();
            cx.notify();
        });
        a_second(window, cx);
        let gone = frames_of(window, cx);
        assert!(!gone.contains_key(&format!("chat-details-body-{id}")), "the find over, it goes back: {:?}", names_with(&gone, "chat-details-"));
    })
    .unwrap();
}
