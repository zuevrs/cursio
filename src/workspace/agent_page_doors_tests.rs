//! The window's answer to a door of a Thread or of an agent's own screen (`Shell::open_agent_settings`): Settings open on Agents with the page of THAT agent picked, in their window beside
//! the Thread, so that the person never leaves it; the Thread in front is told to the page (it says `This Thread uses X` beside the file's value); Settings that were open stay open and are
//! taken to the agent, and the sheet of Customize, which is over the first window, is left where it is (his A1148c). The doors themselves (`/settings`, the row of the list under the field, the line of the head's menu,
//! the palette's row) end in the event that this answers: `chat_ui::window_tests::agent_settings_doors` and `workspace::agent_door_tests`. The shell is GPUI's test platform over a session
//! that is closed (as in `settings_toggle_tests`), the panes are stand-ins whose session is closed, and the files are a throwaway home's: no agent runs.

use super::agent_door_tests::begins_a_thread;
use super::door_tests::tab_of;
use super::settings_toggle_tests::{Opened, opened_with, press, settings_handle, settings_open, settle};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::config::Config;
use crate::palette::Command;
use crate::vendors::VendorId;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 71;
const SCREEN: PaneId = 72;

/// The shell over a tab that has a Thread of Codex (in front) beside the screen of Claude Code.
fn shell_with_thread(cx: &mut TestAppContext, home: &TestHome) -> (Opened, Entity<Workspace>) {
    let o = opened_with(cx, Config::default());
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    let project = home.project();
    o.handle
        .update(cx, |_, window, cx| {
            local.update(cx, |ws, cx| {
                tab_of(ws, &[THREAD, SCREEN], "doors", window, cx);
                ws.active = ws.tabs.len() - 1;
                let (thread, screen) = (ws.panes[&THREAD].terminal.clone(), ws.panes[&SCREEN].terminal.clone());
                thread.update(cx, |terminal, _| terminal.process = Some("cursio".to_string()));
                screen.update(cx, |terminal, _| {
                    terminal.process = Some("claude".to_string());
                    terminal.cwd = Some(project);
                });
            })
        })
        .expect("the window is open");
    begins_a_thread(&local, THREAD, "Codex", home, cx);
    settle(cx, &o);
    (o, local)
}

/// A call of the workspace in front, as a door of its own makes it.
fn door(cx: &mut TestAppContext, o: &Opened, local: &Entity<Workspace>, call: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    o.handle.update(cx, |_, window, cx| local.update(cx, |ws, cx| call(ws, window, cx))).expect("the window is open");
    settle(cx, o);
}

/// The pane in front of its tab is this one.
fn focus(cx: &mut TestAppContext, local: &Entity<Workspace>, id: PaneId) {
    cx.update(|cx| {
        local.update(cx, |ws, _| {
            let at = ws.active;
            ws.tabs[at].focused = id;
        })
    });
}

/// What the settings or the sheet say of themselves.
fn says(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default())
}

fn is_the_sheet(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, cx| shell.customize_view().is_some_and(|view| view.read(cx).is_sheet()))
}

/// The agent whose page is picked, and the agent of the Thread that Settings were opened from.
fn picked(cx: &mut TestAppContext, o: &Opened) -> (Option<VendorId>, Option<VendorId>) {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).agent_page_picked()).unwrap_or_default())
}

#[gpui_kit::test]
fn a_door_of_the_thread_in_front_opens_settings_on_its_agents_page_over_the_window_and_tells_the_page_which_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("page-door-thread");
    let (o, local) = shell_with_thread(cx, &home);
    assert!(!settings_open(cx, &o), "nothing is open until a door is pressed");

    // The palette's row of the Thread in front: the call that a typed `/settings` and the row of the list under the field end in as well.
    door(cx, &o, &local, |ws, window, cx| ws.toggle_settings_in(THREAD, window, cx));
    assert!(settings_open(cx, &o), "the door opened Settings, over the window");
    let seen = says(cx, &o);
    assert!(seen.contains("page: agents") && !is_the_sheet(cx, &o), "the Agents page, and not the sheet of Customize: {seen}");
    assert_eq!(picked(cx, &o), (Some(VendorId::Codex), Some(VendorId::Codex)), "the page of Codex, and the Thread that the door was pressed in is Codex's");
    let window = settings_handle(cx).expect("the settings are a window of their own");
    let keyboard = window.update(cx, |_, window, cx| o.shell.read(cx).settings_view().is_some_and(|view| view.read(cx).has_keyboard(window, cx))).expect("the window is open");
    assert!(keyboard, "the keyboard is in the settings");
    // The person did not leave the Thread: it is still the pane in front.
    local.read_with(cx, |ws, _| assert_eq!(ws.tabs[ws.active].focused, THREAD));

    // The door asked again asks again: Settings stay open, on the same page, and are not put away as a sheet is by the line that opened it.
    door(cx, &o, &local, |ws, window, cx| ws.toggle_settings_in(THREAD, window, cx));
    assert!(settings_open(cx, &o) && says(cx, &o).contains("page: agents"), "the same door once more keeps the page open");
    assert_eq!(picked(cx, &o), (Some(VendorId::Codex), Some(VendorId::Codex)));
}

#[gpui_kit::test]
fn the_line_of_the_head_over_an_agents_own_screen_takes_open_settings_to_that_agent_and_the_page_forgets_the_thread(cx: &mut TestAppContext) {
    let home = TestHome::new("page-door-screen");
    let (o, local) = shell_with_thread(cx, &home);
    door(cx, &o, &local, |ws, window, cx| ws.toggle_settings_in(THREAD, window, cx));
    assert_eq!(picked(cx, &o), (Some(VendorId::Codex), Some(VendorId::Codex)));

    // Claude Code's own screen is in front now: the line of its head's menu asks for the page of Claude Code, and there is no Thread there whose chips could stand against a value.
    focus(cx, &local, SCREEN);
    door(cx, &o, &local, |ws, window, cx| ws.open_omp_settings_from_head(SCREEN, window, cx));
    assert!(settings_open(cx, &o) && says(cx, &o).contains("page: agents"), "Settings that were open stay open: {}", says(cx, &o));
    assert_eq!(picked(cx, &o), (Some(VendorId::Claude), None), "the page of Claude Code, and the Thread of Codex is forgotten");

    // The key of the settings puts them away (their window has the keyboard), and with them closed the same line opens them.
    press(cx, &o, "cmd-,");
    assert!(!settings_open(cx, &o), "the window had the keyboard, so the key closed it");
    door(cx, &o, &local, |ws, window, cx| ws.open_omp_settings_from_head(SCREEN, window, cx));
    assert!(settings_open(cx, &o) && !is_the_sheet(cx, &o), "the line opened Settings");
    assert_eq!(picked(cx, &o), (Some(VendorId::Claude), None));
}

// Changed with A1148c (the settings are a window of their own): the sheet is over the first window and the settings are a window beside it, so a door of the page does not put the sheet
// away to open them ("gives way ... never stand together" is gone): the two are open, each in its own window.
#[gpui_kit::test]
fn the_sheet_of_customize_stays_where_it_is_when_the_page_of_an_agent_opens_in_the_settings_window(cx: &mut TestAppContext) {
    let _stand = crate::settings_ui::CustomizeStand::new("page-door-customize");
    let home = TestHome::new("page-door-customize");
    let (o, local) = shell_with_thread(cx, &home);
    door(cx, &o, &local, |ws, window, cx| ws.run_command(Command::CustomizeSkills, window, cx));
    assert!(is_the_sheet(cx, &o), "the sheet of Customize is open");

    door(cx, &o, &local, |ws, window, cx| ws.toggle_settings_in(THREAD, window, cx));
    assert!(settings_open(cx, &o) && is_the_sheet(cx, &o), "the page of the agent is open in the settings window and the sheet is still over the first window: {}", says(cx, &o));
    assert!(says(cx, &o).contains("page: agents"), "{}", says(cx, &o));
    assert_eq!(picked(cx, &o), (Some(VendorId::Codex), Some(VendorId::Codex)));
}
