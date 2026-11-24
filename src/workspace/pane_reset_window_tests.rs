//! `Reset terminal` of a pane (`pane_reset.rs`): what the pane's screen is after it, the line between Clear screen and Restart shell in the menu of a Terminal and none in a Thread's, the palette's command,
//! and the tool of the head that a person turned on. The window is GPUI's test platform and the panes are stand-ins, whose screens are fed what a program would have printed.

use super::chrome_window_tests::{a_thread, hear, scene};
use super::float_window_tests::{open, run};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, spots};
use super::*;
use crate::chrome_buttons::Hidden;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

/// What a program printed on the screen of the pane: the stand-in has no program, and the bytes go to the emulator as a program's would.
fn print(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId, bytes: &str) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&id].terminal.clone();
        Processor::<StdSyncHandler>::new().advance(&mut *terminal.read(cx).term.lock(), bytes.as_bytes());
    });
}

/// How many lines have scrolled off above the screen of the pane, and whether a program has the mouse reported to it.
fn screen_of(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> (usize, bool) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&id].terminal.clone();
        let term = terminal.read(cx).term.lock();
        (term.history_size(), term.mode().contains(TermMode::MOUSE_REPORT_CLICK))
    })
}

/// Lines enough to scroll a screen, and the mouse reported as letters.
fn something_was_left_on() -> String {
    let lines: String = (0..300).map(|n| format!("line {n}\r\n")).collect();
    format!("{lines}\x1b[?1000h")
}

#[gpui_kit::test]
fn a_reset_makes_the_screen_of_the_pane_new_and_leaves_the_other_panes_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    for id in [1, 2] {
        print(cx, &view, id, &something_was_left_on());
    }
    assert!(screen_of(cx, &view, 1).0 > 0 && screen_of(cx, &view, 1).1, "the screen of pane 1 has lines above it and the mouse on");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::ResetTerminal, window, cx));
    assert_eq!(screen_of(cx, &view, 1), (0, false), "the pane that had the keyboard is new");
    assert!(screen_of(cx, &view, 2).0 > 0 && screen_of(cx, &view, 2).1, "and the other pane of the tab is what it was");
    let said = cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()));
    assert_eq!(said.as_deref(), Some("Terminal reset"), "the pane says what was done");
}

#[gpui_kit::test]
fn the_menu_of_a_terminal_has_the_line_between_clear_screen_and_restart_shell_and_the_palette_lists_the_command(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    for kind in [PaneMenuKind::Screen, PaneMenuKind::Head] {
        let keys: Vec<String> = cx.update(|cx| {
            let ws = view.read(cx);
            pane_menu_lines(kind, ws.pane_facts(1, kind, cx)).keys().into_iter().flatten().map(str::to_string).collect()
        });
        let at = |key: &str| keys.iter().position(|have| have == key).unwrap_or_else(|| panic!("{kind:?} has no {key}: {keys:?}"));
        assert!(at("clear") < at("reset") && at("reset") < at("restart"), "{kind:?}: {keys:?}");
    }
    assert!(Command::ALL.contains(&Command::ResetTerminal), "the palette lists the command");
    assert_eq!(Command::ResetTerminal.shortcut(), None, "it has no key of its own");
    let listed = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::ResetTerminal)));
    assert!(listed(cx), "a Terminal is in front");
    // Pressed in the menu, the line resets the pane the menu is of and not the one with the keyboard.
    print(cx, &view, 2, &something_was_left_on());
    run(cx, handle, &view, |ws, window, cx| ws.open_head_menu(2, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx));
    click(cx, handle, "pane-menu-", "pane-menu-reset");
    assert_eq!(screen_of(cx, &view, 2), (0, false), "the pane of the menu is new");
}

#[gpui_kit::test]
fn a_thread_has_no_screen_to_reset_and_neither_the_menu_nor_the_palette_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 1000.0, &[1, 2], None, None);
    hear(cx, handle, &view, 2, &a_thread(2, "Done."));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    assert!(cx.update(|cx| view.read(cx).panes[&2].shows_chat()), "pane 2 shows a Thread");
    let keys: Vec<String> = cx.update(|cx| {
        let ws = view.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(2, PaneMenuKind::Head, cx)).keys().into_iter().flatten().map(str::to_string).collect()
    });
    assert!(!keys.iter().any(|key| key == "reset") && keys.iter().any(|key| key == "rename"), "a Thread can be named and has no screen: {keys:?}");
    assert!(!cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::ResetTerminal))), "the palette does not list it");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::ResetTerminal, window, cx));
    let said = cx.update(|cx| view.read(cx).panes[&2].note.as_ref().map(|note| note.text.clone()));
    assert_eq!(said, None, "and the command does nothing there");
}

#[gpui_kit::test]
fn the_tool_of_the_head_is_off_until_a_person_turns_it_on_and_resets_its_own_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    assert!(spots(cx, handle, "pane-reset-").is_empty(), "no head draws it while nothing was turned on");
    run(cx, handle, &view, |ws, _, _| {
        ws.config.pane_buttons_hidden = Some(Hidden::default().with("pane-reset", false).written().to_vec());
    });
    let boxes = spots(cx, handle, "pane-reset-");
    assert!(boxes.contains_key("pane-reset-1") && boxes.contains_key("pane-reset-2"), "every Terminal of the tab has the tool: {:?}", boxes.keys().collect::<Vec<_>>());
    for id in [1, 2] {
        print(cx, &view, id, &something_was_left_on());
    }
    click(cx, handle, "pane-reset-", "pane-reset-2");
    assert_eq!(screen_of(cx, &view, 2), (0, false), "the tool is the pane's own: it resets that pane");
    assert!(screen_of(cx, &view, 1).0 > 0, "and no other");
}
