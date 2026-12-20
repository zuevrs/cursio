//! The list at the side that a plugin gives, when the plugin goes while the window waits for its answer, and when it comes back (`plugin_list.rs`, `plugin_list_view.rs`): the window's own list is
//! drawn whole in the very frame that the plugin is known to be gone, the person's choice stays in the file, an answer that comes late finds no question that the window holds (not while the plugin is
//! gone, not after it is back), and a plugin that is back is asked afresh, for the picture as it is then, with a token of its own, and never has the list that stood before it went put back.
//!
//! Everything is inert, and nothing of it is timed by a plugin: the half of the window is a stand-in that nothing serves (`Half::unserved`), what the window asks of the plugin stays in an inbox that the test
//! reads, and what the plugin would answer is put into the window's hands by the token of the question, as the half does when it hears it (`plugin_list_answered`). That is what makes the moment between the
//! question and its answer one that a test can hold, which a plugin that answers in a thousandth of a second never gives. The plugin going and coming back is the news that the half (`Said::Standing`) and
//! the server give of how a plugin stands (`set_plugins`). No plugin code, thread or agent runs.

use super::*;
use crate::luau_window::{Half, Order, Wanted};
use crate::workspace::plugin_list::Place;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

/// Where the plugin's list is held by the window.
fn here() -> Place {
    Place::Side { plugin: "lister".into(), list: "mine".into() }
}

/// What this computer wants run, with nothing in it: the stand-in half is told so, and no folder is read.
fn nothing_wanted() -> Wanted {
    Wanted { plugins_dir: PathBuf::new(), data_dir: PathBuf::new(), enabled: Vec::new(), safe_mode: false, running: String::new() }
}

/// The window with the plugin running, a half that nothing serves (the inbox of its orders comes back) and no list chosen yet.
pub(super) fn plugin_runs(cx: &mut TestAppContext, (_, handle, view, _): &Opened) -> Receiver<Order> {
    plugin_runs_with(cx, *handle, view, vec![lister(PluginStatus::Running)])
}

/// `plugin_runs` for any window of the test, with the plugins that the server lists as `list`.
pub(super) fn plugin_runs_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, list: Vec<PluginSummary>) -> Receiver<Order> {
    let (half, inbox) = Half::unserved();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.plugin_state.luau.keep(half);
            ws.plugin_state.luau.here = Some(nothing_wanted());
            ws.set_plugins(list, cx);
        })
    })
    .expect("the window is open");
    frames(cx, handle);
    inbox
}

/// The person chooses the list `mine` of the plugin, as Settings writes it, and the window looks again.
pub(super) fn choose(cx: &mut TestAppContext, (_, handle, view, _): &Opened) {
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            ws.config.plugin.entry("lister".to_string()).or_default().settings.insert(sidebar_list::CHOICE_KEY.to_string(), serde_json::json!("mine"));
            cx.notify();
        })
    })
    .expect("the window is open");
    frames(cx, *handle);
}

/// The questions that the window asked of the plugin since the last look, each with the token that its answer must bear and the picture that it carried.
pub(super) fn questions(inbox: &Receiver<Order>) -> Vec<(u64, serde_json::Value)> {
    inbox
        .try_iter()
        .filter_map(|order| match order {
            Order::Ask { token, plugin, function, argument } => {
                assert_eq!((plugin.as_str(), function.as_str()), ("lister", "sidebar_mine"), "only the list that was chosen is asked for");
                Some((token, argument))
            }
            _ => None,
        })
        .collect()
}

/// The one question there is.
pub(super) fn only(mut asked: Vec<(u64, serde_json::Value)>) -> (u64, serde_json::Value) {
    assert_eq!(asked.len(), 1, "one question and not one for each frame: {} asked", asked.len());
    asked.remove(0)
}

/// What the plugin would answer to the picture `told`: every Thread in it, the last first, which is not the window's own order.
fn reversed(told: &serde_json::Value) -> serde_json::Value {
    let mut rows: Vec<serde_json::Value> = told["threads"].as_array().expect("the picture lists the Threads").iter().map(|thread| serde_json::json!({ "thread": thread["id"] })).collect();
    rows.reverse();
    serde_json::json!({ "items": rows })
}

/// The answer to the question with `token` reaches the window, as the half hands it over, whether or not the window still holds that question.
pub(super) fn answer(cx: &mut TestAppContext, (_, handle, view, _): &Opened, token: u64, told: &serde_json::Value) {
    let document = reversed(told);
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.plugin_list_answered(token, "lister", Ok(document), cx))).expect("the window is open");
    frames(cx, *handle);
}

/// How the plugin stands now: the server's list of plugins, with what the half says of a plugin that the server counts running laid over it (`Said::Standing`; none when the half has nothing to say).
pub(super) fn stands(cx: &mut TestAppContext, (_, handle, view, _): &Opened, server: Vec<PluginSummary>, half: Option<PluginStatus>) {
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            let standing = &mut ws.plugin_state.luau.standing;
            match half {
                Some(status) => standing.insert("lister".to_string(), status),
                None => standing.remove("lister"),
            };
            ws.set_plugins(server, cx);
        })
    })
    .expect("the window is open");
    frames(cx, *handle);
}

/// What the window holds of the plugin's list: nothing, or the list with the token of the question that is out (none out).
pub(super) fn held(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Option<u64>> {
    cx.update(|cx| view.read(cx).plugin_state.lists.providers.get(&here()).map(|provider| provider.out()))
}

/// The lists that the file chooses.
pub(super) fn chosen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| sidebar_list::chosen(&view.read(cx).config).len())
}

/// The lines of the strip under the rows, by the names that the scripts know them by: none when there is no strip.
fn strip(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut lines = names(cx, handle, "plugin-list-");
    lines.retain(|name| name != "plugin-list-strip");
    lines.sort();
    lines
}

/// The window's own list, whole and alone, as the frame that is drawn now has it.
pub(super) fn windows_list_alone(cx: &mut TestAppContext, handle: AnyWindowHandle, when: &str) {
    assert_eq!(stock_order(cx, handle), [0, 1, 2, 3], "{when}: the window's own rows are all there");
    assert!(plugin_order(cx, handle).is_empty(), "{when}: and none of the plugin's");
}

/// A list that stands, a press that makes the window ask again, and the plugin gone (`go`) before it answers; then its answer that comes late, the plugin back (`back`), and the answers that are late
/// again. `strip_lines` is what the strip under the rows says while the plugin is gone.
fn the_plugin_goes_between_a_press_and_its_answer(cx: &mut TestAppContext, go: impl Fn(&mut TestAppContext, &Opened), back: impl Fn(&mut TestAppContext, &Opened), strip_lines: &[&str]) {
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    let inbox = plugin_runs(cx, &opened);
    assert!(questions(&inbox).is_empty(), "no list is chosen, so the plugin is not asked");
    choose(cx, &opened);
    let (first, told_first) = only(questions(&inbox));
    answer(cx, &opened, first, &told_first);
    assert_eq!(plugin_order(cx, *handle), [3, 2, 1, 0], "the plugin's list is what is drawn");

    // A press on the row of `gamma` changes the picture, and the window asks again as soon as it may: the list that stands is drawn until the answer comes.
    let gamma = cx.update(|cx| view.read(cx).tabs[2].id);
    click(cx, *handle, "plugin-row-", "plugin-row-2");
    let mut asked = Vec::new();
    wait_for(cx, *handle, "the question for the new picture", |_| {
        asked.extend(questions(&inbox));
        !asked.is_empty()
    });
    let (second, told_second) = only(asked);
    assert_ne!(second, first, "every question has a token of its own");
    assert_eq!(front_tab(cx, view), 2, "the press opened the Thread");
    assert_eq!(told_second["front"], serde_json::json!(plugin_list::thread_id(gamma)), "the question carries the picture as the press left it");
    assert_eq!(plugin_order(cx, *handle), [3, 2, 1, 0], "the list that stands is drawn while the question is out");
    assert_eq!(held(cx, view), Some(Some(second)));

    // The plugin goes before it has answered: the window's own list is drawn in that very frame, whole, and what the person did stands.
    go(cx, &opened);
    windows_list_alone(cx, *handle, "the frame after the plugin went");
    assert_eq!(held(cx, view), None, "the window holds nothing for a plugin that is gone, and no question to it");
    assert_eq!(front_tab(cx, view), 2, "the Thread that the press opened is still in front");
    assert_eq!(chosen(cx, view), 1, "the file still chooses the list, so that it comes back with the plugin");
    assert_eq!(strip(cx, *handle), strip_lines);
    assert!(questions(&inbox).is_empty(), "a plugin that is gone is not asked");

    // The answer that was out comes late: no question that the window holds is its own.
    answer(cx, &opened, second, &told_second);
    windows_list_alone(cx, *handle, "after the late answer");
    assert_eq!(held(cx, view), None, "a late answer does not bring the list back");

    // The plugin is back: it is asked afresh, with a token of its own and the picture as it is now, and until it answers the window's own list is drawn, not the one that stood before it went.
    back(cx, &opened);
    let (third, told_third) = only(questions(&inbox));
    assert!(third != first && third != second, "the question to the plugin that is back is a new one: {third} after {first} and {second}");
    assert_eq!(told_third["front"], serde_json::json!(plugin_list::thread_id(gamma)));
    windows_list_alone(cx, *handle, "while the plugin that is back has not answered");
    assert_eq!(held(cx, view), Some(Some(third)));
    assert_eq!(strip(cx, *handle), Vec::<String>::new(), "a plugin that is back and has not failed has nothing to say");

    // The two answers that are late, the older after the newer, are not taken for the answer to this question.
    answer(cx, &opened, second, &told_second);
    answer(cx, &opened, first, &told_first);
    windows_list_alone(cx, *handle, "after the answers that are late again");
    assert_eq!(held(cx, view), Some(Some(third)), "the question that is out is still the one that was asked last");

    // Its own answer brings the plugin's list back.
    answer(cx, &opened, third, &told_third);
    assert_eq!(plugin_order(cx, *handle), [3, 2, 1, 0]);
    assert!(stock_order(cx, *handle).is_empty());
    assert_eq!(front_tab(cx, view), 2);
}

#[gpui_kit::test]
fn a_plugin_that_fails_between_a_press_and_its_answer_gives_the_windows_list_back_and_comes_back_asked_afresh(cx: &mut TestAppContext) {
    // The code stopped: the half says it stands failed though the server counts it running, and the strip says that it is not running (and has no `Try again`: a plugin that is not running is not asked).
    the_plugin_goes_between_a_press_and_its_answer(
        cx,
        |cx, opened| stands(cx, opened, vec![lister(PluginStatus::Running)], Some(PluginStatus::Failed("its code stopped".into()))),
        |cx, opened| stands(cx, opened, vec![lister(PluginStatus::Running)], None),
        &["plugin-list-says", "plugin-list-standard"],
    );
}

#[gpui_kit::test]
fn a_plugin_turned_off_between_a_press_and_its_answer_gives_the_windows_list_back_and_says_nothing(cx: &mut TestAppContext) {
    // Turning it off was a choice, so no strip: the list is the window's, as the person left it.
    the_plugin_goes_between_a_press_and_its_answer(
        cx,
        |cx, opened| stands(cx, opened, vec![lister(PluginStatus::Off)], None),
        |cx, opened| stands(cx, opened, vec![lister(PluginStatus::Running)], None),
        &[],
    );
}

#[gpui_kit::test]
fn a_plugin_taken_away_between_a_press_and_its_answer_gives_the_windows_list_back_and_a_plugin_that_returns_has_its_list_again(cx: &mut TestAppContext) {
    // The server lists no such plugin: the window has nothing to say of it, and the choice that stays in the file is honoured again when the plugin is listed.
    the_plugin_goes_between_a_press_and_its_answer(cx, |cx, opened| stands(cx, opened, Vec::new(), None), |cx, opened| stands(cx, opened, vec![lister(PluginStatus::Running)], None), &[]);
}

#[gpui_kit::test]
fn a_plugin_whose_manifest_changed_between_a_press_and_its_answer_gives_the_windows_list_back_and_is_asked_afresh_once_it_is_approved(cx: &mut TestAppContext) {
    // The folder changed under the plugin: the server lists it as waiting for a yes again, with the pin of what that yes would approve. It is not run, so it is not asked, and the side says nothing of it (it
    // waits for the person and no code of it failed); the yes brings it back as it stands now, and its list is asked for afresh.
    let changed = |status: PluginStatus| PluginSummary { approved: status == PluginStatus::Running, pin: Some("manifest-2:code-1".into()), ..lister(status) };
    the_plugin_goes_between_a_press_and_its_answer(
        cx,
        move |cx, opened| stands(cx, opened, vec![changed(PluginStatus::NeedsApproval)], None),
        move |cx, opened| stands(cx, opened, vec![changed(PluginStatus::Running)], None),
        &[],
    );
}

#[gpui_kit::test]
fn a_plugin_that_goes_while_its_first_question_is_out_leaves_the_windows_list_alone_and_its_late_answer_finds_nothing(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    let inbox = plugin_runs(cx, &opened);
    choose(cx, &opened);
    // The list is chosen and the plugin is asked; the window's own list is what is drawn until it answers.
    let (first, told_first) = only(questions(&inbox));
    windows_list_alone(cx, *handle, "while the first question is out");
    assert_eq!(held(cx, view), Some(Some(first)));

    // The plugin goes before it answers.
    stands(cx, &opened, vec![lister(PluginStatus::Running)], Some(PluginStatus::Failed("its code stopped".into())));
    windows_list_alone(cx, *handle, "the frame after the plugin went");
    assert_eq!(held(cx, view), None);
    assert_eq!(chosen(cx, view), 1, "the choice stays in the file");
    assert_eq!(strip(cx, *handle), ["plugin-list-says", "plugin-list-standard"]);

    // Its answer comes late, and the window's list is still the whole of what is drawn.
    answer(cx, &opened, first, &told_first);
    windows_list_alone(cx, *handle, "after the late answer");
    assert_eq!(held(cx, view), None);

    // The plugin is started again: asked afresh, and the answer that is late, again, is not taken for it.
    stands(cx, &opened, vec![lister(PluginStatus::Running)], None);
    let (second, told_second) = only(questions(&inbox));
    assert_ne!(second, first);
    answer(cx, &opened, first, &told_first);
    windows_list_alone(cx, *handle, "while the question of the plugin that is back is out");
    assert_eq!(held(cx, view), Some(Some(second)));
    answer(cx, &opened, second, &told_second);
    assert_eq!(plugin_order(cx, *handle), [3, 2, 1, 0], "its own answer brings the list in");
}

#[gpui_kit::test]
fn the_standard_list_chosen_while_a_question_is_out_is_drawn_at_once_and_the_plugin_is_not_asked_again(cx: &mut TestAppContext) {
    let opened = four(cx);
    let (_guard, handle, view, _clock) = &opened;
    let inbox = plugin_runs(cx, &opened);
    choose(cx, &opened);
    let (first, told_first) = only(questions(&inbox));

    // `Use the standard list` while the plugin has not answered.
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.plugin_list_left("lister", cx))).expect("the window is open");
    frames(cx, *handle);
    windows_list_alone(cx, *handle, "after the standard list was chosen");
    assert_eq!(held(cx, view), None);
    assert_eq!(chosen(cx, view), 0, "no list is chosen now");

    // The answer comes late, and then the picture changes: nothing is taken, and nothing is asked.
    answer(cx, &opened, first, &told_first);
    windows_list_alone(cx, *handle, "after the late answer");
    assert_eq!(held(cx, view), None, "a list that was put aside is not brought back by an answer");
    set(cx, view, DELTA, agent(AgentState::Waiting, Some("May I?")));
    for _ in 0..30 {
        frames(cx, *handle);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(questions(&inbox).is_empty(), "a plugin whose list is put aside is not asked");

    // The person chooses the list again: the plugin is asked afresh.
    choose(cx, &opened);
    let (second, _) = only(questions(&inbox));
    assert_ne!(second, first);
    windows_list_alone(cx, *handle, "while the new question is out");
}
