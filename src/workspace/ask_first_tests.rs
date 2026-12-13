//! The switches of the card `Ask first` of Settings, General (`ask_first.rs`): closing a tab or a pane where a program runs in front of its shell, and taking the pin off a tab. Each asks once, the way
//! that closing a pinned tab does, and the same press again after the reading closes or unpins; a switch that is off asks nothing. (Archive, which is a row of the Sessions panel, is
//! `card/ask_archive_tests.rs`.) No tab here is in a real folder, and no program runs: a pane says which program is in front, as the server of a window tells it.
//! Closing asks as the window comes (the switch is on unless the file says off); what it asks with, and what the answers do, is `close_ask_tests.rs`.

use super::close_ask::Stand;
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What a pane that has a program in front of its shell asks when it is closed, and what a person reads of it.
const RUNNING: &str = "A program is running in it. Close it again to confirm";
const UNPIN: &str = "Unpin this tab? Unpin it again to confirm";

/// A window with no pane of its own, made with `text` as its file.
fn a_workspace(cx: &mut TestAppContext, text: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let config = Config::parse(text).expect("the file is right");
    popover_kit::window(cx, move |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
        ws._scan = None;
        ws._quiet = None;
        ws._news = None;
        ws.files.watch = None;
        ws.projects.watch = None;
        let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in ids {
            ws.session.unregister(id);
        }
        ws.tabs.clear();
        ws.panes.clear();
        ws
    })
}

/// A tab of one pane that the server of the test never heard of, with `process` in front: a program (`cursio`) or a shell at its prompt (`zsh`, which holds nothing). Its id is the answer.
fn attach(ws: &mut Workspace, id: PaneId, process: &str, pinned: bool, window: &mut Window, cx: &mut Context<Workspace>) -> u64 {
    let info = PaneInfo { pid: id + 100, process: process.to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) };
    let attached = ws.attach_pane(&info, window, cx);
    ws.session.unregister(attached);
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(attached), focused: attached, name: None, kept_with: None, pinned, zoomed: None });
    tab
}

/// What the window said last on the pane of the tab in front, where an ask is put.
fn said(ws: &Workspace) -> Option<String> {
    let id = ws.tabs.get(ws.active)?.focused;
    ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
}

/// The question has been read: the press that comes now is the answer.
fn read(ws: &mut Workspace) {
    ws.closing_pinned.age_for_test(Duration::from_secs(1));
    ws.asking.age_for_test(Duration::from_secs(1));
}

fn pinned(ws: &Workspace, tab: u64) -> bool {
    ws.tabs.iter().find(|found| found.id == tab).is_some_and(|found| found.pinned)
}

#[gpui_kit::test]
fn a_tab_with_a_program_in_it_asks_before_it_closes_where_the_switch_is_on_and_a_shell_at_its_prompt_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, "ask_before_close_running = true\n");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach(ws, 1, "cursio", false, window, cx);
            attach(ws, 2, "zsh", false, window, cx);
            attach(ws, 3, "cursio", false, window, cx);
            attach(ws, 4, "zsh", false, window, cx);
            ws.active = 0;

            // Mended to the new fact: the tab with a program asks with the card that names the program, not with the line on the pane; it stays, and the same press after the reading closes it.
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 4, "the first press asks and closes nothing");
            assert!(ws.close_ask.is_open(), "the card is up");
            assert_eq!(ws.close_ask.named().iter().map(|line| line.stand).collect::<Vec<_>>(), [Stand::Program], "and it names the program");
            assert_eq!(said(ws), None, "no line says it as well");
            read(ws);
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 3, "the same press after the reading closes it");
            assert!(!ws.close_ask.is_open(), "and the card goes with the tab");

            // A shell at its prompt holds nothing: one press closes it, with the switch on.
            ws.request_close_tab(0, window, cx);
            assert_eq!(ws.tabs.len(), 2, "a shell at its prompt closes on one press");

            // The pane that is the whole tab asks as the tab does, by the key of a pane.
            ws.request_close_pane(3, false, window, cx);
            assert_eq!(ws.tabs.len(), 2, "the pane with a program in it asks first");
            assert!(ws.close_ask.is_open(), "with the card");
            read(ws);
            ws.request_close_pane(3, false, window, cx);
            assert_eq!(ws.tabs.len(), 1);
        })
    });
}

// Mended to the new fact: the switch is on as the window comes, so the empty file asks and only a file that says off closes on one press, and then the line at the foot says what ended.
#[gpui_kit::test]
fn a_tab_with_a_program_in_it_asks_as_the_window_comes_and_closes_on_one_press_where_the_switch_is_off(cx: &mut TestAppContext) {
    for (text, asks) in [("", true), ("ask_before_close_running = true\n", true), ("ask_before_close_running = false\n", false)] {
        let (_guard, handle, workspace) = a_workspace(cx, text);
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                attach(ws, 1, "cursio", false, window, cx);
                attach(ws, 2, "zsh", false, window, cx);
                ws.active = 0;
                ws.request_close_tab(0, window, cx);
                if asks {
                    assert_eq!((ws.tabs.len(), ws.close_ask.is_open()), (2, true), "{text:?}: the first press asks and closes nothing");
                } else {
                    assert_eq!(ws.tabs.len(), 1, "{text:?}: the switch is off, and a program in front is closed with its tab on one press");
                    let told = said(ws).unwrap_or_default().to_lowercase();
                    assert!(told.contains("cursio"), "{text:?}: and the foot says what ended: {told:?}");
                }
            })
        });
    }
}

#[gpui_kit::test]
fn closing_the_other_tabs_asks_once_for_the_lot_and_names_the_programs(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, "ask_before_close_running = true\n");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let kept = attach(ws, 1, "zsh", false, window, cx);
            attach(ws, 2, "cursio", false, window, cx);
            attach(ws, 3, "cursio", false, window, cx);
            attach(ws, 4, "zsh", false, window, cx);
            ws.active = 0;
            ws.close_tabs_but(kept, false, window, cx);
            assert_eq!(ws.tabs.len(), 4, "the first press asks and closes nothing");
            // Mended to the new fact: the lot asks with ONE card that names the two programs, as the cross of one tab does, and no line counts them; the shells are not named.
            assert!(ws.close_ask.is_open(), "with one card");
            assert_eq!(ws.close_ask.named().len(), 2, "the two programs are named, the shells are not");
            assert_eq!(said(ws), None, "and no line says it as well");
            read(ws);
            ws.close_tabs_but(kept, false, window, cx);
            assert_eq!(ws.tabs.len(), 1, "the same press after the reading closes the three");
        })
    });
}

#[gpui_kit::test]
fn taking_a_pin_off_asks_where_the_switch_is_on_and_putting_one_on_never_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, "ask_before_unpin = true\n");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let first = attach(ws, 1, "zsh", true, window, cx);
            let second = attach(ws, 2, "zsh", false, window, cx);
            ws.active = 0;

            ws.set_pinned(second, true, cx);
            assert!(pinned(ws, second), "a pin goes on at once");
            assert_eq!(said(ws), None, "and nothing is asked");

            ws.set_pinned(first, false, cx);
            assert!(pinned(ws, first), "the first press asks and takes nothing off");
            assert_eq!(said(ws).as_deref(), Some(UNPIN));
            read(ws);
            ws.set_pinned(first, false, cx);
            assert!(!pinned(ws, first), "the same press after the reading takes it off");

            // The question is of one tab: a press on another tab's pin is a question of its own, and the first is dropped for it.
            ws.set_pinned(first, true, cx);
            ws.set_pinned(second, false, cx);
            assert!(pinned(ws, second), "asked for the second tab");
            ws.set_pinned(first, false, cx);
            assert!(pinned(ws, first), "asked for the first tab, and the question of the second is dropped");
            read(ws);
            ws.set_pinned(second, false, cx);
            assert!(pinned(ws, second), "an answer that was read for the first tab is not one for the second");
        })
    });
}

#[gpui_kit::test]
fn taking_a_pin_off_is_one_press_as_it_always_was_where_the_switch_is_off(cx: &mut TestAppContext) {
    for text in ["", "ask_before_unpin = false\n"] {
        let (_guard, handle, workspace) = a_workspace(cx, text);
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let first = attach(ws, 1, "zsh", true, window, cx);
                ws.active = 0;
                ws.set_pinned(first, false, cx);
                assert!(!pinned(ws, first), "{text:?}: one press takes the pin off");
                assert_eq!(said(ws), None, "{text:?}: and nothing is asked");
            })
        });
    }
}

#[test]
fn what_closing_says_of_programs_that_run_is_one_line_with_the_count() {
    assert_eq!(super::ask_first::running_asks(0), None);
    assert_eq!(super::ask_first::running_asks(1).as_deref(), Some(RUNNING));
    assert_eq!(super::ask_first::running_asks(3).as_deref(), Some("3 programs are running in them. Close it again to confirm"));
}
