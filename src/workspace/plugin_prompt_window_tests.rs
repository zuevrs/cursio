//! The questions that plugins ask the person, in a window (`plugin_prompt.rs`, b2918): a line or a list is drawn in the one search with the plugin's name, an answer is sent once for the number the
//! server gave, Esc and another card taking the place answer `cancelled`, and what the server says of a question that is over closes the card and sends nothing. The window is GPUI's test platform
//! with stand-in panes; what the window sends the server is read from the list it keeps for tests, and the keys are given to it as a person's are.

use super::chrome_window_tests::scene;
use super::*;
use crate::plugin_proto::PluginSummary;
use crate::plugin_proto::prompt::{PickSpec, PromptAnswer, PromptItem, PromptSpec};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn git_tools() -> PluginSummary {
    PluginSummary { id: "git-tools".into(), name: "Git tools".into(), enabled: true, ..PluginSummary::default() }
}

pub(super) fn line() -> PromptSpec {
    PromptSpec { title: "Branch name".into(), placeholder: "feature/".into(), value: "main".into(), timeout: 300, ..PromptSpec::default() }
}

pub(super) fn list(multiple: bool) -> PromptSpec {
    let item = |id: &str, title: &str| PromptItem { id: id.into(), title: title.into(), ..PromptItem::default() };
    PromptSpec {
        title: "Which one?".into(),
        timeout: 300,
        pick: Some(PickSpec { items: vec![item("a", "Alpha"), item("b", "Beta"), item("c", "Gamma")], multiple, allow_other: false }),
        ..PromptSpec::default()
    }
}

/// The window is told a question by the server, as it hears the news: through `on_news`.
pub(super) fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, prompt: u64, spec: PromptSpec) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.on_news(News::PluginPrompt { prompt, plugin: "git-tools".into(), spec }, window, cx))
    })
    .expect("the window is open");
    frames(cx, handle);
}

pub(super) fn sent(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(u64, PromptAnswer)> {
    cx.update(|cx| workspace.read(cx).plugin_state.prompts.sent.clone())
}

pub(super) fn card(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)))
}

pub(super) fn shown(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<u64> {
    cx.update(|cx| workspace.read(cx).plugin_state.prompts.shown_number())
}

pub(super) fn open_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_plugins(vec![git_tools()], cx)));
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn a_line_that_a_plugin_asks_is_drawn_in_the_one_search_with_the_plugins_name_and_answered_with_what_is_typed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    assert_eq!(card(cx, &workspace), None);
    told(cx, handle, &workspace, 7, line());
    let drawn = card(cx, &workspace).expect("the card is open");
    assert!(drawn.starts_with("palette: question, query \"main\""), "the line begins with the value that the plugin gave: {drawn}");
    assert!(drawn.contains("Git tools") && drawn.contains("Branch name"), "who asks, and what: {drawn}");
    assert_eq!(shown(cx, &workspace), Some(7));

    // A Return answers a card only once the keyboard was used in it (`controls::card_keys`): the arrow is the person's first key, and the line that the plugin gave is what it answers with.
    cx.simulate_keystrokes(handle, "down enter");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(7, PromptAnswer::Text { value: "main".into() })]);
    assert_eq!(card(cx, &workspace), None, "the card goes with the answer");
    assert_eq!(shown(cx, &workspace), None);
}

#[gpui_kit::test]
fn what_is_typed_over_the_preset_value_is_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 3, line());
    // The value is selected, as the lines of the window that have one are, so what is typed replaces it.
    cx.simulate_keystrokes(handle, "x y enter");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(3, PromptAnswer::Text { value: "xy".into() })]);
}

#[gpui_kit::test]
fn escape_answers_cancelled_once_and_nothing_stays_open(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(7, PromptAnswer::Cancelled)]);
    assert_eq!(card(cx, &workspace), None);
    assert_eq!(shown(cx, &workspace), None);
    // The server's word that it is over, coming after, sends nothing more.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_news(News::PluginPromptClosed(7), window, cx))).unwrap();
    assert_eq!(sent(cx, &workspace).len(), 1);
}

#[gpui_kit::test]
fn a_list_that_a_plugin_asks_is_answered_with_the_id_of_the_row_taken(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 8, list(false));
    let drawn = card(cx, &workspace).expect("the card is open");
    assert!(drawn.starts_with("palette: pick,") && drawn.contains("Alpha") && drawn.contains("Gamma"), "{drawn}");
    cx.simulate_keystrokes(handle, "down enter");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(8, PromptAnswer::Picked { ids: vec!["b".into()], text: None })]);
    assert_eq!(card(cx, &workspace), None);
}

#[gpui_kit::test]
fn a_list_of_many_answers_with_the_ticked_rows_and_escape_after_ticks_is_still_cancelled(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 9, list(true));
    // The arrows go first: a Return ticks a row only once the keyboard was used in the card (`controls::card_keys`), so `down up` lights the first row again before it ticks.
    cx.simulate_keystrokes(handle, "down up enter down down enter");
    assert!(sent(cx, &workspace).is_empty(), "a tick answers nothing");
    // The row that ends the list is one step on from the last row.
    cx.simulate_keystrokes(handle, "down enter");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(9, PromptAnswer::Picked { ids: vec!["a".into(), "c".into()], text: None })]);

    told(cx, handle, &workspace, 10, list(true));
    cx.simulate_keystrokes(handle, "down up enter escape");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace).last(), Some(&(10, PromptAnswer::Cancelled)), "what was ticked is not an answer unless it was given");
}

#[gpui_kit::test]
fn the_server_saying_the_question_is_over_closes_the_card_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    // The close of another question changes nothing here.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_news(News::PluginPromptClosed(99), window, cx))).unwrap();
    assert!(card(cx, &workspace).is_some());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_news(News::PluginPromptClosed(7), window, cx))).unwrap();
    assert_eq!(card(cx, &workspace), None, "another window answered it, or it timed out");
    assert_eq!(shown(cx, &workspace), None);
    assert!(sent(cx, &workspace).is_empty(), "the server has the answer already");
}

#[gpui_kit::test]
fn another_card_taking_the_place_answers_cancelled_for_the_question_that_lost_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_one("", window, cx))).unwrap();
    assert_eq!(sent(cx, &workspace), [(7, PromptAnswer::Cancelled)], "a question that nobody can see must not wait out its time");
    assert_eq!(shown(cx, &workspace), None);
    assert!(card(cx, &workspace).is_some_and(|drawn| drawn.starts_with("palette: everything")), "the one search is what stands now");
}

#[gpui_kit::test]
fn a_new_question_takes_the_card_of_the_old_one_with_no_answer_for_it_and_the_same_one_told_again_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    let first = cx.update(|cx| workspace.read(cx).palette.clone());
    // The server tells the question that is open again to a window that came back: the card is as it was, with what was typed in it.
    cx.simulate_keystrokes(handle, "z");
    told(cx, handle, &workspace, 7, line());
    assert_eq!(cx.update(|cx| workspace.read(cx).palette.clone()), first, "the same card");
    assert!(card(cx, &workspace).is_some_and(|drawn| drawn.contains("query \"z\"")), "{:?}", card(cx, &workspace));

    told(cx, handle, &workspace, 8, list(false));
    assert_eq!(shown(cx, &workspace), Some(8));
    assert!(sent(cx, &workspace).is_empty(), "the server had moved on from 7 when it told 8: nothing is sent for it");
    assert!(card(cx, &workspace).is_some_and(|drawn| drawn.starts_with("palette: pick,")));
}

#[gpui_kit::test]
fn a_plugin_that_the_list_does_not_have_yet_is_named_by_the_word_it_is_called_by(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    told(cx, handle, &workspace, 7, line());
    assert!(card(cx, &workspace).is_some_and(|drawn| drawn.contains("git-tools")));
}

#[gpui_kit::test]
fn the_window_says_that_it_draws_the_questions_of_plugins_as_it_starts_to_listen(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open_window(cx);
    assert!(cx.update(|cx| workspace.read(cx).session.draws_prompts()), "the session keeps it to say again on every connection");
}
