//! Settings: a text typed in one of the three text areas (`Custom instructions` and the two asks) and not yet kept, because the keyboard is still in it, is owed to the file when the
//! window goes. A window that is dropped sends no word of the keyboard leaving, so the shell asks the view for the picks (`typed_picks`, `Shell::put_the_settings_away`) and writes them
//! once the window has gone. They are the very picks that `Use` makes, one for each text that is not what the file says already.

use super::*;
use ask_words::Ask;

#[gpui_kit::test]
fn what_is_typed_and_not_kept_is_owed_as_the_picks_that_use_makes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    drawn(cx, handle);
    assert!(cx.update(|cx| view.read(cx).typed_picks(cx)).is_empty(), "nothing typed, nothing owed");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_custom_instructions("Answer in French.", window, cx);
            view.type_ask_words(Ask::Commit, "Commit in small steps.", window, cx);
            view.type_ask_words(Ask::PullRequest, "Open it against the base.", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let owed = cx.update(|cx| view.read(cx).typed_picks(cx));
    assert_eq!(
        owed,
        [
            Pick::CustomInstructions("Answer in French.".to_string()),
            Pick::CommitAsk("Commit in small steps.".to_string()),
            Pick::PullRequestAsk("Open it against the base.".to_string()),
        ]
    );
}

#[gpui_kit::test]
fn a_text_that_is_what_the_file_says_already_is_owed_nothing(cx: &mut TestAppContext) {
    let config = Config { custom_instructions: "Answer in French.".to_string(), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_custom_instructions("  Answer in French.  ", window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(cx.update(|cx| view.read(cx).typed_picks(cx)).is_empty(), "the same words, trimmed as Use trims them, are no change");
}
