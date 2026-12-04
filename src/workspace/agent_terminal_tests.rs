//! The row `Terminal` of an empty Thread's list of agents (`build115_new_tab_starts_calm`, t3): a person who opened a Thread and wants a shell chooses it, and
//! this tab becomes a plain shell in the same pane and the same folder. It stands first in the list of a Thread that has said nothing and in no other; a click
//! on it, and Down then Return, do it through the real input path; the refusals are those of a choice of an agent. No agent runs and nothing real is started:
//! the panes are stand-ins whose session is closed.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch::MANAGER_LINE;
use super::agent_switch_tests::own_catalogue;
use super::popover_kit::{click, spots};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::{Event as Said, How};
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 71;

/// A window with one Thread of the agent `Alpha`, that has said nothing, in the project of `home`.
fn empty_thread(cx: &mut TestAppContext, home: &TestHome, machine: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws) = window_of(cx, home, &[(THREAD, "claude")], machine);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", home, cx);
    (guard, handle, ws)
}

/// The list of agents, opened from the name in the head of the Thread as the pane's head opens it.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.open_head_door(THREAD, at, window, cx))).unwrap();
    cx.run_until_parked();
}

fn leaves(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| ws.read(cx).tabs[0].root.leaves())
}

fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, agent: &'static str) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.pick_agent(THREAD, agent, false, window, cx))).unwrap();
    cx.run_until_parked();
}

fn note_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| ws.read(cx).panes.get(&id).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

/// The Thread said something and is at rest: a message of the person's, the agent's answer, and the end of the turn.
fn says_something(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: How::Fine, words: "Done".to_string(), secs: 3 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
}

/// What the tab holds now is one pane, a shell: a new number, no line that started it (a shell has none), no conversation, in the folder of the Thread
/// that was there, in the tab that was there and with the keyboard.
fn assert_turned_into_a_shell(cx: &mut TestAppContext, ws: &Entity<Workspace>, home: &TestHome) -> PaneId {
    let now = leaves(cx, ws);
    assert_eq!(now.len(), 1, "the same pane, in the same place: {now:?}");
    let new = now[0];
    assert_ne!(new, THREAD, "the Thread is gone and a shell stands where it stood");
    let folder = home.project();
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert_eq!(ws.tabs.len(), 1, "no tab was made");
        assert!(!ws.panes.contains_key(&THREAD), "the old pane is gone");
        assert_eq!(ws.tabs[0].focused, new, "the keyboard is in the shell");
        let terminal = ws.panes[&new].terminal.read(cx);
        assert_eq!(terminal.initial_command(), None, "no line was typed into the shell, and it is not an agent that was started from here");
        assert!(terminal.chat().is_none(), "a shell has no conversation");
        assert_eq!(terminal.cwd.as_deref(), Some(folder.as_path()), "the same folder");
        assert!(ws.pane_menu.is_none(), "the list is put away");
    });
    new
}

#[gpui_kit::test]
fn an_empty_thread_has_the_row_terminal_first_and_one_that_has_said_something_has_none(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-order");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    open_list(cx, handle, &ws);
    cx.update(|cx| {
        let ws = ws.read(cx);
        let list = ws.agent_list_for(THREAD, cx).expect("the Thread has the list");
        assert!(list.terminal && !list.carries, "an empty Thread: the row Terminal, and nothing goes along");
        let menu = ws.pane_menu.as_ref().expect("the list is open");
        let said = ws.door_describe(menu.door.as_ref().expect("a door"), cx);
        // Since `build162_agent_list_plain` an agent that is only found has no word, so no brackets: its count of panes is what follows its name.
        assert!(said.starts_with("agent list: open (pane 71): Terminal [a plain shell, no agent]; Alpha (in use) (1 open); Beta"), "{said}");
    });
    // It is drawn above the agents, with its own name for a script, and the first agent is below it.
    let drawn = spots(cx, handle, "");
    let terminal = drawn.get("chat-agent-terminal").copied().expect("the row Terminal is drawn");
    let alpha = drawn.get("agent-list-alpha").copied().expect("the row of Alpha is drawn");
    let heading = drawn.get("agent-list").copied().expect("the head of the list is drawn");
    assert!(heading[1] < terminal[1] && terminal[1] + terminal[3] <= alpha[1] + 0.5, "the head, the row Terminal, then the agents: {heading:?} {terminal:?} {alpha:?}");
    assert!(terminal[3] > 0.0 && terminal[2] > 0.0, "{terminal:?}");

    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).unwrap();
    says_something(cx, &ws);
    cx.update(|cx| {
        let list = ws.read(cx).agent_list_for(THREAD, cx).expect("the Thread has the list");
        assert!(!list.terminal && list.carries, "a Thread with messages has no row Terminal: its head's `>_` shows the agent's own screen");
        let said = crate::chat_ui::agent_list::describe(&list);
        assert!(!said.contains("Terminal"), "{said}");
    });
}

#[gpui_kit::test]
fn a_click_on_the_row_turns_this_tab_into_a_terminal_in_the_same_pane_and_folder(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-click");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    assert_eq!(leaves(cx, &ws), [THREAD]);
    open_list(cx, handle, &ws);
    click(cx, handle, "chat-agent-terminal", "chat-agent-terminal");
    cx.run_until_parked();
    let new = assert_turned_into_a_shell(cx, &ws, &home);
    let drawn = spots(cx, handle, "chat-agent-");
    assert!(drawn.is_empty(), "the list is gone with the Thread: {:?}", drawn.keys().collect::<Vec<_>>());
    cx.update(|cx| assert!(ws.read(cx).panes.contains_key(&new)));
}

#[gpui_kit::test]
fn the_first_down_lights_the_head_of_the_list_and_return_on_it_chooses_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-head");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    open_list(cx, handle, &ws);
    // The library lights the FIRST item of a menu on the first Down, whatever it is (`PopupMenu::select_down` with nothing lit takes index 0, and the head
    // `Agent` is the first item, disabled): that is the same for every list of agents, with or without the row Terminal. Return on it only puts the list away.
    cx.simulate_keystrokes(handle, "down");
    cx.run_until_parked();
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_some(), "a key that only moves the light does not choose, and the list stays"));
    assert_eq!(leaves(cx, &ws), [THREAD], "nothing is chosen by the light alone");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(leaves(cx, &ws), [THREAD], "the head is no row: Return on it chooses nothing");
    assert_eq!(note_of(cx, &ws, THREAD), None, "and says nothing");
}

#[gpui_kit::test]
fn the_second_down_lights_the_row_terminal_which_is_the_first_row_and_return_chooses_it(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-keys");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    open_list(cx, handle, &ws);
    // Down once is the head; Down again is the first thing that can be chosen, and that is the row Terminal, before the first agent.
    cx.simulate_keystrokes(handle, "down down");
    cx.run_until_parked();
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_some(), "the light moved and nothing was chosen"));
    assert_eq!(leaves(cx, &ws), [THREAD], "the light alone changes nothing");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_turned_into_a_shell(cx, &ws, &home);
}

#[gpui_kit::test]
fn escape_after_the_light_moved_shuts_the_list_and_leaves_the_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-escape");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    open_list(cx, handle, &ws);
    cx.simulate_keystrokes(handle, "down escape");
    cx.run_until_parked();
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_none(), "Escape shuts the list"));
    assert_eq!(leaves(cx, &ws), [THREAD], "the Thread is as it was");
    assert_eq!(note_of(cx, &ws, THREAD), None);
}

#[gpui_kit::test]
fn a_choice_made_in_code_does_what_a_click_does_and_a_pane_that_is_no_longer_a_thread_is_left_alone(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-pick");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    ask(cx, handle, &ws, "terminal");
    assert_turned_into_a_shell(cx, &ws, &home);
    // A second choice of the row, for a pane number that is no Thread now, does nothing.
    let after = leaves(cx, &ws);
    ask(cx, handle, &ws, "terminal");
    assert_eq!(leaves(cx, &ws), after, "THREAD is not a pane any more: nothing happens");
}

#[gpui_kit::test]
fn a_manager_and_an_agent_at_work_are_not_turned_into_a_terminal_and_say_why_in_the_words_of_a_choice_of_an_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-refuse");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| ws.read(cx).session.set_manager(THREAD, true));
    ask(cx, handle, &ws, "terminal");
    assert_eq!(note_of(cx, &ws, THREAD), Some((MANAGER_LINE.to_string(), true)), "a Manager stays what it is");
    assert_eq!(leaves(cx, &ws), [THREAD]);
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.session.set_manager(THREAD, false);
        let terminal = ws.panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() }, Said::Started, Said::Working { doing: Some("Writing".to_string()), secs: 2 }],
                cx,
            )
        });
    });
    cx.update(|cx| ws.update(cx, |ws, _| ws.panes.get_mut(&THREAD).expect("the pane").note = None));
    cx.run_until_parked();
    ask(cx, handle, &ws, "terminal");
    let (text, bad) = note_of(cx, &ws, THREAD).expect("a Thread at work is not cut");
    assert_eq!(text, "Alpha is at work. Stop the agent first, then choose another", "the words of a choice of an agent, with the agent's name");
    assert!(bad);
    assert_eq!(leaves(cx, &ws), [THREAD], "no pane was made, replaced or closed by either");
}

#[gpui_kit::test]
fn a_thread_that_has_said_something_is_left_as_it_is_by_a_choice_of_the_row_that_the_list_no_longer_has(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-said");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    says_something(cx, &ws);
    ask(cx, handle, &ws, "terminal");
    assert_eq!(leaves(cx, &ws), [THREAD], "what the agent said is not thrown away for a shell");
    assert_eq!(note_of(cx, &ws, THREAD), None, "and nothing is said: the row was never offered");
}

#[gpui_kit::test]
fn a_thread_whose_folder_is_gone_says_so_and_stays(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-gone");
    let (_guard, handle, ws) = empty_thread(cx, &home, false);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(home.project().join("a folder that went \u{1f642}")));
    });
    ask(cx, handle, &ws, "terminal");
    assert_eq!(leaves(cx, &ws), [THREAD], "a shell is not started in a folder that is not there");
}

#[gpui_kit::test]
fn the_window_of_another_computer_has_no_list_and_so_no_row_and_a_choice_that_reaches_it_does_nothing_while_the_computer_is_not_reached(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-terminal-computer");
    let (_guard, handle, ws) = empty_thread(cx, &home, true);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(ws.agent_list_for(THREAD, cx).is_none(), "what a Thread on a Computer is made of is not known from here: no list, so no row");
        assert!(!ws.is_switchable_thread(THREAD, cx));
    });
    // A choice that did reach it would be that Computer's own shell (the pane is made by the session of the window, which is the Computer's): with
    // no Computer reached (`far`, which a stand-in window has not) it is not started and nothing is said, as for a choice of an agent there.
    ask(cx, handle, &ws, "terminal");
    assert_eq!(leaves(cx, &ws), [THREAD], "no shell is started where the Computer is not reached");
    assert_eq!(note_of(cx, &ws, THREAD), None);
    cx.update(|cx| assert_eq!(ws.read(cx).machine.as_deref(), Some("elsewhere"), "still the window of that Computer"));
}

#[test]
fn the_row_is_named_for_a_script_and_says_its_second_line_and_key_once() {
    use crate::chat_ui::agent_list::{AgentList, TERMINAL, TERMINAL_NOTE, describe};
    assert_eq!(TERMINAL, "terminal", "no agent of the catalogue has this id");
    assert_eq!(TERMINAL_NOTE, "a plain shell, no agent");
    let list = |terminal| AgentList { terminal, ..AgentList::default() };
    assert!(describe(&list(true)).starts_with("Terminal [a plain shell, no agent]"));
    assert!(!describe(&list(false)).contains("Terminal"));
}
