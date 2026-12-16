//! An agent that is taken out of a window into a window of its own and given back (`agent_window.rs`): one place holds the session at any time, the way back returns the words in
//! the field and the place among the tabs, a quit saves the agent that is out as the tab it was, and the program goes on working across it all. The windows are stand-ins over
//! a session of the test that keeps no pane; nothing is spawned.

use super::agent_window_tests::{COMPUTER, a_conversation, a_first_window, draw, give_a_tab, pane_info};
use super::*;
use crate::actions::CloseWindow;
use crate::chat::Event;
use crate::config::State;
use crate::scrollsave::{self, ChatDraft};
use gpui_kit::AnyWindowHandle;
use gpui_kit::TestAppContext;

/// The words of a Thread that was answered, with the session it is of.
pub(super) fn a_session(session: &str) -> Vec<Event> {
    let mut told = a_conversation();
    if let Some(Event::Hello { session: slot, .. }) = told.get_mut(1) {
        *slot = Some(session.to_string());
    }
    told
}

/// A tab of one pane in the first window that is a Thread, told `words`.
pub(super) fn give_a_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, words: Vec<Event>) {
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let attached = ws.attach_pane(&pane_info(id), window, cx);
            ws.session.unregister(attached);
            let terminal = ws.panes[&attached].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&words, cx));
            let tab = ws.next_tab;
            ws.next_tab += 1;
            ws.tabs.push(Tab { id: tab, root: Node::Leaf(attached), focused: attached, name: None, kept_with: None, pinned: false, zoomed: None });
        })
    });
    cx.run_until_parked();
}

/// The first window with three tabs, a screen, a Thread (pane 2, session `session-two`) and a screen, and the Thread's tab in front.
pub(super) fn three_tabs(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    give_a_thread(cx, handle, &first, 2, a_session("session-two"));
    give_a_tab(cx, handle, &first, 3);
    cx.update(|cx| first.update(cx, |ws, _| ws.active = 1));
    (guard, handle, first)
}

/// Asks the first window to take the agent in pane `id` out, and says what it answered.
pub(super) fn move_it(cx: &mut TestAppContext, handle: AnyWindowHandle, first: &Entity<Workspace>, id: PaneId) -> bool {
    let moved = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.move_pane_to_window(id, window, cx))).expect("the first window is open");
    cx.run_until_parked();
    moved
}

/// The window that holds the agent of pane `id` after it was taken out, and its workspace.
pub(super) fn seat_of(cx: &mut TestAppContext, first: &Entity<Workspace>, id: PaneId) -> (AnyWindowHandle, Entity<Workspace>) {
    cx.update(|cx| {
        let seat = first.read(cx).moved.iter().find(|seat| seat.pane == id).expect("the agent is out in a window");
        (seat.window, seat.workspace.upgrade().expect("its window is open"))
    })
}

/// How many of these windows' workspaces hold the pane `id`.
fn holders(cx: &mut TestAppContext, id: PaneId, workspaces: &[&Entity<Workspace>]) -> usize {
    cx.update(|cx| workspaces.iter().filter(|workspace| workspace.read(cx).panes.contains_key(&id)).count())
}

fn field_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&id].chat.clone().expect("the pane shows a Thread").read(cx).draft(cx))
}

/// The panes of the tabs of a window, in the order of the tabs.
pub(super) fn tab_panes(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Vec<PaneId>> {
    cx.update(|cx| workspace.read(cx).tabs.iter().map(|tab| tab.root.leaves()).collect())
}

/// Closes the window of an agent as the red button does, and as the system then removes it.
pub(super) fn press_the_red_button(cx: &mut TestAppContext, window: AnyWindowHandle) {
    assert!(gpui_kit::VisualTestContext::from_window(window, cx).simulate_close(), "the window is let close");
    let _ = cx.update_window(window, |_, window, _| window.remove_window());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn taking_an_agent_out_leaves_exactly_one_place_that_holds_it(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let terminal = cx.update(|cx| first.read(cx).panes[&2].terminal.clone());
    assert_eq!(holders(cx, 2, &[&first]), 1);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, handle);
    draw(cx, agent_handle);
    assert_eq!(holders(cx, 2, &[&first, &agent]), 1, "the session is held by one window");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3]], "its tab went with it, and the others stayed");
    assert_eq!(tab_panes(cx, &agent), vec![vec![2]]);
    cx.update(|cx| {
        let (first, agent) = (first.read(cx), agent.read(cx));
        assert_eq!(first.tabs[first.active].focused, 3, "the tab that stood after it comes to the front, as when the tab is closed");
        assert!(first.closed.is_empty(), "taking an agent out is not closing its tab: nothing is offered to be reopened");
        assert_eq!((first.moved.len(), first.moved[0].pane, first.moved[0].at), (1, 2, 1), "the place its tab stood is kept");
        let there = &agent.panes[&2].terminal;
        assert_eq!(there.entity_id(), terminal.entity_id(), "it is the same program, not another one that was started or resumed");
        assert!(there.read(cx).exited.is_none() && there.read(cx).ended().is_none(), "the move did not end the program");
        assert!(agent.panes[&2].chat.is_some(), "the Thread is shown in the new window");
    });
}

#[gpui_kit::test]
fn an_agent_that_stands_beside_another_pane_leaves_the_tab_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    // Far from the numbers that the session of the test hands out to the pane that the split makes.
    give_a_tab(cx, handle, &first, 41);
    let _ = handle.update(cx, |_, window, cx| {
        first.update(cx, |ws, cx| {
            ws.split(Axis::Columns, window, cx);
            let leaves = ws.tabs[0].root.leaves();
            for &id in &leaves {
                ws.session.unregister(id);
            }
        })
    });
    let beside = cx.update(|cx| first.read(cx).tabs[0].root.leaves());
    assert_eq!(beside.len(), 2, "a tab of two panes");
    assert_ne!(beside[0], beside[1], "two panes with two numbers");
    assert!(move_it(cx, handle, &first, beside[0]));
    assert_eq!(tab_panes(cx, &first), vec![vec![beside[1]]], "the tab stays with the pane that was beside it");
    cx.update(|cx| assert_eq!(first.read(cx).tabs[0].focused, beside[1]));
    let (agent_handle, agent) = seat_of(cx, &first, beside[0]);
    assert_eq!(tab_panes(cx, &agent), vec![vec![beside[0]]]);
    press_the_red_button(cx, agent_handle);
    assert_eq!(tab_panes(cx, &first), vec![vec![beside[0]], vec![beside[1]]], "it comes back as a tab of its own, at the place its tab stood");
}

#[gpui_kit::test]
fn the_red_button_puts_the_agent_back_as_a_tab_at_its_place_with_the_words_in_its_field(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("agent-window-red-button");
    let key = "chat-session::session-two".to_string();
    scrollsave::write_chat_draft_in(drafts.path(), std::slice::from_ref(&key), &ChatDraft { text: "half a thought".into(), ..Default::default() }).unwrap();
    let (_guard, handle, first) = three_tabs(cx);
    assert_eq!(field_of(cx, &first, 2), "half a thought", "the words were in the field of the Thread of the first window");
    // They are not on disk any more, so that what the new window shows is what the Thread that was left kept for it.
    scrollsave::clear_draft_in(drafts.path(), std::slice::from_ref(&key));
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    assert_eq!(field_of(cx, &agent, 2), "half a thought", "the words went with the agent");
    scrollsave::clear_draft_in(drafts.path(), std::slice::from_ref(&key));
    press_the_red_button(cx, agent_handle);
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window is gone");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "the agent is a tab of the first window again, between the two it stood between");
    assert_eq!(holders(cx, 2, &[&first, &agent]), 1, "and the first window is the one that holds it");
    assert_eq!(field_of(cx, &first, 2), "half a thought", "with the words in its field");
    cx.update(|cx| {
        let first = first.read(cx);
        assert_eq!(first.tabs[first.active].focused, 2, "it is the tab in front");
        assert!(first.moved.is_empty(), "nothing is out any more");
    });
}

#[gpui_kit::test]
fn the_key_that_closes_the_window_gives_the_agent_back_too(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, agent_handle);
    cx.dispatch_action(agent_handle, CloseWindow);
    cx.run_until_parked();
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window is gone");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]]);
    assert_eq!(holders(cx, 2, &[&first, &agent]), 1);
}

#[gpui_kit::test]
fn a_second_request_to_close_the_window_before_it_is_gone_gives_the_agent_back_once(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, agent_handle);
    // The red button pressed twice, or the red button and the taskbar's `Close window`: both requests reach the window before the system has taken it away.
    for press in 1..=2 {
        assert!(gpui_kit::VisualTestContext::from_window(agent_handle, cx).simulate_close(), "request {press} is let through");
    }
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "the agent is back, as a tab at its place, after the first request");
    let _ = cx.update_window(agent_handle, |_, window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "and the second request gave nothing back again");
    assert_eq!(holders(cx, 2, &[&first, &agent]), 1, "one window holds the session");
    cx.update(|cx| assert!(first.read(cx).moved.is_empty(), "nothing is out any more"));
}

#[gpui_kit::test]
fn a_tab_that_was_put_back_goes_to_the_end_where_its_place_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    // The agent stood last: the tabs that stood before it go while it is away.
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.select_tab_at(2, window, cx)));
    assert!(move_it(cx, handle, &first, 3));
    let (agent_handle, _) = seat_of(cx, &first, 3);
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.close_tab_at(0, window, cx)));
    press_the_red_button(cx, agent_handle);
    assert_eq!(tab_panes(cx, &first), vec![vec![2], vec![3]], "it is at the end, where its place was");
}

#[gpui_kit::test]
fn quitting_with_an_agent_out_saves_it_as_the_tab_it_was(cx: &mut TestAppContext) {
    let path = crate::config::state_path_for(Some(COMPUTER));
    let _ = std::fs::remove_file(&path);
    let (_guard, handle, first) = three_tabs(cx);
    cx.update(|cx| first.update(cx, |ws, _| ws.active = 2));
    let before = cx.update(|cx| first.read(cx).state(cx));
    assert!(move_it(cx, handle, &first, 2));
    let after = cx.update(|cx| first.read(cx).state(cx));
    assert_eq!(after.tabs.len(), 3, "the layout has the tab of the agent that is out");
    let panes = |state: &State| state.tabs.iter().map(|tab| serde_json::to_value(&tab.root).expect("a layout")).collect::<Vec<_>>();
    assert_eq!(panes(&after), panes(&before), "each is where it was, the agent's between the two");
    assert_eq!(after.active, before.active, "the tab that was in front is the one that is in front, wherever it moved to");
    // A saved agent says when it was last seen, to the second, so two saves that straddle a second differ in that word only: it is left out of what is compared.
    let of = |state: &State, at: usize, key: &str| {
        let mut tab = serde_json::to_value(&state.tabs[at]).expect("a layout");
        for agent in tab["agents"].as_object_mut().into_iter().flat_map(|agents| agents.values_mut()) {
            if let Some(agent) = agent.as_object_mut() {
                agent.remove("seen_at");
            }
        }
        tab[key].clone()
    };
    for key in ["focused", "name", "pinned", "agents"] {
        assert_eq!(of(&after, 1, key), of(&before, 1, key), "the tab says what it said: {key}");
    }
    // The write that a quit makes puts it in the file.
    cx.update(|cx| first.update(cx, |ws, cx| ws.save_now(cx)));
    State::wait_for_saves();
    let saved = State::load_for(Some(COMPUTER));
    assert_eq!(panes(&saved), panes(&before), "the file has three tabs and the agent in the middle");
    let _ = std::fs::remove_file(&path);
}

#[gpui_kit::test]
fn the_only_tab_of_a_window_that_goes_out_is_still_saved(cx: &mut TestAppContext) {
    let path = crate::config::state_path_for(Some(COMPUTER));
    let _ = std::fs::remove_file(&path);
    let (_guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, 2, a_session("session-two"));
    assert!(move_it(cx, handle, &first, 2));
    cx.update(|cx| assert!(first.read(cx).tabs.is_empty(), "the window has no tab of its own"));
    cx.update(|cx| first.update(cx, |ws, cx| ws.save_now(cx)));
    State::wait_for_saves();
    let saved = State::load_for(Some(COMPUTER));
    assert_eq!(saved.tabs.len(), 1, "a window with no tab of its own writes the one that is out, which a window with none and none out does not");
    let _ = std::fs::remove_file(&path);
}

#[gpui_kit::test]
fn a_working_agent_goes_on_working_in_the_window_and_back(cx: &mut TestAppContext) {
    let mut told = a_session("session-two");
    told.extend([Event::Started, Event::Working { doing: Some("thinking".into()), secs: 3 }]);
    let (_guard, handle, first) = a_first_window(cx);
    give_a_tab(cx, handle, &first, 1);
    give_a_thread(cx, handle, &first, 2, told);
    let terminal = cx.update(|cx| first.read(cx).panes[&2].terminal.clone());
    let working = |cx: &mut TestAppContext| cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some()));
    assert!(working(cx), "the agent is at work");
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    assert!(working(cx), "it is at work in its window");
    // What it says now is told in the new window, to the one Thread that shows it.
    let said = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "Still here.".into(), fresh: true }], cx)));
    cx.run_until_parked();
    draw(cx, agent_handle);
    assert!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())) > said, "its words reached its Thread");
    assert_eq!(holders(cx, 2, &[&first, &agent]), 1);
    press_the_red_button(cx, agent_handle);
    assert!(working(cx), "and at work when it is back");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 4 }], cx)));
    cx.run_until_parked();
    assert!(!working(cx), "its turn ended in the window it came back to");
}

#[gpui_kit::test]
fn an_agent_that_is_out_is_brought_to_the_front_and_never_taken_out_a_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let windows = cx.update(|cx| cx.windows().len());
    assert!(move_it(cx, handle, &first, 2), "it says that the agent is in a window");
    assert_eq!(cx.update(|cx| cx.windows().len()), windows, "and makes no other");
    cx.update(|cx| assert_eq!(first.read(cx).moved.len(), 1));
    // A row of the Sessions list or a hit of the search goes to the pane by `reveal`, and to a session by the pane that holds it: both find the window.
    let revealed = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.reveal(2, window, cx))).expect("the first window is open");
    assert!(revealed, "the window of the agent is what it brings to the front");
    let holder = cx.update(|cx| first.read(cx).holder_of_session(PaneId::MAX, "session-two", cx));
    assert_eq!(holder.map(|holder| holder.pane), Some(2), "the session is held, so a row of it does not start it a second time");
    assert!(cx.update(|cx| first.read(cx).holder_of_session(PaneId::MAX, "another-session", cx)).is_none());
}

#[gpui_kit::test]
fn what_cannot_be_taken_out_stays(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(!move_it(cx, handle, &first, 99), "there is no such pane");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]]);
    cx.update(|cx| assert!(first.read(cx).moved.is_empty()));
}

#[gpui_kit::test]
fn the_news_of_a_pane_that_is_out_goes_to_its_window_and_the_end_of_its_program_closes_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    let tell = |cx: &mut TestAppContext, news: News| {
        let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.on_news(news, window, cx)));
        cx.run_until_parked();
    };
    tell(cx, News::Named { pane: 2, name: Some("Fix the build".into()) });
    cx.update(|cx| {
        assert_eq!(agent.read(cx).tab_label(0, cx).0, "Fix the build", "the window of the agent heard its name");
        assert_eq!(first.read(cx).panes.len(), 2, "the first window has the panes it had");
    });
    // The pane was closed from somewhere else (the command line): the window that has it ends it, and goes.
    tell(cx, News::Gone(2));
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window of an agent that is gone is gone");
    cx.update(|cx| {
        let first = first.read(cx);
        assert!(first.moved.is_empty(), "and the place of its tab is let go of");
        assert_eq!(first.tabs.len(), 2);
    });
}

/// The first window with five tabs: a screen, a Thread (pane 2), a screen, a Thread (pane 4) and a screen, the tab of pane 2 in front.
pub(super) fn five_tabs(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, first) = three_tabs(cx);
    give_a_thread(cx, handle, &first, 4, a_session("session-four"));
    give_a_tab(cx, handle, &first, 5);
    (guard, handle, first)
}

#[gpui_kit::test]
fn quitting_with_two_agents_out_saves_each_between_the_tabs_it_stood_between(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    let before = cx.update(|cx| first.read(cx).state(cx));
    // The one that stood first goes first, so the second is the third of the four tabs that are here when it goes, and stood fourth of the five.
    assert!(move_it(cx, handle, &first, 2));
    assert!(move_it(cx, handle, &first, 4));
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3], vec![5]], "both are out");
    let after = cx.update(|cx| first.read(cx).state(cx));
    let panes = |state: &State| state.tabs.iter().map(|tab| serde_json::to_value(&tab.root).expect("a layout")).collect::<Vec<_>>();
    assert_eq!(panes(&after), panes(&before), "the layout has each where it stood: the first Thread after one screen and the second after two");
}

#[gpui_kit::test]
fn two_agents_given_back_in_the_order_they_went_out_come_back_where_they_stood(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    assert!(move_it(cx, handle, &first, 4));
    let ((two, _), (four, _)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    press_the_red_button(cx, two);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3], vec![5]], "the first is back after the first screen, and the other is still out");
    press_the_red_button(cx, four);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3], vec![4], vec![5]], "the second is back after the second screen: the first that came back stood before it");
    cx.update(|cx| assert!(first.read(cx).moved.is_empty(), "nothing is out any more"));
}

#[gpui_kit::test]
fn an_agent_that_went_out_first_comes_back_where_it_stood_while_one_that_stood_before_it_is_still_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    // The one that stood second goes out last: when the other comes back, that tab is not among the tabs that are here.
    assert!(move_it(cx, handle, &first, 4));
    assert!(move_it(cx, handle, &first, 2));
    let ((two, _), (four, _)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    press_the_red_button(cx, four);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3], vec![4], vec![5]], "the second Thread is back after the second screen, the first Thread still out");
    press_the_red_button(cx, two);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3], vec![4], vec![5]], "and the first is back after the first screen");
}

#[gpui_kit::test]
fn an_agent_that_is_out_does_not_count_the_place_of_one_that_ended_while_it_was_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    assert!(move_it(cx, handle, &first, 4));
    // The first agent is closed from somewhere else (the command line): its tab is nowhere, and the place of the tab after it is one less.
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.on_news(News::Gone(2), window, cx)));
    cx.run_until_parked();
    let (four, _) = seat_of(cx, &first, 4);
    press_the_red_button(cx, four);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3], vec![4], vec![5]], "the second Thread is back after the second screen: the tab that ended is not counted");
}
