//! A link in the answer of a side goes where the setting `Open web links in` says (b2674), through the Thread that the side is beside: the rows of a side are drawn by a view of their own
//! that nothing in the window listens to, so a press on a link there asks the Thread's view, which holds the setting and is the one the window hears. No agent runs: the Thread and
//! the side are told by hand.

use super::asking_states::{QUESTION, ask, works};
use super::*;
use crate::config::WebLinks;
use gpui_kit::MouseButton;

const DOCS: &str = "https://example.com/docs";

#[gpui_kit::test]
fn a_link_in_the_answer_of_a_side_goes_where_the_setting_of_the_thread_beside_it_says(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    // Two turns: the second answer is the row at 4, which the Thread's own rows (they end at 2) do not have.
    let link = format!("[Read the docs of the project here]({DOCS})");
    for (question, answer) in [(QUESTION, "src/main.rs starts it."), ("and where are the docs?", link.as_str())] {
        ask(cx, handle, &view, question);
        side_hears(cx, &standing, works(question));
        side_hears(cx, &standing, vec![Event::Said { text: answer.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
        drawn(cx, handle, &view, 860.0, 700.0);
    }
    cx.update(|cx| view.update(cx, |view, _| view.set_web_links(WebLinks::Cursio)));
    let asked = std::rc::Rc::new(RefCell::new(Vec::<String>::new()));
    let into = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::OpenBrowser(url) = event {
                into.borrow_mut().push(url.clone());
            }
        })
        .detach()
    });
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let answer = boxes.get("chat-said-4").copied().unwrap_or_else(|| panic!("the side's second answer is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-said")).collect::<Vec<_>>()));
    super::super::small_hands::press(cx, handle, answer.0 + 40.0, answer.1 + 12.0, MouseButton::Left, 1);
    // Mended to the new fact (b3266): the press asks first, in the Thread that the side is beside, and `Open Link` is what asks the window.
    assert!(asked.borrow().is_empty(), "a press only asks");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let go = boxes.get("chat-link-ask-open").copied().unwrap_or_else(|| panic!("the question is in the Thread: {:?}", boxes.keys().filter(|name| name.starts_with("chat-link")).collect::<Vec<_>>()));
    super::super::small_hands::press(cx, handle, go.0 + go.2 / 2.0, go.1 + go.3 / 2.0, MouseButton::Left, 1);
    assert_eq!(*asked.borrow(), [DOCS], "the Thread beside the side was asked to open the address in Cursio's own Browser");
    assert_eq!(cx.opened_url(), None, "and the system was handed nothing");
}
