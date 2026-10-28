//! Restart shell in the window (`build81`, f6, `restart.rs`): the line in the pane's menu and the palette's command, what is asked first, why the line
//! is greyed, and that the new pane takes the place of the old one (in the split, among the floats, zoomed, parked, with its helpers). GPUI's test
//! window. The server's half (a real shell, the order of the news) is `server_restart_tests.rs`; the whole path in a real window is `restart_shell_gui.sh`.

use super::door_tests::pane_info;
use super::float::{Corner, Hand};
use super::float_window_tests::{open, run, settle, with_a_float};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, spots};
use super::restart::{NOT_A_SHELL, OLDER_SERVER};
use super::*;
use crate::mark::Mark;
use crate::palette::{Choice, Command};
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::TestAppContext;
use std::time::Duration;

/// What the server tells a window of a shell that it started in the place of the pane `from`.
fn restarted(id: PaneId, from: PaneId) -> PaneInfo {
    PaneInfo { restarted_from: Some(from), name: Some("build".to_string()), ..pane_info(id) }
}

/// The new pane is a made-up number that nothing runs under: the server of the test never heard of it, and the window is not to look in the real
/// process table for its program (`tab_of` does the same for the panes it makes).
fn quiet(ws: &mut Workspace, id: PaneId) {
    ws.session.unregister(id);
    super::panes::set_pane_procs_for_test(id, pane_info(id).pid, Vec::new());
}

fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0))
}

fn working() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// Puts `program` in front of the shell of the pane `id`, as the window learns it from the server.
fn with_program(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, id: PaneId, program: &str) {
    let program = program.to_string();
    run(cx, handle, view, move |ws, _, cx| ws.panes[&id].terminal.update(cx, |terminal, _| terminal.process = Some(program)));
}

/// What the pane `id` says in the corner of its screen.
fn note_of(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&id].note.as_ref().map(|note| note.text.clone()))
}

/// Makes the pane `id` a Thread (it has said who it is).
fn make_thread(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("sess".into()) },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_new_pane_takes_the_place_of_the_old_one_in_the_split_with_the_keyboard_the_colour_and_the_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let mark = Mark::default().with_tint(Some(2)).with_glyph(Some(1));
    run(cx, handle, &view, |ws, window, cx| {
        ws.focus_pane(2, window, cx);
        ws.panes.get_mut(&2).expect("pane 2").mark = mark;
    });
    // The news of a pane that came from outside, as the window hears it: the hook of `adopt` is what gives it the old one's place.
    run(cx, handle, &view, |ws, window, cx| {
        ws.adopt(&restarted(9, 2), window, cx);
        quiet(ws, 9);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 2, "no tab was made for it: it is not a pane from outside");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 9, 3], "the new pane stands where the old one stood");
        assert_eq!(ws.tabs[0].focused, 9, "and has the keyboard that the old one had");
        assert!(!ws.panes.contains_key(&2) && ws.panes.contains_key(&9), "the old pane is gone from the window");
        assert_eq!(ws.panes[&9].mark, mark, "it wears the colour and the picture that the person gave the pane");
        assert_eq!(ws.panes[&9].own_name.as_deref(), Some("build"), "and the name");
        assert!(ws.panes[&1].note.is_none() && ws.panes[&3].note.is_none(), "the other panes were not touched");
    });
}

#[gpui_kit::test]
fn a_restarted_float_is_still_a_float_in_its_corner_over_the_same_pane_and_is_drawn_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, _, _| {
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("pane 2 floats").corner = Corner::TopLeft;
    });
    assert!(spots(cx, handle, "float-").contains_key("float-2"), "the float is drawn before");
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.take_restart(&restarted(9, 2), 2, window, cx), "the window held the pane");
        quiet(ws, 9);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        assert_eq!(tab.root.leaves(), vec![1, 3], "the split is as it was: the new pane is no tiled one");
        let float = ws.float.get(tab.id, 9).expect("the new pane floats");
        assert_eq!((float.corner, float.owner), (Corner::TopLeft, 3), "in the corner of the old one, over the pane it floated over");
        assert!(ws.float.get(tab.id, 2).is_none(), "the old pane floats no more");
        assert_eq!(tab.focused, 9, "the keyboard is in the new pane, which was the one that had it");
        assert_eq!(ws.float_hand(9), Hand::Return);
    });
    let now = spots(cx, handle, "float-");
    assert!(now.contains_key("float-9") && !now.contains_key("float-2"), "the frame is drawn for the new pane only: {now:?}");
}

#[gpui_kit::test]
fn a_zoomed_pane_is_still_the_zoomed_one_after_its_shell_is_restarted(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, window, cx| ws.toggle_zoom(2, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].zoomed, Some(2)));
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.take_restart(&restarted(9, 2), 2, window, cx));
        quiet(ws, 9);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs[0].zoomed, Some(9), "the new pane fills the tab as the old one did");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 9, 3]);
    });
}

#[gpui_kit::test]
fn a_parked_pane_stays_parked_when_its_shell_is_restarted(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(3, window, cx)));
    cx.update(|cx| assert!(view.read(cx).is_parked(3), "the pane is on the pile"));
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.take_restart(&restarted(9, 3), 3, window, cx), "a parked pane is the window's too");
        quiet(ws, 9);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.is_parked(9) && !ws.is_parked(3), "the pile has the new pane in the place of the old one");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2], "and no tab holds it");
        assert!(ws.panes.contains_key(&9) && !ws.panes.contains_key(&3));
    });
}

#[gpui_kit::test]
fn the_helpers_of_the_old_pane_stand_under_the_new_one_and_the_new_one_under_the_manager_of_the_old_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 5]]);
    // Pane 2 is a helper of pane 1, and pane 5 a helper of pane 2.
    run(cx, handle, &view, |ws, _, _| {
        for (child, parent) in [(2, 1), (5, 2)] {
            ws.session.note_parent_pane(child, parent);
            rail::set_parent(&(ws.machine.clone(), child), Some((ws.machine.clone(), parent)));
        }
    });
    run(cx, handle, &view, |ws, window, cx| {
        let info = PaneInfo { parent: Some(1), ..restarted(9, 2) };
        assert!(ws.take_restart(&info, 2, window, cx));
        quiet(ws, 9);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let key = |id: PaneId| (ws.machine.clone(), id);
        assert_eq!(rail::parent_of(&key(9)), Some(key(1)), "the new pane stands under the Manager of the old one");
        assert_eq!(ws.session.parent_pane(9), Some(1));
        assert_eq!(rail::parent_of(&key(5)), Some(key(9)), "the helper that the old pane had stands under the new one");
        assert_eq!(rail::parent_of(&key(2)), None, "the old pane has no link left");
        assert!(ws.panes.contains_key(&5), "the helper goes on running: it was not ended with the shell");
    });
}

#[gpui_kit::test]
fn a_restart_of_a_pane_this_window_does_not_hold_is_not_taken_and_the_new_pane_is_adopted_as_any_that_came_from_outside(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[4]]);
    let took = run(cx, handle, &view, |ws, window, cx| ws.take_restart(&restarted(9, 77), 77, window, cx));
    assert!(!took, "nothing in this window stands for pane 77");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.panes.contains_key(&9), "a refusal makes nothing");
        assert_eq!(ws.tabs.len(), 2);
    });
    run(cx, handle, &view, |ws, window, cx| {
        ws.adopt(&restarted(9, 77), window, cx);
        quiet(ws, 9);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 3, "it gets a tab of its own behind the front one, as a pane from outside does");
        assert_eq!(ws.tabs[2].root.leaves(), vec![9]);
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2], "the tabs that were there are as they were");
    });
}

#[gpui_kit::test]
fn a_shell_at_its_prompt_is_restarted_at_once_and_a_program_in_front_asks_for_the_press_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    // Nothing is in front of the shell at its prompt, so nothing is lost: the server is asked at once.
    assert!(run(cx, handle, &view, |ws, _, cx| ws.restart_shell(1, false, cx)), "the server was asked");
    assert_eq!(note_of(cx, &view, 1), None, "and nothing was said");

    // A program is in front of the shell of pane 2: the question is put in the pane, with the program's name.
    with_program(cx, handle, &view, 2, "cargo");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "the first press asks");
    assert_eq!(note_of(cx, &view, 2).as_deref(), Some("cargo is running in this pane. Restart the shell again to confirm"));
    // A second press at once is the same gesture (a double click, a key held), not the answer.
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "a press before the question was read is not its answer");
    // Nor is a press of a key that is held, however long it was held.
    run(cx, handle, &view, |ws, _, _| ws.closing_pinned.age_for_test(Duration::from_millis(700)));
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, true, cx)), "a held key never answers");
    // A press after a quiet moment is the answer.
    run(cx, handle, &view, |ws, _, _| ws.closing_pinned.age_for_test(Duration::from_millis(400)));
    assert!(run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "the press that follows the question after a pause restarts the shell");
    // The answer is used up: the next press asks again.
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "one answer for one restart");
    // A question that waited too long is forgotten, and the press asks again.
    run(cx, handle, &view, |ws, _, _| ws.closing_pinned.age_for_test(Duration::from_secs(7)));
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "after six seconds the same press asks again");
}

#[gpui_kit::test]
fn a_program_that_ended_has_nothing_running_in_front_of_its_shell_and_the_question_is_not_asked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    with_program(cx, handle, &view, 2, "cargo");
    run(cx, handle, &view, |ws, _, cx| ws.panes[&2].terminal.update(cx, |terminal, _| terminal.exited = Some(0)));
    assert!(run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "the shell has ended: there is nothing to lose, and it is asked at once");
    assert_eq!(note_of(cx, &view, 2), None);
}

#[gpui_kit::test]
fn the_line_is_greyed_with_a_reason_for_an_agent_and_for_an_older_server_and_nothing_is_asked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    let why = |cx: &mut TestAppContext, id: PaneId| cx.update(|cx| view.read(cx).restart_not_now(id, cx));
    let line = |cx: &mut TestAppContext, id: PaneId| {
        cx.update(|cx| {
            let ws = view.read(cx);
            pane_menu_lines(PaneMenuKind::Screen, ws.pane_facts(id, PaneMenuKind::Screen, cx))
                .groups
                .into_iter()
                .flatten()
                .find(|line| line.key == "restart")
                .map(|line| (line.enabled, line.why_title, line.why_not))
        })
    };
    assert_eq!(why(cx, 1), None, "a shell at its prompt");
    assert_eq!(line(cx, 1), Some((true, "", None)), "its line is there and not greyed");

    // An agent's program in the pane, and an agent that says how it is: not shells.
    with_program(cx, handle, &view, 2, "claude");
    run(cx, handle, &view, |ws, _, cx| ws.panes[&3].terminal.update(cx, |terminal, _| terminal.status = Some(working())));
    for id in [2, 3] {
        assert_eq!(why(cx, id), Some(NOT_A_SHELL), "pane {id}");
        assert_eq!(line(cx, id), Some((false, NOT_A_SHELL.title, Some(NOT_A_SHELL.says))), "pane {id}: greyed, with the reason in a tip");
    }
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(2, false, cx)), "nothing is asked");
    assert_eq!(note_of(cx, &view, 2).as_deref(), Some(NOT_A_SHELL.says), "and the pane says why");

    // A server that did not say `restart` in its welcome is not sent the request: the line is greyed and says what to do.
    run(cx, handle, &view, |ws, _, _| ws.session.set_reads_for_test(&["float"]));
    assert_eq!(why(cx, 1), Some(OLDER_SERVER));
    assert_eq!(line(cx, 1), Some((false, OLDER_SERVER.title, Some(OLDER_SERVER.says))));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(1, window, cx));
    assert!(!run(cx, handle, &view, |ws, _, cx| ws.restart_shell(1, false, cx)));
    assert!(note_of(cx, &view, 1).is_some_and(|text| text.contains("Quit and End All Panes")), "{:?}", note_of(cx, &view, 1));
}

#[gpui_kit::test]
fn the_palette_lists_restart_shell_for_a_terminal_pane_only_and_the_command_acts_on_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[4]]);
    let offered = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::RestartShell)))
    };
    assert!(offered(cx), "a Terminal pane has a shell to restart");
    assert_eq!((Command::RestartShell.title(), Command::RestartShell.shortcut()), ("Restart shell", None), "the words of the picture, and no key");
    // The command reaches the pane that has the keyboard: with a program in front of it, that pane asks.
    with_program(cx, handle, &view, 2, "cargo");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::RestartShell, window, cx));
    assert_eq!(note_of(cx, &view, 2).as_deref(), Some("cargo is running in this pane. Restart the shell again to confirm"));
    assert_eq!(note_of(cx, &view, 1), None, "the other pane said nothing");
    // A Thread has no shell: the command is not listed while it has the keyboard.
    make_thread(cx, &view, 1);
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(1, window, cx));
    assert!(!offered(cx), "a Thread has no shell to restart");
}

#[gpui_kit::test]
fn the_line_of_the_menu_asks_for_the_pane_the_menu_is_of_and_puts_the_menu_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    with_program(cx, handle, &view, 3, "cargo");
    // The menu of pane 3, which has a program in front of its shell, while the keyboard is in pane 1.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_pane_menu(3, at(), window, cx))).expect("the window is open");
    click(cx, handle, "pane-menu-", "pane-menu-restart");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.pane_menu.is_none(), "the menu is put away");
        assert_eq!(ws.tabs[0].focused, 3, "the keyboard is in the pane the menu was of");
    });
    assert_eq!(note_of(cx, &view, 3).as_deref(), Some("cargo is running in this pane. Restart the shell again to confirm"), "the line asked in pane 3");
    assert_eq!(note_of(cx, &view, 1), None);
}
