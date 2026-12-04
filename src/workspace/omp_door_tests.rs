//! Tests of the sheet of omp's settings over omp's own screen (`omp_door`): the line `omp settings` is in the head menu of a pane that
//! shows omp's screen and in no other pane's that is not a Thread of omp, the sheet that it opens begins on Appearance and says that the
//! omp that is running has a change at once, the tab that was picked is where the next one begins, the keyboard is in the sheet while it is
//! open and back on the screen when it is put away, and the roles of omp's models are fields where the pane knows no models.

use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, window};
use super::*;
use crate::omp_config::{Error, Out, Runner};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::sync::Mutex;

/// The `omp config` of these tests: a setting in Appearance and two in Model, and every `set` and `reset` is answered as asked.
struct StandIn {
    calls: Mutex<Vec<Vec<String>>>,
}

impl Runner for StandIn {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        self.calls.lock().unwrap().push(args.to_vec());
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let stdout = match words.as_slice() {
            ["config", "list", "--json"] => r#"{
  "theme.dark": {"type": "string", "value": "gruvbox", "description": "Theme file for dark mode"},
  "defaultThinkingLevel": {"type": "enum", "value": "high", "description": "How much the model thinks by default"},
  "prewalk.enabled": {"type": "boolean", "value": false, "description": "Walk the project before the first message"}
}"#
            .to_string(),
            ["config", "list"] => "[appearance]\n  theme.dark = gruvbox (string)\n\n[model]\n  defaultThinkingLevel = high (minimal|low|medium|high|xhigh|max|auto)\n  prewalk.enabled = false (boolean)\n".to_string(),
            ["config", "set", id, value, "--json"] => format!(r#"{{"key":"{id}","value":"{value}"}}"#),
            other => return Ok(Out { status: 1, stdout: String::new(), stderr: format!("unexpected args: {other:?}") }),
        };
        Ok(Out { status: 0, stdout, stderr: String::new() })
    }
}

fn stand_in() -> Arc<StandIn> {
    Arc::new(StandIn { calls: Mutex::new(Vec::new()) })
}

/// An omp that is not there: every call fails the way a missing program does.
struct Missing;

impl Runner for Missing {
    fn run(&self, _: &[String]) -> Result<Out, Error> {
        Err(Error::NoOmp("omp is not installed or was not found on PATH".to_string()))
    }
}

const OMP: PaneId = 61;
const CLAUDE: PaneId = 62;
const SHELL: PaneId = 63;
const ENDED: PaneId = 64;

/// A window with four panes in Terminal form: omp's screen, Claude Code's, a shell, and the screen of an omp that has ended.
fn panes_of_four(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[OMP, CLAUDE, SHELL, ENDED], "main", window, cx);
        ws.panes[&OMP].terminal.update(cx, |terminal, _| terminal.process = Some("omp".to_string()));
        ws.panes[&CLAUDE].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws.panes[&ENDED].terminal.update(cx, |terminal, _| {
            terminal.process = Some("omp".to_string());
            terminal.exited = Some(0);
        });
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

/// The sheet over the screen of this pane says its words, or None when it is shut.
fn said(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update_window(handle, |_, _, cx| workspace.read(cx).panes[&id].omp_sheet.as_ref().map(|door| door.report(cx))).unwrap()
}

/// The line `omp settings` of the pane's head menu is clicked: the menu is opened by hand, as the pane's `...` does.
fn press_omp_settings(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(id, at, window, cx))).unwrap();
    click(cx, handle, "pane-menu-", "pane-menu-omp-settings");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

#[gpui_kit::test]
fn the_head_menu_of_a_pane_that_shows_omps_screen_has_omp_settings_and_no_other_terminal_pane_has(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = panes_of_four(cx);
    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        let keys_of = |id: PaneId| -> Vec<String> {
            pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx)).keys().into_iter().flatten().map(str::to_string).collect()
        };
        assert!(keys_of(OMP).contains(&"omp-settings".to_string()), "omp's screen has the line: {:?}", keys_of(OMP));
        assert!(!keys_of(CLAUDE).contains(&"omp-settings".to_string()), "Claude Code's screen has none: {:?}", keys_of(CLAUDE));
        assert!(!keys_of(SHELL).contains(&"omp-settings".to_string()), "a shell has none: {:?}", keys_of(SHELL));
        assert!(!keys_of(ENDED).contains(&"omp-settings".to_string()), "an omp that has ended has no program to change: {:?}", keys_of(ENDED));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_opens_the_sheet_on_appearance_with_the_words_of_omps_own_screen_and_the_keyboard_is_in_it_until_esc(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = panes_of_four(cx);
    let runner = stand_in();
    let _in_place = crate::chat_ui::stand_in_for_omp(runner.clone());
    assert_eq!(said(cx, handle, &workspace, OMP), None, "the sheet is shut until it is asked for");

    press_omp_settings(cx, handle, &workspace, OMP);
    let first = said(cx, handle, &workspace, OMP).expect("the line opened the sheet over omp's screen");
    assert!(first.contains("omp settings: ready, tab appearance"), "a sheet over omp's own screen begins on Appearance:\n{first}");
    assert!(
        first.contains("omp foot: Saved in ~/.omp/agent on this computer; a running omp picks changes up at once"),
        "the foot says that omp has a change at once, in the words of the screen and not of a thread:\n{first}"
    );
    assert!(!first.contains("omp rows: 0"), "the settings were read: {first}");
    assert_eq!(said(cx, handle, &workspace, CLAUDE), None, "no other pane has a sheet");
    assert!(runner.calls.lock().unwrap().iter().any(|call| call.join(" ") == "config list --json"), "omp's own `config` was asked");

    // The sheet is the drawn one, over the pane: its tabs are on the page, and the keyboard is in it and not on the screen under it.
    let names = super::popover_kit::drawn(cx, handle, "omp-");
    assert!(names.contains(&"omp-tab-appearance".to_string()) && names.contains(&"omp-settings".to_string()), "the sheet is drawn: {names:?}");
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        let pane = &ws.panes[&OMP];
        assert!(pane.focus_handle(cx).is_focused(window), "the pane's keyboard is the sheet's while it is open");
        assert!(!pane.view.read(cx).focus.is_focused(window), "and not the screen's under it");
        // What is typed (as the input method does it, and as a script's `type` step does) goes to the sheet's search.
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.type_text("timeout", window, cx))).unwrap();
    let searched = said(cx, handle, &workspace, OMP).unwrap();
    assert!(searched.contains("search \"timeout\""), "typed words are the sheet's search:\n{searched}");

    // Esc clears the search first, as it does over a Thread; the next puts the sheet away, and the keyboard is on the screen again.
    let esc = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.press("escape", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    esc(cx);
    let cleared = said(cx, handle, &workspace, OMP).expect("the first Esc leaves the sheet where it is");
    assert!(cleared.contains("search \"\""), "and clears the search:\n{cleared}");
    esc(cx);
    cx.update_window(handle, |_, window, cx| {
        let pane = &workspace.read(cx).panes[&OMP];
        assert!(pane.omp_sheet.is_none(), "Esc puts the sheet away");
        assert!(pane.view.read(cx).focus.is_focused(window), "the keyboard is on omp's screen again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_tab_that_was_picked_over_omps_screen_is_where_the_next_sheet_over_it_begins(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = panes_of_four(cx);
    let _in_place = crate::chat_ui::stand_in_for_omp(stand_in());

    press_omp_settings(cx, handle, &workspace, OMP);
    assert!(said(cx, handle, &workspace, OMP).unwrap().contains("tab appearance"));
    click(cx, handle, "omp-tab-", "omp-tab-model");
    assert!(said(cx, handle, &workspace, OMP).unwrap().contains("tab model"), "the pick took");

    // The line once more puts it away (a toggle, as `/settings` is in a Thread), and again opens a new sheet on the tab that was left.
    press_omp_settings(cx, handle, &workspace, OMP);
    assert_eq!(said(cx, handle, &workspace, OMP), None, "the line is a toggle");
    press_omp_settings(cx, handle, &workspace, OMP);
    let again = said(cx, handle, &workspace, OMP).expect("the line opened the sheet again");
    assert!(again.contains("omp settings: ready, tab model"), "the next sheet begins where the last one was left:\n{again}");
}

#[gpui_kit::test]
fn over_omps_screen_the_roles_of_its_models_are_fields_that_write_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = panes_of_four(cx);
    let _in_place = crate::chat_ui::stand_in_for_omp(stand_in());
    let dir = std::env::temp_dir().join(format!("cursio-omp-door-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.yml"), "modelRoles:\n  default: anthropic/claude-opus-4-6\n").unwrap();

    // The roles are read from the profile's folder when the sheet opens; the Model tab is where this sheet was left.
    crate::testkit::acp::omp_rpc::with_test_omp_agent_dir(&dir, || press_omp_settings(cx, handle, &workspace, OMP));
    click(cx, handle, "omp-tab-", "omp-tab-model");
    let page = said(cx, handle, &workspace, OMP).unwrap();
    assert!(page.contains("omp role default: anthropic/claude-opus-4-6") && page.contains("omp role smol: Not set"), "the five roles are on the Model tab:\n{page}");

    // A screen offers no list of models, so a role is a field: click it, type the model, Enter.
    click(cx, handle, "omp-set-modelroles-", "omp-set-modelroles-smol");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.type_text("openai/gpt-5-mini", window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    let written = crate::acp::omp_rpc::OmpModelConfig::load_from_dir(&dir);
    assert_eq!(written.roles.get("smol").map(String::as_str), Some("openai/gpt-5-mini"), "the role is in omp's file: {:?}", written.roles);
    assert_eq!(written.roles.get("default").map(String::as_str), Some("anthropic/claude-opus-4-6"), "and the others are as they were");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_sheet_over_omps_screen_that_could_not_read_has_its_retry_and_no_way_to_the_screen_it_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = panes_of_four(cx);
    let _in_place = crate::chat_ui::stand_in_for_omp(Arc::new(Missing));

    press_omp_settings(cx, handle, &workspace, OMP);
    let names = super::popover_kit::drawn(cx, handle, "omp-");
    assert!(names.contains(&"omp-failed".to_string()) && names.contains(&"omp-retry".to_string()), "the failure says so and can be tried again: {names:?}");
    assert!(!names.contains(&"omp-open-terminal".to_string()), "a way to omp's screen is no use over omp's screen: {names:?}");
}
