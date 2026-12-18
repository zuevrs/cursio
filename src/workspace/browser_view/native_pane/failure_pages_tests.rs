//! `Ask agent` on pages that did not load, with more than one of the person's pages open: the question is about the page in front as its failure stands now (a page left behind, a page that loads again
//! and a page that failed at another address are not what is asked about), and every question tells the address as an address that goes to an agent is told, whatever the page kept in it or the person typed.
//! A window of the test platform with a stand-in for the system's web view: no real page, no web view, no agent. Every secret is an obvious marker and every host is one that is reserved for tests.
use super::super::head_like_thread_tests::{frames, native_browser};
use super::life_kit_tests::{front, open_tab, say, select_tab};
use super::*;
use crate::browser::native::model::Change;
use crate::workspace::popover_kit as kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What a page that asked for a sign-in leaves in its address: a field of the query that names a secret, a page number, and a route that carries a field.
const FIRST: &str = "https://first.invalid/app?page=2&code=PRIVATE-MARKER-1#/callback?state=PRIVATE-MARKER-2";
const SECOND: &str = "https://second.invalid/report?token=PRIVATE-MARKER-3&view=all";
const THIRD: &str = "https://third.invalid/list?page=3&sig=PRIVATE-MARKER-4";
/// What a person typed with a sign-in in it: the window keeps what was typed, to ask for it again.
const TYPED: &str = "https://name:PRIVATE-MARKER-5@typed.invalid/app?page=2&token=PRIVATE-MARKER-6";
const REFUSED: &str = "the connection was refused";
const SLOW: &str = "it took too long";

/// A page that was asked for and did not load, as the system's web view says it: the address, the load, the failure, the blank page that it leaves, the end of the load.
fn fails(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, address: &str, why: &str) {
    for change in [Change::Url(address.to_string()), Change::Loading(true), Change::Failed(why.to_string()), Change::Url(String::new()), Change::Loading(false)] {
        say(cx, ws, tab, change);
    }
}

/// `Ask agent` is pressed on the page in front. No agent is open, so the question is put on the clipboard, as the other things that the browser adds to a prompt are, and it is read from there.
fn asked(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    frames(cx, handle);
    kit::click(cx, handle, "native-", "native-ask-agent");
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("with no agent open the question is on the clipboard")
}

#[gpui_kit::test]
fn ask_agent_asks_about_the_page_in_front_as_its_failure_stands_and_tells_its_address_without_what_is_private(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let first = front(cx, &ws);
    fails(cx, &ws, first, FIRST, REFUSED);
    let second = open_tab(cx, handle, &ws, Some(SECOND));
    fails(cx, &ws, second, SECOND, SLOW);

    // The page in front is the second: the question is about it and about nothing of the first.
    let of_second = asked(cx, handle);
    assert!(of_second.contains("https://second.invalid/report?token=\u{2026}&view=all") && of_second.contains(SLOW), "{of_second}");
    assert!(!of_second.contains("first.invalid") && !of_second.contains(REFUSED) && !of_second.contains("PRIVATE"), "{of_second}");

    // The first page comes back to the front: the question is about it, with its own reason, and the second page's is not what is left of the one before.
    select_tab(cx, handle, &ws, first);
    let of_first = asked(cx, handle);
    assert!(of_first.contains("https://first.invalid/app?page=2&code=\u{2026}#/callback?state=\u{2026}") && of_first.contains(REFUSED), "{of_first}");
    assert!(!of_first.contains("second.invalid") && !of_first.contains(SLOW) && !of_first.contains("PRIVATE"), "{of_first}");

    // Each page asks again as it asked, however often the person goes between them.
    select_tab(cx, handle, &ws, second);
    assert_eq!(asked(cx, handle), of_second);
    select_tab(cx, handle, &ws, first);
    assert_eq!(asked(cx, handle), of_first);

    // The second page is tried again: the load that begins is the end of its failure, and the page has nothing that an agent could be asked about.
    select_tab(cx, handle, &ws, second);
    say(cx, &ws, second, Change::Loading(true));
    frames(cx, handle);
    assert!(!kit::spots(cx, handle, "native-").contains_key("native-ask-agent"), "a page that loads again has no failure to ask about");
    // It fails again, at another address (the server sent it on): the question is about that one, and not about the one that failed before.
    fails(cx, &ws, second, THIRD, REFUSED);
    let of_third = asked(cx, handle);
    assert!(of_third.contains("https://third.invalid/list?page=3&sig=\u{2026}") && of_third.contains(REFUSED), "{of_third}");
    assert!(!of_third.contains("second.invalid") && !of_third.contains("PRIVATE"), "{of_third}");
    // The first page has not been touched by any of it.
    select_tab(cx, handle, &ws, first);
    assert_eq!(asked(cx, handle), of_first);
}

#[gpui_kit::test]
fn an_address_that_was_typed_with_a_sign_in_and_did_not_load_is_asked_about_without_it(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let tab = front(cx, &ws);
    // What the person typed is the page's address until the page says another, and a page that is asked for with a sign-in in its address is not followed, so no word of the page changes it.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_navigate(TYPED.to_string(), window, cx))).expect("the window is open");
    for change in [Change::Loading(true), Change::Failed(REFUSED.to_string()), Change::Url(String::new()), Change::Loading(false)] {
        say(cx, &ws, tab, change);
    }
    let question = asked(cx, handle);
    assert!(question.contains("https://typed.invalid/app?page=2&token=\u{2026}") && question.contains(REFUSED), "{question}");
    assert!(!question.contains("PRIVATE"), "{question}");
    cx.update(|cx| assert_eq!(ws.read(cx).native_tab().expect("a tab").page.url, TYPED, "the window keeps what was typed, to ask for it again"));
}
