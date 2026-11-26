//! What the window with no tab hears (`empty_window.rs`, `fix97_empty_window_keys`). The window that stays when the last tab is closed
//! registered two actions, New Tab and the palette, where the window with tabs registers some fifty, so a person who had just closed
//! the last tab pressed Shift-Cmd-T (the way back, as in a browser), Shift-Cmd-L or an interface zoom key, or chose the same in a menu,
//! and nothing happened (r106's picture of this window was drawn in the Light inks over a dark ground because its `theme` step reached no
//! one). The first part is the window of the Workspace alone, with the key map of the app: each key is pressed in a window with no tab and
//! what it did is read. The second part is the window as it really is, the shell over the workspace, because the shell's own root already
//! hears four of the actions of the list (Settings, Welcome, Minimize and Zoom): it holds that, the keyboard that must come back to the
//! window when a sheet or the palette goes, and that every action that the keys and the menus offer is either heard here or named in
//! `empty_window::NOT_HEARD` with its reason, so that a new one is a choice. GPUI's test window cannot minimize or zoom (`unimplemented!`),
//! so those two are asked whether they are heard and are never dispatched.

use super::door_tests::{quiet_workspace, tab_of};
use super::empty_window::NOT_HEARD;
use super::popover_kit::window;
use super::*;
use crate::config::{AcpAgentConfig, Config, State};
use crate::session::Session;
use crate::shell::Shell;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, KeyContext, OwnedMenuItem, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the window told its shell, in words (the events that these keys make; the others are `other`).
type Told = Rc<RefCell<Vec<String>>>;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The window of the Workspace alone, with the app's own keys and menus, one tab of one stand-in pane, drawn once. `agent` is a stand-in
/// that New Thread may start (the catalogue is only it).
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        let mut ws = quiet_workspace(window, cx);
        // The only agent there is is `sh` under a made-up name, and it is the default: nothing is started (the session is closed).
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = vec![AcpAgentConfig { name: "Stand In".into(), command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() }];
        ws.config.default_chat_agent = Some("Stand In".into());
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        // The folder of the pane is one that is there, as a person's is: a folder that is gone is not gone back to (`reopen_closed_tab`).
        let (terminal, folder) = (ws.panes[&1].terminal.clone(), std::env::temp_dir());
        terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// The last tab is closed the way the window closes it, and the window is told that it is empty, as the shell tells it.
fn close_the_last_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn empty(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).is_empty_window()), "the scene is the window with no tab");
    (guard, handle, view)
}

fn words_of(event: &WorkspaceEvent) -> String {
    match event {
        WorkspaceEvent::Appearance(appearance) => format!("appearance {appearance:?}"),
        WorkspaceEvent::Setting(pick) => format!("setting {pick:?}"),
        WorkspaceEvent::Settings => "settings".to_string(),
        WorkspaceEvent::Welcome => "welcome".to_string(),
        WorkspaceEvent::Tell(text) => format!("tell {text}"),
        _ => "other".to_string(),
    }
}

/// What the window tells its shell from now on.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Told {
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| log.borrow_mut().push(words_of(event))).detach();
    });
    told
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

fn dark(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).theme.appearance == Appearance::Dark)
}

/// Whether the keyboard is in the window itself (the empty one's own handle), which is where its keys are heard.
fn keyboard_in_window(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let own = view.read(cx).empty_focus.clone();
        own.is_focused(window)
    })
    .expect("the window is open")
}

/// The name of an action without its namespace, as `NOT_HEARD` has it.
fn short(action: &dyn Action) -> String {
    action.name().rsplit("::").next().unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn shift_cmd_l_changes_the_look_of_the_window_with_no_tab_and_the_second_press_changes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = empty(cx);
    let told = listen(cx, &view);
    assert!(dark(cx, &view));
    press(cx, handle, "cmd-shift-l");
    assert!(!dark(cx, &view), "Light and Dark is heard in the window with no tab: it went to Light");
    assert_eq!(*told.borrow(), ["appearance Light"], "and the other computers are told, as for the window with tabs");
    press(cx, handle, "cmd-shift-l");
    assert!(dark(cx, &view), "the second press is back in Dark");
    assert_eq!(told.borrow().len(), 2);
    assert!(cx.update(|cx| view.read(cx).is_empty_window()), "it is the window with no tab all the while");
}

#[gpui_kit::test]
fn the_menus_light_or_dark_reaches_the_window_with_no_tab_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = empty(cx);
    let item = menu_action(cx, "View", "Light or Dark");
    cx.update_window(handle, |_, window, cx| window.dispatch_action(item, cx)).expect("the window is open");
    settle(cx, handle);
    assert!(!dark(cx, &view), "the item that the menu bar has for it is heard here as the key is");
}

#[gpui_kit::test]
fn shift_cmd_t_gives_back_the_tab_that_was_closed_and_the_keyboard_to_its_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    // The tab carries its name; it is the record that comes back.
    close_the_last_tab(cx, handle, &view);
    assert_eq!(tabs(cx, &view), 0);
    press(cx, handle, "cmd-shift-t");
    assert_eq!(tabs(cx, &view), 1, "Reopen Closed Tab is heard in the window with no tab: the tab is back");
    assert!(!cx.update(|cx| view.read(cx).is_empty_window()), "and the window is not empty any more");
    let (name, in_pane) = cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        let pane = ws.focused_pane().expect("the tab has a pane in front");
        (ws.tabs[0].name.clone(), pane.focus_handle(cx).is_focused(window))
    })
    .expect("the window is open");
    assert_eq!(name.as_deref(), Some("only"), "it is the tab that was closed, with the name it had");
    assert!(in_pane, "the keyboard is in its pane");
    // A second press has nothing to bring back and does nothing (and says it nowhere: a pane would carry the words).
    press(cx, handle, "cmd-shift-t");
    assert_eq!(tabs(cx, &view), 1);
}

#[gpui_kit::test]
fn the_interface_zoom_keys_ask_the_shell_for_the_next_step_the_one_before_and_the_whole(cx: &mut TestAppContext) {
    let (_guard, handle, view) = empty(cx);
    let told = listen(cx, &view);
    let now = crate::scale::percent();
    let up = crate::config::UiScale(now).stepped(true).0;
    let down = crate::config::UiScale(now).stepped(false).0;
    press(cx, handle, "cmd-alt-=");
    press(cx, handle, "cmd-alt--");
    press(cx, handle, "cmd-alt-0");
    let whole = crate::config::UiScale::WHOLE;
    assert_eq!(
        *told.borrow(),
        [format!("setting UiScale({up})"), format!("setting UiScale({down})"), format!("setting UiScale({whole})")],
        "Interface Bigger, Smaller and Actual Size ask the shell, which writes the size and every window takes it up"
    );
}

#[gpui_kit::test]
fn the_keys_of_the_one_search_open_the_projects_and_the_sessions_and_the_keyboard_comes_back_when_they_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = empty(cx);
    press(cx, handle, "cmd-o");
    let (open, projects) = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| (true, palette.read(cx).is_projects())).unwrap_or_default());
    assert!(open && projects, "Go to a Project is heard in the window with no tab");
    press(cx, handle, "escape");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "Escape closes it");
    assert!(keyboard_in_window(cx, handle, &view), "and the keyboard is the window's again, where its keys are heard");
    press(cx, handle, "cmd-shift-s");
    let narrowed = cx.update(|cx| {
        view.read(cx).palette.as_ref().map(|palette| (palette.read(cx).is_one(), palette.read(cx).narrowed() == crate::palette::goto::Narrow::Agents))
    });
    assert_eq!(narrowed, Some((true, true)), "Go to a Session is the one search narrowed to the sessions");
    press(cx, handle, "escape");
    assert!(keyboard_in_window(cx, handle, &view));
    // The proof that it is heard: a key of the window still does its work after the two.
    press(cx, handle, "cmd-t");
    assert_eq!(tabs(cx, &view), 1, "New Tab is still heard after the palette has come and gone");
}

#[gpui_kit::test]
fn new_thread_opens_a_tab_with_the_default_agent_in_the_window_with_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = empty(cx);
    press(cx, handle, "cmd-alt-n");
    assert_eq!(tabs(cx, &view), 1, "New Thread is heard in the window with no tab, as New Tab is");
    let typed = cx.update(|cx| {
        let ws = view.read(cx);
        ws.focused_pane().and_then(|pane| pane.terminal.read(cx).initial_command().map(str::to_string))
    });
    assert!(typed.as_deref().is_some_and(|line| line.contains("acp") && line.contains("Stand In")), "the thread is the default agent's: {typed:?}");
}

/// The keys of the actions that the window with no tab leaves out, as the app binds them; the ones the app has no key for are asked
/// by `is_action_available` alone.
const LEFT_OUT_KEYS: &[(&str, &str)] = &[
    ("CloseTab", "cmd-alt-w"),
    ("RenameTab", "cmd-shift-r"),
    ("PinTab", "cmd-alt-p"),
    ("SplitRight", "cmd-d"),
    ("SplitDown", "cmd-shift-d"),
    ("SplitLeft", "cmd-shift-left"),
    ("NextTab", "cmd-shift-]"),
    ("PreviousTab", "cmd-shift-["),
    ("OpenRecentAgents", "ctrl-tab"),
    ("OpenLeastRecentAgents", "ctrl-shift-tab"),
    ("ShowAllTabs", "cmd-shift-\\"),
    ("ToggleActivityFilter", "cmd-alt-i"),
    ("FocusNextPane", "cmd-]"),
    ("FocusPreviousPane", "cmd-["),
    ("EqualizePanes", "cmd-ctrl-="),
    ("ParkPane", "ctrl-shift-down"),
    ("ParkedPanes", "ctrl-shift-up"),
    ("MoveTabLeft", "ctrl-shift-,"),
    ("MoveTabRight", "ctrl-shift-."),
    ("MoveTabUp", "ctrl-alt-up"),
    ("MoveTabDown", "ctrl-alt-down"),
    ("ZoomPane", "cmd-shift-enter"),
    ("ZenMode", "ctrl-cmd-z"),
    ("NextAttention", "cmd-j"),
    ("NextAgent", "alt-down"),
    ("PreviousAgent", "alt-up"),
    ("IncreaseFontSize", "cmd-="),
    ("DecreaseFontSize", "cmd--"),
    ("ResetFontSize", "cmd-0"),
    ("OpenFind", "cmd-f"),
    ("FindNext", "cmd-g"),
    ("FindPrevious", "cmd-shift-g"),
    ("OpenHistory", "cmd-r"),
    ("InsertRecentPath", "ctrl-cmd-i"),
    ("ToggleFiles", "cmd-b"),
    ("ToggleFilesFill", "cmd-shift-m"),
    ("FindFile", "cmd-shift-b"),
    ("OpenTabs", "cmd-shift-o"),
    ("AskAgent", "cmd-shift-a"),
    ("FocusSessions", "cmd-alt-s"),
    ("FocusFiles", "cmd-alt-f"),
    ("FocusChanges", "cmd-alt-c"),
    ("ContextMenu", "shift-f10"),
    ("SelectTab", "cmd-1"),
    ("PopOutPane", "ctrl-cmd-p"),
    ("SwitchForm", "ctrl-cmd-t"),
    ("SearchInFiles", "cmd-shift-f"),
    ("NextSearchResult", "f4"),
    ("PreviousSearchResult", "shift-f4"),
    ("OpenGallery", "cmd-shift-'"),
    ("OpenBranchPicker", "cmd-alt-."),
    ("GoToRecentPane", "ctrl-cmd-r"),
    ("GoToRecentPaneInTab", "ctrl-cmd-shift-r"),
    ("FocusBackInWindow", "ctrl-cmd-b"),
    ("FocusBackInTab", "ctrl-cmd-shift-b"),
    ("MarkAsUnread", "cmd-alt-u"),
];

#[gpui_kit::test]
fn the_keys_that_the_window_with_no_tab_leaves_out_do_nothing_and_are_named_with_their_reasons(cx: &mut TestAppContext) {
    let (_guard, handle, view) = empty(cx);
    let told = listen(cx, &view);
    let named: BTreeSet<&str> = NOT_HEARD.iter().map(|(name, _)| *name).collect();
    for (name, key) in LEFT_OUT_KEYS {
        assert!(named.contains(name), "{name} is left out here and NOT_HEARD does not say why");
        press(cx, handle, key);
        assert_eq!(tabs(cx, &view), 0, "{name} ({key}) did not open or change a tab");
        assert!(cx.update(|cx| view.read(cx).palette.is_none()), "{name} ({key}) opened nothing");
        assert!(cx.update(|cx| view.read(cx).is_empty_window()), "{name} ({key}) left the window as it was");
        assert!(dark(cx, &view), "{name} ({key}) changed no look");
        assert!(keyboard_in_window(cx, handle, &view), "{name} ({key}) left the keyboard where it was");
    }
    assert_eq!(*told.borrow(), Vec::<String>::new(), "and none of them told the shell anything");
    for (name, reason) in NOT_HEARD {
        assert!(!reason.trim().is_empty(), "{name} has no reason");
    }
}

fn menu_action(cx: &TestAppContext, menu_name: &str, item_name: &str) -> Box<dyn Action> {
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let menu = menus.iter().find(|menu| menu.name.as_ref() == menu_name).unwrap_or_else(|| panic!("missing menu {menu_name}"));
    menu.items
        .iter()
        .find_map(|item| match item {
            OwnedMenuItem::Action { name, action, .. } if name.as_str() == item_name => Some(action.boxed_clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing item {item_name} in {menu_name}"))
}

// ---- the window as it is: the shell over the workspace ------------------------------------------------------------------------------

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing (its session is closed), with the app's keys and menus and a first screen
/// that asks no agent; the one tab it has is closed, and the window is the one with no tab.
fn opened_empty(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let o = Opened { _guard: guard, handle, shell };
    settle(cx, o.handle);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    assert_eq!(local.read_with(cx, |ws, _| ws.tabs.len()), 1, "the shell starts with one tab of a shell that never runs");
    o
}

fn close_its_last_tab(cx: &mut TestAppContext, o: &Opened) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |ws, cx| ws.close_tab_at(0, window, cx))).expect("the window is open");
    settle(cx, o.handle);
    assert!(local.read_with(cx, |ws, _| ws.is_empty_window()), "the window of the shell has no tab now");
}

/// The actions that the app registers for the whole application with `cx.on_action` (`app::run`): a window of the test platform has not
/// run that, so they are not on its path, and they are not the window's to hear.
const APP_WIDE: &[&str] = &["Hide", "HideOthers", "ShowAll", "About", "OpenConfigFile", "OpenGuide"];

#[gpui_kit::test]
fn the_shell_already_hears_settings_welcome_minimize_and_zoom_in_the_window_with_no_tab(cx: &mut TestAppContext) {
    let o = opened_empty(cx);
    close_its_last_tab(cx, &o);
    let heard = o
        .handle
        .update(cx, |_, window, cx| {
            [
                ("OpenSettings", window.is_action_available(&OpenSettings, cx)),
                ("OpenWelcome", window.is_action_available(&OpenWelcome, cx)),
                ("Minimize", window.is_action_available(&Minimize, cx)),
                ("Zoom", window.is_action_available(&Zoom, cx)),
            ]
        })
        .expect("the window is open");
    assert_eq!(heard, [("OpenSettings", true), ("OpenWelcome", true), ("Minimize", true), ("Zoom", true)], "the root of the shell hears them");
    // And Cmd-, does what it does in the window with tabs: the settings are over the window.
    cx.simulate_keystrokes(o.handle, "cmd-,");
    settle(cx, o.handle);
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()), "Cmd-, opens the settings over the window with no tab");
}

#[gpui_kit::test]
fn the_keys_of_the_window_are_heard_again_when_the_settings_go_from_over_the_window_with_no_tab(cx: &mut TestAppContext) {
    let o = opened_empty(cx);
    close_its_last_tab(cx, &o);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    cx.simulate_keystrokes(o.handle, "cmd-,");
    settle(cx, o.handle);
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()));
    cx.simulate_keystrokes(o.handle, "escape");
    settle(cx, o.handle);
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_none()), "Escape closes the settings");
    // The proof that the window has the keyboard: its own keys work.
    cx.simulate_keystrokes(o.handle, "cmd-shift-l");
    settle(cx, o.handle);
    assert!(local.read_with(cx, |ws, _| ws.theme.appearance == Appearance::Light), "Shift-Cmd-L is heard once the settings are gone");
    cx.simulate_keystrokes(o.handle, "cmd-t");
    settle(cx, o.handle);
    assert_eq!(local.read_with(cx, |ws, _| ws.tabs.len()), 1, "and so is Cmd-T");
}

#[gpui_kit::test]
fn every_action_that_the_keys_and_the_menus_offer_is_heard_by_the_window_with_no_tab_or_is_named_with_its_reason(cx: &mut TestAppContext) {
    let o = opened_empty(cx);
    close_its_last_tab(cx, &o);
    // What the keys of the Workspace context (and the ones with no context) and the lines of the menus can send to a window.
    let mut offered: Vec<Box<dyn Action>> = Vec::new();
    cx.update(|cx| {
        let mut here = KeyContext::default();
        here.add("Workspace");
        for binding in cx.key_bindings().borrow().bindings() {
            if binding.predicate().is_none_or(|predicate| predicate.eval(std::slice::from_ref(&here))) {
                offered.push(binding.action().boxed_clone());
            }
        }
    });
    for menu in cx.read(|cx| cx.get_menus()).expect("menus installed") {
        for item in menu.items {
            if let OwnedMenuItem::Action { action, os_action: None, .. } = item {
                offered.push(action);
            }
        }
    }
    let mut seen = BTreeSet::new();
    let (mut not_named, mut named_and_heard) = (Vec::new(), Vec::new());
    for action in &offered {
        let name = short(action.as_ref());
        // What a text field does with a key is the field's own: no action of the kinds of the library is the window's.
        if name == "NoAction" || action.name().starts_with("zed::") || action.name().contains("input::") || !seen.insert(name.clone()) {
            continue;
        }
        if APP_WIDE.contains(&name.as_str()) {
            continue;
        }
        let heard = o.handle.update(cx, |_, window, cx| window.is_action_available(action.as_ref(), cx)).expect("the window is open");
        let named = NOT_HEARD.iter().any(|(left_out, _)| *left_out == name);
        if !heard && !named {
            not_named.push(name);
        } else if heard && named {
            named_and_heard.push(name);
        }
    }
    assert!(
        not_named.is_empty(),
        "these are offered by a key or a menu line, and the window with no tab does not hear them nor says why: register each in \
         `render_empty` or add it to `NOT_HEARD` with its reason: {not_named:?}"
    );
    assert!(named_and_heard.is_empty(), "these are named in NOT_HEARD and are heard: take them out of the list: {named_and_heard:?}");
    // Every row names an action that is offered, so that a row of an action that is gone does not stay.
    let stale: Vec<&str> = NOT_HEARD.iter().map(|(name, _)| *name).filter(|name| !seen.contains(*name)).collect();
    assert!(stale.is_empty(), "NOT_HEARD names actions that no key or menu line offers any more: {stale:?}");
}
