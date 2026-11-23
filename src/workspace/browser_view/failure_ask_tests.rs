//! `Ask agent` on the page that did not load (his A1065a): the page says `Can't reach 127.0.0.1:8939` with the reason and `Try again`, and a second way out puts the question of what is wrong on the
//! prompt of an agent, with the address and the reason in it and nothing of a page (there is none). With no agent open the words are on the clipboard, as the other things that the browser adds to a prompt are.
use super::head_like_thread_tests::{frames, native_browser};
use super::native_pane::failure_for_agent;
use crate::browser::native::model::Change;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

const ADDRESS: &str = "http://127.0.0.1:8939/";
const REFUSED: &str = "the connection was refused";

#[test]
fn the_question_names_the_address_and_the_reason_and_leaves_out_what_a_sign_in_leaves() {
    let words = failure_for_agent(ADDRESS, REFUSED);
    assert!(words.contains("http://127.0.0.1:8939/") && words.contains(REFUSED), "{words}");
    assert!(words.ends_with('?'), "it asks something: {words}");
    let signed = failure_for_agent("https://shop.example/plans?token=abc123secret456&page=2", REFUSED);
    assert!(signed.contains("shop.example/plans") && !signed.contains("abc123secret456"), "{signed}");
    assert!(!failure_for_agent("https://user:hunter2@host.test/", REFUSED).contains("hunter2"));
}

#[test]
fn a_question_with_no_reason_or_no_address_still_reads_as_one() {
    let no_reason = failure_for_agent(ADDRESS, "  ");
    assert!(no_reason.contains("127.0.0.1:8939") && !no_reason.contains(": ."), "{no_reason}");
    let no_address = failure_for_agent("about:blank", "it took too long");
    assert!(no_address.contains("this page") && no_address.contains("it took too long"), "{no_address}");
    assert!(!failure_for_agent("", "").trim().is_empty());
}

#[test]
fn the_line_that_says_the_error_went_to_a_prompt_is_information_with_the_agents_name_after_it_and_not_a_refusal() {
    let said = format!("{} (Claude Code)", super::annotating::FAILURE_ADDED);
    assert!(super::is_info_notice(&said), "it is drawn as what is said of the element is, not as a trouble: {said}");
    assert!(!super::is_info_notice("The agent could not be asked"), "a line of another kind is still a refusal");
}

#[gpui_kit::test]
fn ask_agent_on_a_page_that_did_not_load_puts_the_question_where_an_agent_is_asked(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    for change in [Change::Loading(true), Change::Url(ADDRESS.to_string()), Change::Failed(REFUSED.to_string()), Change::Url(String::new()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
    frames(cx, handle);
    let drawn = kit::spots(cx, handle, "native-");
    assert!(drawn.contains_key("native-try-again") && drawn.contains_key("native-ask-agent"), "the page has both ways out: {:?}", drawn.keys().collect::<Vec<_>>());

    kit::click(cx, handle, "native-", "native-ask-agent");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("with no agent open the question is on the clipboard");
    assert!(copied.contains("127.0.0.1:8939") && copied.contains(REFUSED), "{copied}");
    let said = cx.update(|cx| ws.read(cx).browser.said.as_ref().map(|(said, _)| said.clone())).expect("the foot says what happened");
    assert!(said.starts_with("No agent open"), "{said}");
}
