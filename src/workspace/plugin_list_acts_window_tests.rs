//! A plugin that goes while a line of it is out in two windows, with its list at the side of one of them (`plugin_actions.rs`, `plugin_list.rs`, `chat_ui/plugin_acts.rs`): it is turned off, or its folder is
//! changed so that it waits for a yes again (or is approved again as other code), while one window waits for the plugin's answer about the words that were selected in an answer of the agent and the other
//! shows the card (the preview) of what it made of such words. Every window is
//! told, as the server tells them all, and in each of them the asking and the card are put away at once with one quiet line, an answer that comes after finds nobody, the person's Cancel finds nothing to cancel,
//! the words that nobody sent are still in the field, and the list at the side is the window's own, whole, until the plugin is back. A plugin that is back is asked afresh, for its list and for every line, under
//! tickets and tokens of its own, and what the old code answers late is nobody's.
//!
//! Nothing runs and nothing is sent: the half of each window is a stand-in that nothing serves (`Half::unserved`), what the window asks of the plugin stays in an inbox that the test reads, and what the plugin
//! would answer is put into the window's hands by the ticket or the token of the question, as the half does when it hears it. The plugin is synthetic: a name, one list and one line, and no code.

use super::returned::{answer, choose, chosen, held, only, plugin_runs_with, questions, stands, windows_list_alone};
use super::*;
use crate::chat::{Event, How, Item};
use crate::chat_ui::{ActLine, ActWhat, ChatView};
use crate::luau_window::Order;
use crate::plugin_host::actions::{self, OnMessage};
use crate::plugin_message::Role;
use crate::plugin_proto::PluginMessageActionSpec;
use crate::testkit::steps::settle;
use gpui_kit::WindowOptions;
use std::sync::mpsc::Receiver;

/// The Thread of the second window.
const LEFT: PaneId = 9861;

/// The words that are selected in the answer `Answer 1.` when a line is picked.
const WORDS: &str = "swer";

/// The plugin `lister` as it stands with `status` and the folder `pin`: its list `mine`, and one line in the menu of the selected words of an answer of the agent (it takes the whole answer too).
fn planner(status: PluginStatus, pin: &str) -> PluginSummary {
    PluginSummary {
        capabilities: vec![actions::PERMISSION.into()],
        message_actions: vec![PluginMessageActionSpec { id: "task".into(), title: "Make a task".into(), on: Vec::new(), roles: vec!["agent".into()], to: "new_thread".into() }],
        approved: status == PluginStatus::Running,
        pin: Some(pin.into()),
        ..lister(status)
    }
}

/// A second window of the app, with one tab that holds the Thread `LEFT`. It is opened under the lock that the test already holds for its first window: a test takes the lock of the window registry once, and the
/// app opens its other windows under it.
fn another_window(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Workspace>) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                crate::app::bind_keys(cx);
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[LEFT], "left", window, cx);
                ws.active = 0;
                ws.config.tabs = crate::config::TabsLayout::Vertical;
                ws
            })
        })
        .expect("a second window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (handle, view)
}

/// The pane shows a Thread over two turns, as the program of the pane would tell them: the second answer, `Answer 1.`, is what a line is picked on.
fn thread_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, session: &str) {
    let mut told = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(session.to_string()) }];
    for (n, words) in ["first", "second"].into_iter().enumerate() {
        told.push(Event::User { text: words.into(), queued: false, files: Vec::new() });
        told.push(Event::Said { text: format!("Answer {n}."), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

fn chat_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

/// The row of the Thread in `pane` that holds the answer `words`.
fn row_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str) -> usize {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        let log = terminal.read(cx);
        log.chat().expect("the pane holds a conversation").items.iter().position(|item| matches!(item, Item::Said(text) if text == words)).expect("the answer is a row")
    })
}

/// The quiet lines that the Thread in `pane` says: where the window tells why nothing was done.
fn notes(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        let log = terminal.read(cx);
        log.chat().expect("the pane holds a conversation").items.iter().filter_map(|item| if let Item::Note { text, bad: false } = item { Some(text.clone()) } else { None }).collect()
    })
}

/// The asking that waits, the card that stands and the rewrite that could be taken back in a Thread, one line each.
fn standing(cx: &mut TestAppContext, chat: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| chat.read(cx).plugin_act_describe())
}

fn draft_of(cx: &mut TestAppContext, chat: &Entity<ChatView>) -> String {
    cx.update(|cx| chat.read(cx).draft(cx))
}

/// Words are typed in the field of the Thread, as the input method does it.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, chat: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(text, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The lines that the plugins offer in the menu of selected words of an answer of the agent, as the window tells them to every Thread.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).act_lines_for(ActWhat::Message(OnMessage::Selection, Role::Agent)).len())
}

/// The line of the plugin as the menu of selected words of an answer of the agent holds it now.
fn menu_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> ActLine {
    cx.update(|cx| workspace.read(cx).act_lines_for(ActWhat::Message(OnMessage::Selection, Role::Agent)).pop().expect("the plugin's line is offered for the selected words"))
}

/// The person picks `line` in the menu of the words `WORDS` selected in the answer `Answer 1.` of the Thread in `pane`: the window checks the line once more, and where it is still the plugin's the plugin's
/// code is called under a ticket. The tickets of the calls that were made are returned: none where the window refused.
fn pick_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, line: &ActLine, inbox: &Receiver<Order>) -> Vec<u64> {
    let chat = chat_of(cx, workspace, pane);
    let row = row_of(cx, workspace, pane, "Answer 1.");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.plugin_act_pick(line, row, Some(WORDS.to_string()), cx)));
    cx.run_until_parked();
    inbox
        .try_iter()
        .filter_map(|order| match order {
            Order::Act { plugin, ticket, .. } => {
                assert_eq!(plugin, "lister", "only the plugin of the line is called");
                Some(ticket)
            }
            _ => None,
        })
        .collect()
}

/// The line is picked in a menu that is opened now, and the plugin's code is called once, under the ticket that is returned.
fn pick(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, inbox: &Receiver<Order>) -> u64 {
    let line = menu_line(cx, workspace);
    let mut called = pick_line(cx, workspace, pane, &line, inbox);
    assert_eq!(called.len(), 1, "the plugin's code is called once, under a ticket: {called:?}");
    called.remove(0)
}

/// The plugin's answer to the call under `ticket` reaches the window, as the half hands it over, whether or not the window still holds an asking for it.
fn answer_act(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ticket: u64, words: &str) {
    cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| ws.plugin_act_answer(ticket, Ok(serde_json::json!(words)), cx))).expect("the window is open");
    frames(cx, handle);
}

/// The server's list of plugins reaches the window.
fn plugins_stand(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| ws.set_plugins(list, cx))).expect("the window is open");
    frames(cx, handle);
}

/// The person's Cancel (or Escape) on the card or the asking of the Thread, as it reaches the Thread. Whether it found one.
fn cancel(cx: &mut TestAppContext, handle: AnyWindowHandle, chat: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.cancel_plugin_act(window, cx))).expect("the window is open")
}

/// How many questions for a list and calls for a line the window sent to the plugin since the last look.
fn asked_since(inbox: &Receiver<Order>) -> usize {
    inbox.try_iter().filter(|order| matches!(order, Order::Ask { .. } | Order::Act { .. })).count()
}

fn waits(lines: &[String]) -> bool {
    lines.len() == 1 && lines[0].starts_with("plugin act waiting")
}

fn card_stands(lines: &[String]) -> bool {
    lines.len() == 1 && lines[0].starts_with("plugin act card")
}

/// The plugin of the test goes in two windows while a line of it is out, and comes back. What each window is told (`go`, `back`) is what the server lists then: in the first window the plugin has its list at
/// the side, the plugin made a card (the preview) from selected words of an answer of the agent, and the plugin's code is working at its answer about such words in the second.
fn the_plugin_goes_while_a_line_of_it_is_out_in_two_windows(cx: &mut TestAppContext, tag: &str, go: (Vec<PluginSummary>, Vec<PluginSummary>), back: (Vec<PluginSummary>, Vec<PluginSummary>)) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(tag);
    let one = four(cx);
    let (_guard, handle_one, first, _clock) = &one;
    let (handle_two, second) = another_window(cx);
    thread_in(cx, first, ALPHA, "withdrawn-first");
    thread_in(cx, &second, LEFT, "withdrawn-second");
    settle(cx, *handle_one);
    settle(cx, handle_two);
    let (chat_one, chat_two) = (chat_of(cx, first, ALPHA), chat_of(cx, &second, LEFT));

    let running = planner(PluginStatus::Running, "manifest-1:code-1");
    let inbox_one = plugin_runs_with(cx, *handle_one, first, vec![running.clone()]);
    let inbox_two = plugin_runs_with(cx, handle_two, &second, vec![running]);
    assert_eq!((offered(cx, first), offered(cx, &second)), (1, 1), "both windows offer the line of the plugin that runs");

    // The first window has the plugin's list at the side, and the plugin has answered it.
    choose(cx, &one);
    let (token, told) = only(questions(&inbox_one));
    answer(cx, &one, token, &told);
    assert_eq!(plugin_order(cx, *handle_one), [3, 2, 1, 0], "the plugin's list is what is drawn at the side of the first window");

    // The person has written words that nobody sent, in both Threads.
    type_into(cx, *handle_one, &chat_one, "words nobody sent, first window");
    type_into(cx, handle_two, &chat_two, "words nobody sent, second window");

    // The first window shows the card of what the plugin made of selected words; the second still waits for the plugin.
    let made_one = pick(cx, first, ALPHA, &inbox_one);
    answer_act(cx, *handle_one, first, made_one, "Task: made by the plugin");
    let waiting_two = pick(cx, &second, LEFT, &inbox_two);
    assert!(card_stands(&standing(cx, &chat_one)), "the first window shows a card: {:?}", standing(cx, &chat_one));
    assert!(waits(&standing(cx, &chat_two)), "the second window waits for the plugin: {:?}", standing(cx, &chat_two));
    // A menu of selected words that was opened while the plugin ran holds its line, in each window, until the person picks in it.
    let (menu_one, menu_two) = (menu_line(cx, first), menu_line(cx, &second));

    // The plugin goes. Every window is told, as the server tells them all.
    stands(cx, &one, go.0.clone(), None);
    plugins_stand(cx, handle_two, &second, go.1.clone());
    let runs = [go.0.iter().any(|plugin| plugin.status == PluginStatus::Running), go.1.iter().any(|plugin| plugin.status == PluginStatus::Running)];
    for (ix, (pane, workspace, chat)) in [(ALPHA, first, &chat_one), (LEFT, &second, &chat_two)].into_iter().enumerate() {
        let window = ["the first window", "the second window"][ix];
        assert!(standing(cx, chat).is_empty(), "{window}: the asking and the card were put away: {:?}", standing(cx, chat));
        assert!(notes(cx, workspace, pane).iter().any(|note| note.contains("not on any more")), "{window}: {:?}", notes(cx, workspace, pane));
        assert_eq!(offered(cx, workspace), usize::from(runs[ix]), "{window}: the line is offered while the plugin runs as it was asked for, and by no menu when it does not");
    }
    assert_eq!(draft_of(cx, &chat_one), "words nobody sent, first window", "the words that nobody sent are still in the field");
    assert_eq!(draft_of(cx, &chat_two), "words nobody sent, second window");
    windows_list_alone(cx, *handle_one, "the frame after the plugin went");
    assert_eq!(held(cx, first), None, "the window holds nothing for a plugin that went");
    assert_eq!(chosen(cx, first), 1, "the choice stays in the file, so that the list comes back with the plugin");
    assert!(plugin_order(cx, handle_two).is_empty(), "nothing of the plugin is at the side of the second window");

    // The answers that were out come late, and the person's Cancel comes after the plugin went: nobody holds anything for them.
    answer_act(cx, handle_two, &second, waiting_two, "Task: from the plugin that went");
    answer_act(cx, *handle_one, first, made_one, "Task: from the plugin that went");
    for (handle, chat) in [(*handle_one, &chat_one), (handle_two, &chat_two)] {
        assert!(standing(cx, chat).is_empty(), "a late answer makes no card");
        assert!(!cancel(cx, handle, chat), "Cancel finds no preview and no asking");
    }
    assert_eq!(asked_since(&inbox_one) + asked_since(&inbox_two), 0, "a plugin that went is neither asked for a list nor called for a line");

    // The line is picked in a menu that was opened before the plugin went: the window checks it once more. Where the plugin does not run the code is not called and nothing waits; where it runs as other
    // code it is the plugin of the line still, and this is a new asking of the code that runs now.
    for (ix, (pane, workspace, chat, inbox, menu)) in [(ALPHA, first, &chat_one, &inbox_one, &menu_one), (LEFT, &second, &chat_two, &inbox_two, &menu_two)].into_iter().enumerate() {
        let called = pick_line(cx, workspace, pane, menu, inbox);
        assert_eq!(called.len(), usize::from(runs[ix]), "{}: the code is called only where the plugin runs: {called:?}", ["the first window", "the second window"][ix]);
        let state = standing(cx, chat);
        assert!(if runs[ix] { waits(&state) } else { state.is_empty() }, "{}: {state:?}", ["the first window", "the second window"][ix]);
    }

    // The plugin is back: the first window asks it afresh for its list, under a token of its own, and both windows offer its line again.
    stands(cx, &one, back.0.clone(), None);
    plugins_stand(cx, handle_two, &second, back.1.clone());
    let (fresh, told_fresh) = only(questions(&inbox_one));
    assert_ne!(fresh, token, "the question to the plugin that is back is a new one");
    windows_list_alone(cx, *handle_one, "while the plugin that is back has not answered");
    assert_eq!(held(cx, first), Some(Some(fresh)));
    answer(cx, &one, fresh, &told_fresh);
    assert_eq!(plugin_order(cx, *handle_one), [3, 2, 1, 0], "its own answer brings the plugin's list back");
    assert_eq!((offered(cx, first), offered(cx, &second)), (1, 1), "both windows offer the line again");

    // The line is picked again: an asking of its own. What the old code answers late is nobody's, even where another asking waits.
    let again_one = pick(cx, first, ALPHA, &inbox_one);
    let again_two = pick(cx, &second, LEFT, &inbox_two);
    assert!(again_one != made_one && again_two != waiting_two, "every asking has a ticket of its own");
    answer_act(cx, handle_two, &second, waiting_two, "Task: from the old code");
    assert!(waits(&standing(cx, &chat_two)), "the old answer was not taken for the asking that waits now: {:?}", standing(cx, &chat_two));
    answer_act(cx, handle_two, &second, again_two, "Task: made after the plugin was back");
    answer_act(cx, *handle_one, first, again_one, "Task: made after the plugin was back");
    assert!(card_stands(&standing(cx, &chat_one)) && card_stands(&standing(cx, &chat_two)), "the answers of the plugin that is back make cards");

    // The person cancels the preview in the second window: it is given up, and the words are theirs. The plugin goes once more under the card of the first.
    assert!(cancel(cx, handle_two, &chat_two), "the card was given up");
    assert!(standing(cx, &chat_two).is_empty());
    assert_eq!(draft_of(cx, &chat_two), "words nobody sent, second window");
    stands(cx, &one, go.0, None);
    plugins_stand(cx, handle_two, &second, go.1);
    assert!(standing(cx, &chat_one).is_empty(), "the card of the first window was taken down again: {:?}", standing(cx, &chat_one));
    assert!(standing(cx, &chat_two).is_empty());
    assert_eq!(draft_of(cx, &chat_one), "words nobody sent, first window");
    windows_list_alone(cx, *handle_one, "the second time the plugin went");
    assert_eq!(held(cx, first), None);
}

#[gpui_kit::test]
fn a_plugin_turned_off_while_a_line_of_it_is_out_in_two_windows_leaves_no_asking_no_card_and_the_windows_own_list(cx: &mut TestAppContext) {
    let (off, on) = (planner(PluginStatus::Off, "manifest-1:code-1"), planner(PluginStatus::Running, "manifest-1:code-1"));
    the_plugin_goes_while_a_line_of_it_is_out_in_two_windows(cx, "plugin-withdrawn-off", (vec![off.clone()], vec![off]), (vec![on.clone()], vec![on]));
}

#[gpui_kit::test]
fn a_plugin_whose_manifest_changed_while_a_line_of_it_is_out_is_withdrawn_in_both_windows_and_asked_afresh_once_it_is_approved(cx: &mut TestAppContext) {
    // The first window is told that the plugin waits for a yes again; the second hears only that it runs as other code (a window that was not told what came between), which withdraws the line too.
    let (waits_for_a_yes, other_code) = (planner(PluginStatus::NeedsApproval, "manifest-2:code-1"), planner(PluginStatus::Running, "manifest-2:code-1"));
    the_plugin_goes_while_a_line_of_it_is_out_in_two_windows(cx, "plugin-withdrawn-changed", (vec![waits_for_a_yes], vec![other_code.clone()]), (vec![other_code.clone()], vec![other_code]));
}
