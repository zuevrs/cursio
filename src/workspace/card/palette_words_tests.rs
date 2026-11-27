//! The palette lines of his b4163 in a window: `Focus filter` puts the keyboard in the filter at the foot of the tab list and is offered only where that filter is drawn; `Refresh sessions` lets go of what was read of the earlier
//! sessions, and is offered while some are shown; the two lists of the updates open on the value in use and a pick hands on what the page of Settings writes; `Copy debug info` puts the report of the page Diagnostics on the
//! clipboard, with no word of anything that was said in the window. A test says that a row is offered and that a thing happened, never how it looks.

use super::past_rows_tests::{foot_has_the_keyboard, sessions_of, window_of};
use super::session_archive_tests::settle;
use super::*;
use crate::config::{Config, TabsLayout, UpdateChannel};
use crate::config_edit::Pick;
use crate::palette::{Choice, Command};
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::palette_scene_tests::{Opened, find_command, list_is_open, open, palette_says, press, type_words};
use crate::workspace::update_levels::Level;
use crate::workspace::{Workspace, WorkspaceEvent};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// The command is run as a pick of the palette runs it, with no frame between its end and what the caller reads.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
}

/// The lines that the window tells the shell, in order.
fn listen_for_tells(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let told = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(text) = event {
                heard.borrow_mut().push(text.clone());
            }
        })
    });
    (told, listening)
}

/// The row that the keys are on, as the script reads it.
fn lit(said: &str) -> String {
    said.lines().find(|line| line.starts_with("  > ")).unwrap_or_else(|| panic!("a row is lit: {said}")).to_string()
}

#[gpui_kit::test]
fn focus_filter_is_offered_where_the_filter_is_drawn_and_puts_the_keyboard_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, false, 3, sessions_of("focus-filter", 2));
    settle(cx, handle);
    assert!(offered(cx, &view, Command::FocusFilter), "the tabs are in the list");
    assert!(!foot_has_the_keyboard(cx, handle, &view), "the keyboard is not in the filter to begin with");
    run(cx, handle, &view, Command::FocusFilter);
    settle(cx, handle);
    assert!(foot_has_the_keyboard(cx, handle, &view), "the keyboard is in the filter of the foot");
    // A list that is put away has no filter drawn, and tabs along the top have no list.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.away = true;
            cx.notify();
        })
    });
    assert!(!offered(cx, &view, Command::FocusFilter), "a list that is put away has no filter");
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.away = false;
            ws.config.tabs = TabsLayout::Horizontal;
            cx.notify();
        })
    });
    assert!(!offered(cx, &view, Command::FocusFilter), "tabs along the top have none");
}

#[gpui_kit::test]
fn focus_filter_does_nothing_where_no_filter_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Horizontal, false, 2, sessions_of("focus-filter-top", 2));
    settle(cx, handle);
    assert!(!offered(cx, &view, Command::FocusFilter));
    run(cx, handle, &view, Command::FocusFilter);
    settle(cx, handle);
    assert!(!foot_has_the_keyboard(cx, handle, &view), "a key bound to it by hand goes nowhere in a window that has no such filter");
}

#[gpui_kit::test]
fn refresh_sessions_is_offered_while_sessions_are_shown_and_lets_go_of_what_was_read(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, false, 1, sessions_of("refresh", 3));
    settle(cx, handle);
    // Nothing of the sessions is shown: the switch of the rows is off and no door was asked for.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.past = false;
            cx.notify();
        })
    });
    assert!(!offered(cx, &view, Command::RefreshSessions), "no session is shown, so there is nothing to read again");
    // The rows of the list are shown while the switch is on.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.past = true;
            cx.notify();
        })
    });
    assert!(offered(cx, &view, Command::RefreshSessions), "the rows of the past sessions are shown");
    assert!(cx.update(|cx| view.read(cx).files.card.earlier.is_some()), "the sessions were read");
    let (told, _listening) = listen_for_tells(cx, &view);
    run(cx, handle, &view, Command::RefreshSessions);
    assert!(cx.update(|cx| view.read(cx).files.card.earlier.is_none()), "what was read is let go of, to be read again");
    assert_eq!(told.borrow().len(), 1, "one line says that they are read again: {:?}", told.borrow());
}

#[gpui_kit::test]
fn refresh_sessions_is_offered_over_the_card_of_the_sessions_as_well(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, true, 1, sessions_of("refresh-open", 3));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.past = false;
            cx.notify();
        })
    });
    settle(cx, handle);
    assert!(offered(cx, &view, Command::RefreshSessions), "a door to the sessions was asked for, and they are shown");
}

/// The command is found by words that do not begin with `set `: that word narrows the list to the switches of the settings (`palette.rs` `rows_for`), and the setting of the same name, Update
/// channel, has its row there, so the title typed as it is written lists that row alone. The words go without it, and the list is narrowed to the commands (Command-]), as a hand does it.
fn find_by_its_words(cx: &mut TestAppContext, o: &Opened, command: Command, words: &str) {
    press(cx, o, "cmd-p");
    type_words(cx, o, words);
    press(cx, o, "cmd-]");
    let said = palette_says(cx, o);
    assert!(said.contains("narrowed: Commands") && said.contains(&format!("> {}", command.label())), "the row that is lit is the command's own: {said}");
}

#[gpui_kit::test]
fn the_update_channel_list_lights_the_channel_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "update_channel = \"preview\"\n");
    find_by_its_words(cx, &o, Command::SetUpdateChannel, "update channel");
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: values"), "the page of the values: {said}");
    assert!(said.contains("2 results"), "{said}");
    assert!(lit(&said).contains("UpdateChannel(Preview), in use"), "the channel in use is the one that is lit: {said}");
    press(cx, &o, "up");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::UpdateChannel(UpdateChannel::Stable)]);
    assert!(!list_is_open(cx, &o), "the page is gone");
    let written = Config::parse(&crate::config_edit::apply("update_channel = \"preview\"\n", &o.heard.borrow()[0].changes()).unwrap()).unwrap();
    assert_eq!(written.update_channel(), UpdateChannel::Stable);
}

#[gpui_kit::test]
fn the_update_automation_list_lights_the_step_the_file_stands_on_and_a_pick_hands_on_what_the_switches_write(cx: &mut TestAppContext) {
    let file = "check_updates = false\n";
    let o = open(cx, file);
    find_command(cx, &o, Command::SetUpdateAutomation);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: values"), "the page of the values: {said}");
    assert!(said.contains("3 results"), "a Mac has the three steps: {said}");
    assert!(lit(&said).contains(&format!("{:?}, in use", Level::Off.pick(false))), "the look is off, so the first step is the one that is lit: {said}");
    press(cx, &o, "down");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Level::Look.pick(false)]);
    assert!(!list_is_open(cx, &o), "the page is gone");
    let written = Config::parse(&crate::config_edit::apply(file, &o.heard.borrow()[0].changes()).unwrap()).unwrap();
    assert!(written.check_updates() && !written.download_updates(), "the look is on and the download is off");
}

fn asks() -> PaneStatus {
    PaneStatus {
        state: AgentState::Waiting,
        message: Some("May I run the tests of the private project?".to_string()),
        serial: 1,
        task: Some("Fix the build of the private project".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

#[gpui_kit::test]
fn copy_debug_info_puts_the_report_of_diagnostics_on_the_clipboard_and_no_word_that_was_said_in_the_window(cx: &mut TestAppContext) {
    let o = open(cx, "");
    cx.update(|cx| o.view.update(cx, |ws, cx| ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(asks()))));
    let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
    let look = crate::doctor::standing::sample_look_at(&home);
    let (told, _listening) = listen_for_tells(cx, &o.view);
    cx.update(|cx| o.view.update(cx, |ws, cx| ws.debug_info_found(&look, &[], false, cx)));
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("text is on the clipboard");
    assert_eq!(copied, crate::doctor::standing::report_text(&look, &[], false, &home), "the text that the page Diagnostics copies");
    assert!(home.is_empty() || !copied.contains(&home), "the home folder is written `~`");
    for said in ["May I run the tests", "Fix the build", "private project"] {
        assert!(!copied.contains(said), "a word of a message is in the report: {said}");
    }
    assert_eq!(told.borrow().len(), 1, "one line says that it was copied: {:?}", told.borrow());
}

#[gpui_kit::test]
fn the_command_does_not_ask_the_real_session_server_in_a_test(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let (told, _listening) = listen_for_tells(cx, &o.view);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    run(cx, o.handle, &o.view, Command::CopyDebugInfo);
    settle(cx, o.handle);
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("before"), "no look was made, so nothing was written");
    assert!(told.borrow().is_empty());
    assert!(offered(cx, &o.view, Command::CopyDebugInfo), "the command is listed all the same");
}
