//! A plugin that goes while a line of it is out in two windows, with its list at the side of one of them (`plugin_actions.rs`, `plugin_list.rs`, `chat_ui/plugin_acts.rs`): it is turned off, or its folder is
//! changed so that it waits for a yes again (or is approved again as other code), while one window waits for the plugin's answer about the words that were selected in an answer of the agent and the other
//! shows the card (the preview) of what it made of such words. Every window is
//! told, as the server tells them all, and in each of them the asking and the card are put away at once with one quiet line, an answer that comes after finds nobody, the person's Cancel finds nothing to cancel,
//! the words that nobody sent are still in the field, and the list at the side is the window's own, whole, until the plugin is back. A plugin that is back is asked afresh, for its list and for every line, under
//! tickets and tokens of its own, and what the old code answers late is nobody's. A second plugin that has a line of its own out beside it is no part of that: it keeps its asking and its card, in either window,
//! until it goes itself (the test of the two plugins), and a menu that stood open holds a line of each plugin that is called, or refused, for its own sake. The last two tests give the list a second provider, which has
//! a line of its own and puts an icon and a menu line into the rows of the list: when the plugin of the list loses its code its card goes and its list with it, the second provider keeps its icons and its line, and a
//! message that is told over in the other window drops the second provider's answer for that change and for nothing else; when the second provider goes after a Cancel, or its call fails, nothing of the list or of the
//! first plugin is touched. The red notes that Cursio itself said and the words that nobody sent stand through all of it.
//!
//! Nothing runs and nothing is sent: the half of each window is a stand-in that nothing serves (`Half::unserved`), what the window asks of the plugin stays in an inbox that the test reads, and what the plugin
//! would answer is put into the window's hands by the ticket or the token of the question, as the half does when it hears it. The plugins are synthetic: a name, one list and one line, or one line alone, and no code.

use super::returned::{answer, choose, chosen, held, only, plugin_runs_with, questions, stands, windows_list_alone};
use super::slots::{add_on, arrange, expected_icons, icons};
use super::*;
use crate::chat::{Event, How, Item};
use crate::chat_ui::{ActLine, ActWhat, ChatView};
use crate::luau_window::Order;
use crate::plugin_action::bind::Stale;
use crate::plugin_host::actions::{self, OnMessage};
use crate::plugin_message::Role;
use crate::plugin_proto::PluginMessageActionSpec;
use crate::testkit::steps::settle;
use gpui_kit::WindowOptions;
use std::sync::mpsc::Receiver;

// What goes along with the draft, and the words selected in it, when the plugin of the list goes under a rewrite of those words.
#[path = "plugin_list_attached_window_tests.rs"]
mod attached;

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

/// A second plugin, `other`, that gives no list: it adds one line of its own to the menu of the selected words of an answer of the agent, beside the one of the plugin `lister`.
fn other_plugin(status: PluginStatus, pin: &str) -> PluginSummary {
    PluginSummary {
        id: "other".into(),
        name: "Other".into(),
        kind: PluginKind::Luau,
        enabled: status == PluginStatus::Running,
        approved: status == PluginStatus::Running,
        status,
        pin: Some(pin.into()),
        capabilities: vec![actions::PERMISSION.into()],
        message_actions: vec![PluginMessageActionSpec { id: "plan".into(), title: "Make a plan".into(), on: Vec::new(), roles: vec!["agent".into()], to: "new_thread".into() }],
        ..PluginSummary::default()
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
    thread_with(cx, workspace, pane, session, None);
}

/// `thread_in` for a Thread that Cursio has said something in before its first turn: a red note, which no plugin wrote.
fn thread_with(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, session: &str, warning: Option<&str>) {
    let mut told = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(session.to_string()) }];
    told.extend(warning.map(|text| Event::Note { text: text.to_string(), bad: true }));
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

/// The person picks `line` of plugin `who` in the menu of the words `WORDS` selected in the answer `Answer 1.` of the Thread in `pane`: the window checks the line once more, and where it is still the plugin's the
/// plugin's code is called under a ticket. The tickets of the calls that were made are returned: none where the window refused.
fn pick_line_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, line: &ActLine, inbox: &Receiver<Order>) -> Vec<u64> {
    let chat = chat_of(cx, workspace, pane);
    let row = row_of(cx, workspace, pane, "Answer 1.");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.plugin_act_pick(line, row, Some(WORDS.to_string()), cx)));
    cx.run_until_parked();
    inbox
        .try_iter()
        .filter_map(|order| match order {
            Order::Act { plugin, ticket, .. } => {
                assert_eq!(plugin, who, "only the plugin of the line is called");
                Some(ticket)
            }
            _ => None,
        })
        .collect()
}

/// `pick_line_of` for the plugin `lister`, which is the one that most of the tests here have.
fn pick_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, line: &ActLine, inbox: &Receiver<Order>) -> Vec<u64> {
    pick_line_of(cx, workspace, pane, "lister", line, inbox)
}

/// The line is picked in a menu that is opened now, and the plugin's code is called once, under the ticket that is returned.
fn pick(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, inbox: &Receiver<Order>) -> u64 {
    let line = menu_line(cx, workspace);
    let mut called = pick_line(cx, workspace, pane, &line, inbox);
    assert_eq!(called.len(), 1, "the plugin's code is called once, under a ticket: {called:?}");
    called.remove(0)
}

/// The line of plugin `who` as the menu of selected words of an answer of the agent holds it now: the menu holds the lines of every plugin that runs and offers one.
fn menu_line_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, who: &str) -> ActLine {
    cx.update(|cx| {
        let lines = workspace.read(cx).act_lines_for(ActWhat::Message(OnMessage::Selection, Role::Agent));
        lines.into_iter().find(|line| line.offer.provider.plugin == who).expect("the plugin's line is offered for the selected words")
    })
}

/// The plugins that have a line in the menu of selected words of an answer of the agent now, in the order of the menu.
fn offered_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).act_lines_for(ActWhat::Message(OnMessage::Selection, Role::Agent)).into_iter().map(|line| line.offer.provider.plugin).collect())
}

/// The line of plugin `who` is picked in a menu that is opened now, and that plugin's code is called once, under the ticket that is returned.
fn pick_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, inbox: &Receiver<Order>) -> u64 {
    let line = menu_line_of(cx, workspace, who);
    let mut called = pick_line_of(cx, workspace, pane, who, &line, inbox);
    assert_eq!(called.len(), 1, "the code of {who} is called once, under a ticket: {called:?}");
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

/// The plugin of the list goes while a second plugin has a line of its own out beside it, and then the second goes as the plugin of the list comes back, in one update. The plugin `lister` has its list at the
/// side of the first window, where its line has made a card; the plugin `other` is at work on selected words in the second window. Every window is told, as the server tells them all.
#[gpui_kit::test]
fn the_plugin_of_the_list_goes_with_its_card_while_a_second_plugin_keeps_its_asking_and_its_card_until_it_goes_itself(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-two");
    let one = four(cx);
    let (_guard, handle_one, first, _clock) = &one;
    let (handle_two, elsewhere) = another_window(cx);
    thread_in(cx, first, ALPHA, "two-first");
    thread_in(cx, &elsewhere, LEFT, "two-second");
    settle(cx, *handle_one);
    settle(cx, handle_two);
    let (chat_one, chat_two) = (chat_of(cx, first, ALPHA), chat_of(cx, &elsewhere, LEFT));

    // What the server lists: whether the plugin of the list runs, and whether the other one does.
    let status = |runs: bool| if runs { PluginStatus::Running } else { PluginStatus::Off };
    let both = |list: bool, other: bool| vec![planner(status(list), "manifest-1:code-1"), other_plugin(status(other), "manifest-1:code-1")];
    let inbox_one = plugin_runs_with(cx, *handle_one, first, both(true, true));
    let inbox_two = plugin_runs_with(cx, handle_two, &elsewhere, both(true, true));
    assert_eq!(offered_by(cx, first), ["lister", "other"], "both plugins have their line in the menu of the first window");
    assert_eq!(offered_by(cx, &elsewhere), ["lister", "other"], "and in the menu of the second");

    // The first window has the plugin's list at the side, and the plugin has answered it.
    choose(cx, &one);
    let (token, told) = only(questions(&inbox_one));
    answer(cx, &one, token, &told);
    assert_eq!(plugin_order(cx, *handle_one), [3, 2, 1, 0], "the plugin's list is what is drawn at the side of the first window");

    // The person has written words that nobody sent, in both Threads.
    type_into(cx, *handle_one, &chat_one, "words nobody sent, first window");
    type_into(cx, handle_two, &chat_two, "words nobody sent, second window");

    // The plugin of the list made a card from selected words in the first window, and the other plugin is at work on such words in the second. Menus that were opened before keep the lines for later.
    let made_one = pick_of(cx, first, ALPHA, "lister", &inbox_one);
    answer_act(cx, *handle_one, first, made_one, "Task: made by the plugin of the list");
    let waiting_two = pick_of(cx, &elsewhere, LEFT, "other", &inbox_two);
    assert!(card_stands(&standing(cx, &chat_one)), "the first window shows a card: {:?}", standing(cx, &chat_one));
    assert!(waits(&standing(cx, &chat_two)), "the second window waits for the other plugin: {:?}", standing(cx, &chat_two));
    let (old_of_the_list, old_of_the_other) = (menu_line_of(cx, first, "lister"), menu_line_of(cx, first, "other"));

    // The plugin of the list goes. Its card is taken down, and the other plugin has not changed, so what it has out is as it was.
    stands(cx, &one, both(false, true), None);
    plugins_stand(cx, handle_two, &elsewhere, both(false, true));
    assert!(standing(cx, &chat_one).is_empty(), "the card of the plugin that went was taken down: {:?}", standing(cx, &chat_one));
    assert!(notes(cx, first, ALPHA).iter().any(|note| note.contains("not on any more")), "{:?}", notes(cx, first, ALPHA));
    assert!(waits(&standing(cx, &chat_two)), "what the other plugin has out is as it was: {:?}", standing(cx, &chat_two));
    assert!(notes(cx, &elsewhere, LEFT).iter().all(|note| !note.contains("not on any more")), "nothing is said of a plugin that did not go: {:?}", notes(cx, &elsewhere, LEFT));
    assert_eq!(offered_by(cx, first), ["other"], "only the plugin that runs has its line in the menu");
    assert_eq!(offered_by(cx, &elsewhere), ["other"]);
    windows_list_alone(cx, *handle_one, "the frame after the plugin of the list went");
    assert_eq!(held(cx, first), None, "the window holds nothing for the plugin that went");
    assert_eq!(chosen(cx, first), 1, "the choice stays in the file, so that the list comes back with the plugin");
    assert_eq!(asked_since(&inbox_one) + asked_since(&inbox_two), 0, "the going of a plugin asks nothing of the other");

    // What the plugin of the list answers late is nobody's, and the answer of the other plugin is still its own and makes its card, under the words that nobody sent.
    answer_act(cx, *handle_one, first, made_one, "Task: from the plugin that went");
    assert!(standing(cx, &chat_one).is_empty(), "a late answer makes no card");
    assert!(!cancel(cx, *handle_one, &chat_one), "Cancel finds nothing to cancel in the first window");
    answer_act(cx, handle_two, &elsewhere, waiting_two, "Task: made by the other plugin");
    assert!(card_stands(&standing(cx, &chat_two)), "the answer of the plugin that stayed makes its card: {:?}", standing(cx, &chat_two));
    assert_eq!(draft_of(cx, &chat_one), "words nobody sent, first window");
    assert_eq!(draft_of(cx, &chat_two), "words nobody sent, second window");

    // The lines of a menu that was opened before the plugin went: the one of the plugin that went is refused, and the one of the other plugin is an asking of its own.
    let refused = pick_line_of(cx, first, ALPHA, "lister", &old_of_the_list, &inbox_one);
    assert!(refused.is_empty(), "the code of the plugin that went is not called: {refused:?}");
    assert!(standing(cx, &chat_one).is_empty(), "and nothing waits for it");
    let kept = pick_line_of(cx, first, ALPHA, "other", &old_of_the_other, &inbox_one);
    assert_eq!(kept.len(), 1, "the other plugin is called once, as its line was picked: {kept:?}");
    assert!(waits(&standing(cx, &chat_one)), "{:?}", standing(cx, &chat_one));

    // The plugin of the list comes back and the other goes, in one update: the first window asks the plugin of the list afresh, and what the other plugin had out is put away in both windows.
    stands(cx, &one, both(true, false), None);
    plugins_stand(cx, handle_two, &elsewhere, both(true, false));
    assert!(standing(cx, &chat_one).is_empty(), "the asking of the plugin that went was put away: {:?}", standing(cx, &chat_one));
    assert!(standing(cx, &chat_two).is_empty(), "so was its card: {:?}", standing(cx, &chat_two));
    assert!(notes(cx, &elsewhere, LEFT).iter().any(|note| note.contains("not on any more")), "{:?}", notes(cx, &elsewhere, LEFT));
    assert_eq!(offered_by(cx, first), ["lister"], "only the plugin that runs has its line in the menu, whichever it is");
    assert_eq!(offered_by(cx, &elsewhere), ["lister"]);
    let (fresh, told_fresh) = only(questions(&inbox_one));
    assert_ne!(fresh, token, "the question to the plugin that is back is a new one");
    windows_list_alone(cx, *handle_one, "while the plugin that is back has not answered");
    answer(cx, &one, fresh, &told_fresh);
    assert_eq!(plugin_order(cx, *handle_one), [3, 2, 1, 0], "its own answer brings its list back");
    answer_act(cx, handle_two, &elsewhere, waiting_two, "Task: from the plugin that went");
    answer_act(cx, *handle_one, first, kept[0], "Task: from the plugin that went");
    assert!(standing(cx, &chat_one).is_empty() && standing(cx, &chat_two).is_empty(), "the answers that were out find nobody");
    assert_eq!(draft_of(cx, &chat_one), "words nobody sent, first window");
    assert_eq!(draft_of(cx, &chat_two), "words nobody sent, second window");

    // Both are back: the line is an asking of its own, and what the old code answers late is nobody's, even where another asking waits.
    stands(cx, &one, both(true, true), None);
    plugins_stand(cx, handle_two, &elsewhere, both(true, true));
    let again_two = pick_of(cx, &elsewhere, LEFT, "other", &inbox_two);
    assert_ne!(again_two, waiting_two, "every asking has a ticket of its own");
    answer_act(cx, handle_two, &elsewhere, waiting_two, "Task: from the old code");
    assert!(waits(&standing(cx, &chat_two)), "the old answer was not taken for the asking that waits now: {:?}", standing(cx, &chat_two));
}

/// The plugin `lister` as `planner` has it, with room in the rows of its list for the icons and the menu lines that other plugins add to them (`plugin_list_slots`).
fn scribe(status: PluginStatus) -> PluginSummary {
    let mut plugin = planner(status, "manifest-1:code-1");
    plugin.sidebar_lists[0].slots = vec!["icon".to_string(), "menu".to_string()];
    plugin
}

/// A second plugin, `b`, that gives no list: it has a line of its own in the menu of the selected words of an answer of the agent, and it puts an icon and a menu line into the rows of the list that the person gave it to.
fn second_provider(status: PluginStatus) -> PluginSummary {
    PluginSummary {
        capabilities: vec!["places".to_string(), actions::PERMISSION.to_string()],
        message_actions: vec![PluginMessageActionSpec { id: "plan".into(), title: "Make a plan".into(), on: Vec::new(), roles: vec!["agent".into()], to: "new_thread".into() }],
        pin: Some("manifest-1:code-1".into()),
        ..add_on("b", status)
    }
}

/// What the server lists: the plugin of the list, the second provider, and `c`, which only adds an icon and a menu line to the rows.
fn providers(list: PluginStatus, second: PluginStatus) -> Vec<PluginSummary> {
    vec![scribe(list), second_provider(second), add_on("c", PluginStatus::Running)]
}

/// A plugin whose code stopped, as the half of a window says it.
fn stopped() -> PluginStatus {
    PluginStatus::Failed("its code stopped".into())
}

/// The red notes that the Thread in `pane` holds, in the order that they stand: what Cursio itself said went wrong, which no plugin writes, moves or takes away.
fn warnings(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        let log = terminal.read(cx);
        log.chat().expect("the pane holds a conversation").items.iter().filter_map(|item| if let Item::Note { text, bad: true } = item { Some(text.clone()) } else { None }).collect()
    })
}

/// The program of the pane tells its Thread `told`, as the session's reader does.
fn pane_hears(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, told: Vec<Event>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The agent tells the Thread in `pane` over from the answer `was` on, with `words` as the answer: what stands in that row is another message now.
fn retell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, was: &str, words: &str) {
    let keep = row_of(cx, workspace, pane, was);
    pane_hears(cx, workspace, pane, vec![Event::Truncated { keep }, Event::Said { text: words.into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
}

/// The plugin's code stopped under the call `ticket`: the half hands the window the words of the failure, whether or not the window still holds an asking for it.
fn fail_act(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ticket: u64, why: &str) {
    cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| ws.plugin_act_answer(ticket, Err(why.to_string()), cx))).expect("the window is open");
    frames(cx, handle);
}

/// What Cursio said in red in both Threads before the first turn, and what the person wrote in each without sending it.
const WARNING: &str = "Could not save the file";
const WORDS_ONE: &str = "words nobody sent, first window";
const WORDS_TWO: &str = "words nobody sent, second window";

/// Two windows that the same plugins serve. The first has the list of `lister` at its side, with the icon and the menu line of `b` and `c` in each row (`plugin_list_slots`); the second shows one Thread. Both
/// Threads hold the red note that Cursio said, and the person has written words in both that nobody sent. The half of each window is a stand-in that nothing serves, and nothing was asked of it yet.
struct Pair {
    one: Opened,
    handle_one: AnyWindowHandle,
    first: Entity<Workspace>,
    handle_two: AnyWindowHandle,
    elsewhere: Entity<Workspace>,
    chat_one: Entity<ChatView>,
    chat_two: Entity<ChatView>,
    inbox_one: Receiver<Order>,
    inbox_two: Receiver<Order>,
    /// The rows of the list in the order that its author gave them.
    order: Vec<usize>,
}

fn two_windows(cx: &mut TestAppContext) -> Pair {
    let one = four(cx);
    let (handle_one, first) = (one.1, one.2.clone());
    let (handle_two, elsewhere) = another_window(cx);
    thread_with(cx, &first, ALPHA, "providers-first", Some(WARNING));
    thread_with(cx, &elsewhere, LEFT, "providers-second", Some(WARNING));
    settle(cx, handle_one);
    settle(cx, handle_two);
    let (chat_one, chat_two) = (chat_of(cx, &first, ALPHA), chat_of(cx, &elsewhere, LEFT));
    let running = || providers(PluginStatus::Running, PluginStatus::Running);
    let inbox_one = plugin_runs_with(cx, handle_one, &first, running());
    let inbox_two = plugin_runs_with(cx, handle_two, &elsewhere, running());
    let order = arrange(cx, &one, running(), &["b", "c"]);
    assert!(questions(&inbox_one).is_empty(), "the list stands for the picture that the window shows, so nothing is asked");
    assert_eq!(plugin_order(cx, handle_one), order, "the list of the plugin is what is drawn at the side of the first window");
    assert_eq!(icons(cx, handle_one), expected_icons(&order, &["b", "c"]), "each add-on has its icon in each row");
    assert_eq!(offered_by(cx, &first), ["b", "lister"], "both plugins have their line in the menu of the first window, in the order of their names");
    assert_eq!(offered_by(cx, &elsewhere), ["b", "lister"], "and in the menu of the second");
    type_into(cx, handle_one, &chat_one, WORDS_ONE);
    type_into(cx, handle_two, &chat_two, WORDS_TWO);
    assert_eq!((warnings(cx, &first, ALPHA), warnings(cx, &elsewhere, LEFT)), (vec![WARNING.to_string()], vec![WARNING.to_string()]), "Cursio's own note stands in both Threads");
    Pair { one, handle_one, first, handle_two, elsewhere, chat_one, chat_two, inbox_one, inbox_two, order }
}

/// The plugin of the list loses its code while its card stands in the first window and the second provider's asking waits in the second, with the icons and the menu lines of the second provider in the rows
/// of the list. The window that holds the list falls back to its own at once and drops the card with one quiet line; the other window is not told of a plugin that had nothing out there; and the second
/// provider keeps its asking, its line and its place in the menus. A message that is told over in the second window drops that asking's answer for the change and for nothing else. The answers and the failure that
/// the plugin of the list sends late find nobody, its old menu line is refused, and when it is back the first window asks it afresh and the icons come back with its list. The red notes and the words nobody sent
/// are as they were, and the press on the icon of the other add-on asks that add-on for its command and no other.
#[gpui_kit::test]
fn a_list_provider_that_disconnects_under_an_open_transform_takes_only_its_own_card_and_list_while_the_second_provider_and_every_warning_stand(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-providers");
    let Pair { one, handle_one, first, handle_two, elsewhere, chat_one, chat_two, inbox_one, inbox_two, order } = two_windows(cx);
    let warned = (warnings(cx, &first, ALPHA), warnings(cx, &elsewhere, LEFT));
    let words = |cx: &mut TestAppContext| (draft_of(cx, &chat_one), draft_of(cx, &chat_two));

    // The plugin of the list made a card from selected words in the first window, and the second provider is at work on such words in the second. A menu that was opened before keeps the line of the plugin of the list.
    let made_one = pick_of(cx, &first, ALPHA, "lister", &inbox_one);
    answer_act(cx, handle_one, &first, made_one, "Task: made by the plugin of the list");
    let waiting_two = pick_of(cx, &elsewhere, LEFT, "b", &inbox_two);
    assert!(card_stands(&standing(cx, &chat_one)), "the first window shows a card: {:?}", standing(cx, &chat_one));
    assert!(waits(&standing(cx, &chat_two)), "the second window waits for the second provider: {:?}", standing(cx, &chat_two));
    let old_line = menu_line_of(cx, &first, "lister");

    // The plugin of the list loses its code: the first window hears it from its half, the second from the server.
    stands(cx, &one, providers(PluginStatus::Running, PluginStatus::Running), Some(stopped()));
    plugins_stand(cx, handle_two, &elsewhere, providers(stopped(), PluginStatus::Running));
    assert!(standing(cx, &chat_one).is_empty(), "the card of the plugin that went was taken down: {:?}", standing(cx, &chat_one));
    assert!(notes(cx, &first, ALPHA).iter().any(|note| note.contains("not on any more")), "{:?}", notes(cx, &first, ALPHA));
    assert!(waits(&standing(cx, &chat_two)), "what the second provider has out is as it was: {:?}", standing(cx, &chat_two));
    assert!(notes(cx, &elsewhere, LEFT).iter().all(|note| !note.contains("not on any more")), "nothing is said of a plugin that had nothing out there: {:?}", notes(cx, &elsewhere, LEFT));
    assert_eq!(offered_by(cx, &first), ["b"], "only the second provider has its line in the menu of the first window");
    assert_eq!(offered_by(cx, &elsewhere), ["b"], "and of the second");
    windows_list_alone(cx, handle_one, "the frame after the plugin of the list went");
    assert!(icons(cx, handle_one).is_empty(), "the window's own rows carry no icon of anybody's, though the second provider runs");
    assert_eq!((warnings(cx, &first, ALPHA), warnings(cx, &elsewhere, LEFT)), warned, "Cursio's own notes are as they were");
    assert_eq!(words(cx), (WORDS_ONE.to_string(), WORDS_TWO.to_string()), "the words that nobody sent are still in the fields");
    assert_eq!(asked_since(&inbox_one) + asked_since(&inbox_two), 0, "the going of the plugin of the list asks nothing of anybody");

    // The message under the second provider's asking is told over in the second window: the answer comes for words that are not there any more, and is dropped for that and for nothing else.
    retell(cx, &elsewhere, LEFT, "Answer 1.", "Answer 1, told over.");
    answer_act(cx, handle_two, &elsewhere, waiting_two, "Plan: made by the second provider");
    assert!(standing(cx, &chat_two).is_empty(), "no card is made for words that are not in the message any more: {:?}", standing(cx, &chat_two));
    assert_eq!(notes(cx, &elsewhere, LEFT).last().cloned(), Some(Stale::Words.words()), "the Thread says that the answer was dropped for the words");
    assert_eq!(warnings(cx, &elsewhere, LEFT), warned.1, "the red note was not touched by the change of the message");
    retell(cx, &elsewhere, LEFT, "Answer 1, told over.", "Answer 1.");

    // What the plugin of the list answers or fails with comes late, and its old menu line is picked after it went: nobody holds anything for them, and its code is not called.
    answer_act(cx, handle_one, &first, made_one, "Task: from the plugin that went");
    fail_act(cx, handle_one, &first, made_one, "its code stopped");
    assert!(standing(cx, &chat_one).is_empty(), "a late answer makes no card: {:?}", standing(cx, &chat_one));
    assert!(!cancel(cx, handle_one, &chat_one), "Cancel finds no preview and no asking");
    let refused = pick_line_of(cx, &first, ALPHA, "lister", &old_line, &inbox_one);
    assert!(refused.is_empty(), "the code of the plugin that went is not called: {refused:?}");
    assert!(standing(cx, &chat_one).is_empty(), "and nothing waits for it");

    // The second provider's line is picked in the first window, where the plugin of the list is gone: its code is called once, as its own.
    let second_one = pick_of(cx, &first, ALPHA, "b", &inbox_one);
    assert!(waits(&standing(cx, &chat_one)), "the second provider is asked: {:?}", standing(cx, &chat_one));

    // The plugin of the list is back: the first window asks it afresh, under a token of its own, and what the second provider has out there is as it was until the list answers.
    stands(cx, &one, providers(PluginStatus::Running, PluginStatus::Running), None);
    plugins_stand(cx, handle_two, &elsewhere, providers(PluginStatus::Running, PluginStatus::Running));
    let (fresh, told_fresh) = only(questions(&inbox_one));
    windows_list_alone(cx, handle_one, "while the plugin that is back has not answered");
    assert!(waits(&standing(cx, &chat_one)), "the asking of the second provider stands through the return of the plugin of the list: {:?}", standing(cx, &chat_one));
    answer(cx, &one, fresh, &told_fresh);
    assert_eq!(plugin_order(cx, handle_one), [3, 2, 1, 0], "its own answer brings its list back");
    assert_eq!(icons(cx, handle_one), expected_icons(&order, &["b", "c"]), "with the icons of both add-ons in each row");
    assert_eq!(offered_by(cx, &first), ["b", "lister"], "both plugins have their line in the menu again");
    answer_act(cx, handle_one, &first, second_one, "Plan: made by the second provider");
    assert!(card_stands(&standing(cx, &chat_one)), "the second provider's answer makes its card: {:?}", standing(cx, &chat_one));

    // The icon of the other add-on asks that add-on for its command, and no other.
    click(cx, handle_one, "plugin-slot-icon-", &format!("plugin-slot-icon-{}-c", order[1]));
    let asked = first.read_with(cx, |ws, _| ws.plugin_state.asked_lately());
    assert_eq!(asked, [("c".to_string(), "c-run".to_string())], "c was asked for its own command, and nobody else was");
    assert_eq!((warnings(cx, &first, ALPHA), warnings(cx, &elsewhere, LEFT)), warned, "Cursio's own notes are as they were at the end");
    assert_eq!(words(cx), (WORDS_ONE.to_string(), WORDS_TWO.to_string()), "and so are the words that nobody sent");
}

/// The second provider goes after the person gave its asking up, and again after its call failed, while the card of the plugin of the list stands in the first window and its list is drawn with the icons of
/// both add-ons. The late answer after the Cancel finds nobody and says nothing; nothing of the plugin of the list is touched, nor of the other add-on: the card, the list, its icons and the press on them are as
/// they were, and what the second provider's icons and line did is gone while it is away and back with it. A call that fails with the words of its code says so once, and the window that learns afterwards that
/// the plugin does not run adds nothing to it. Cursio's red notes and the words nobody sent are as they were.
#[gpui_kit::test]
fn a_second_provider_that_disconnects_after_a_cancel_or_a_failed_call_leaves_the_card_the_list_and_the_other_add_on_as_they_were(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-second-provider");
    let Pair { one, handle_one, first, handle_two, elsewhere, chat_one, chat_two, inbox_one, inbox_two, order } = two_windows(cx);
    let warned = (warnings(cx, &first, ALPHA), warnings(cx, &elsewhere, LEFT));

    let made_one = pick_of(cx, &first, ALPHA, "lister", &inbox_one);
    answer_act(cx, handle_one, &first, made_one, "Task: made by the plugin of the list");
    let waiting_two = pick_of(cx, &elsewhere, LEFT, "b", &inbox_two);
    assert!(card_stands(&standing(cx, &chat_one)), "the first window shows a card: {:?}", standing(cx, &chat_one));
    assert!(waits(&standing(cx, &chat_two)), "the second window waits for the second provider: {:?}", standing(cx, &chat_two));

    // The person gives the second provider's asking up, and the provider goes after that: nothing stands for it any more, so nothing is put away and nothing is said.
    assert!(cancel(cx, handle_two, &chat_two), "the asking was given up");
    let said = notes(cx, &elsewhere, LEFT);
    stands(cx, &one, providers(PluginStatus::Running, stopped()), None);
    plugins_stand(cx, handle_two, &elsewhere, providers(PluginStatus::Running, stopped()));
    assert!(standing(cx, &chat_two).is_empty(), "nothing stands in the second window: {:?}", standing(cx, &chat_two));
    assert_eq!(notes(cx, &elsewhere, LEFT), said, "nothing is said of a plugin that had nothing out");

    // What it made comes late, whole: nobody waits for it.
    answer_act(cx, handle_two, &elsewhere, waiting_two, "Plan: made after the Cancel");
    assert!(standing(cx, &chat_two).is_empty(), "a late answer after the Cancel makes no card: {:?}", standing(cx, &chat_two));
    assert!(!cancel(cx, handle_two, &chat_two), "and Cancel finds nothing");
    assert_eq!(notes(cx, &elsewhere, LEFT), said, "a late answer says nothing");

    // The plugin of the list and the other add-on are none of that.
    assert!(card_stands(&standing(cx, &chat_one)), "the card of the plugin of the list stands: {:?}", standing(cx, &chat_one));
    assert!(notes(cx, &first, ALPHA).iter().all(|note| !note.contains("not on any more")), "nothing is said in the first window: {:?}", notes(cx, &first, ALPHA));
    assert_eq!(plugin_order(cx, handle_one), [3, 2, 1, 0], "the plugin's list is still what is drawn");
    assert!(stock_order(cx, handle_one).is_empty(), "and the window's own is not");
    assert_eq!(icons(cx, handle_one), expected_icons(&order, &["c"]), "the icons of the second provider are gone from every row and the other add-on's are where they were");
    assert_eq!(offered_by(cx, &first), ["lister"], "only the plugin of the list has its line in the menu");
    assert_eq!(asked_since(&inbox_one) + asked_since(&inbox_two), 0, "the going of a provider asks nothing of the others");
    click(cx, handle_one, "plugin-slot-icon-", &format!("plugin-slot-icon-{}-c", order[1]));
    let asked = first.read_with(cx, |ws, _| ws.plugin_state.asked_lately());
    assert_eq!(asked, [("c".to_string(), "c-run".to_string())], "the other add-on is asked for its command, and the one that went is not");

    // The second provider is back and is asked again. Its call fails with the words of its code, and then the window hears that the plugin does not run: one quiet line, said once.
    stands(cx, &one, providers(PluginStatus::Running, PluginStatus::Running), None);
    plugins_stand(cx, handle_two, &elsewhere, providers(PluginStatus::Running, PluginStatus::Running));
    assert_eq!(icons(cx, handle_one), expected_icons(&order, &["b", "c"]), "the icons of the second provider are back");
    let again = pick_of(cx, &elsewhere, LEFT, "b", &inbox_two);
    assert_ne!(again, waiting_two, "every asking has a ticket of its own");
    let before = notes(cx, &elsewhere, LEFT).len();
    fail_act(cx, handle_two, &elsewhere, again, "its code stopped");
    assert!(standing(cx, &chat_two).is_empty(), "the call that failed is no asking any more: {:?}", standing(cx, &chat_two));
    assert_eq!(notes(cx, &elsewhere, LEFT).len(), before + 1, "one quiet line says that it failed");
    plugins_stand(cx, handle_two, &elsewhere, providers(PluginStatus::Running, stopped()));
    assert_eq!(notes(cx, &elsewhere, LEFT).len(), before + 1, "and the window's hearing that the plugin does not run says nothing more");

    assert!(card_stands(&standing(cx, &chat_one)), "the card of the plugin of the list stands through all of it: {:?}", standing(cx, &chat_one));
    assert_eq!((warnings(cx, &first, ALPHA), warnings(cx, &elsewhere, LEFT)), warned, "Cursio's own notes are as they were in both windows");
    assert_eq!((draft_of(cx, &chat_one), draft_of(cx, &chat_two)), (WORDS_ONE.to_string(), WORDS_TWO.to_string()), "the words that nobody sent are still in the fields");
}
