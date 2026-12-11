//! The press on `Open nodejs.org` of the card or the band of a Thread whose Node.js is missing (`Way::OpenNodePage`) opens the page of Node.js where a link of the Thread opens: in Cursio's own
//! Browser when the setting `Open web links in` says `Cursio`, and in the browser of the system otherwise. The Thread is told by hand, and the window's way of listening is a list of the addresses
//! that it was asked to open. What the two cards draw and when is `chat_states::node_page_tests`.

use super::*;
use crate::config::WebLinks;
use crate::welcome::plan::NODE_GET_IT;
use std::cell::RefCell;
use std::rc::Rc;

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

#[gpui_kit::test]
fn the_page_of_node_opens_in_cursios_browser_or_the_systems_as_the_setting_says_and_nowhere_else(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let asked = heard_by_the_window(cx, &view);
    let press = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let states = view.read(cx).states.clone();
            states.update(cx, |_, cx| cx.emit(Way::OpenNodePage));
        });
    };
    assert_eq!(cx.opened_url(), None, "nothing is opened by the Thread coming");
    cx.update(|cx| view.update(cx, |view, _| view.set_web_links(WebLinks::Cursio)));
    press(cx);
    assert_eq!(*asked.borrow(), [NODE_GET_IT], "the window was asked to open the page in Cursio's own Browser");
    assert_eq!(cx.opened_url(), None, "and the system was handed nothing");
    cx.update(|cx| view.update(cx, |view, _| view.set_web_links(WebLinks::System)));
    press(cx);
    assert_eq!(cx.opened_url().as_deref(), Some(NODE_GET_IT), "the system was handed the page of Node.js, and no other");
    assert_eq!(asked.borrow().len(), 1, "and Cursio's Browser was asked for nothing more");
}
