//! A window that holds an agent taken out of another window is a window of the app: what the settings say, and the side the system is on, reach it as they reach the first window. The shell
//! tells the windows it holds, and these are no part of its list (`Workspace::follow_in_agent_windows`), so a look that was changed while an agent was out stood as it was in the window of
//! the agent until the agent came back. The size of the letters (a zoom) is the same: it goes to the other windows of the shell's list, and to the windows of agents by the window they
//! came from.

use super::agent_window_move_tests::{five_tabs, move_it, seat_of, three_tabs};
use super::agent_window_tests::pane_info;
use super::*;
use crate::config::ThemeChoice;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;

fn worn(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> &'static str {
    workspace.read_with(cx, |ws, _| ws.theme.scheme)
}

#[gpui_kit::test]
fn a_theme_chosen_while_an_agent_is_out_in_a_window_of_its_own_is_worn_there_too(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let old = first.read_with(cx, |ws, _| ws.config.clone());
    let new = Config { theme: ThemeChoice::from_word("nord"), tabs_fill: !old.tabs_fill, ..old.clone() };
    // What the shell does when the settings changed: the window that it holds takes them up, and then the windows that hold an agent of it.
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.apply_config(&new, cx);
                ws.choose_theme(new.theme, window, cx);
                ws.follow_in_agent_windows(&old, &new, cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    assert_eq!(worn(cx, &first), "nord");
    assert_eq!(worn(cx, &agent), "nord", "the window of the agent wears the look that was chosen");
    assert_eq!(agent.read_with(cx, |ws, _| ws.config.tabs_fill), new.tabs_fill, "and keeps the options that were changed");
}

#[gpui_kit::test]
fn the_system_turning_dark_while_an_agent_is_out_reaches_the_window_of_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    let config = Config { theme_light: ThemeChoice::from_word("solarized-light"), theme_dark: ThemeChoice::from_word("nord"), ..Config::default() };
    // Both windows are in `auto` with the person's two looks, as the shell leaves a window after the file said so.
    for (window_handle, workspace) in [(handle, &first), (agent_handle, &agent)] {
        workspace.update(cx, |ws, cx| ws.apply_config(&config, cx));
        window_handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(config.theme, window, cx))).expect("the window is open");
    }
    assert_eq!(worn(cx, &agent), "solarized-light", "the system of a test is light");
    let changed = handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.follow_system(Appearance::Dark, window, cx);
                ws.follow_system_in_agent_windows(Appearance::Dark, cx)
            })
        })
        .expect("the first window is open");
    assert!(changed, "the window of the agent put on the look of the dark side");
    assert_eq!(worn(cx, &first), "nord");
    assert_eq!(worn(cx, &agent), "nord");
}

fn letters(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    workspace.read_with(cx, |ws, _| ws.font_size)
}

#[gpui_kit::test]
fn a_zoom_of_the_first_window_reaches_the_windows_of_the_agents_that_are_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the first agent is out");
    assert!(move_it(cx, handle, &first, 4), "and so is the second");
    let ((_, two), (_, four)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    let wanted = letters(cx, &first) + 3.0;
    cx.update(|cx| first.update(cx, |ws, cx| ws.apply_font_size(wanted, cx)));
    cx.run_until_parked();
    assert_eq!(letters(cx, &two), wanted, "the window of the first agent wears the size that the first window was zoomed to");
    assert_eq!(letters(cx, &four), wanted, "and so does the window of the second");
}

#[gpui_kit::test]
fn a_zoom_in_the_window_of_an_agent_reaches_the_first_window_and_the_window_of_another_agent(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the first agent is out");
    assert!(move_it(cx, handle, &first, 4), "and so is the second");
    let ((_, two), (_, four)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    let wanted = letters(cx, &two) - 2.0;
    cx.update(|cx| two.update(cx, |ws, cx| ws.apply_font_size(wanted, cx)));
    cx.run_until_parked();
    assert_eq!(letters(cx, &first), wanted, "the first window takes the size that the window of an agent was zoomed to");
    assert_eq!(letters(cx, &four), wanted, "and so does the window of the other agent, which the shell does not tell");
}

// What the shell tells each window of its list by walking the list reaches the windows that hold an agent too (`Workspace::*_agent_windows`, called where the shell walks its list): the folder of
// looks read again, what the system says of transparency, the dots of the queue, the lock of the keyboard, a link to pick up, the memory, the side that was picked and a look that they pick. Each
// of these stood as it was in the window of an agent until the agent came back. A look that the settings only point at is the exception, by the person's order: it is shown in the windows of the shell's
// list and the other windows stay as they are until it is picked. What the shell tells of the window being away is no such push (see the last test).

#[gpui_kit::test]
fn a_look_that_was_written_while_an_agent_is_out_is_in_the_list_of_its_window_when_the_folder_is_read_again(cx: &mut TestAppContext) {
    let own = crate::theme::custom::OwnList::begin();
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let known = |cx: &mut TestAppContext| agent.read_with(cx, |ws, _| ws.look.known.len());
    let before = known(cx);
    let dir = crate::testkit::import::tests_folder("agent-window-relook");
    std::fs::write(dir.join("test-agent-window-midnight.toml"), "name = \"Agent Window Midnight\"\nextends = \"nord\"\nbackground = \"#0b1020\"\n").unwrap();
    own.reload(&dir);
    assert_eq!(known(cx), before, "the window of the agent was made before the look was written: it does not know it yet");
    // What the shell does when it hears that the folder changed: the window that it holds reads the list again, and then the windows that hold an agent of it.
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.relook(window, cx);
                ws.relook_agent_windows(cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    assert_eq!(known(cx), before + 1, "the window of the agent has the look in its list now");
}

/// What the system says of transparency is the program's own switch, and a test puts it back to saying nothing.
struct SaysNothing;

impl Drop for SaysNothing {
    fn drop(&mut self) {
        crate::access::tell(crate::access::Display::default());
    }
}

#[gpui_kit::test]
fn what_the_system_says_of_transparency_reaches_the_window_of_an_agent_that_is_out(cx: &mut TestAppContext) {
    let _nothing = SaysNothing;
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    // Both windows wear the Glass look, where the system can show the desktop through them.
    for (window_handle, workspace) in [(handle, &first), (agent_handle, &agent)] {
        window_handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(crate::config::InterfaceStyle::Glass, window, cx))).expect("the window is open");
    }
    let glass = |cx: &mut TestAppContext| agent.read_with(cx, |ws, _| ws.theme.glass);
    let can = crate::theme::glass_supported();
    assert_eq!(glass(cx), can, "as it was made, with nothing asked of the system");
    // The system now asks for less transparency, and the shell dresses the windows that it holds again, and then the windows that hold an agent of it.
    assert!(crate::access::tell(crate::access::Display { increase_contrast: false, reduce_transparency: true }), "that is a change");
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.dress_again(window, cx);
                ws.dress_agent_windows_again(cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    assert!(!glass(cx), "the window of the agent is the solid look as soon as it is told");
    assert!(!first.read_with(cx, |ws, _| ws.theme.glass), "as the first window is");
}

#[gpui_kit::test]
fn the_dots_of_the_queue_reach_the_window_of_an_agent_that_is_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let machine = first.read_with(cx, |ws, _| ws.machine.clone());
    let standings = std::collections::HashMap::from([((machine, 2), crate::waiting::Standing::Answered)]);
    assert!(agent.read_with(cx, |ws, _| ws.queue_view.is_empty()), "no pane of the window has a word of the queue yet");
    cx.update(|cx| first.update(cx, |ws, cx| ws.set_queue_view_in_agent_windows(&standings, cx)));
    cx.run_until_parked();
    assert!(agent.read_with(cx, |ws, _| matches!(ws.queue_view.get(&2), Some(crate::waiting::Standing::Answered))), "the window of the agent has the queue's word for its pane");
}

#[gpui_kit::test]
fn the_lock_of_the_secure_keyboard_is_told_to_the_window_of_an_agent_that_is_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    assert!(!agent.read_with(cx, |ws, _| ws.secure_on), "the keyboard is not protected");
    cx.update(|cx| first.update(cx, |ws, cx| ws.set_secure_input_in_agent_windows(true, cx)));
    assert!(agent.read_with(cx, |ws, _| ws.secure_on), "the window of the agent draws the lock while the keyboard is protected");
    cx.update(|cx| first.update(cx, |ws, cx| ws.set_secure_input_in_agent_windows(false, cx)));
    assert!(!agent.read_with(cx, |ws, _| ws.secure_on), "and not when it is not");
}

#[gpui_kit::test]
fn a_link_that_was_lost_while_the_window_was_away_is_picked_up_for_the_windows_of_the_agents_that_are_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let picked_up = |cx: &mut TestAppContext| cx.update(|cx| first.update(cx, |ws, cx| ws.pick_up_lost_link_in_agent_windows(cx)));
    assert_eq!(picked_up(cx), 0, "no link is lost: nothing is picked up");
    agent.update(cx, |ws, _| ws.session.set_no_answer_for_test(true));
    assert_eq!(picked_up(cx), 1, "the computer of the agent's window does not answer: its window picks the link up as it comes to the front");
    agent.update(cx, |ws, _| ws.session.set_no_answer_for_test(false));
}

#[gpui_kit::test]
fn a_system_short_of_memory_is_answered_by_the_window_of_an_agent_that_is_out(cx: &mut TestAppContext) {
    use crate::memory::pressure::Pressure;
    const HIDDEN: PaneId = 7771;
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    // The window of the agent has a second tab that is out of view, with as much history as a pane of the window keeps: it is what a system that is short of memory has let go of.
    agent_handle
        .update(cx, |_, window, cx| {
            agent.update(cx, |ws, cx| {
                let info = PaneInfo { scrollback: 10_000, ..pane_info(HIDDEN) };
                let attached = ws.attach_pane(&info, window, cx);
                ws.session.unregister(attached);
                super::panes::set_pane_procs_for_test(HIDDEN, info.pid, Vec::new());
                let tab = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab { id: tab, root: Node::Leaf(HIDDEN), focused: HIDDEN, name: None, kept_with: None, pinned: false, zoomed: None });
                ws.active = 0;
                ws.tune_history(cx);
            })
        })
        .expect("the window of the agent is open");
    let light = |cx: &mut TestAppContext| cx.update(|cx| agent.read(cx).panes[&HIDDEN].terminal.read(cx).is_light());
    assert!(!light(cx), "a moment out of view is not enough with room");
    let told = cx.update(|cx| first.update(cx, |ws, cx| ws.let_go_of_memory_in_agent_windows(Pressure::Warn, cx)));
    assert_eq!(told, 1, "the window of the agent was told");
    assert!(light(cx), "the history of the tab that is out of view in the window of the agent is let go of");
}

fn side(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Appearance {
    workspace.read_with(cx, |ws, _| ws.theme.appearance)
}

#[gpui_kit::test]
fn the_side_that_was_picked_in_a_window_reaches_the_window_of_an_agent_that_is_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let other = side(cx, &first).toggled();
    assert_ne!(side(cx, &agent), other, "the window of the agent is on the side that is left");
    // What the shell does when a window says that the person picked the other side: the windows of its list follow (`sync_appearance`), and the windows that hold an agent of each of them.
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.apply_theme(other, window, cx);
                ws.sync_appearance_in_agent_windows(other, cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    assert_eq!(side(cx, &first), other);
    assert_eq!(side(cx, &agent), other, "the window of the agent is on the side that was picked");
}

// MENDED to the new fact: the windows of agents were shown a look that the settings only pointed at, and are not any more. Other windows stay as they are until the look is picked.
#[gpui_kit::test]
fn a_look_that_the_settings_only_point_at_stays_off_the_window_of_an_agent_that_is_out_until_it_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let wore = worn(cx, &agent);
    assert_ne!(wore, "nord", "the look that is tried is another one");
    // What the shell does when the settings point at a look (`Shell::try_looks`): each window of its list wears it, and the windows that hold an agent are not told.
    let point = |cx: &mut TestAppContext, choice: Option<ThemeChoice>| {
        handle
            .update(cx, |_, window, cx| {
                first.update(cx, |ws, cx| match choice {
                    Some(choice) => ws.try_choice(choice, window, cx),
                    None => ws.untry_choice(window, cx),
                })
            })
            .expect("the first window is open");
        cx.run_until_parked();
    };
    point(cx, Some(ThemeChoice::from_word("nord")));
    assert_eq!(worn(cx, &first), "nord", "the window that the settings belong to shows the look");
    assert_eq!(worn(cx, &agent), wore, "the window of the agent is not shown a look that is only pointed at");
    point(cx, None);
    assert_eq!(worn(cx, &agent), wore, "and nothing is put back in it, for nothing was put on");
    // A pick is what reaches it.
    cx.update(|cx| first.update(cx, |ws, cx| ws.choose_theme_in_agent_windows(ThemeChoice::from_word("nord"), cx)));
    assert_eq!(worn(cx, &agent), "nord", "the look that was picked is worn in the window of the agent");
}

#[gpui_kit::test]
fn a_look_that_the_settings_pick_and_the_file_already_says_reaches_the_window_of_an_agent_that_is_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    // Both windows were given a look by hand and no longer follow the system, while the file still says `auto`.
    for (window_handle, workspace) in [(handle, &first), (agent_handle, &agent)] {
        window_handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(ThemeChoice::from_word("nord"), window, cx))).expect("the window is open");
    }
    assert!(!agent.read_with(cx, |ws, _| ws.follows_the_system()), "the window of the agent was given a look by hand");
    // `auto` is picked in the settings. The file changes by nothing, so what `follow_in_agent_windows` hands on has no look to put on; the shell has the windows of its list take the pick
    // (`choose_theme`), and then the windows that hold an agent of each of them.
    handle
        .update(cx, |_, window, cx| {
            first.update(cx, |ws, cx| {
                ws.choose_theme(ThemeChoice::Auto, window, cx);
                ws.choose_theme_in_agent_windows(ThemeChoice::Auto, cx);
            })
        })
        .expect("the first window is open");
    cx.run_until_parked();
    assert!(first.read_with(cx, |ws, _| ws.follows_the_system()), "the first window follows the system again");
    assert!(agent.read_with(cx, |ws, _| ws.follows_the_system()), "and so does the window of the agent");
    assert_eq!(worn(cx, &agent), worn(cx, &first), "it wears the look that the first window does");
}

#[gpui_kit::test]
fn the_window_of_an_agent_that_is_out_has_the_word_of_being_away_that_its_first_window_said(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let (_agent_handle, agent) = seat_of(cx, &first, 2);
    let said_away = || Session::take_said_for_test().iter().filter(|request| matches!(request, crate::wire::Request::Away { .. })).count();
    let _ = said_away();
    // What the shell says for each window of its list (`Shell::tell_presence`) is not told to the windows that hold an agent: each holds a clone of the connection of its window, which keeps the
    // one word that it last said, so a word that went by the first window is the word of the window of the agent, and the same word again is not sent.
    first.read_with(cx, |ws, _| ws.tell_away(true));
    assert_eq!(said_away(), 1, "the word goes once");
    agent.read_with(cx, |ws, _| ws.tell_away(true));
    assert_eq!(said_away(), 0, "the window of the agent has the word already, and says nothing of its own");
}
