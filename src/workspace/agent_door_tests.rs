//! Tests of the doors to the settings of the agents other than omp (`omp_door`, `chat_ui::omp_settings`): the line in the head menu of a Thread and of a pane that shows the agent's own
//! screen, the palette's row, what each asks for (the agent's page in Settings, which the window opens: `workspace::agent_page_doors_tests`), and where there is no door (a shell, an agent
//! that has ended, an agent with no settings file that Cursio knows, a computer that is not this one). The files are a throwaway home's (`agent_sheet::test_home`): no test reads the
//! home of whoever runs it, and no agent runs: the panes are stand-ins whose session is closed.

use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, spots, window};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat::Event as Said;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

const THREAD: PaneId = 71;
const CODEX_SCREEN: PaneId = 72;
const PI_SCREEN: PaneId = 73;
const GEMINI_SCREEN: PaneId = 74;
const SHELL: PaneId = 75;
const ENDED: PaneId = 76;
const OMP_SCREEN: PaneId = 77;

/// The words that a head menu says of a pane, in order, and its keys: what a person reads and what a script clicks.
pub(super) fn menu_of(ws: &Workspace, id: PaneId, cx: &gpui_kit::App) -> (String, Vec<String>) {
    let lines = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx));
    (lines.says(), lines.keys().into_iter().flatten().map(str::to_string).collect())
}

/// A pane that shows a Thread of the agent `who`, in the project folder of `home`.
pub(super) fn begins_a_thread(ws: &Entity<Workspace>, id: PaneId, who: &str, home: &TestHome, cx: &mut TestAppContext) {
    let project = home.project();
    let (who, cwd) = (who.to_string(), project.to_string_lossy().into_owned());
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(project.clone());
            terminal.hears(&[Said::Reset, Said::Hello { who, cwd, ready: true, session: Some(format!("agent-door-{id}")) }], cx);
        });
    });
    cx.run_until_parked();
}

/// A window with the panes `ids` in one tab, each a stand-in in the Terminal form: `process` says the program that runs in it (as the
/// pane's own program would be named) and `cwd` is the project of `home`. `machine` is the window of another computer.
pub(super) fn window_of(cx: &mut TestAppContext, home: &TestHome, ids: &[(PaneId, &'static str)], machine: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let project = home.project();
    let ids: Vec<(PaneId, &'static str)> = ids.to_vec();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if machine {
            ws.machine = Some("elsewhere".to_string());
        }
        let panes: Vec<PaneId> = ids.iter().map(|(id, _)| *id).collect();
        tab_of(&mut ws, &panes, "main", window, cx);
        for (id, process) in &ids {
            let (project, process) = (project.clone(), *process);
            ws.panes[id].terminal.update(cx, |terminal, _| {
                terminal.process = Some(process.to_string());
                terminal.cwd = Some(project);
            });
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    (guard, handle, workspace)
}

/// The line of the pane's head menu for the agent's settings is clicked: the menu is opened by hand, as the pane's `...` does.
pub(super) fn press_settings_line(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(id, at, window, cx))).unwrap();
    click(cx, handle, "pane-menu-", "pane-menu-agent-settings");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// What the sheet over a Thread says of itself, or None when it is shut.
pub(super) fn thread_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update_window(handle, |_, _, cx| workspace.read(cx).panes[&id].chat.as_ref().and_then(|chat| chat.read(cx).agent_sheet_report(cx))).unwrap()
}

/// What the sheet over an agent's screen says of itself, or None when it is shut.
pub(super) fn screen_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update_window(handle, |_, _, cx| workspace.read(cx).panes[&id].agent_sheet.as_ref().map(|door| door.report(cx))).unwrap()
}

/// What the window asked of its owner for an agent's settings (`WorkspaceEvent::AgentSettings`), by the key of the agent, in order: the doors of this file end there, and the
/// window that opens the page is the shell's (`workspace::agent_page_doors_tests`).
pub(super) fn settings_asked(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<&'static str>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::AgentSettings(vendor) = event {
                ears.borrow_mut().push(vendor.spec().key);
            }
        })
    });
    (heard, listening)
}

// ---- the line of the head menu ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_head_menu_of_a_thread_and_of_an_agents_own_screen_has_a_line_for_its_settings_and_no_other_pane_has(cx: &mut TestAppContext) {
    let home = TestHome::new("door-head");
    let (_guard, handle, workspace) = window_of(
        cx,
        &home,
        &[(THREAD, "cursio"), (CODEX_SCREEN, "codex"), (PI_SCREEN, "pi"), (GEMINI_SCREEN, "gemini"), (SHELL, "zsh"), (ENDED, "claude"), (OMP_SCREEN, "omp")],
        false,
    );
    begins_a_thread(&workspace, THREAD, "Claude Code", &home, cx);
    cx.update(|cx| {
        let ended = workspace.read(cx).panes[&ENDED].terminal.clone();
        ended.update(cx, |terminal, _| terminal.exited = Some(0));
    });
    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        let (says, keys) = menu_of(ws, THREAD, cx);
        assert!(says.contains("Claude Code settings") && keys.contains(&"agent-settings".to_string()), "a Claude Code Thread has its line: {says} {keys:?}");
        assert!(!keys.contains(&"omp-settings".to_string()), "and it is not omp's: {keys:?}");
        let (says, keys) = menu_of(ws, CODEX_SCREEN, cx);
        assert!(says.contains("Codex settings") && keys.contains(&"agent-settings".to_string()), "Codex's own screen has its line: {says} {keys:?}");
        let (says, _) = menu_of(ws, PI_SCREEN, cx);
        assert!(says.contains("pi settings"), "pi's own screen has its line: {says}");
        // Gemini CLI has a Terminal form since `fix16_agent_dsh_gemini`, so its own screen is one more of them.
        let (says, keys) = menu_of(ws, GEMINI_SCREEN, cx);
        assert!(says.contains("Gemini CLI settings") && keys.contains(&"agent-settings".to_string()), "Gemini CLI's own screen has its line: {says} {keys:?}");
        // omp keeps the line that it had, under the key its scripts click.
        let (says, keys) = menu_of(ws, OMP_SCREEN, cx);
        assert!(says.contains("omp settings") && keys.contains(&"omp-settings".to_string()) && !keys.contains(&"agent-settings".to_string()), "{says} {keys:?}");
        // A shell has none, and an agent that has ended has no program to change the settings of.
        for (id, why) in [(SHELL, "a shell"), (ENDED, "an agent that has ended")] {
            let (says, keys) = menu_of(ws, id, cx);
            assert!(!keys.contains(&"agent-settings".to_string()) && !keys.contains(&"omp-settings".to_string()), "{why} has no line: {says} {keys:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_of_each_agent_that_has_a_sheet_has_the_line_and_grok_that_has_none_does_not(cx: &mut TestAppContext) {
    let home = TestHome::new("door-each");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    // The names that the Threads call themselves by (`Hello { who }`), and what the line says for each.
    let seven = [
        ("Claude Code", Some("Claude Code settings")),
        ("Codex", Some("Codex settings")),
        ("Cursor Agent", Some("Cursor Agent settings")),
        ("OpenCode", Some("OpenCode settings")),
        ("pi", Some("pi settings")),
        ("Gemini CLI", Some("Gemini CLI settings")),
        ("dsh", Some("dsh settings")),
        ("Grok", None),
    ];
    for (who, line) in seven {
        begins_a_thread(&workspace, THREAD, who, &home, cx);
        cx.update_window(handle, |_, _, cx| {
            let (says, keys) = menu_of(workspace.read(cx), THREAD, cx);
            match line {
                Some(line) => assert!(says.contains(line) && keys.contains(&"agent-settings".to_string()), "{who}: {says} {keys:?}"),
                None => assert!(!keys.contains(&"agent-settings".to_string()) && !keys.contains(&"omp-settings".to_string()), "{who} has no sheet: {says} {keys:?}"),
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_line_of_a_thread_asks_for_the_agents_page_each_time_it_is_pressed_and_no_sheet_opens_over_the_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("door-thread");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    begins_a_thread(&workspace, THREAD, "Claude Code", &home, cx);
    let (asked, _listening) = settings_asked(cx, &workspace);
    assert!(asked.borrow().is_empty(), "nothing is asked until a door is pressed");

    press_settings_line(cx, handle, &workspace, THREAD);
    assert_eq!(*asked.borrow(), ["claude"], "the line asks the window for the page of Claude Code, the agent of this Thread");
    assert_eq!(thread_sheet(cx, handle, &workspace, THREAD), None, "and no sheet opens over the Thread: the page is in Settings, over the window");
    let drawn = super::popover_kit::drawn(cx, handle, "agent-");
    assert!(!drawn.contains(&"agent-sheet".to_string()), "no sheet is drawn: {drawn:?}");

    // The page is not a sheet of the Thread's that a second press puts away: the door asked again asks again, and the window (which knows whether Settings are open) answers.
    press_settings_line(cx, handle, &workspace, THREAD);
    assert_eq!(*asked.borrow(), ["claude", "claude"], "the line is a door and not a toggle for these agents");
}

#[gpui_kit::test]
fn the_line_over_an_agents_screen_asks_for_the_agents_page_and_nothing_opens_over_the_screen(cx: &mut TestAppContext) {
    let home = TestHome::new("door-screen");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(CODEX_SCREEN, "codex"), (SHELL, "zsh")], false);
    let (asked, _listening) = settings_asked(cx, &workspace);
    assert_eq!(screen_sheet(cx, handle, &workspace, CODEX_SCREEN), None, "nothing is over the screen until the line is pressed");

    press_settings_line(cx, handle, &workspace, CODEX_SCREEN);
    assert_eq!(*asked.borrow(), ["codex"], "the line asks the window for the page of Codex, whose screen it is");
    assert_eq!(screen_sheet(cx, handle, &workspace, CODEX_SCREEN), None, "no sheet opens over Codex's screen");
    assert_eq!(screen_sheet(cx, handle, &workspace, SHELL), None, "and none over any other pane");
    let said = cx.update_window(handle, |_, _, cx| workspace.read(cx).chat_report(cx)).unwrap();
    assert!(!said.contains("agent sheet"), "a script sees no sheet in `chat`:\n{said}");

    // The pane's own keyboard stays where it was: what is typed is for the screen, as before the line was pressed (the window that opens Settings takes the keyboard itself).
    cx.update_window(handle, |_, window, cx| {
        let pane = &workspace.read(cx).panes[&CODEX_SCREEN];
        assert!(pane.agent_sheet.is_none(), "the pane holds no sheet");
        assert!(pane.view.read(cx).focus.is_focused(window), "the keyboard is on the agent's screen");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_window_of_another_computer_has_no_line_for_an_agent_whose_files_are_on_this_one_and_omps_stays(cx: &mut TestAppContext) {
    let home = TestHome::new("door-far");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio"), (CODEX_SCREEN, "codex"), (OMP_SCREEN, "omp")], true);
    begins_a_thread(&workspace, THREAD, "Claude Code", &home, cx);
    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        for (id, what) in [(THREAD, "a Thread of Claude Code"), (CODEX_SCREEN, "Codex's screen")] {
            let (says, keys) = menu_of(ws, id, cx);
            assert!(!keys.contains(&"agent-settings".to_string()), "{what} on another computer: its files are not on this one, so no sheet that reads them: {says} {keys:?}");
        }
        assert!(menu_of(ws, OMP_SCREEN, cx).1.contains(&"omp-settings".to_string()), "omp's sheet asks omp, wherever it runs, so its line stays");
        assert!(ws.palette_entries(cx).iter().all(|entry| entry.choice != crate::palette::Choice::ThreadSettings), "and the palette has no row for it");
    })
    .unwrap();
}

// ---- the palette's row ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_palette_has_the_settings_row_of_the_thread_in_front_and_choosing_it_asks_for_the_agents_page_and_a_screen_has_no_row(cx: &mut TestAppContext) {
    let home = TestHome::new("door-palette");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio"), (CODEX_SCREEN, "codex")], false);
    begins_a_thread(&workspace, THREAD, "Claude Code", &home, cx);
    let (asked, _listening) = settings_asked(cx, &workspace);
    let row = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, _, cx| {
            workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == crate::palette::Choice::ThreadSettings).map(|entry| (entry.title, entry.detail))
        })
        .unwrap()
    };
    let focus = |cx: &mut TestAppContext, id: PaneId| {
        cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, _| ws.tabs[0].focused = id)).unwrap();
    };

    focus(cx, THREAD);
    assert_eq!(
        row(cx),
        Some(("Thread settings".to_string(), Some("Claude Code's settings, in this Thread".to_string()))),
        "the Thread in front is Claude Code's: the row says whose settings"
    );
    // Over a screen the row is not offered: the palette's row is for a Thread, as the word `/settings` is, and the screen has its menu.
    focus(cx, CODEX_SCREEN);
    assert_eq!(row(cx), None, "a pane that shows an agent's own screen has no such row");

    focus(cx, THREAD);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_settings_in(THREAD, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["claude"], "choosing the row asks the window for the page of the agent of the Thread in front");
    assert!(thread_sheet(cx, handle, &workspace, THREAD).is_none(), "and no sheet opens over the Thread");
}

// ---- no gear -------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_footer_of_a_thread_has_no_gear_for_the_seven(cx: &mut TestAppContext) {
    let home = TestHome::new("door-no-gear");
    home.write(".claude/settings.json", "{\"model\": \"opus\"}");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(600.0)));
        window.render_frame(cx);
    })
    .unwrap();
    for who in ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "pi", "Gemini CLI", "dsh"] {
        begins_a_thread(&workspace, THREAD, who, &home, cx);
        let drawn = spots(cx, handle, "chat-");
        assert!(!drawn.contains_key("chat-omp-settings") && !drawn.contains_key("chat-more-omp-settings"), "{who} has no gear in the footer, and no row of one: {drawn:?}");
    }
}
