//! What the person's Browser pane never does, whatever a page says: it never loses what was typed in the address field when a page loads or fails, a page that did not load always has a card that
//! says why and has both ways out (`Try again`, `Ask agent`) whatever the reason is and whoever gave it, and what a page was refused is said as one plain sentence. Logic and the window's own
//! probes: no test here reads a size, a colour or a word of a look. A window of the test platform with a stand-in for the system's web view.
use super::scene_tests::{press, the_field_has_the_keyboard, type_in_the_field, with_pages_seen};
use super::*;
use crate::browser::native::model::Change;
use crate::workspace::float_window_tests::settle;
use super::super::head_like_thread_tests::{frames, native_browser};
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

const ADDRESS: &str = "http://127.0.0.1:8939/";

/// Every kind of reason that a host gives for a page that did not load: the words of `io_words` that the Mac says for a refused or a lost connection, the sentences that both hosts say for the rest,
/// a sentence of the system's that nothing names, and no words at all.
const REASONS: [&str; 13] = [
    "the connection was refused",
    "it took too long",
    "the connection was lost",
    "the network cannot be reached",
    "The server's name could not be found",
    "The site's certificate is not valid",
    "The secure connection could not be made",
    "The page is not on a secure connection",
    "The server's answer could not be understood",
    "The server asks for a sign-in that was not given",
    "The page could not be loaded",
    "Something that the system alone knows went wrong",
    "",
];

fn say(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, change: Change) {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
}

#[gpui_kit::test]
fn a_page_that_did_not_load_has_a_card_with_both_ways_out_whatever_the_reason_is(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    for reason in REASONS.into_iter().chain(["   "]) {
        for change in [Change::Url(ADDRESS.to_string()), Change::Loading(true), Change::Failed(reason.to_string())] {
            say(cx, &ws, tab, change);
        }
        frames(cx, handle);
        let card = kit::spots(cx, handle, "state-native-failed");
        assert!(card.contains_key("state-native-failed"), "a page that failed for {reason:?} has a card");
        let ways = kit::spots(cx, handle, "native-");
        assert!(ways.contains_key("native-try-again") && ways.contains_key("native-ask-agent"), "{reason:?} leaves both ways out: {:?}", ways.keys().collect::<Vec<_>>());
        // The next load takes the failure away and the card with it.
        say(cx, &ws, tab, Change::Loading(true));
        frames(cx, handle);
        assert!(kit::spots(cx, handle, "state-native-failed").is_empty(), "the card of {reason:?} is gone when the page loads again");
    }
}

#[gpui_kit::test]
fn what_is_typed_in_the_address_field_is_not_lost_when_the_page_loads_or_fails(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    type_in_the_field(cx, handle, &ws, "exam");
    assert!(the_field_has_the_keyboard(cx, handle, &ws), "the person is typing");
    let asked = went.keyboard.borrow().len();
    for change in [
        Change::Loading(true),
        Change::Url("https://example.com/".to_string()),
        Change::Title("Example Domain".to_string()),
        Change::History { back: true, forward: false },
        Change::Loading(false),
        Change::Loading(true),
        Change::Url(ADDRESS.to_string()),
        Change::Failed("the connection was refused".to_string()),
        Change::Url(String::new()),
        Change::Loading(false),
    ] {
        say(cx, &ws, tab, change.clone());
        settle(cx, handle);
        let typed = cx.update(|cx| ws.read(cx).browser.field.as_ref().map(|field| field.read(cx).text().to_string()));
        assert_eq!(typed.as_deref(), Some("exam"), "what was typed is still in the field after {change:?}");
        assert!(the_field_has_the_keyboard(cx, handle, &ws), "and the keyboard is still in it after {change:?}");
    }
    assert!(went.keyboard.borrow()[asked..].iter().all(|page| !page), "no change of the page gave the keyboard to the page while the address was typed");
}

#[cfg(target_os = "macos")]
#[test]
fn what_a_page_was_refused_is_said_as_one_plain_sentence() {
    for what in [Refusal::Download("report.pdf".to_string()), Refusal::Download(String::new()), Refusal::Address, Refusal::Unshowable, Refusal::Popup] {
        let words = refusal_words(what.clone());
        let first = words.chars().next().expect("words");
        // The sentence of a named download opens with the file's own name, as the page gave it, and a name has no capital to ask for.
        let opens_with_a_name = matches!(&what, Refusal::Download(name) if !name.is_empty());
        assert!((opens_with_a_name || first.is_uppercase()) && !words.ends_with('.') && !words.contains(['_', '{', '}']) && words.chars().count() < 120, "{what:?}: {words:?}");
    }
    assert!(refusal_words(Refusal::Download("report.pdf".to_string())).contains("report.pdf"), "a download that has a name says which");
}

#[gpui_kit::test]
fn a_line_that_is_no_page_is_refused_in_the_windows_words_and_nothing_is_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    for typed in ["mailto:a@b.c", "file:///etc/hosts", "data:text/html,hi"] {
        cx.update(|cx| ws.update(cx, |ws, _| ws.browser.said = None));
        let asked = went.to.borrow().len();
        type_in_the_field(cx, handle, &ws, typed);
        press(cx, handle, "enter");
        let said = cx.update(|cx| ws.read(cx).browser.said.as_ref().map(|(text, _)| text.clone()));
        let reason = crate::browser::stream::typed_address(typed).expect_err("a line that is refused");
        assert_eq!(said, Some(crate::workspace::browser_view::typed_refusal_words(&reason)), "{typed:?} is refused in the window's words");
        assert_eq!(went.to.borrow().len(), asked, "{typed:?}: no page is asked for");
    }
}
