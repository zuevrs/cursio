//! The delegate of a page on the Mac (`Wire`), as far as it can be asked without a web view and without a window: the sheets themselves are looked at in a real window. What is pinned
//! here is what a person never sees until it is wrong: that the web view finds the answers to a page's dialogs and file chooser on its delegate at all (it asks `respondsToSelector:`
//! and does without a dialog, silently, when the answer is no), and that a page is answered exactly once even when no sheet can be shown (a page that is never answered stays stopped).
use super::*;
use objc2::ClassType;
use std::cell::Cell;
use std::rc::Rc;

fn wire() -> Retained<Wire> {
    let (wake, _woken) = futures::channel::mpsc::unbounded::<()>();
    Wire::new(Events::new(wake), 1)
}

#[test]
fn the_delegate_answers_the_dialogs_the_file_chooser_and_the_challenges_of_a_page() {
    let class = Wire::class();
    for selector in [
        sel!(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:),
        sel!(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:),
        sel!(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:),
        sel!(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:),
        sel!(webView:didReceiveAuthenticationChallenge:completionHandler:),
    ] {
        assert!(class.instance_method(selector).is_some(), "the delegate does not answer {selector:?}: a page's dialog would never be shown, and a site that asks for a password or has a certificate that cannot be checked would never be answered");
    }
}

#[test]
fn a_dialog_that_has_no_window_to_stand_on_is_answered_once_and_at_once_as_a_cancel() {
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let words = dialogs::sheet(Kind::Prompt, "example.com", "Your name?");
    wire().ask(None, &words, &[dialogs::prompt_line("Ada")], move |response, typed| {
        seen.set(seen.get() + 1);
        assert_eq!((response, typed.is_empty()), (NO_ANSWER, true), "no sheet ran, so nothing was chosen and nothing was typed");
    });
    assert_eq!(calls.get(), 1, "the page was answered exactly once");
}

#[test]
fn a_chooser_that_has_no_window_to_stand_on_gives_the_page_no_file_once() {
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    wire().choose(None, true, false, move |files| {
        seen.set(seen.get() + 1);
        assert!(files.is_none(), "no panel ran, so no file was taken");
    });
    assert_eq!(calls.get(), 1, "the page was answered exactly once");
}
