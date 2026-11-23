//! A link of a Thread goes where the setting `Open web links in` says (b2674, S12): `System` hands it to the browser of the system, as every link always went, and `Cursio` asks the
//! window to open it in Cursio's own Browser (`ChatEvent::OpenBrowser`, as a localhost pill does), so the one choice holds for what a Thread says as it holds for a pane's output.
//! The words of an answer, the line `Open link` of a link's menu, the link of a page that was fetched and the places of a search of the web all ask it. No agent runs: the Thread
//! is told by hand, and the window's way of listening is a list of the addresses that it was asked to open.

use super::edit_and_revert::click_named;
use super::message_time::{at, boxes, live_thread_saying, middle};
use super::small_hands::press;
use super::*;
use crate::chat::{Detail, How};
use crate::config::WebLinks;
use gpui_kit::MouseButton;
use std::cell::RefCell;
use std::rc::Rc;

const DOCS: &str = "https://example.com/docs";

/// The addresses that the Thread asked the window to open in Cursio's own Browser, as the window hears them.
fn heard_by_the_window(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<String>>> {
    let kept = Rc::new(RefCell::new(Vec::new()));
    let into = kept.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::OpenBrowser(url) = event {
                into.borrow_mut().push(url.clone());
            }
        })
        .detach()
    });
    kept
}

/// The setting `Open web links in`, as the window gives it to a Thread.
fn set(cx: &mut TestAppContext, view: &Entity<ChatView>, links: WebLinks) {
    cx.update(|cx| view.update(cx, |view, _| view.set_web_links(links)));
}

#[gpui_kit::test]
fn a_link_in_the_words_of_an_answer_and_the_open_line_of_its_menu_go_to_cursios_browser_when_the_setting_says_cursio(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, &format!("[Read the whole documentation of the project here]({DOCS})"));
    set(cx, &view, WebLinks::Cursio);
    let asked = heard_by_the_window(cx, &view);
    let answer = at(&boxes(cx, handle), "chat-said-1");
    let (x, y) = (answer.0 + 40.0, answer.1 + 12.0);
    // A click on the link asks first (b3266, `link_ask`); `Open Link` then asks the window to open it in Cursio's Browser, and nothing goes to the system.
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert!(asked.borrow().is_empty(), "the click only asks");
    let (go_x, go_y) = middle(at(&boxes(cx, handle), "chat-link-ask-open"));
    press(cx, handle, go_x, go_y, MouseButton::Left, 1);
    assert_eq!(*asked.borrow(), [DOCS], "the window was asked to open the address in Cursio's own Browser");
    assert_eq!(cx.opened_url(), None, "and the system was handed nothing");
    // `Open link` of the link's menu does what a click does.
    press(cx, handle, x, y, MouseButton::Right, 1);
    let (open_x, open_y) = middle(at(&boxes(cx, handle), "chat-link-menu-open"));
    press(cx, handle, open_x, open_y, MouseButton::Left, 1);
    assert_eq!(*asked.borrow(), [DOCS, DOCS], "the line of the menu asks the same");
    assert_eq!(cx.opened_url(), None, "and hands the system nothing either");
}

/// A Thread with one call of a tool (`kind`), whose row is then opened, and a press on `name` in it. What the call printed is `printed`.
fn press_in_the_row_of_a_call(cx: &mut TestAppContext, kind: &str, title: &str, printed: Vec<Detail>, name: &str) -> (Rc<RefCell<Vec<String>>>, Option<String>) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = vec![
        Event::User { text: "look it up".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "c1".into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "c1".into(), title: title.into(), ok: true, details: printed, stopped: false },
        Event::Said { text: "Found it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    set(cx, &view, WebLinks::Cursio);
    let asked = heard_by_the_window(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 860.0);
        // A frame is drawn before the clock is moved: the card's motion begins at the first frame after the press.
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        window.render_frame(cx);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let open = drawn_again(window, cx);
        assert!(open.contains_key(name), "{name} is drawn in the open row: {:?}", names_with(&open, "chat-"));
        click_named(window, cx, name);
    })
    .expect("the window is open");
    let system = cx.opened_url();
    (asked, system)
}

#[gpui_kit::test]
fn the_link_of_a_page_that_was_fetched_goes_to_cursios_browser_when_the_setting_says_cursio(cx: &mut TestAppContext) {
    let (asked, system) = press_in_the_row_of_a_call(cx, "fetch", &format!("Fetch {DOCS}"), vec![Detail::Output("<title>Docs</title>".into())], "chat-tool-link-1");
    assert_eq!(*asked.borrow(), [DOCS], "the window was asked to open the page in Cursio's own Browser");
    assert_eq!(system, None, "and the system was handed nothing");
}

#[gpui_kit::test]
fn a_place_that_a_search_of_the_web_found_goes_to_cursios_browser_when_the_setting_says_cursio(cx: &mut TestAppContext) {
    let places = serde_json::json!([{"title": "Page 0", "url": "https://example.com/docs/p0"}]);
    let (asked, system) = press_in_the_row_of_a_call(cx, "web_search", "\"rust gpui table layout\"", vec![Detail::Output(format!("Links: {places}"))], "chat-web-place-1-0");
    assert_eq!(*asked.borrow(), ["https://example.com/docs/p0"], "the window was asked to open the place in Cursio's own Browser");
    assert_eq!(system, None, "and the system was handed nothing");
}
